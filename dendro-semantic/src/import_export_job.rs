//! Asynchronous import/export jobs with persistent checkpoints, resumable
//! sharding, failure rollback/pause, idempotent replay and audit trail.
//!
//! Import jobs parse/validate/map a JSON, NDJSON or CSV source against the
//! compiled semantic snapshot (entity fields, required fields, value/cross
//! field constraints and write field/row policies) before batching records to
//! an explicit [`ImportBatchSink`].  Export jobs wrap the explicit
//! materialization plan/file exporter (JSON/CSV) with the same job state
//! machine, checkpoint, rollback and audit contract.
//!
//! Nothing here runs implicitly from compile/sync/activate; callers invoke
//! the explicit job-store methods and provide the sink (for imports) or rows
//! (for exports).

use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use dendro_aef::import_export_job::*;
use dendro_aef::semantic::*;
use serde::{Deserialize, Serialize};
use serde_json::Value as Json;
use sha2::{Digest, Sha256};

use crate::constraints::ValueConstraintValidator;
use crate::draft::{
    field_policy_decision, policies_for_entities, row_policy_allows,
};
use crate::error::{SemanticError, SemanticResult};
use crate::materialization::{
    execute_file_export, rollback_file_export, validate_materialization_plan,
    MaterializationReceipt,
};

pub const ASYNC_JOB_CHECKPOINT_FILE: &str = "async-job.json";
pub const ASYNC_JOB_AUDIT_FILE: &str = "async-job.audit.jsonl";
pub const ASYNC_JOB_LOCK_FILE: &str = "async-job.lock";

static ASYNC_JOB_TMP_COUNTER: AtomicU64 = AtomicU64::new(0);

fn job_err(code: &'static str, message: impl Into<String>) -> SemanticError {
    SemanticError::new(code, message)
}

fn checkpoint_err(message: impl Into<String>) -> SemanticError {
    SemanticError::new("semantic_async_job_checkpoint", message)
}

fn locked_err(path: &Path) -> SemanticError {
    SemanticError::new(
        "semantic_async_job_locked",
        format!("async job store is locked: {}", path.display()),
    )
}

fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// One validated, mapped import record delivered to a batch sink.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ImportRecord {
    pub record_key: String,
    pub fields: BTreeMap<String, Json>,
}

/// Explicit import batch execution sink.
///
/// `apply_batch` must treat one batch atomically; `rollback` explicitly undoes
/// all applied records for `job_id`.  The runtime never writes business tables
/// directly and never executes raw SQL.
pub trait ImportBatchSink {
    fn apply_batch(
        &mut self,
        job_id: &str,
        batch_index: usize,
        records: &[ImportRecord],
    ) -> SemanticResult<()>;

    fn rollback(&mut self, job_id: &str) -> SemanticResult<()>;
}

/// Reference in-memory import sink used by tests and lightweight callers.
#[derive(Debug, Default)]
pub struct MemoryImportSink {
    applied: BTreeMap<String, Vec<ImportRecord>>,
}

impl MemoryImportSink {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn records(&self, job_id: &str) -> &[ImportRecord] {
        self.applied
            .get(job_id)
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }

    pub fn record_count(&self, job_id: &str) -> usize {
        self.records(job_id).len()
    }

    pub fn job_ids(&self) -> Vec<String> {
        self.applied.keys().cloned().collect()
    }
}

impl ImportBatchSink for MemoryImportSink {
    fn apply_batch(
        &mut self,
        job_id: &str,
        _batch_index: usize,
        records: &[ImportRecord],
    ) -> SemanticResult<()> {
        self.applied
            .entry(job_id.to_string())
            .or_default()
            .extend(records.iter().cloned());
        Ok(())
    }

    fn rollback(&mut self, job_id: &str) -> SemanticResult<()> {
        self.applied.remove(job_id);
        Ok(())
    }
}

/// Per-invocation options for async job execution.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AsyncJobRunOptions {
    /// Optional cap on batches executed by this call before returning paused.
    #[serde(default)]
    pub max_batches: Option<usize>,
}

impl AsyncJobRunOptions {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_max_batches(mut self, max_batches: usize) -> Self {
        self.max_batches = Some(max_batches);
        self
    }
}

fn validate_run_options(options: &AsyncJobRunOptions) -> SemanticResult<()> {
    if options.max_batches == Some(0) {
        return Err(job_err(
            "semantic_async_job",
            "max_batches when present must be positive",
        ));
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Persisted checkpoint
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
struct AsyncJobCheckpoint {
    format_version: u32,
    spec: AsyncJobSpec,
    spec_hash: String,
    input_digest: String,
    #[serde(default)]
    records: Vec<ImportRecord>,
    #[serde(default)]
    records_digest: String,
    total_records: usize,
    total_batches: usize,
    completed_batches: usize,
    processed_records: usize,
    status: AsyncJobStatus,
    #[serde(default)]
    failure: Option<String>,
    #[serde(default)]
    output_digest: Option<String>,
    #[serde(default)]
    export_receipt: Option<MaterializationReceipt>,
}

impl AsyncJobCheckpoint {
    fn progress(&self) -> AsyncJobProgress {
        AsyncJobProgress {
            job_id: self.spec.job_id.clone(),
            kind: self.spec.kind,
            spec_hash: self.spec_hash.clone(),
            snapshot_id: self.spec.snapshot_id.clone(),
            content_hash: self.spec.content_hash.clone(),
            target_object_id: self.spec.target_object_id.clone(),
            batch_size: self.spec.batch_size,
            total_records: self.total_records,
            total_batches: self.total_batches,
            completed_batches: self.completed_batches,
            processed_records: self.processed_records,
            status: self.status,
            failure: self.failure.clone(),
            output_digest: self.output_digest.clone(),
            plan_id: if self.spec.kind == AsyncJobKind::Export {
                self.spec.materialization_plan_id.clone()
            } else {
                None
            },
            plan_hash: if self.spec.kind == AsyncJobKind::Export {
                self.spec.materialization_plan_hash.clone()
            } else {
                None
            },
        }
    }

    fn receipt(
        &self,
        batches_executed: usize,
        resumed_from_batch: usize,
        replayed: bool,
        rolled_back: bool,
    ) -> AsyncJobReceipt {
        AsyncJobReceipt {
            job_id: self.spec.job_id.clone(),
            kind: self.spec.kind,
            spec_hash: self.spec_hash.clone(),
            snapshot_id: self.spec.snapshot_id.clone(),
            content_hash: self.spec.content_hash.clone(),
            target_object_id: self.spec.target_object_id.clone(),
            status: self.status,
            batches_executed,
            resumed_from_batch,
            processed_records: self.processed_records,
            total_records: self.total_records,
            output_digest: self.output_digest.clone(),
            plan_id: if self.spec.kind == AsyncJobKind::Export {
                self.spec.materialization_plan_id.clone()
            } else {
                None
            },
            plan_hash: if self.spec.kind == AsyncJobKind::Export {
                self.spec.materialization_plan_hash.clone()
            } else {
                None
            },
            replayed,
            rolled_back,
            audit_recorded: true,
        }
    }

    fn validate(&self, path: &Path) -> SemanticResult<()> {
        let location = path.display();
        if self.format_version != ASYNC_JOB_CHECKPOINT_FORMAT_VERSION {
            return Err(checkpoint_err(format!(
                "unsupported async job checkpoint format version {} in {location} (expected {})",
                self.format_version, ASYNC_JOB_CHECKPOINT_FORMAT_VERSION
            )));
        }
        self.spec.validate().map_err(|error| {
            checkpoint_err(format!(
                "invalid async job checkpoint spec in {location}: {}",
                error.message
            ))
        })?;
        if self.spec_hash != async_job_spec_hash(&self.spec) {
            return Err(checkpoint_err(format!(
                "async job checkpoint spec hash does not match canonical spec hash in {location}"
            )));
        }
        if self.input_digest.trim().is_empty() {
            return Err(checkpoint_err(
                "async job checkpoint requires a non-empty input digest",
            ));
        }
        match self.spec.kind {
            AsyncJobKind::Import => {
                if self.records.len() != self.total_records {
                    return Err(checkpoint_err(format!(
                        "import checkpoint records {} do not match total_records {}",
                        self.records.len(),
                        self.total_records
                    )));
                }
                let expected_batches = self.total_records.div_ceil(self.spec.batch_size);
                if self.total_batches != expected_batches {
                    return Err(checkpoint_err(format!(
                        "import checkpoint total_batches {} does not match {} records / batch size {}",
                        self.total_batches, self.total_records, self.spec.batch_size
                    )));
                }
                if self.completed_batches > self.total_batches {
                    return Err(checkpoint_err(
                        "import checkpoint completed_batches exceeds total_batches",
                    ));
                }
                let expected_processed =
                    (self.completed_batches * self.spec.batch_size).min(self.total_records);
                if self.processed_records != expected_processed {
                    return Err(checkpoint_err(format!(
                        "import checkpoint processed_records {} does not match completed batches {} (expected {expected_processed})",
                        self.processed_records, self.completed_batches
                    )));
                }
                let digest = import_records_digest(&self.records);
                if self.records_digest != digest {
                    return Err(checkpoint_err(
                        "import checkpoint records digest does not match stored records",
                    ));
                }
                if self.export_receipt.is_some() {
                    return Err(checkpoint_err(
                        "import checkpoint must not carry an export receipt",
                    ));
                }
                if self.status == AsyncJobStatus::Completed {
                    if self.completed_batches != self.total_batches {
                        return Err(checkpoint_err(
                            "completed import checkpoint must have all batches completed",
                        ));
                    }
                    if self.output_digest.as_deref() != Some(self.records_digest.as_str()) {
                        return Err(checkpoint_err(
                            "completed import checkpoint output digest must match records digest",
                        ));
                    }
                } else if self.status == AsyncJobStatus::RolledBack {
                    if let Some(digest) = &self.output_digest {
                        if digest != &self.records_digest {
                            return Err(checkpoint_err(
                                "rolled-back import checkpoint output digest does not match records digest",
                            ));
                        }
                    }
                } else if self.output_digest.is_some() {
                    return Err(checkpoint_err(
                        "non-completed import checkpoint must not carry an output digest",
                    ));
                }
            }
            AsyncJobKind::Export => {
                if !self.records.is_empty() || !self.records_digest.is_empty() {
                    return Err(checkpoint_err(
                        "export checkpoint must not stage import records",
                    ));
                }
                if self.total_batches != 1 || self.completed_batches > 1 {
                    return Err(checkpoint_err(
                        "export checkpoint must describe exactly one atomic export batch",
                    ));
                }
                match self.status {
                    AsyncJobStatus::Completed => {
                        if self.completed_batches != 1 {
                            return Err(checkpoint_err(
                                "completed export checkpoint requires completed_batches = 1",
                            ));
                        }
                        let Some(receipt) = &self.export_receipt else {
                            return Err(checkpoint_err(
                                "completed export checkpoint requires an export receipt",
                            ));
                        };
                        if receipt.rows_exported != self.processed_records {
                            return Err(checkpoint_err(
                                "completed export checkpoint processed_records does not match export receipt",
                            ));
                        }
                        if self.output_digest != receipt.output_digest {
                            return Err(checkpoint_err(
                                "completed export checkpoint output digest does not match export receipt",
                            ));
                        }
                        if self.spec.materialization_plan_id.as_deref()
                            != Some(receipt.plan_id.as_str())
                            || self.spec.materialization_plan_hash.as_deref()
                                != Some(receipt.plan_hash.as_str())
                        {
                            return Err(checkpoint_err(
                                "completed export checkpoint plan identity does not match spec",
                            ));
                        }
                    }
                    AsyncJobStatus::RolledBack => {
                        if let Some(receipt) = &self.export_receipt {
                            if self.spec.materialization_plan_hash.as_deref()
                                != Some(receipt.plan_hash.as_str())
                            {
                                return Err(checkpoint_err(
                                    "rolled-back export receipt plan hash does not match spec",
                                ));
                            }
                        }
                    }
                    _ => {
                        if self.completed_batches != 0
                            || self.processed_records != 0
                            || self.export_receipt.is_some()
                            || self.output_digest.is_some()
                        {
                            return Err(checkpoint_err(
                                "incomplete export checkpoint must not claim completed export state",
                            ));
                        }
                    }
                }
            }
        }
        if self.status == AsyncJobStatus::Failed && self.failure.is_none() {
            return Err(checkpoint_err(
                "failed async job checkpoint requires a failure message",
            ));
        }
        Ok(())
    }
}

fn import_records_digest(records: &[ImportRecord]) -> String {
    let canonical = serde_json::to_vec(records).unwrap_or_default();
    sha256_hex(&canonical)
}

fn rows_digest(rows: &[BTreeMap<String, Json>]) -> SemanticResult<String> {
    let canonical = serde_json::to_vec(rows)
        .map_err(|error| job_err("semantic_async_job", format!("encode export rows: {error}")))?;
    Ok(sha256_hex(&canonical))
}

// ---------------------------------------------------------------------------
// Locking/persistence helpers
// ---------------------------------------------------------------------------

struct AsyncJobLockGuard {
    path: PathBuf,
}

impl Drop for AsyncJobLockGuard {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

fn lock_is_stale(path: &Path) -> bool {
    let Ok(text) = fs::read_to_string(path) else {
        return false;
    };
    let Ok(pid) = text.trim().parse::<u32>() else {
        return false;
    };
    if pid == std::process::id() {
        return false;
    }
    !Path::new(&format!("/proc/{pid}")).exists()
}

fn acquire_lock(root: &Path) -> SemanticResult<AsyncJobLockGuard> {
    let lock = root.join(ASYNC_JOB_LOCK_FILE);
    for attempt in 0..2 {
        match OpenOptions::new().write(true).create_new(true).open(&lock) {
            Ok(mut file) => {
                if let Err(error) =
                    write!(file, "{}", std::process::id()).and_then(|_| file.sync_all())
                {
                    drop(file);
                    let _ = fs::remove_file(&lock);
                    return Err(job_err(
                        "semantic_async_job",
                        format!("write async job lock {}: {error}", lock.display()),
                    ));
                }
                return Ok(AsyncJobLockGuard { path: lock });
            }
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
                if attempt == 0 && lock_is_stale(&lock) {
                    let _ = fs::remove_file(&lock);
                    continue;
                }
                return Err(locked_err(&lock));
            }
            Err(error) => {
                return Err(job_err(
                    "semantic_async_job",
                    format!("create async job lock {}: {error}", lock.display()),
                ))
            }
        }
    }
    Err(locked_err(&lock))
}

fn sync_directory(path: &Path) {
    if let Ok(dir) = File::open(path) {
        let _ = dir.sync_all();
    }
}

fn atomic_write_checkpoint(root: &Path, checkpoint: &AsyncJobCheckpoint) -> SemanticResult<()> {
    let path = root.join(ASYNC_JOB_CHECKPOINT_FILE);
    let bytes = serde_json::to_vec_pretty(checkpoint)
        .map_err(|error| checkpoint_err(format!("encode async job checkpoint: {error}")))?;
    let temp = root.join(format!(
        ".async-job.tmp-{}-{}",
        std::process::id(),
        ASYNC_JOB_TMP_COUNTER.fetch_add(1, Ordering::Relaxed)
    ));
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temp)
        .map_err(|error| checkpoint_err(format!("create {}: {error}", temp.display())))?;
    if let Err(error) = file
        .write_all(&bytes)
        .and_then(|_| file.sync_all())
        .map_err(|error| checkpoint_err(format!("write {}: {error}", temp.display())))
    {
        let _ = fs::remove_file(&temp);
        return Err(error);
    }
    drop(file);
    if let Err(error) = fs::rename(&temp, &path) {
        let _ = fs::remove_file(&temp);
        return Err(checkpoint_err(format!(
            "commit {}: {error}",
            path.display()
        )));
    }
    sync_directory(root);
    Ok(())
}

fn read_checkpoint(root: &Path) -> SemanticResult<Option<AsyncJobCheckpoint>> {
    let path = root.join(ASYNC_JOB_CHECKPOINT_FILE);
    if !path.exists() {
        return Ok(None);
    }
    let bytes = fs::read(&path)
        .map_err(|error| checkpoint_err(format!("read {}: {error}", path.display())))?;
    let checkpoint: AsyncJobCheckpoint = serde_json::from_slice(&bytes)
        .map_err(|error| checkpoint_err(format!("decode {}: {error}", path.display())))?;
    checkpoint.validate(&path)?;
    Ok(Some(checkpoint))
}

fn append_audit(root: &Path, event: &AsyncJobAuditEvent) -> SemanticResult<()> {
    let path = root.join(ASYNC_JOB_AUDIT_FILE);
    let line = serde_json::to_string(event)
        .map_err(|error| checkpoint_err(format!("encode async job audit: {error}")))?;
    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
        .map_err(|error| checkpoint_err(format!("open {}: {error}", path.display())))?;
    file.write_all(line.as_bytes())
        .and_then(|_| file.write_all(b"\n"))
        .and_then(|_| file.sync_all())
        .map_err(|error| checkpoint_err(format!("write {}: {error}", path.display())))
}

fn audit_event(
    action: &str,
    checkpoint: &AsyncJobCheckpoint,
    batch_index: Option<usize>,
    status: AsyncJobStatus,
    message: Option<String>,
) -> AsyncJobAuditEvent {
    AsyncJobAuditEvent {
        action: action.to_string(),
        job_id: checkpoint.spec.job_id.clone(),
        kind: checkpoint.spec.kind,
        status,
        batch_index,
        completed_batches: checkpoint.completed_batches,
        processed_records: checkpoint.processed_records,
        message,
    }
}

fn transition(checkpoint: &mut AsyncJobCheckpoint, next: AsyncJobStatus) -> SemanticResult<()> {
    if !checkpoint.status.can_transition_to(next) {
        return Err(checkpoint_err(format!(
            "invalid async job transition {} -> {} for job `{}`",
            checkpoint.status.as_str(),
            next.as_str(),
            checkpoint.spec.job_id
        )));
    }
    checkpoint.status = next;
    Ok(())
}

fn validate_checkpoint_identity(
    checkpoint: &AsyncJobCheckpoint,
    spec: &AsyncJobSpec,
    spec_hash: &str,
) -> SemanticResult<()> {
    if checkpoint.spec.kind != spec.kind
        || checkpoint.spec.job_id != spec.job_id
        || checkpoint.spec_hash != spec_hash
        || checkpoint.spec != *spec
    {
        return Err(checkpoint_err(format!(
            "async job checkpoint `{}` does not match supplied job spec/hash",
            checkpoint.spec.job_id
        )));
    }
    Ok(())
}

fn validate_expected_identity(
    checkpoint: &AsyncJobCheckpoint,
    expected_job_id: &str,
    expected_spec_hash: &str,
) -> SemanticResult<()> {
    if checkpoint.spec.job_id != expected_job_id || checkpoint.spec_hash != expected_spec_hash {
        return Err(checkpoint_err(format!(
            "async job checkpoint `{}`/`{}` does not match expected job id/spec hash",
            checkpoint.spec.job_id, checkpoint.spec_hash
        )));
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Import parsing / validation
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FieldKind {
    Bool,
    Integer,
    Number,
    String,
}

fn field_kind(type_name: &str) -> FieldKind {
    let lower = type_name.trim().to_ascii_lowercase();
    if lower.starts_with("dictionary:") {
        return FieldKind::String;
    }
    if lower == "bool"
        || lower == "boolean"
        || lower.starts_with("bool(")
        || lower.starts_with("boolean(")
    {
        FieldKind::Bool
    } else if lower == "integer"
        || lower == "int"
        || lower == "int32"
        || lower == "int64"
        || lower == "bigint"
        || lower == "smallint"
        || lower.starts_with("integer(")
    {
        FieldKind::Integer
    } else if lower == "number"
        || lower == "decimal"
        || lower == "numeric"
        || lower == "float"
        || lower == "double"
        || lower.starts_with("decimal(")
        || lower.starts_with("numeric(")
        || lower.starts_with("number(")
        || lower.starts_with("float(")
        || lower.starts_with("double(")
        || lower.starts_with("money")
    {
        FieldKind::Number
    } else {
        FieldKind::String
    }
}

#[derive(Debug, Clone)]
struct FieldBinding {
    def: SemanticFieldDef,
    names: Vec<String>,
}

fn build_field_bindings(entity: &EntityDef) -> Vec<FieldBinding> {
    entity
        .fields
        .iter()
        .map(|field| {
            let mut names = vec![
                field.id.to_ascii_lowercase(),
                field.exposed_name().to_ascii_lowercase(),
            ];
            names.extend(field.aliases.iter().map(|alias| alias.to_ascii_lowercase()));
            names.sort();
            names.dedup();
            FieldBinding {
                def: field.clone(),
                names,
            }
        })
        .collect()
}

fn resolve_field_index(fields: &[FieldBinding], reference: &str) -> SemanticResult<usize> {
    let raw = reference.trim();
    let reference = raw.rsplit_once('#').map(|(_, field)| field).unwrap_or(raw);
    if reference.is_empty() {
        return Err(job_err(
            "semantic_import_mapping",
            "import field reference must be non-empty",
        ));
    }
    let matches: Vec<usize> = fields
        .iter()
        .enumerate()
        .filter(|(_, binding)| {
            binding
                .names
                .iter()
                .any(|name| name.eq_ignore_ascii_case(reference))
        })
        .map(|(index, _)| index)
        .collect();
    match matches.as_slice() {
        [] => Err(job_err(
            "semantic_import_mapping",
            format!("unknown import target field `{reference}`"),
        )),
        [index] => Ok(*index),
        _ => Err(job_err(
            "semantic_import_mapping",
            format!("ambiguous import target field `{reference}`"),
        )),
    }
}

#[derive(Debug, Clone)]
struct MappingEntry {
    source: String,
    target_index: usize,
    required: bool,
}

struct ImportMappingPlan {
    identity: bool,
    entries: Vec<MappingEntry>,
}

fn build_mapping_plan(
    fields: &[FieldBinding],
    mappings: &[ImportFieldMapping],
) -> SemanticResult<ImportMappingPlan> {
    if mappings.is_empty() {
        return Ok(ImportMappingPlan {
            identity: true,
            entries: Vec::new(),
        });
    }
    let mut entries = Vec::with_capacity(mappings.len());
    for mapping in mappings {
        let target_index = resolve_field_index(fields, &mapping.target)?;
        if fields[target_index].def.derived.is_some() {
            return Err(job_err(
                "semantic_import_mapping",
                format!(
                    "derived field `{}` cannot be an import target",
                    fields[target_index].def.id
                ),
            ));
        }
        entries.push(MappingEntry {
            source: mapping.source.clone(),
            target_index,
            required: mapping.required,
        });
    }
    Ok(ImportMappingPlan {
        identity: false,
        entries,
    })
}

fn parse_json_row(value: Json, context: &str) -> SemanticResult<BTreeMap<String, Json>> {
    match value {
        Json::Object(map) => Ok(map.into_iter().collect()),
        _ => Err(job_err(
            "semantic_import",
            format!("{context} must be a JSON object row"),
        )),
    }
}

fn parse_import_source(
    bytes: &[u8],
    format: ImportFormat,
) -> SemanticResult<(Option<Vec<String>>, Vec<BTreeMap<String, Json>>)> {
    match format {
        ImportFormat::Json => {
            let value: Json = serde_json::from_slice(bytes)
                .map_err(|error| job_err("semantic_import", format!("parse JSON import: {error}")))?;
            let rows_value = match value {
                Json::Array(items) => items,
                Json::Object(mut map) => match map.remove("rows") {
                    Some(Json::Array(items)) => items,
                    Some(_) => {
                        return Err(job_err(
                            "semantic_import",
                            "JSON import envelope `rows` must be an array",
                        ))
                    }
                    None => {
                        return Err(job_err(
                            "semantic_import",
                            "JSON import must be an array of rows or an envelope with `rows`",
                        ))
                    }
                },
                _ => {
                    return Err(job_err(
                        "semantic_import",
                        "JSON import must be an array of rows or an envelope with `rows`",
                    ))
                }
            };
            let mut rows = Vec::with_capacity(rows_value.len());
            for (index, item) in rows_value.into_iter().enumerate() {
                rows.push(parse_json_row(item, &format!("JSON row {}", index + 1))?);
            }
            Ok((None, rows))
        }
        ImportFormat::Ndjson => {
            let text = String::from_utf8(bytes.to_vec())
                .map_err(|_| job_err("semantic_import", "NDJSON import must be UTF-8"))?;
            let mut rows = Vec::new();
            for (line_no, line) in text.lines().enumerate() {
                if line.trim().is_empty() {
                    continue;
                }
                let value: Json = serde_json::from_str(line).map_err(|error| {
                    job_err(
                        "semantic_import",
                        format!("parse NDJSON import line {}: {error}", line_no + 1),
                    )
                })?;
                rows.push(parse_json_row(
                    value,
                    &format!("NDJSON line {}", line_no + 1),
                )?);
            }
            Ok((None, rows))
        }
        ImportFormat::Csv => parse_csv_source(bytes),
    }
}

fn parse_csv_source(
    bytes: &[u8],
) -> SemanticResult<(Option<Vec<String>>, Vec<BTreeMap<String, Json>>)> {
    let text = String::from_utf8(bytes.to_vec())
        .map_err(|_| job_err("semantic_import", "CSV import must be UTF-8"))?;
    let parsed = parse_csv_rows(&text)?;
    let Some(header_row) = parsed.first().cloned() else {
        return Err(job_err(
            "semantic_import",
            "CSV import requires a header row",
        ));
    };
    if header_row.is_empty() || header_row.iter().all(|cell| cell.trim().is_empty()) {
        return Err(job_err(
            "semantic_import",
            "CSV import header must be non-empty",
        ));
    }
    let mut header_set = BTreeSet::new();
    for name in &header_row {
        if name.trim().is_empty() {
            return Err(job_err(
                "semantic_import",
                "CSV import header contains an empty column name",
            ));
        }
        if !header_set.insert(name.clone()) {
            return Err(job_err(
                "semantic_import",
                format!("CSV import header repeats column `{name}`"),
            ));
        }
    }
    let mut rows = Vec::with_capacity(parsed.len().saturating_sub(1));
    for (row_no, row) in parsed.into_iter().skip(1).enumerate() {
        if row.len() != header_row.len() {
            return Err(job_err(
                "semantic_import",
                format!(
                    "CSV row {} has {} columns but header has {}",
                    row_no + 2,
                    row.len(),
                    header_row.len()
                ),
            ));
        }
        let mut map = BTreeMap::new();
        for (index, value) in row.into_iter().enumerate() {
            map.insert(header_row[index].clone(), Json::String(value));
        }
        rows.push(map);
    }
    Ok((Some(header_row), rows))
}

fn parse_csv_rows(text: &str) -> SemanticResult<Vec<Vec<String>>> {
    let mut rows = Vec::new();
    let mut row = Vec::new();
    let mut field = String::new();
    let mut in_quotes = false;
    let mut just_closed_quote = false;
    let mut chars = text.chars().peekable();
    let mut saw_char = false;
    let push_row = |row: &mut Vec<String>, field: &mut String, rows: &mut Vec<Vec<String>>| {
        row.push(std::mem::take(field));
        rows.push(std::mem::take(row));
    };
    while let Some(ch) = chars.next() {
        saw_char = true;
        if in_quotes {
            if ch == '"' {
                if matches!(chars.peek(), Some('"')) {
                    chars.next();
                    field.push('"');
                } else {
                    in_quotes = false;
                    just_closed_quote = true;
                }
            } else {
                field.push(ch);
            }
            continue;
        }
        if just_closed_quote {
            match ch {
                ',' => {
                    just_closed_quote = false;
                    row.push(std::mem::take(&mut field));
                    continue;
                }
                '\r' => {
                    if matches!(chars.peek(), Some('\n')) {
                        chars.next();
                    }
                    just_closed_quote = false;
                    if !(row.is_empty() && field.is_empty()) {
                        push_row(&mut row, &mut field, &mut rows);
                    }
                    continue;
                }
                '\n' => {
                    just_closed_quote = false;
                    if !(row.is_empty() && field.is_empty()) {
                        push_row(&mut row, &mut field, &mut rows);
                    }
                    continue;
                }
                other => {
                    return Err(job_err(
                        "semantic_import",
                        format!(
                            "unexpected character `{other}` after closing CSV quote"
                        ),
                    ))
                }
            }
        }
        match ch {
            '"' => {
                if !field.is_empty() {
                    return Err(job_err(
                        "semantic_import",
                        "CSV quote must begin at the start of a field",
                    ));
                }
                in_quotes = true;
            }
            ',' => row.push(std::mem::take(&mut field)),
            '\r' => {
                if matches!(chars.peek(), Some('\n')) {
                    chars.next();
                }
                if !(row.is_empty() && field.is_empty()) {
                    push_row(&mut row, &mut field, &mut rows);
                }
            }
            '\n' => {
                if !(row.is_empty() && field.is_empty()) {
                    push_row(&mut row, &mut field, &mut rows);
                }
            }
            other => field.push(other),
        }
    }
    if in_quotes {
        return Err(job_err(
            "semantic_import",
            "unterminated quoted CSV field",
        ));
    }
    if saw_char && !(row.is_empty() && field.is_empty()) {
        push_row(&mut row, &mut field, &mut rows);
    }
    Ok(rows)
}

fn validate_csv_headers(
    headers: &[String],
    fields: &[FieldBinding],
    mapping: &ImportMappingPlan,
) -> SemanticResult<()> {
    if mapping.identity {
        let mut targets = BTreeSet::new();
        for header in headers {
            let index = resolve_field_index(fields, header)?;
            if fields[index].def.derived.is_some() {
                return Err(job_err(
                    "semantic_import_mapping",
                    format!("derived field `{}` cannot be imported", fields[index].def.id),
                ));
            }
            if !targets.insert(fields[index].def.id.clone()) {
                return Err(job_err(
                    "semantic_import_mapping",
                    format!("CSV headers map multiple columns to field `{}`", fields[index].def.id),
                ));
            }
        }
    } else {
        for header in headers {
            if !mapping
                .entries
                .iter()
                .any(|entry| entry.source == *header)
            {
                return Err(job_err(
                    "semantic_import_mapping",
                    format!("unmapped CSV column `{header}`"),
                ));
            }
        }
        for entry in &mapping.entries {
            if entry.required && !headers.iter().any(|header| header == &entry.source) {
                return Err(job_err(
                    "semantic_import_mapping",
                    format!("required import column `{}` is missing from CSV header", entry.source),
                ));
            }
        }
    }
    Ok(())
}

fn parse_bool_text(text: &str) -> Option<bool> {
    match text.trim().to_ascii_lowercase().as_str() {
        "true" | "1" => Some(true),
        "false" | "0" => Some(false),
        _ => None,
    }
}

fn coerce_value(
    binding: &FieldBinding,
    value: &Json,
    csv: bool,
) -> SemanticResult<Json> {
    let kind = field_kind(&binding.def.type_name);
    if value.is_null() {
        return Ok(Json::Null);
    }
    if csv {
        let Some(text) = value.as_str() else {
            return Err(job_err(
                "semantic_import_validation",
                format!("CSV value for field `{}` must be a string cell", binding.def.id),
            ));
        };
        if text.is_empty() && binding.def.nullable {
            return Ok(Json::Null);
        }
        return match kind {
            FieldKind::Bool => parse_bool_text(text)
                .map(Json::Bool)
                .ok_or_else(|| {
                    job_err(
                        "semantic_import_validation",
                        format!(
                            "field `{}` value `{text}` is not a boolean",
                            binding.def.id
                        ),
                    )
                }),
            FieldKind::Integer => text.trim().parse::<i64>().map(|number| Json::Number(number.into())).map_err(|_| {
                job_err(
                    "semantic_import_validation",
                    format!(
                        "field `{}` value `{text}` is not an integer",
                        binding.def.id
                    ),
                )
            }),
            FieldKind::Number => {
                let number = text.trim().parse::<f64>().map_err(|_| {
                    job_err(
                        "semantic_import_validation",
                        format!("field `{}` value `{text}` is not a number", binding.def.id),
                    )
                })?;
                if !number.is_finite() {
                    return Err(job_err(
                        "semantic_import_validation",
                        format!("field `{}` value `{text}` must be finite", binding.def.id),
                    ));
                }
                serde_json::Number::from_f64(number)
                    .map(Json::Number)
                    .ok_or_else(|| {
                        job_err(
                            "semantic_import_validation",
                            format!("field `{}` value `{text}` is not representable", binding.def.id),
                        )
                    })
            }
            FieldKind::String => Ok(Json::String(text.to_string())),
        };
    }
    match kind {
        FieldKind::Bool => {
            if value.is_boolean() {
                Ok(value.clone())
            } else {
                Err(job_err(
                    "semantic_import_validation",
                    format!("field `{}` requires a boolean value", binding.def.id),
                ))
            }
        }
        FieldKind::Integer => {
            if let Some(number) = value.as_i64() {
                Ok(Json::Number(number.into()))
            } else {
                Err(job_err(
                    "semantic_import_validation",
                    format!("field `{}` requires an integer value", binding.def.id),
                ))
            }
        }
        FieldKind::Number => {
            if value.is_number() && value.as_f64().is_some_and(f64::is_finite) {
                Ok(value.clone())
            } else {
                Err(job_err(
                    "semantic_import_validation",
                    format!("field `{}` requires a finite numeric value", binding.def.id),
                ))
            }
        }
        FieldKind::String => {
            if value.is_string() {
                Ok(value.clone())
            } else {
                Err(job_err(
                    "semantic_import_validation",
                    format!("field `{}` requires a string value", binding.def.id),
                ))
            }
        }
    }
}

fn scalar_key_text(value: &Json) -> Option<String> {
    match value {
        Json::Null => None,
        Json::Bool(flag) => Some(flag.to_string()),
        Json::Number(number) => Some(number.to_string()),
        Json::String(text) => Some(text.clone()),
        Json::Array(_) | Json::Object(_) => None,
    }
}

#[allow(clippy::too_many_arguments)]
fn validate_import_row(
    snapshot: &SemanticCatalogSnapshot,
    entity: &EntityDef,
    entity_id: &str,
    fields: &[FieldBinding],
    mapping: &ImportMappingPlan,
    access: &SemanticAccessContext,
    policies: &[PolicyDef],
    validator: &ValueConstraintValidator,
    raw_row: &BTreeMap<String, Json>,
    csv: bool,
    row_index: usize,
) -> SemanticResult<ImportRecord> {
    let mut mapped: BTreeMap<String, Json> = BTreeMap::new();
    if mapping.identity {
        for (source, value) in raw_row {
            let index = resolve_field_index(fields, source).map_err(|error| {
                job_err(
                    "semantic_import_mapping",
                    format!("row {}: {}", row_index + 1, error.message),
                )
            })?;
            if fields[index].def.derived.is_some() {
                return Err(job_err(
                    "semantic_import_mapping",
                    format!(
                        "row {}: derived field `{}` cannot be imported",
                        row_index + 1,
                        fields[index].def.id
                    ),
                ));
            }
            let target = fields[index].def.id.clone();
            if mapped.contains_key(&target) {
                return Err(job_err(
                    "semantic_import_mapping",
                    format!(
                        "row {}: multiple source columns map to field `{target}`",
                        row_index + 1
                    ),
                ));
            }
            let coerced = coerce_value(&fields[index], value, csv).map_err(|error| {
                job_err(
                    error.code,
                    format!("row {}: {}", row_index + 1, error.message),
                )
            })?;
            mapped.insert(target, coerced);
        }
    } else {
        for source in raw_row.keys() {
            if !mapping
                .entries
                .iter()
                .any(|entry| entry.source == *source)
            {
                return Err(job_err(
                    "semantic_import_mapping",
                    format!("row {}: unmapped source column `{source}`", row_index + 1),
                ));
            }
        }
        for entry in &mapping.entries {
            let Some(value) = raw_row.get(&entry.source) else {
                if entry.required {
                    return Err(job_err(
                        "semantic_import_mapping",
                        format!(
                            "row {}: required source column `{}` is missing",
                            row_index + 1,
                            entry.source
                        ),
                    ));
                }
                continue;
            };
            let binding = &fields[entry.target_index];
            let value = coerce_value(binding, value, csv).map_err(|error| {
                job_err(
                    error.code,
                    format!("row {}: {}", row_index + 1, error.message),
                )
            })?;
            mapped.insert(binding.def.id.clone(), value);
        }
    }

    for binding in fields {
        if binding.def.derived.is_some() {
            continue;
        }
        match mapped.get(&binding.def.id) {
            None if !binding.def.nullable => {
                return Err(job_err(
                    "semantic_import_validation",
                    format!(
                        "row {}: required field `{}` is missing",
                        row_index + 1,
                        binding.def.id
                    ),
                ));
            }
            Some(Json::Null) if !binding.def.nullable => {
                return Err(job_err(
                    "semantic_import_validation",
                    format!(
                        "row {}: field `{}` must not be null",
                        row_index + 1,
                        binding.def.id
                    ),
                ));
            }
            _ => {}
        }
    }

    validator
        .validate_record_strict(entity_id, &mapped)
        .map_err(|error| {
            job_err(
                "semantic_import_validation",
                format!("row {}: {}", row_index + 1, error.message),
            )
        })?;

    for field_id in mapped.keys() {
        let Some(binding) = fields.iter().find(|binding| &binding.def.id == field_id) else {
            return Err(job_err(
                "semantic_import_mapping",
                format!("row {}: unknown mapped field `{field_id}`", row_index + 1),
            ));
        };
        let decision = field_policy_decision(&binding.def, policies, access, DraftAction::Write);
        if !decision.allowed {
            return Err(job_err(
                "semantic_import_policy",
                format!(
                    "row {}: field `{field_id}` denied by write policy: {}",
                    row_index + 1,
                    decision.reasons.join("; ")
                ),
            ));
        }
    }
    if !row_policy_allows(snapshot, entity_id, policies, &mapped, access, DraftAction::Write)
        .map_err(|error| {
            job_err(
                "semantic_import_policy",
                format!(
                    "row {}: evaluate write row policy: {}",
                    row_index + 1,
                    error.message
                ),
            )
        })?
    {
        return Err(job_err(
            "semantic_import_policy",
            format!(
                "row {}: row denied by write policy for entity `{entity_id}`",
                row_index + 1
            ),
        ));
    }

    let mut primary_fields = Vec::new();
    for key in &entity.keys {
        if key.primary {
            for field in &key.fields {
                primary_fields.push(field.clone());
            }
        }
    }
    let record_key = if primary_fields.is_empty() {
        format!("row-{}", row_index + 1)
    } else {
        let mut parts = Vec::with_capacity(primary_fields.len());
        for primary in &primary_fields {
            let index = resolve_field_index(fields, primary).map_err(|error| {
                job_err(
                    "semantic_import_mapping",
                    format!("row {}: primary key field: {}", row_index + 1, error.message),
                )
            })?;
            let field_id = &fields[index].def.id;
            let Some(value) = mapped.get(field_id) else {
                return Err(job_err(
                    "semantic_import_validation",
                    format!(
                        "row {}: primary key field `{field_id}` is missing",
                        row_index + 1
                    ),
                ));
            };
            let Some(text) = scalar_key_text(value) else {
                return Err(job_err(
                    "semantic_import_validation",
                    format!(
                        "row {}: primary key field `{field_id}` must be a non-null scalar",
                        row_index + 1
                    ),
                ));
            };
            parts.push(text);
        }
        parts.join("|")
    };

    Ok(ImportRecord {
        record_key,
        fields: mapped,
    })
}

fn prepare_import_records(
    snapshot: &SemanticCatalogSnapshot,
    spec: &AsyncJobSpec,
    bytes: &[u8],
) -> SemanticResult<(String, Vec<ImportRecord>)> {
    let spec_hash = async_job_spec_hash(spec);
    if spec.snapshot_id != snapshot.snapshot_id || spec.content_hash != snapshot.content_hash {
        return Err(job_err(
            "semantic_import",
            format!(
                "import job `{}` snapshot `{}`/`{}` does not match compiled snapshot `{}`/`{}`",
                spec.job_id,
                spec.snapshot_id,
                spec.content_hash,
                snapshot.snapshot_id,
                snapshot.content_hash
            ),
        ));
    }
    let target = spec.target_object_id.trim();
    let entity_id = target.strip_prefix("entity:").ok_or_else(|| {
        job_err(
            "semantic_import",
            format!(
                "import job `{}` target `{target}` must use entity:<id>",
                spec.job_id
            ),
        )
    })?;
    let entity_id = entity_id.trim();
    if entity_id.is_empty() {
        return Err(job_err("semantic_import", "import entity id must be non-empty"));
    }
    let Some(entity) = snapshot.entity(entity_id).cloned() else {
        return Err(job_err(
            "semantic_import",
            format!("import target entity `{entity_id}` does not exist in snapshot"),
        ));
    };
    let fields = build_field_bindings(&entity);
    let mapping = build_mapping_plan(&fields, &spec.mappings)?;
    let format = spec
        .import_format
        .ok_or_else(|| job_err("semantic_import", "import job requires import_format"))?;
    let parsed = parse_import_source(bytes, format)?;
    if let Some(headers) = &parsed.0 {
        validate_csv_headers(headers, &fields, &mapping)?;
    }
    let access = SemanticAccessContext::with_roles(spec.roles.iter().cloned());
    let policies = policies_for_entities(snapshot, entity_id, entity_id);
    let validator = ValueConstraintValidator::new(snapshot.clone());
    let csv = format == ImportFormat::Csv;
    let mut records = Vec::with_capacity(parsed.1.len());
    let mut keys = BTreeSet::new();
    for (row_index, raw_row) in parsed.1.iter().enumerate() {
        let record = validate_import_row(
            snapshot,
            &entity,
            entity_id,
            &fields,
            &mapping,
            &access,
            &policies,
            &validator,
            raw_row,
            csv,
            row_index,
        )?;
        if !keys.insert(record.record_key.clone()) {
            return Err(job_err(
                "semantic_import_validation",
                format!(
                    "import job `{}` repeats record key `{}`",
                    spec.job_id, record.record_key
                ),
            ));
        }
        records.push(record);
    }
    Ok((spec_hash, records))
}

// ---------------------------------------------------------------------------
// File-backed async job store
// ---------------------------------------------------------------------------

/// Persistent file-backed async import/export job store (single active job per
/// store directory + atomic checkpoint, JSONL audit, process lock).
#[derive(Debug, Clone)]
pub struct FileAsyncJobStore {
    root: PathBuf,
}

impl FileAsyncJobStore {
    pub fn open(root: impl AsRef<Path>) -> SemanticResult<Self> {
        let root = root.as_ref().to_path_buf();
        fs::create_dir_all(&root).map_err(|error| {
            job_err(
                "semantic_async_job",
                format!("create {}: {error}", root.display()),
            )
        })?;
        Ok(Self { root })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn progress(&self) -> SemanticResult<Option<AsyncJobProgress>> {
        let _guard = acquire_lock(&self.root)?;
        let Some(checkpoint) = read_checkpoint(&self.root)? else {
            return Ok(None);
        };
        Ok(Some(checkpoint.progress()))
    }

    pub fn audit_log(&self) -> SemanticResult<Vec<AsyncJobAuditEvent>> {
        let _guard = acquire_lock(&self.root)?;
        let path = self.root.join(ASYNC_JOB_AUDIT_FILE);
        if !path.exists() {
            return Ok(Vec::new());
        }
        let text = fs::read_to_string(&path)
            .map_err(|error| checkpoint_err(format!("read {}: {error}", path.display())))?;
        let mut events = Vec::new();
        for (line_no, line) in text.lines().enumerate() {
            if line.trim().is_empty() {
                continue;
            }
            let event: AsyncJobAuditEvent = serde_json::from_str(line).map_err(|error| {
                checkpoint_err(format!(
                    "decode async job audit {} line {}: {error}",
                    path.display(),
                    line_no + 1
                ))
            })?;
            events.push(event);
        }
        Ok(events)
    }

    /// Run a fresh import job, or idempotently replay a completed one.
    pub fn run_import(
        &mut self,
        snapshot: &SemanticCatalogSnapshot,
        spec: &AsyncJobSpec,
        sink: &mut dyn ImportBatchSink,
        options: &AsyncJobRunOptions,
    ) -> SemanticResult<AsyncJobReceipt> {
        self.execute_import(snapshot, spec, sink, options, false)
    }

    /// Resume a paused/failed/in-progress import checkpoint, or replay a
    /// completed one idempotently.
    pub fn resume_import(
        &mut self,
        snapshot: &SemanticCatalogSnapshot,
        spec: &AsyncJobSpec,
        sink: &mut dyn ImportBatchSink,
        options: &AsyncJobRunOptions,
    ) -> SemanticResult<AsyncJobReceipt> {
        self.execute_import(snapshot, spec, sink, options, true)
    }

    fn execute_import(
        &mut self,
        snapshot: &SemanticCatalogSnapshot,
        spec: &AsyncJobSpec,
        sink: &mut dyn ImportBatchSink,
        options: &AsyncJobRunOptions,
        resume: bool,
    ) -> SemanticResult<AsyncJobReceipt> {
        validate_run_options(options)?;
        spec.validate()
            .map_err(|error| job_err("semantic_async_job", error.message))?;
        if spec.kind != AsyncJobKind::Import {
            return Err(job_err(
                "semantic_import",
                "run_import requires an import job spec",
            ));
        }
        if spec.snapshot_id != snapshot.snapshot_id
            || spec.content_hash != snapshot.content_hash
        {
            return Err(job_err(
                "semantic_import",
                format!(
                    "import job `{}` snapshot `{}`/`{}` does not match compiled snapshot `{}`/`{}`",
                    spec.job_id,
                    spec.snapshot_id,
                    spec.content_hash,
                    snapshot.snapshot_id,
                    snapshot.content_hash
                ),
            ));
        }
        let spec_hash = async_job_spec_hash(spec);
        let _guard = acquire_lock(&self.root)?;
        let existing = read_checkpoint(&self.root)?;
        let (mut checkpoint, resumed_from_batch) = match existing {
            Some(mut checkpoint) => {
                validate_checkpoint_identity(&checkpoint, spec, &spec_hash)?;
                if checkpoint.status == AsyncJobStatus::Completed {
                    append_audit(
                        &self.root,
                        &audit_event(
                            "replayed",
                            &checkpoint,
                            None,
                            AsyncJobStatus::Completed,
                            Some("idempotent completed import job replay".to_string()),
                        ),
                    )?;
                    let resumed_from = checkpoint.completed_batches;
                    return Ok(checkpoint.receipt(0, resumed_from, true, false));
                }
                if matches!(
                    checkpoint.status,
                    AsyncJobStatus::Cancelled | AsyncJobStatus::RolledBack
                ) {
                    return Err(checkpoint_err(format!(
                        "import job `{}` is {}; create a new job",
                        checkpoint.spec.job_id,
                        checkpoint.status.as_str()
                    )));
                }
                if !resume {
                    return Err(checkpoint_err(format!(
                        "import job `{}` checkpoint is {}; call resume_import or rollback_import",
                        checkpoint.spec.job_id,
                        checkpoint.status.as_str()
                    )));
                }
                // Verify source bytes did not change since the checkpoint was
                // created; a changed source fails closed instead of mixing
                // record sets across batches.
                let source_path = checkpoint
                    .spec
                    .source_path
                    .as_deref()
                    .ok_or_else(|| checkpoint_err("import checkpoint missing source_path"))?;
                let bytes = fs::read(source_path).map_err(|error| {
                    job_err(
                        "semantic_import",
                        format!("read import source `{source_path}`: {error}"),
                    )
                })?;
                let digest = sha256_hex(&bytes);
                if digest != checkpoint.input_digest {
                    return Err(checkpoint_err(
                        "import source changed since checkpoint; refusing to resume mixed inputs",
                    ));
                }
                let resumed_from = checkpoint.completed_batches;
                if checkpoint.status != AsyncJobStatus::Running {
                    transition(&mut checkpoint, AsyncJobStatus::Running)?;
                    checkpoint.failure = None;
                    atomic_write_checkpoint(&self.root, &checkpoint)?;
                }
                append_audit(
                    &self.root,
                    &audit_event(
                        "resumed",
                        &checkpoint,
                        None,
                        AsyncJobStatus::Running,
                        None,
                    ),
                )?;
                (checkpoint, resumed_from)
            }
            None => {
                if resume {
                    return Err(checkpoint_err("no async job checkpoint exists to resume"));
                }
                let source_path = spec
                    .source_path
                    .as_deref()
                    .ok_or_else(|| job_err("semantic_import", "import job requires source_path"))?;
                let bytes = fs::read(source_path).map_err(|error| {
                    job_err(
                        "semantic_import",
                        format!("read import source `{source_path}`: {error}"),
                    )
                })?;
                let input_digest = sha256_hex(&bytes);
                let (_, records) = prepare_import_records(snapshot, spec, &bytes)?;
                let total_records = records.len();
                let records_digest = import_records_digest(&records);
                let total_batches = total_records.div_ceil(spec.batch_size);
                let mut checkpoint = AsyncJobCheckpoint {
                    format_version: ASYNC_JOB_CHECKPOINT_FORMAT_VERSION,
                    spec: spec.clone(),
                    spec_hash: spec_hash.clone(),
                    input_digest,
                    records,
                    records_digest,
                    total_records,
                    total_batches,
                    completed_batches: 0,
                    processed_records: 0,
                    status: AsyncJobStatus::Queued,
                    failure: None,
                    output_digest: None,
                    export_receipt: None,
                };
                atomic_write_checkpoint(&self.root, &checkpoint)?;
                append_audit(
                    &self.root,
                    &audit_event("queued", &checkpoint, None, AsyncJobStatus::Queued, None),
                )?;
                transition(&mut checkpoint, AsyncJobStatus::Running)?;
                atomic_write_checkpoint(&self.root, &checkpoint)?;
                append_audit(
                    &self.root,
                    &audit_event("started", &checkpoint, None, AsyncJobStatus::Running, None),
                )?;
                (checkpoint, 0)
            }
        };

        let mut batches_executed = 0usize;
        while checkpoint.completed_batches < checkpoint.total_batches {
            if let Some(cap) = options.max_batches {
                if batches_executed >= cap {
                    break;
                }
            }
            let batch_index = checkpoint.completed_batches;
            let start = batch_index * checkpoint.spec.batch_size;
            let end = (start + checkpoint.spec.batch_size).min(checkpoint.records.len());
            let batch_records = checkpoint.records[start..end].to_vec();
            match sink.apply_batch(&checkpoint.spec.job_id, batch_index, &batch_records) {
                Ok(()) => {
                    checkpoint.completed_batches += 1;
                    checkpoint.processed_records = (checkpoint.completed_batches
                        * checkpoint.spec.batch_size)
                        .min(checkpoint.records.len());
                    checkpoint.failure = None;
                    atomic_write_checkpoint(&self.root, &checkpoint)?;
                    append_audit(
                        &self.root,
                        &audit_event(
                            "batch_completed",
                            &checkpoint,
                            Some(batch_index),
                            AsyncJobStatus::Running,
                            None,
                        ),
                    )?;
                    batches_executed += 1;
                }
                Err(error) => {
                    let message = error.message.clone();
                    match checkpoint.spec.failure_policy {
                        AsyncJobFailurePolicy::Pause => {
                            transition(&mut checkpoint, AsyncJobStatus::Failed)?;
                            checkpoint.failure = Some(message.clone());
                            atomic_write_checkpoint(&self.root, &checkpoint)?;
                            append_audit(
                                &self.root,
                                &audit_event(
                                    "failed",
                                    &checkpoint,
                                    Some(batch_index),
                                    AsyncJobStatus::Failed,
                                    Some(message),
                                ),
                            )?;
                            return Err(error);
                        }
                        AsyncJobFailurePolicy::Rollback => {
                            let rollback_result = sink.rollback(&checkpoint.spec.job_id);
                            let checkpoint_path = self.root.join(ASYNC_JOB_CHECKPOINT_FILE);
                            if checkpoint_path.exists() {
                                fs::remove_file(&checkpoint_path).map_err(|remove_error| {
                                    checkpoint_err(format!(
                                        "remove checkpoint {}: {remove_error}",
                                        checkpoint_path.display()
                                    ))
                                })?;
                                sync_directory(&self.root);
                            }
                            append_audit(
                                &self.root,
                                &audit_event(
                                    "failed",
                                    &checkpoint,
                                    Some(batch_index),
                                    AsyncJobStatus::Failed,
                                    Some(message.clone()),
                                ),
                            )?;
                            let mut rolled = checkpoint.clone();
                            rolled.status = AsyncJobStatus::RolledBack;
                            append_audit(
                                &self.root,
                                &audit_event(
                                    "rollback",
                                    &rolled,
                                    Some(batch_index),
                                    AsyncJobStatus::RolledBack,
                                    Some(
                                        "failure policy rollback discarded staged import progress"
                                            .to_string(),
                                    ),
                                ),
                            )?;
                            if let Err(rollback_error) = rollback_result {
                                return Err(job_err(
                                    "semantic_import_rollback",
                                    format!(
                                        "batch failed: {}; sink rollback failed: {}",
                                        message, rollback_error.message
                                    ),
                                ));
                            }
                            return Err(error);
                        }
                    }
                }
            }
        }

        if checkpoint.completed_batches == checkpoint.total_batches {
            transition(&mut checkpoint, AsyncJobStatus::Completed)?;
            checkpoint.failure = None;
            checkpoint.output_digest = Some(checkpoint.records_digest.clone());
            atomic_write_checkpoint(&self.root, &checkpoint)?;
            append_audit(
                &self.root,
                &audit_event("completed", &checkpoint, None, AsyncJobStatus::Completed, None),
            )?;
            Ok(checkpoint.receipt(batches_executed, resumed_from_batch, false, false))
        } else {
            transition(&mut checkpoint, AsyncJobStatus::Paused)?;
            checkpoint.failure = None;
            atomic_write_checkpoint(&self.root, &checkpoint)?;
            append_audit(
                &self.root,
                &audit_event("paused", &checkpoint, None, AsyncJobStatus::Paused, None),
            )?;
            Ok(checkpoint.receipt(batches_executed, resumed_from_batch, false, false))
        }
    }

    /// Explicitly roll back an import job, invoking the sink's explicit
    /// rollback; the terminal checkpoint is retained for progress/audit.
    pub fn rollback_import(
        &mut self,
        sink: &mut dyn ImportBatchSink,
        expected_job_id: &str,
        expected_spec_hash: &str,
    ) -> SemanticResult<AsyncJobReceipt> {
        let _guard = acquire_lock(&self.root)?;
        let mut checkpoint = read_checkpoint(&self.root)?
            .ok_or_else(|| checkpoint_err("no async job checkpoint exists to roll back"))?;
        if checkpoint.spec.kind != AsyncJobKind::Import {
            return Err(job_err(
                "semantic_async_job",
                "rollback_import requires an import job checkpoint",
            ));
        }
        validate_expected_identity(&checkpoint, expected_job_id, expected_spec_hash)?;
        if checkpoint.status == AsyncJobStatus::RolledBack {
            return Err(checkpoint_err("import job is already rolled back"));
        }
        if checkpoint.status == AsyncJobStatus::Cancelled {
            return Err(checkpoint_err("cancelled import job cannot be rolled back"));
        }
        sink.rollback(&checkpoint.spec.job_id)?;
        transition(&mut checkpoint, AsyncJobStatus::RolledBack)?;
        atomic_write_checkpoint(&self.root, &checkpoint)?;
        append_audit(
            &self.root,
            &audit_event(
                "rolled_back",
                &checkpoint,
                None,
                AsyncJobStatus::RolledBack,
                Some("explicit import job rollback".to_string()),
            ),
        )?;
        let resumed_from = checkpoint.completed_batches;
        Ok(checkpoint.receipt(0, resumed_from, false, true))
    }

    /// Cancel an in-progress/paused/failed import job and roll back its sink
    /// records.
    pub fn cancel_import(
        &mut self,
        sink: &mut dyn ImportBatchSink,
        expected_job_id: &str,
        expected_spec_hash: &str,
    ) -> SemanticResult<AsyncJobReceipt> {
        let _guard = acquire_lock(&self.root)?;
        let mut checkpoint = read_checkpoint(&self.root)?
            .ok_or_else(|| checkpoint_err("no async job checkpoint exists to cancel"))?;
        if checkpoint.spec.kind != AsyncJobKind::Import {
            return Err(job_err(
                "semantic_async_job",
                "cancel_import requires an import job checkpoint",
            ));
        }
        validate_expected_identity(&checkpoint, expected_job_id, expected_spec_hash)?;
        if !checkpoint.status.can_transition_to(AsyncJobStatus::Cancelled) {
            return Err(checkpoint_err(format!(
                "import job `{}` in status {} cannot be cancelled",
                checkpoint.spec.job_id,
                checkpoint.status.as_str()
            )));
        }
        sink.rollback(&checkpoint.spec.job_id)?;
        transition(&mut checkpoint, AsyncJobStatus::Cancelled)?;
        atomic_write_checkpoint(&self.root, &checkpoint)?;
        append_audit(
            &self.root,
            &audit_event(
                "cancelled",
                &checkpoint,
                None,
                AsyncJobStatus::Cancelled,
                Some("explicit import job cancellation".to_string()),
            ),
        )?;
        let resumed_from = checkpoint.completed_batches;
        Ok(checkpoint.receipt(0, resumed_from, false, false))
    }

    /// Run a fresh export job through the explicit materialization file
    /// exporter, or idempotently replay a completed one.
    pub fn run_export(
        &mut self,
        spec: &AsyncJobSpec,
        snapshot: &SemanticCatalogSnapshot,
        plan: &SemanticMaterializationPlan,
        rows: &[BTreeMap<String, Json>],
        options: &AsyncJobRunOptions,
    ) -> SemanticResult<AsyncJobReceipt> {
        self.execute_export(spec, snapshot, plan, rows, options, false)
    }

    /// Resume a paused/failed/in-progress export job, or replay completed one.
    pub fn resume_export(
        &mut self,
        spec: &AsyncJobSpec,
        snapshot: &SemanticCatalogSnapshot,
        plan: &SemanticMaterializationPlan,
        rows: &[BTreeMap<String, Json>],
        options: &AsyncJobRunOptions,
    ) -> SemanticResult<AsyncJobReceipt> {
        self.execute_export(spec, snapshot, plan, rows, options, true)
    }

    fn validate_export_inputs(
        spec: &AsyncJobSpec,
        snapshot: &SemanticCatalogSnapshot,
        plan: &SemanticMaterializationPlan,
    ) -> SemanticResult<()> {
        spec.validate()
            .map_err(|error| job_err("semantic_async_job", error.message))?;
        if spec.kind != AsyncJobKind::Export {
            return Err(job_err(
                "semantic_export_job",
                "export job requires an export job spec",
            ));
        }
        validate_materialization_plan(plan)?;
        if spec.snapshot_id != snapshot.snapshot_id
            || spec.content_hash != snapshot.content_hash
            || plan.snapshot_id != snapshot.snapshot_id
            || plan.content_hash != snapshot.content_hash
        {
            return Err(job_err(
                "semantic_export_job",
                "export job spec/plan snapshot does not match the compiled snapshot",
            ));
        }
        if spec.materialization_plan_id.as_deref() != Some(plan.plan_id.as_str())
            || spec.materialization_plan_hash.as_deref() != Some(plan.plan_hash.as_str())
        {
            return Err(job_err(
                "semantic_export_job",
                "export job spec does not match the materialization plan id/hash",
            ));
        }
        if plan.target.object_id() != spec.target_object_id {
            return Err(job_err(
                "semantic_export_job",
                "export job target_object_id does not match the materialization plan target",
            ));
        }
        if !matches!(
            plan.format,
            MaterializationFormat::Json | MaterializationFormat::Csv
        ) {
            return Err(job_err(
                "semantic_export_job",
                "async export job requires a JSON or CSV materialization plan",
            ));
        }
        Ok(())
    }

    fn execute_export(
        &mut self,
        spec: &AsyncJobSpec,
        snapshot: &SemanticCatalogSnapshot,
        plan: &SemanticMaterializationPlan,
        rows: &[BTreeMap<String, Json>],
        options: &AsyncJobRunOptions,
        resume: bool,
    ) -> SemanticResult<AsyncJobReceipt> {
        validate_run_options(options)?;
        Self::validate_export_inputs(spec, snapshot, plan)?;
        let spec_hash = async_job_spec_hash(spec);
        let input_digest = rows_digest(rows)?;
        let _guard = acquire_lock(&self.root)?;
        let existing = read_checkpoint(&self.root)?;
        let resumed_from_batch;
        let mut checkpoint = match existing {
            Some(mut checkpoint) => {
                validate_checkpoint_identity(&checkpoint, spec, &spec_hash)?;
                if checkpoint.input_digest != input_digest {
                    return Err(checkpoint_err(
                        "export job input rows changed since checkpoint; refusing to mix export inputs",
                    ));
                }
                if checkpoint.status == AsyncJobStatus::Completed {
                    append_audit(
                        &self.root,
                        &audit_event(
                            "replayed",
                            &checkpoint,
                            None,
                            AsyncJobStatus::Completed,
                            Some("idempotent completed export job replay".to_string()),
                        ),
                    )?;
                    let resumed_from = checkpoint.completed_batches;
                    return Ok(checkpoint.receipt(0, resumed_from, true, false));
                }
                if matches!(
                    checkpoint.status,
                    AsyncJobStatus::Cancelled | AsyncJobStatus::RolledBack
                ) {
                    return Err(checkpoint_err(format!(
                        "export job `{}` is {}; create a new job",
                        checkpoint.spec.job_id,
                        checkpoint.status.as_str()
                    )));
                }
                if !resume {
                    return Err(checkpoint_err(format!(
                        "export job `{}` checkpoint is {}; call resume_export or rollback_export",
                        checkpoint.spec.job_id,
                        checkpoint.status.as_str()
                    )));
                }
                let resumed_from = checkpoint.completed_batches;
                if checkpoint.status != AsyncJobStatus::Running {
                    transition(&mut checkpoint, AsyncJobStatus::Running)?;
                    checkpoint.failure = None;
                    atomic_write_checkpoint(&self.root, &checkpoint)?;
                }
                append_audit(
                    &self.root,
                    &audit_event(
                        "resumed",
                        &checkpoint,
                        None,
                        AsyncJobStatus::Running,
                        None,
                    ),
                )?;
                resumed_from_batch = resumed_from;
                checkpoint
            }
            None => {
                if resume {
                    return Err(checkpoint_err("no async job checkpoint exists to resume"));
                }
                let mut checkpoint = AsyncJobCheckpoint {
                    format_version: ASYNC_JOB_CHECKPOINT_FORMAT_VERSION,
                    spec: spec.clone(),
                    spec_hash: spec_hash.clone(),
                    input_digest,
                    records: Vec::new(),
                    records_digest: String::new(),
                    total_records: rows.len(),
                    total_batches: 1,
                    completed_batches: 0,
                    processed_records: 0,
                    status: AsyncJobStatus::Queued,
                    failure: None,
                    output_digest: None,
                    export_receipt: None,
                };
                atomic_write_checkpoint(&self.root, &checkpoint)?;
                append_audit(
                    &self.root,
                    &audit_event("queued", &checkpoint, None, AsyncJobStatus::Queued, None),
                )?;
                transition(&mut checkpoint, AsyncJobStatus::Running)?;
                atomic_write_checkpoint(&self.root, &checkpoint)?;
                append_audit(
                    &self.root,
                    &audit_event("started", &checkpoint, None, AsyncJobStatus::Running, None),
                )?;
                resumed_from_batch = 0;
                checkpoint
            }
        };

        let output_path = checkpoint
            .spec
            .output_path
            .as_deref()
            .ok_or_else(|| job_err("semantic_export_job", "export job requires output_path"))?;
        let export_result = execute_file_export(plan, snapshot, rows, output_path);
        match export_result {
            Ok(receipt) => {
                transition(&mut checkpoint, AsyncJobStatus::Completed)?;
                checkpoint.completed_batches = 1;
                checkpoint.processed_records = receipt.rows_exported;
                checkpoint.failure = None;
                checkpoint.output_digest = receipt.output_digest.clone();
                checkpoint.export_receipt = Some(receipt.clone());
                atomic_write_checkpoint(&self.root, &checkpoint)?;
                append_audit(
                    &self.root,
                    &audit_event(
                        if receipt.replayed { "replayed" } else { "completed" },
                        &checkpoint,
                        None,
                        AsyncJobStatus::Completed,
                        None,
                    ),
                )?;
                let mut job_receipt = checkpoint.receipt(1, resumed_from_batch, receipt.replayed, false);
                job_receipt.processed_records = receipt.rows_exported;
                job_receipt.total_records = checkpoint.total_records;
                Ok(job_receipt)
            }
            Err(error) => {
                let message = error.message.clone();
                match checkpoint.spec.failure_policy {
                    AsyncJobFailurePolicy::Pause => {
                        transition(&mut checkpoint, AsyncJobStatus::Failed)?;
                        checkpoint.failure = Some(message.clone());
                        atomic_write_checkpoint(&self.root, &checkpoint)?;
                        append_audit(
                            &self.root,
                            &audit_event(
                                "failed",
                                &checkpoint,
                                None,
                                AsyncJobStatus::Failed,
                                Some(message),
                            ),
                        )?;
                        Err(error)
                    }
                    AsyncJobFailurePolicy::Rollback => {
                        let checkpoint_path = self.root.join(ASYNC_JOB_CHECKPOINT_FILE);
                        if checkpoint_path.exists() {
                            fs::remove_file(&checkpoint_path).map_err(|remove_error| {
                                checkpoint_err(format!(
                                    "remove checkpoint {}: {remove_error}",
                                    checkpoint_path.display()
                                ))
                            })?;
                            sync_directory(&self.root);
                        }
                        append_audit(
                            &self.root,
                            &audit_event(
                                "failed",
                                &checkpoint,
                                None,
                                AsyncJobStatus::Failed,
                                Some(message.clone()),
                            ),
                        )?;
                        let mut rolled = checkpoint.clone();
                        rolled.status = AsyncJobStatus::RolledBack;
                        append_audit(
                            &self.root,
                            &audit_event(
                                "rollback",
                                &rolled,
                                None,
                                AsyncJobStatus::RolledBack,
                                Some(
                                    "failure policy rollback discarded export job progress"
                                        .to_string(),
                                ),
                            ),
                        )?;
                        Err(error)
                    }
                }
            }
        }
    }

    /// Explicitly roll back an export job through the materialization file
    /// rollback contract; the terminal checkpoint is retained.
    pub fn rollback_export(
        &mut self,
        expected_job_id: &str,
        expected_spec_hash: &str,
    ) -> SemanticResult<AsyncJobReceipt> {
        let _guard = acquire_lock(&self.root)?;
        let mut checkpoint = read_checkpoint(&self.root)?
            .ok_or_else(|| checkpoint_err("no async job checkpoint exists to roll back"))?;
        if checkpoint.spec.kind != AsyncJobKind::Export {
            return Err(job_err(
                "semantic_async_job",
                "rollback_export requires an export job checkpoint",
            ));
        }
        validate_expected_identity(&checkpoint, expected_job_id, expected_spec_hash)?;
        if checkpoint.status == AsyncJobStatus::RolledBack {
            return Err(checkpoint_err("export job is already rolled back"));
        }
        if checkpoint.status == AsyncJobStatus::Cancelled {
            return Err(checkpoint_err("cancelled export job cannot be rolled back"));
        }
        if checkpoint.status == AsyncJobStatus::Completed {
            let output_path = checkpoint
                .spec
                .output_path
                .as_deref()
                .ok_or_else(|| job_err("semantic_export_job", "export job requires output_path"))?;
            let plan_hash = checkpoint
                .spec
                .materialization_plan_hash
                .as_deref()
                .ok_or_else(|| job_err("semantic_export_job", "export job requires plan hash"))?;
            let _ = rollback_file_export(output_path, plan_hash)?;
        }
        transition(&mut checkpoint, AsyncJobStatus::RolledBack)?;
        atomic_write_checkpoint(&self.root, &checkpoint)?;
        append_audit(
            &self.root,
            &audit_event(
                "rolled_back",
                &checkpoint,
                None,
                AsyncJobStatus::RolledBack,
                Some("explicit export job rollback".to_string()),
            ),
        )?;
        let resumed_from = checkpoint.completed_batches;
        Ok(checkpoint.receipt(0, resumed_from, false, true))
    }

    /// Cancel an unfinished export job.
    pub fn cancel_export(
        &mut self,
        expected_job_id: &str,
        expected_spec_hash: &str,
    ) -> SemanticResult<AsyncJobReceipt> {
        let _guard = acquire_lock(&self.root)?;
        let mut checkpoint = read_checkpoint(&self.root)?
            .ok_or_else(|| checkpoint_err("no async job checkpoint exists to cancel"))?;
        if checkpoint.spec.kind != AsyncJobKind::Export {
            return Err(job_err(
                "semantic_async_job",
                "cancel_export requires an export job checkpoint",
            ));
        }
        validate_expected_identity(&checkpoint, expected_job_id, expected_spec_hash)?;
        if !checkpoint.status.can_transition_to(AsyncJobStatus::Cancelled) {
            return Err(checkpoint_err(format!(
                "export job `{}` in status {} cannot be cancelled",
                checkpoint.spec.job_id,
                checkpoint.status.as_str()
            )));
        }
        transition(&mut checkpoint, AsyncJobStatus::Cancelled)?;
        atomic_write_checkpoint(&self.root, &checkpoint)?;
        append_audit(
            &self.root,
            &audit_event(
                "cancelled",
                &checkpoint,
                None,
                AsyncJobStatus::Cancelled,
                Some("explicit export job cancellation".to_string()),
            ),
        )?;
        let resumed_from = checkpoint.completed_batches;
        Ok(checkpoint.receipt(0, resumed_from, false, false))
    }
}
