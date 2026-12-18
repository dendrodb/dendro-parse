//! Explicit dual-write / cut-read / rollback cutover orchestration.
//!
//! The coordinator owns source and target [`CutoverTarget`] endpoints and a
//! strict stage machine:
//!
//! `SourceOnly → DualWrite → CutRead → Completed` with `DualWrite|CutRead →
//! RolledBack`.  Dual-write writes both endpoints in one logical operation;
//! target failures compensate the source write so no partial dual-write is
//! observable.  Cut-read requires source/target consistency (optionally
//! verified through the explicit migration executor).  Rollback switches reads
//! and writes back to the source while preserving the target for inspection.
//! No DDL or implicit materialization is performed.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use dendro_aef::semantic::SemanticCatalogSnapshot;
use serde::{Deserialize, Serialize};

use crate::error::{SemanticError, SemanticResult};
use crate::migration::{execute_migration, MigrationAction, MigrationRecord};

static CUTOVER_TMP_COUNTER: AtomicU64 = AtomicU64::new(0);

fn cutover_err(code: &'static str, message: impl Into<String>) -> SemanticError {
    SemanticError::new(code, message)
}

fn bare_entity_id(reference: &str) -> &str {
    reference.strip_prefix("entity:").unwrap_or(reference)
}

fn normalize_key(entity: &str, record_key: &str) -> SemanticResult<(String, String)> {
    let entity = bare_entity_id(entity.trim()).trim().to_string();
    let record_key = record_key.trim().to_string();
    if entity.is_empty() || record_key.is_empty() {
        return Err(cutover_err(
            "semantic_cutover_record",
            "cutover record requires non-empty entity and record_key",
        ));
    }
    Ok((entity, record_key))
}

fn normalize_record(record: MigrationRecord) -> SemanticResult<MigrationRecord> {
    let (entity, record_key) = normalize_key(&record.entity, &record.record_key)?;
    let mut normalized = record;
    normalized.entity = entity;
    normalized.record_key = record_key;
    Ok(normalized)
}

fn sorted_records(mut records: Vec<MigrationRecord>) -> Vec<MigrationRecord> {
    records.sort_by(|a, b| {
        (a.entity.as_str(), a.record_key.as_str()).cmp(&(b.entity.as_str(), b.record_key.as_str()))
    });
    records
}

/// Lifecycle stage of a source→target cutover.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CutoverStage {
    /// Reads/writes only source; target untouched.
    SourceOnly,
    /// Reads source; writes replicated to source and target.
    DualWrite,
    /// Reads target; writes still replicated to source and target so rollback
    /// remains lossless.
    CutRead,
    /// Cutover rolled back: reads/writes source only; target retained.
    RolledBack,
    /// Cutover finalized: reads/writes target only; source retired.
    Completed,
}

impl CutoverStage {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::SourceOnly => "source_only",
            Self::DualWrite => "dual_write",
            Self::CutRead => "cut_read",
            Self::RolledBack => "rolled_back",
            Self::Completed => "completed",
        }
    }

    pub const fn reads_target(self) -> bool {
        matches!(self, Self::CutRead | Self::Completed)
    }
}

/// One successful stage transition recorded by the coordinator.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CutoverTransition {
    pub from: CutoverStage,
    pub to: CutoverStage,
    #[serde(default)]
    pub reason: Option<String>,
}

/// Logical record endpoint used by the cutover coordinator.
///
/// Implementations must make `write`/`delete` atomic per record (on error the
/// endpoint state must be unchanged) so coordinator compensation can restore
/// the source after a target failure.
pub trait CutoverTarget {
    fn read(&self, entity: &str, record_key: &str) -> SemanticResult<Option<MigrationRecord>>;
    fn list(&self) -> SemanticResult<Vec<MigrationRecord>>;
    fn write(&mut self, record: &MigrationRecord) -> SemanticResult<()>;
    fn delete(&mut self, entity: &str, record_key: &str) -> SemanticResult<()>;
}

/// Reference in-memory target with optional deterministic write/delete failure
/// injection for testing/orchestration validation.
#[derive(Debug, Clone, Default)]
pub struct MemoryCutoverTarget {
    records: BTreeMap<(String, String), MigrationRecord>,
    fail_next_writes: usize,
    fail_next_deletes: usize,
}

impl MemoryCutoverTarget {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_records(
        records: impl IntoIterator<Item = MigrationRecord>,
    ) -> SemanticResult<Self> {
        let mut target = Self::new();
        for record in records {
            let record = normalize_record(record)?;
            target
                .records
                .insert((record.entity.clone(), record.record_key.clone()), record);
        }
        Ok(target)
    }

    pub fn fail_next_writes(&mut self, count: usize) {
        self.fail_next_writes = count;
    }

    pub fn fail_next_deletes(&mut self, count: usize) {
        self.fail_next_deletes = count;
    }

    pub fn records(&self) -> Vec<MigrationRecord> {
        self.records.values().cloned().collect()
    }

    pub fn record(&self, entity: &str, record_key: &str) -> Option<&MigrationRecord> {
        let entity = bare_entity_id(entity.trim());
        self.records
            .get(&(entity.to_string(), record_key.to_string()))
    }
}

impl CutoverTarget for MemoryCutoverTarget {
    fn read(&self, entity: &str, record_key: &str) -> SemanticResult<Option<MigrationRecord>> {
        let key = normalize_key(entity, record_key)?;
        Ok(self.records.get(&key).cloned())
    }

    fn list(&self) -> SemanticResult<Vec<MigrationRecord>> {
        Ok(sorted_records(self.records.values().cloned().collect()))
    }

    fn write(&mut self, record: &MigrationRecord) -> SemanticResult<()> {
        if self.fail_next_writes > 0 {
            self.fail_next_writes -= 1;
            return Err(cutover_err(
                "semantic_cutover_target",
                "simulated target write failure",
            ));
        }
        let record = normalize_record(record.clone())?;
        self.records
            .insert((record.entity.clone(), record.record_key.clone()), record);
        Ok(())
    }

    fn delete(&mut self, entity: &str, record_key: &str) -> SemanticResult<()> {
        if self.fail_next_deletes > 0 {
            self.fail_next_deletes -= 1;
            return Err(cutover_err(
                "semantic_cutover_target",
                "simulated target delete failure",
            ));
        }
        let key = normalize_key(entity, record_key)?;
        self.records.remove(&key);
        Ok(())
    }
}

/// Reference atomic JSON-file target (sidecar, no DDL).
#[derive(Debug, Clone)]
pub struct FileCutoverTarget {
    path: PathBuf,
    records: BTreeMap<(String, String), MigrationRecord>,
}

impl FileCutoverTarget {
    pub fn open(path: impl AsRef<Path>) -> SemanticResult<Self> {
        let path = path.as_ref().to_path_buf();
        let records = if path.exists() {
            let bytes = fs::read(&path).map_err(|error| {
                cutover_err(
                    "semantic_cutover_store",
                    format!("read {}: {error}", path.display()),
                )
            })?;
            let list: Vec<MigrationRecord> = serde_json::from_slice(&bytes).map_err(|error| {
                cutover_err(
                    "semantic_cutover_store",
                    format!("decode {}: {error}", path.display()),
                )
            })?;
            let mut map = BTreeMap::new();
            for record in list {
                let record = normalize_record(record)?;
                let key = (record.entity.clone(), record.record_key.clone());
                if map.insert(key, record.clone()).is_some() {
                    return Err(cutover_err(
                        "semantic_cutover_store",
                        format!(
                            "duplicate record in {} for `{}` / `{}`",
                            path.display(),
                            record.entity,
                            record.record_key
                        ),
                    ));
                }
            }
            map
        } else {
            BTreeMap::new()
        };
        Ok(Self { path, records })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    fn persist(&self, records: &BTreeMap<(String, String), MigrationRecord>) -> SemanticResult<()> {
        let list: Vec<MigrationRecord> = records.values().cloned().collect();
        let bytes = serde_json::to_vec_pretty(&list).map_err(|error| {
            cutover_err("semantic_cutover_store", format!("encode records: {error}"))
        })?;
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent).map_err(|error| {
                cutover_err(
                    "semantic_cutover_store",
                    format!("create {}: {error}", parent.display()),
                )
            })?;
        }
        let file_name = self
            .path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("cutover-records.json");
        let temp = self.path.with_file_name(format!(
            ".{file_name}.tmp-{}-{}",
            std::process::id(),
            CUTOVER_TMP_COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        fs::write(&temp, &bytes).map_err(|error| {
            cutover_err(
                "semantic_cutover_store",
                format!("write {}: {error}", temp.display()),
            )
        })?;
        if let Err(error) = fs::rename(&temp, &self.path) {
            let _ = fs::remove_file(&temp);
            return Err(cutover_err(
                "semantic_cutover_store",
                format!("commit {}: {error}", self.path.display()),
            ));
        }
        if let Ok(dir) = fs::File::open(self.path.parent().unwrap_or_else(|| Path::new("."))) {
            let _ = dir.sync_all();
        }
        Ok(())
    }
}

impl CutoverTarget for FileCutoverTarget {
    fn read(&self, entity: &str, record_key: &str) -> SemanticResult<Option<MigrationRecord>> {
        let key = normalize_key(entity, record_key)?;
        Ok(self.records.get(&key).cloned())
    }

    fn list(&self) -> SemanticResult<Vec<MigrationRecord>> {
        Ok(sorted_records(self.records.values().cloned().collect()))
    }

    fn write(&mut self, record: &MigrationRecord) -> SemanticResult<()> {
        let record = normalize_record(record.clone())?;
        let mut next = self.records.clone();
        next.insert((record.entity.clone(), record.record_key.clone()), record);
        self.persist(&next)?;
        self.records = next;
        Ok(())
    }

    fn delete(&mut self, entity: &str, record_key: &str) -> SemanticResult<()> {
        let key = normalize_key(entity, record_key)?;
        if !self.records.contains_key(&key) {
            return Ok(());
        }
        let mut next = self.records.clone();
        next.remove(&key);
        self.persist(&next)?;
        self.records = next;
        Ok(())
    }
}

fn records_consistent(left: &[MigrationRecord], right: &[MigrationRecord]) -> bool {
    let left = sorted_records(left.to_vec());
    let right = sorted_records(right.to_vec());
    if left.len() != right.len() {
        return false;
    }
    left.iter()
        .zip(&right)
        .all(|(a, b)| a.entity == b.entity && a.record_key == b.record_key && a.fields == b.fields)
}

/// Source→target cutover coordinator with explicit staged routing and
/// compensating dual-write semantics.
#[derive(Debug)]
pub struct CutoverOrchestrator<S: CutoverTarget, T: CutoverTarget> {
    source: S,
    target: T,
    stage: CutoverStage,
    transitions: Vec<CutoverTransition>,
}

impl<S: CutoverTarget, T: CutoverTarget> CutoverOrchestrator<S, T> {
    pub fn new(source: S, target: T) -> Self {
        Self {
            source,
            target,
            stage: CutoverStage::SourceOnly,
            transitions: Vec::new(),
        }
    }

    pub fn stage(&self) -> CutoverStage {
        self.stage
    }

    pub fn transitions(&self) -> &[CutoverTransition] {
        &self.transitions
    }

    pub fn source(&self) -> &S {
        &self.source
    }

    pub fn target(&self) -> &T {
        &self.target
    }

    fn transition(&mut self, to: CutoverStage, reason: Option<String>) {
        let from = self.stage;
        self.stage = to;
        self.transitions
            .push(CutoverTransition { from, to, reason });
    }

    /// Enter dual-write from SourceOnly.
    pub fn start_dual_write(&mut self) -> SemanticResult<()> {
        if self.stage != CutoverStage::SourceOnly {
            return Err(cutover_err(
                "semantic_cutover_state",
                format!(
                    "cannot start dual-write from stage `{}`",
                    self.stage.as_str()
                ),
            ));
        }
        self.transition(CutoverStage::DualWrite, None);
        Ok(())
    }

    /// Verify source/target consistency before switching reads to the target.
    pub fn verify_consistency(&self) -> SemanticResult<()> {
        let source = self.source.list()?;
        let target = self.target.list()?;
        if !records_consistent(&source, &target) {
            return Err(cutover_err(
                "semantic_cutover_inconsistent",
                format!(
                    "source ({} records) and target ({} records) are not consistent",
                    source.len(),
                    target.len()
                ),
            ));
        }
        Ok(())
    }

    /// Switch reads to the target after verifying consistency.
    pub fn cut_read(&mut self) -> SemanticResult<()> {
        if self.stage != CutoverStage::DualWrite {
            return Err(cutover_err(
                "semantic_cutover_state",
                format!("cannot cut reads from stage `{}`", self.stage.as_str()),
            ));
        }
        self.verify_consistency()?;
        self.transition(CutoverStage::CutRead, None);
        Ok(())
    }

    /// Verify consistency by running the explicit migration transform over
    /// source records and comparing the result with target records, then
    /// switch reads to target.
    pub fn cut_read_with_migration(
        &mut self,
        previous: &SemanticCatalogSnapshot,
        next: &SemanticCatalogSnapshot,
        actions: &[MigrationAction],
    ) -> SemanticResult<()> {
        if self.stage != CutoverStage::DualWrite {
            return Err(cutover_err(
                "semantic_cutover_state",
                format!("cannot cut reads from stage `{}`", self.stage.as_str()),
            ));
        }
        let source = self.source.list()?;
        let migrated = execute_migration(previous, next, actions, &source)?;
        let target = self.target.list()?;
        if !records_consistent(&migrated.records, &target) {
            return Err(cutover_err(
                "semantic_cutover_inconsistent",
                format!(
                    "migrated source ({} records) and target ({} records) are not consistent",
                    migrated.records.len(),
                    target.len()
                ),
            ));
        }
        self.transition(
            CutoverStage::CutRead,
            Some("migration_verified".to_string()),
        );
        Ok(())
    }

    /// Roll back from DualWrite/CutRead to SourceOnly routing, retaining target
    /// records for inspection.
    pub fn rollback(&mut self) -> SemanticResult<()> {
        if !matches!(self.stage, CutoverStage::DualWrite | CutoverStage::CutRead) {
            return Err(cutover_err(
                "semantic_cutover_state",
                format!("cannot roll back from stage `{}`", self.stage.as_str()),
            ));
        }
        self.transition(CutoverStage::RolledBack, None);
        Ok(())
    }

    /// Finalize cutover after CutRead: retire source and route all traffic to
    /// target.
    pub fn finalize(&mut self) -> SemanticResult<()> {
        if self.stage != CutoverStage::CutRead {
            return Err(cutover_err(
                "semantic_cutover_state",
                format!("cannot finalize from stage `{}`", self.stage.as_str()),
            ));
        }
        self.transition(CutoverStage::Completed, None);
        Ok(())
    }

    /// Route a read according to the current stage.
    pub fn read(&self, entity: &str, record_key: &str) -> SemanticResult<Option<MigrationRecord>> {
        if self.stage.reads_target() {
            self.target.read(entity, record_key)
        } else {
            self.source.read(entity, record_key)
        }
    }

    fn dual_write(&mut self, record: &MigrationRecord) -> SemanticResult<()> {
        let previous_source = self.source.read(&record.entity, &record.record_key)?;
        self.source.write(record)?;
        if let Err(error) = self.target.write(record) {
            let compensation = match previous_source {
                Some(previous) => self.source.write(&previous),
                None => self.source.delete(&record.entity, &record.record_key),
            };
            if let Err(compensation_error) = compensation {
                return Err(cutover_err(
                    "semantic_cutover_rollback",
                    format!(
                        "target write failed ({}); source compensation also failed: {}",
                        error.message, compensation_error.message
                    ),
                ));
            }
            return Err(error);
        }
        Ok(())
    }

    fn dual_delete(&mut self, entity: &str, record_key: &str) -> SemanticResult<()> {
        let key = normalize_key(entity, record_key)?;
        let previous_source = self.source.read(&key.0, &key.1)?;
        self.source.delete(&key.0, &key.1)?;
        if let Err(error) = self.target.delete(&key.0, &key.1) {
            if let Some(previous) = previous_source {
                if let Err(compensation_error) = self.source.write(&previous) {
                    return Err(cutover_err(
                        "semantic_cutover_rollback",
                        format!(
                            "target delete failed ({}); source compensation also failed: {}",
                            error.message, compensation_error.message
                        ),
                    ));
                }
            }
            return Err(error);
        }
        Ok(())
    }

    /// Route a write according to the current stage.  During DualWrite and
    /// CutRead both endpoints receive the write atomically (compensating the
    /// source if the target fails) so rollback remains lossless.
    pub fn write(&mut self, record: MigrationRecord) -> SemanticResult<()> {
        let record = normalize_record(record)?;
        match self.stage {
            CutoverStage::SourceOnly | CutoverStage::RolledBack => self.source.write(&record),
            CutoverStage::Completed => self.target.write(&record),
            CutoverStage::DualWrite | CutoverStage::CutRead => self.dual_write(&record),
        }
    }

    /// Route a delete according to the current stage with dual-delete
    /// compensation during DualWrite/CutRead.
    pub fn delete(&mut self, entity: &str, record_key: &str) -> SemanticResult<()> {
        let key = normalize_key(entity, record_key)?;
        match self.stage {
            CutoverStage::SourceOnly | CutoverStage::RolledBack => {
                self.source.delete(&key.0, &key.1)
            }
            CutoverStage::Completed => self.target.delete(&key.0, &key.1),
            CutoverStage::DualWrite | CutoverStage::CutRead => self.dual_delete(&key.0, &key.1),
        }
    }
}
