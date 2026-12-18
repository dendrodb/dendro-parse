//! Batched migration execution with persistent checkpoints, resumable
//! progress, failure rollback and a persistent audit trail.
//!
//! The reference [`FileMigrationBatchStore`] executes an explicit
//! `execute_migration` plan over deterministic record batches.  Completed
//! batches are staged in an atomic checkpoint sidecar; a completed migration
//! atomically replaces `migration-target.json`, while paused/failed runs keep
//! their checkpoint for explicit `resume` or `rollback`.  No business-table
//! DDL or implicit materialization is ever performed.

use std::collections::BTreeMap;
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use dendro_aef::semantic::SemanticCatalogSnapshot;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::compat::build_migration_plan;
use crate::error::{SemanticError, SemanticResult};
use crate::migration::{
    execute_migration, migration_digest, normalize_migration_records, validate_migration_receipt,
    MigrationAction, MigrationExecutionReceipt, MigrationOutcome, MigrationReceiptStep,
    MigrationRecord,
};

pub const MIGRATION_CHECKPOINT_FILE: &str = "migration-checkpoint.json";
pub const MIGRATION_TARGET_FILE: &str = "migration-target.json";
pub const MIGRATION_AUDIT_FILE: &str = "migration-audit.jsonl";
pub const MIGRATION_LOCK_FILE: &str = "migration.lock";
pub const MIGRATION_BATCH_FORMAT_VERSION: u32 = 1;

static MIGRATION_BATCH_TMP_COUNTER: AtomicU64 = AtomicU64::new(0);

fn batch_err(message: impl Into<String>) -> SemanticError {
    SemanticError::new("semantic_migration_batch", message)
}

fn checkpoint_err(message: impl Into<String>) -> SemanticError {
    SemanticError::new("semantic_migration_checkpoint", message)
}

fn locked_err(path: &Path) -> SemanticError {
    SemanticError::new(
        "semantic_migration_locked",
        format!("migration batch store is locked: {}", path.display()),
    )
}

/// Lifecycle status persisted in a migration batch checkpoint.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MigrationBatchStatus {
    Running,
    Paused,
    Completed,
    Failed,
    RolledBack,
}

/// What to do when a batch fails.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MigrationFailurePolicy {
    /// Persist the failed checkpoint (completed batches staged) so the caller
    /// can inspect/rollback/resume.
    Pause,
    /// Discard the checkpoint/staged progress; the committed target remains
    /// untouched.
    Rollback,
}

/// Batch execution options.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MigrationBatchOptions {
    pub batch_size: usize,
    #[serde(default = "default_failure_policy")]
    pub failure_policy: MigrationFailurePolicy,
    /// Optional cap on how many new batches this call executes before pausing.
    #[serde(default)]
    pub max_batches: Option<usize>,
}

fn default_failure_policy() -> MigrationFailurePolicy {
    MigrationFailurePolicy::Rollback
}

impl MigrationBatchOptions {
    pub fn new(batch_size: usize) -> Self {
        Self {
            batch_size,
            failure_policy: default_failure_policy(),
            max_batches: None,
        }
    }
}

/// Observable progress/checkpoint snapshot for a migration batch run.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MigrationBatchProgress {
    pub migration_id: String,
    pub previous_snapshot_id: String,
    pub next_snapshot_id: String,
    pub batch_size: usize,
    pub total_records: usize,
    pub total_batches: usize,
    pub completed_batches: usize,
    pub processed_records: usize,
    pub staged_record_count: usize,
    pub staged_digest: String,
    pub status: MigrationBatchStatus,
    #[serde(default)]
    pub failure: Option<String>,
}

/// Result of one run/resume invocation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MigrationBatchOutcome {
    pub status: MigrationBatchStatus,
    pub progress: MigrationBatchProgress,
    pub batches_executed: usize,
    pub resumed_from_batch: usize,
    /// Present only when `status == Completed` (or idempotent replay).
    #[serde(default)]
    pub outcome: Option<MigrationOutcome>,
}

/// Persistent audit event written for each batch/rollback lifecycle change.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MigrationBatchAuditEvent {
    pub action: String,
    pub migration_id: String,
    #[serde(default)]
    pub batch_index: Option<usize>,
    pub completed_batches: usize,
    pub processed_records: usize,
    pub status: String,
    #[serde(default)]
    pub message: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct StepAffected {
    kind: String,
    object: String,
    code: String,
    requires_upcast: bool,
    affected_records: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct MigrationBatchCheckpoint {
    format_version: u32,
    migration_id: String,
    previous_snapshot_id: String,
    previous_content_hash: String,
    next_snapshot_id: String,
    next_content_hash: String,
    actions_digest: String,
    input_digest: String,
    batch_size: usize,
    total_records: usize,
    total_batches: usize,
    completed_batches: usize,
    processed_records: usize,
    staged_records: Vec<MigrationRecord>,
    affected: Vec<StepAffected>,
    status: MigrationBatchStatus,
    #[serde(default)]
    failure: Option<String>,
    #[serde(default)]
    receipt: Option<MigrationExecutionReceipt>,
}

impl MigrationBatchCheckpoint {
    fn progress(&self) -> SemanticResult<MigrationBatchProgress> {
        Ok(MigrationBatchProgress {
            migration_id: self.migration_id.clone(),
            previous_snapshot_id: self.previous_snapshot_id.clone(),
            next_snapshot_id: self.next_snapshot_id.clone(),
            batch_size: self.batch_size,
            total_records: self.total_records,
            total_batches: self.total_batches,
            completed_batches: self.completed_batches,
            processed_records: self.processed_records,
            staged_record_count: self.staged_records.len(),
            staged_digest: migration_digest(&self.staged_records)?,
            status: self.status,
            failure: self.failure.clone(),
        })
    }

    fn validate(&self, path: &Path) -> SemanticResult<()> {
        if self.format_version != MIGRATION_BATCH_FORMAT_VERSION {
            return Err(checkpoint_err(format!(
                "unsupported migration checkpoint format version {} in {} (expected {})",
                self.format_version,
                path.display(),
                MIGRATION_BATCH_FORMAT_VERSION
            )));
        }
        if self.batch_size == 0 {
            return Err(checkpoint_err(
                "migration checkpoint batch_size must be positive",
            ));
        }
        let expected_batches = self.total_records.div_ceil(self.batch_size);
        if self.total_batches != expected_batches {
            return Err(checkpoint_err(format!(
                "migration checkpoint total_batches {} does not match {} records / batch size {}",
                self.total_batches, self.total_records, self.batch_size
            )));
        }
        if self.completed_batches > self.total_batches {
            return Err(checkpoint_err(
                "migration checkpoint completed_batches exceeds total_batches",
            ));
        }
        let expected_processed = (self.completed_batches * self.batch_size).min(self.total_records);
        if self.processed_records != expected_processed
            || self.staged_records.len() != self.processed_records
        {
            return Err(checkpoint_err(format!(
                "migration checkpoint staged/processed mismatch: processed={}, staged={}, expected={expected_processed}",
                self.processed_records,
                self.staged_records.len()
            )));
        }
        if self.status == MigrationBatchStatus::Completed {
            if self.completed_batches != self.total_batches
                || self.receipt.is_none()
                || self.staged_records.len() != self.total_records
            {
                return Err(checkpoint_err(
                    "completed migration checkpoint is missing final receipt/batches/records",
                ));
            }
        }
        if self.status == MigrationBatchStatus::RolledBack {
            return Err(checkpoint_err(
                "rolled-back migration checkpoint must not be persisted",
            ));
        }
        Ok(())
    }
}

#[derive(Debug)]
struct MigrationLockGuard {
    path: PathBuf,
}

impl Drop for MigrationLockGuard {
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

fn acquire_lock(root: &Path) -> SemanticResult<MigrationLockGuard> {
    let lock = root.join(MIGRATION_LOCK_FILE);
    for attempt in 0..2 {
        match OpenOptions::new().write(true).create_new(true).open(&lock) {
            Ok(mut file) => {
                if let Err(error) =
                    write!(file, "{}", std::process::id()).and_then(|_| file.sync_all())
                {
                    drop(file);
                    let _ = fs::remove_file(&lock);
                    return Err(batch_err(format!(
                        "write migration lock {}: {error}",
                        lock.display()
                    )));
                }
                return Ok(MigrationLockGuard { path: lock });
            }
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
                if attempt == 0 && lock_is_stale(&lock) {
                    let _ = fs::remove_file(&lock);
                    continue;
                }
                return Err(locked_err(&lock));
            }
            Err(error) => {
                return Err(batch_err(format!(
                    "create migration lock {}: {error}",
                    lock.display()
                )))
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

fn atomic_write_json<T: Serialize>(root: &Path, file_name: &str, value: &T) -> SemanticResult<()> {
    let path = root.join(file_name);
    let bytes = serde_json::to_vec_pretty(value)
        .map_err(|error| checkpoint_err(format!("encode {file_name}: {error}")))?;
    let temp = root.join(format!(
        ".{file_name}.tmp-{}-{}",
        std::process::id(),
        MIGRATION_BATCH_TMP_COUNTER.fetch_add(1, Ordering::Relaxed)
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

fn read_checkpoint(root: &Path) -> SemanticResult<Option<MigrationBatchCheckpoint>> {
    let path = root.join(MIGRATION_CHECKPOINT_FILE);
    if !path.exists() {
        return Ok(None);
    }
    let bytes = fs::read(&path)
        .map_err(|error| checkpoint_err(format!("read {}: {error}", path.display())))?;
    let checkpoint: MigrationBatchCheckpoint = serde_json::from_slice(&bytes)
        .map_err(|error| checkpoint_err(format!("decode {}: {error}", path.display())))?;
    checkpoint.validate(&path)?;
    Ok(Some(checkpoint))
}

fn append_audit(root: &Path, event: &MigrationBatchAuditEvent) -> SemanticResult<()> {
    let path = root.join(MIGRATION_AUDIT_FILE);
    let line = serde_json::to_string(event)
        .map_err(|error| checkpoint_err(format!("encode migration audit: {error}")))?;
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
    migration_id: &str,
    batch_index: Option<usize>,
    completed_batches: usize,
    processed_records: usize,
    status: MigrationBatchStatus,
    message: Option<String>,
) -> MigrationBatchAuditEvent {
    MigrationBatchAuditEvent {
        action: action.to_string(),
        migration_id: migration_id.to_string(),
        batch_index,
        completed_batches,
        processed_records,
        status: match status {
            MigrationBatchStatus::Running => "running",
            MigrationBatchStatus::Paused => "paused",
            MigrationBatchStatus::Completed => "completed",
            MigrationBatchStatus::Failed => "failed",
            MigrationBatchStatus::RolledBack => "rolled_back",
        }
        .to_string(),
        message,
    }
}

fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn actions_digest(actions: &[MigrationAction]) -> SemanticResult<String> {
    let mut ordered: Vec<MigrationAction> = actions.to_vec();
    ordered.sort_by(|a, b| {
        (a.object.as_str(), a.code.as_str(), a.kind.as_str()).cmp(&(
            b.object.as_str(),
            b.code.as_str(),
            b.kind.as_str(),
        ))
    });
    let bytes = serde_json::to_vec(&ordered)
        .map_err(|error| batch_err(format!("encode migration actions: {error}")))?;
    Ok(sha256_hex(&bytes))
}

fn input_digest(records: &[MigrationRecord]) -> SemanticResult<String> {
    let bytes = serde_json::to_vec(records)
        .map_err(|error| batch_err(format!("encode migration records: {error}")))?;
    Ok(sha256_hex(&bytes))
}

fn migration_identity(
    previous: &SemanticCatalogSnapshot,
    next: &SemanticCatalogSnapshot,
    actions_digest: &str,
    input_digest: &str,
    batch_size: usize,
) -> String {
    let text = format!(
        "{}|{}|{}|{}|{}|{}|{}",
        previous.snapshot_id,
        previous.content_hash,
        next.snapshot_id,
        next.content_hash,
        actions_digest,
        input_digest,
        batch_size
    );
    sha256_hex(text.as_bytes())
}

fn sorted_records(mut records: Vec<MigrationRecord>) -> Vec<MigrationRecord> {
    records.sort_by(|a, b| {
        (a.entity.as_str(), a.record_key.as_str()).cmp(&(b.entity.as_str(), b.record_key.as_str()))
    });
    records
}

fn validate_batch_options(options: &MigrationBatchOptions) -> SemanticResult<()> {
    if options.batch_size == 0 {
        return Err(batch_err("batch_size must be positive"));
    }
    if options.max_batches == Some(0) {
        return Err(batch_err("max_batches when present must be positive"));
    }
    Ok(())
}

fn validate_checkpoint_identity(
    checkpoint: &MigrationBatchCheckpoint,
    previous: &SemanticCatalogSnapshot,
    next: &SemanticCatalogSnapshot,
    actions_digest: &str,
    input_digest: &str,
    batch_size: usize,
) -> SemanticResult<()> {
    let expected_id = migration_identity(previous, next, actions_digest, input_digest, batch_size);
    let matches = checkpoint.migration_id == expected_id
        && checkpoint.previous_snapshot_id == previous.snapshot_id
        && checkpoint.previous_content_hash == previous.content_hash
        && checkpoint.next_snapshot_id == next.snapshot_id
        && checkpoint.next_content_hash == next.content_hash
        && checkpoint.actions_digest == actions_digest
        && checkpoint.input_digest == input_digest
        && checkpoint.batch_size == batch_size;
    if !matches {
        return Err(checkpoint_err(format!(
            "migration checkpoint `{}` does not match snapshots/actions/input/batch_size",
            checkpoint.migration_id
        )));
    }
    Ok(())
}

fn build_final_receipt(
    previous: &SemanticCatalogSnapshot,
    next: &SemanticCatalogSnapshot,
    normalized_input: &[MigrationRecord],
    output: &[MigrationRecord],
    affected: &[StepAffected],
) -> SemanticResult<MigrationExecutionReceipt> {
    let plan = build_migration_plan(previous, next);
    let original_by_key: BTreeMap<(&str, &str), &MigrationRecord> = normalized_input
        .iter()
        .map(|record| ((record.entity.as_str(), record.record_key.as_str()), record))
        .collect();
    let transformed_record_count = output
        .iter()
        .filter(|record| {
            original_by_key
                .get(&(record.entity.as_str(), record.record_key.as_str()))
                .is_none_or(|original| {
                    original.fields != record.fields || original.snapshot_id != record.snapshot_id
                })
        })
        .count();
    let steps: Vec<MigrationReceiptStep> = plan
        .steps
        .iter()
        .map(|step| {
            let affected_records = affected
                .iter()
                .find(|entry| {
                    entry.object == step.object
                        && entry.code == step.code
                        && entry.kind == step.kind
                        && entry.requires_upcast == step.requires_upcast
                })
                .map(|entry| entry.affected_records)
                .unwrap_or(0);
            MigrationReceiptStep {
                kind: step.kind.clone(),
                object: step.object.clone(),
                code: step.code.clone(),
                requires_upcast: step.requires_upcast,
                affected_records,
            }
        })
        .collect();
    let receipt = MigrationExecutionReceipt {
        previous_snapshot_id: previous.snapshot_id.clone(),
        next_snapshot_id: next.snapshot_id.clone(),
        previous_content_hash: previous.content_hash.clone(),
        next_content_hash: next.content_hash.clone(),
        compatible: plan.compatible,
        steps,
        record_count: normalized_input.len(),
        transformed_record_count,
        output_digest: migration_digest(output)?,
    };
    validate_migration_receipt(previous, next, &receipt)?;
    Ok(receipt)
}

fn completed_outcome(
    checkpoint: MigrationBatchCheckpoint,
    previous: &SemanticCatalogSnapshot,
    next: &SemanticCatalogSnapshot,
    resumed_from_batch: usize,
    batches_executed: usize,
) -> SemanticResult<MigrationBatchOutcome> {
    let progress = checkpoint.progress()?;
    let receipt = checkpoint
        .receipt
        .clone()
        .ok_or_else(|| checkpoint_err("completed migration checkpoint is missing receipt"))?;
    validate_migration_receipt(previous, next, &receipt)?;
    let records = checkpoint.staged_records;
    let outcome = MigrationOutcome {
        records: records.clone(),
        receipt,
    };
    Ok(MigrationBatchOutcome {
        status: MigrationBatchStatus::Completed,
        progress,
        batches_executed,
        resumed_from_batch,
        outcome: Some(outcome),
    })
}

fn initial_checkpoint(
    previous: &SemanticCatalogSnapshot,
    next: &SemanticCatalogSnapshot,
    actions_digest: String,
    input_digest: String,
    batch_size: usize,
    total_records: usize,
) -> MigrationBatchCheckpoint {
    let total_batches = total_records.div_ceil(batch_size);
    let plan = build_migration_plan(previous, next);
    let affected = plan
        .steps
        .iter()
        .map(|step| StepAffected {
            kind: step.kind.clone(),
            object: step.object.clone(),
            code: step.code.clone(),
            requires_upcast: step.requires_upcast,
            affected_records: 0,
        })
        .collect();
    MigrationBatchCheckpoint {
        format_version: MIGRATION_BATCH_FORMAT_VERSION,
        migration_id: migration_identity(
            previous,
            next,
            &actions_digest,
            &input_digest,
            batch_size,
        ),
        previous_snapshot_id: previous.snapshot_id.clone(),
        previous_content_hash: previous.content_hash.clone(),
        next_snapshot_id: next.snapshot_id.clone(),
        next_content_hash: next.content_hash.clone(),
        actions_digest,
        input_digest,
        batch_size,
        total_records,
        total_batches,
        completed_batches: 0,
        processed_records: 0,
        staged_records: Vec::new(),
        affected,
        status: MigrationBatchStatus::Running,
        failure: None,
        receipt: None,
    }
}

/// File-backed batched migration runner/checkpoint store.
#[derive(Debug, Clone)]
pub struct FileMigrationBatchStore {
    root: PathBuf,
}

impl FileMigrationBatchStore {
    pub fn open(root: impl AsRef<Path>) -> SemanticResult<Self> {
        let root = root.as_ref().to_path_buf();
        fs::create_dir_all(&root)
            .map_err(|error| batch_err(format!("create {}: {error}", root.display())))?;
        Ok(Self { root })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn checkpoint(&self) -> SemanticResult<Option<MigrationBatchProgress>> {
        let _guard = acquire_lock(&self.root)?;
        let Some(checkpoint) = read_checkpoint(&self.root)? else {
            return Ok(None);
        };
        checkpoint.progress().map(Some)
    }

    pub fn target_records(&self) -> SemanticResult<Option<Vec<MigrationRecord>>> {
        let _guard = acquire_lock(&self.root)?;
        let path = self.root.join(MIGRATION_TARGET_FILE);
        if !path.exists() {
            return Ok(None);
        }
        let bytes = fs::read(&path)
            .map_err(|error| checkpoint_err(format!("read {}: {error}", path.display())))?;
        let records: Vec<MigrationRecord> = serde_json::from_slice(&bytes)
            .map_err(|error| checkpoint_err(format!("decode {}: {error}", path.display())))?;
        Ok(Some(records))
    }

    pub fn audit_log(&self) -> SemanticResult<Vec<MigrationBatchAuditEvent>> {
        let _guard = acquire_lock(&self.root)?;
        let path = self.root.join(MIGRATION_AUDIT_FILE);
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
            let event: MigrationBatchAuditEvent = serde_json::from_str(line).map_err(|error| {
                checkpoint_err(format!(
                    "decode migration audit {} line {}: {error}",
                    path.display(),
                    line_no + 1
                ))
            })?;
            events.push(event);
        }
        Ok(events)
    }

    /// Explicitly discard a paused/failed/running checkpoint and projected
    /// progress, leaving the committed target untouched.
    pub fn rollback(&mut self) -> SemanticResult<Option<MigrationBatchProgress>> {
        let _guard = acquire_lock(&self.root)?;
        let Some(checkpoint) = read_checkpoint(&self.root)? else {
            return Ok(None);
        };
        if checkpoint.status == MigrationBatchStatus::Completed {
            return Err(checkpoint_err(
                "completed migration cannot be rolled back; committed target remains final",
            ));
        }
        let mut progress = checkpoint.progress()?;
        progress.status = MigrationBatchStatus::RolledBack;
        let path = self.root.join(MIGRATION_CHECKPOINT_FILE);
        fs::remove_file(&path).map_err(|error| {
            checkpoint_err(format!("remove checkpoint {}: {error}", path.display()))
        })?;
        sync_directory(&self.root);
        append_audit(
            &self.root,
            &audit_event(
                "rollback",
                &checkpoint.migration_id,
                None,
                checkpoint.completed_batches,
                checkpoint.processed_records,
                MigrationBatchStatus::RolledBack,
                Some("explicit rollback discarded staged migration progress".to_string()),
            ),
        )?;
        Ok(Some(progress))
    }

    /// Start a fresh migration, or idempotently return a completed checkpoint
    /// matching the same snapshots/actions/records/batch size.
    pub fn run(
        &mut self,
        previous: &SemanticCatalogSnapshot,
        next: &SemanticCatalogSnapshot,
        actions: &[MigrationAction],
        records: &[MigrationRecord],
        options: &MigrationBatchOptions,
    ) -> SemanticResult<MigrationBatchOutcome> {
        self.execute(previous, next, actions, records, options, false)
    }

    /// Continue a paused/failed/running checkpoint, or idempotently return a
    /// completed one.
    pub fn resume(
        &mut self,
        previous: &SemanticCatalogSnapshot,
        next: &SemanticCatalogSnapshot,
        actions: &[MigrationAction],
        records: &[MigrationRecord],
        options: &MigrationBatchOptions,
    ) -> SemanticResult<MigrationBatchOutcome> {
        self.execute(previous, next, actions, records, options, true)
    }

    fn execute(
        &mut self,
        previous: &SemanticCatalogSnapshot,
        next: &SemanticCatalogSnapshot,
        actions: &[MigrationAction],
        records: &[MigrationRecord],
        options: &MigrationBatchOptions,
        resume: bool,
    ) -> SemanticResult<MigrationBatchOutcome> {
        validate_batch_options(options)?;
        let _guard = acquire_lock(&self.root)?;

        let mut normalized = normalize_migration_records(previous, records)?;
        normalized = sorted_records(normalized);
        let input_digest = input_digest(&normalized)?;
        let actions_digest = actions_digest(actions)?;

        // Validate plan/action coverage even when there are zero records.
        let _ = execute_migration(previous, next, actions, &[])?;

        let existing = read_checkpoint(&self.root)?;
        let (mut checkpoint, resumed_from_batch) = match existing {
            Some(checkpoint) => {
                validate_checkpoint_identity(
                    &checkpoint,
                    previous,
                    next,
                    &actions_digest,
                    &input_digest,
                    options.batch_size,
                )?;
                if checkpoint.status == MigrationBatchStatus::Completed {
                    append_audit(
                        &self.root,
                        &audit_event(
                            "replayed",
                            &checkpoint.migration_id,
                            None,
                            checkpoint.completed_batches,
                            checkpoint.processed_records,
                            MigrationBatchStatus::Completed,
                            Some("idempotent completed checkpoint replay".to_string()),
                        ),
                    )?;
                    let resumed_from = checkpoint.completed_batches;
                    return completed_outcome(checkpoint, previous, next, resumed_from, 0);
                }
                if !resume {
                    return Err(checkpoint_err(format!(
                        "migration checkpoint `{}` is {}; call resume or rollback",
                        checkpoint.migration_id,
                        format_status(checkpoint.status)
                    )));
                }
                let resumed_from_batch = checkpoint.completed_batches;
                (checkpoint, resumed_from_batch)
            }
            None => {
                if resume {
                    return Err(checkpoint_err("no migration checkpoint exists to resume"));
                }
                let checkpoint = initial_checkpoint(
                    previous,
                    next,
                    actions_digest.clone(),
                    input_digest.clone(),
                    options.batch_size,
                    normalized.len(),
                );
                let checkpoint_clone = checkpoint.clone();
                atomic_write_json(&self.root, MIGRATION_CHECKPOINT_FILE, &checkpoint_clone)?;
                append_audit(
                    &self.root,
                    &audit_event(
                        "started",
                        &checkpoint.migration_id,
                        None,
                        0,
                        0,
                        MigrationBatchStatus::Running,
                        None,
                    ),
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
            let start = batch_index * checkpoint.batch_size;
            let end = (start + checkpoint.batch_size).min(normalized.len());
            let batch_records = &normalized[start..end];
            let batch_result = execute_migration(previous, next, actions, batch_records);
            match batch_result {
                Ok(batch) => {
                    for step in &batch.receipt.steps {
                        if let Some(entry) = checkpoint.affected.iter_mut().find(|entry| {
                            entry.object == step.object
                                && entry.code == step.code
                                && entry.kind == step.kind
                                && entry.requires_upcast == step.requires_upcast
                        }) {
                            entry.affected_records =
                                entry.affected_records.saturating_add(step.affected_records);
                        }
                    }
                    checkpoint.staged_records.extend(batch.records);
                    checkpoint.completed_batches += 1;
                    checkpoint.processed_records = checkpoint.staged_records.len();
                    checkpoint.status = MigrationBatchStatus::Running;
                    checkpoint.failure = None;
                    atomic_write_json(&self.root, MIGRATION_CHECKPOINT_FILE, &checkpoint)?;
                    append_audit(
                        &self.root,
                        &audit_event(
                            "batch_completed",
                            &checkpoint.migration_id,
                            Some(batch_index),
                            checkpoint.completed_batches,
                            checkpoint.processed_records,
                            MigrationBatchStatus::Running,
                            None,
                        ),
                    )?;
                    batches_executed += 1;
                }
                Err(error) => {
                    let message = error.message.clone();
                    match options.failure_policy {
                        MigrationFailurePolicy::Rollback => {
                            append_audit(
                                &self.root,
                                &audit_event(
                                    "failed",
                                    &checkpoint.migration_id,
                                    Some(batch_index),
                                    checkpoint.completed_batches,
                                    checkpoint.processed_records,
                                    MigrationBatchStatus::Failed,
                                    Some(message.clone()),
                                ),
                            )?;
                            let checkpoint_path = self.root.join(MIGRATION_CHECKPOINT_FILE);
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
                                    "rollback",
                                    &checkpoint.migration_id,
                                    Some(batch_index),
                                    checkpoint.completed_batches,
                                    checkpoint.processed_records,
                                    MigrationBatchStatus::RolledBack,
                                    Some(
                                        "failure policy rollback discarded staged progress"
                                            .to_string(),
                                    ),
                                ),
                            )?;
                            return Err(error);
                        }
                        MigrationFailurePolicy::Pause => {
                            checkpoint.status = MigrationBatchStatus::Failed;
                            checkpoint.failure = Some(message);
                            atomic_write_json(&self.root, MIGRATION_CHECKPOINT_FILE, &checkpoint)?;
                            append_audit(
                                &self.root,
                                &audit_event(
                                    "failed",
                                    &checkpoint.migration_id,
                                    Some(batch_index),
                                    checkpoint.completed_batches,
                                    checkpoint.processed_records,
                                    MigrationBatchStatus::Failed,
                                    checkpoint.failure.clone(),
                                ),
                            )?;
                            return Err(error);
                        }
                    }
                }
            }
        }

        if checkpoint.completed_batches == checkpoint.total_batches {
            let sorted = sorted_records(checkpoint.staged_records);
            let receipt =
                build_final_receipt(previous, next, &normalized, &sorted, &checkpoint.affected)?;
            checkpoint.staged_records = sorted.clone();
            checkpoint.processed_records = sorted.len();
            checkpoint.receipt = Some(receipt.clone());
            checkpoint.status = MigrationBatchStatus::Completed;
            checkpoint.failure = None;
            atomic_write_json(&self.root, MIGRATION_TARGET_FILE, &sorted)?;
            atomic_write_json(&self.root, MIGRATION_CHECKPOINT_FILE, &checkpoint)?;
            append_audit(
                &self.root,
                &audit_event(
                    "completed",
                    &checkpoint.migration_id,
                    None,
                    checkpoint.completed_batches,
                    checkpoint.processed_records,
                    MigrationBatchStatus::Completed,
                    None,
                ),
            )?;
            let progress = checkpoint.progress()?;
            let outcome = MigrationOutcome {
                records: sorted,
                receipt,
            };
            Ok(MigrationBatchOutcome {
                status: MigrationBatchStatus::Completed,
                progress,
                batches_executed,
                resumed_from_batch,
                outcome: Some(outcome),
            })
        } else {
            checkpoint.status = MigrationBatchStatus::Paused;
            checkpoint.failure = None;
            atomic_write_json(&self.root, MIGRATION_CHECKPOINT_FILE, &checkpoint)?;
            append_audit(
                &self.root,
                &audit_event(
                    "paused",
                    &checkpoint.migration_id,
                    None,
                    checkpoint.completed_batches,
                    checkpoint.processed_records,
                    MigrationBatchStatus::Paused,
                    None,
                ),
            )?;
            let progress = checkpoint.progress()?;
            Ok(MigrationBatchOutcome {
                status: MigrationBatchStatus::Paused,
                progress,
                batches_executed,
                resumed_from_batch,
                outcome: None,
            })
        }
    }
}

fn format_status(status: MigrationBatchStatus) -> &'static str {
    match status {
        MigrationBatchStatus::Running => "running",
        MigrationBatchStatus::Paused => "paused",
        MigrationBatchStatus::Completed => "completed",
        MigrationBatchStatus::Failed => "failed",
        MigrationBatchStatus::RolledBack => "rolled_back",
    }
}
