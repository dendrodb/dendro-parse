//! Explicit transaction adapter and persistent pinned-record version carrier.
//!
//! `SemanticSqlExecutor` implementations opt into transactions/savepoints via
//! the default trait hooks; `SemanticTransaction` wraps one executor handle,
//! commits explicitly, and rolls back on drop if the caller abandons an active
//! transaction.  `FileRecordVersionStore` implements the immutable
//! `RecordVersionCarrier` contract with atomic JSON persistence and conflict
//! detection (sidecar file only, never business-table DDL).

use std::collections::BTreeMap;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;

use dendro_ir::meta::{MetaError, MetaResult};
use dendro_aef::semantic::{PinnedRecordVersion, RecordVersionCarrier};
use serde::{Deserialize, Serialize};

use crate::error::{SemanticError, SemanticResult};
use crate::meta_store::{SemanticSqlExecutor, SqlParam, SqlRows};

static VERSION_TMP_COUNTER: AtomicU64 = AtomicU64::new(0);

fn tx_err(message: impl Into<String>) -> SemanticError {
    SemanticError::new("semantic_tx", message)
}

/// RAII transaction handle over [`SemanticSqlExecutor`].
///
/// The wrapped executor must implement `begin_transaction`/`commit_transaction`/
/// `rollback_transaction` and optionally savepoints; otherwise operations fail
/// closed with `semantic_tx_unsupported`.  Dropping an active handle attempts
/// rollback so a forgotten transaction never silently commits.
pub struct SemanticTransaction<'a, E: SemanticSqlExecutor> {
    executor: Option<&'a mut E>,
    active: bool,
}

impl<'a, E: SemanticSqlExecutor> SemanticTransaction<'a, E> {
    pub fn begin(executor: &'a mut E) -> SemanticResult<Self> {
        executor.begin_transaction()?;
        Ok(Self {
            executor: Some(executor),
            active: true,
        })
    }

    fn executor_mut(&mut self) -> SemanticResult<&mut E> {
        if !self.active {
            return Err(tx_err("transaction is no longer active"));
        }
        self.executor
            .as_deref_mut()
            .ok_or_else(|| tx_err("transaction executor handle is not available"))
    }

    pub fn execute(&mut self, sql: &str, params: &[SqlParam]) -> SemanticResult<u64> {
        self.executor_mut()?.execute(sql, params)
    }

    pub fn query(&mut self, sql: &str, params: &[SqlParam]) -> SemanticResult<SqlRows> {
        self.executor_mut()?.query(sql, params)
    }

    pub fn savepoint(&mut self, name: &str) -> SemanticResult<()> {
        if name.trim().is_empty() {
            return Err(tx_err("savepoint name must be non-empty"));
        }
        self.executor_mut()?.create_savepoint(name)
    }

    pub fn rollback_to(&mut self, name: &str) -> SemanticResult<()> {
        if name.trim().is_empty() {
            return Err(tx_err("savepoint name must be non-empty"));
        }
        self.executor_mut()?.rollback_to_savepoint(name)
    }

    pub fn release(&mut self, name: &str) -> SemanticResult<()> {
        if name.trim().is_empty() {
            return Err(tx_err("savepoint name must be non-empty"));
        }
        self.executor_mut()?.release_savepoint(name)
    }

    pub fn commit(mut self) -> SemanticResult<()> {
        {
            let executor = self
                .executor
                .as_deref_mut()
                .ok_or_else(|| tx_err("transaction executor handle is not available"))?;
            if !self.active {
                return Err(tx_err("transaction is no longer active"));
            }
            executor.commit_transaction()?;
        }
        self.active = false;
        self.executor = None;
        Ok(())
    }

    pub fn rollback(mut self) -> SemanticResult<()> {
        {
            let executor = self
                .executor
                .as_deref_mut()
                .ok_or_else(|| tx_err("transaction executor handle is not available"))?;
            if !self.active {
                return Err(tx_err("transaction is no longer active"));
            }
            executor.rollback_transaction()?;
        }
        self.active = false;
        self.executor = None;
        Ok(())
    }
}

impl<E: SemanticSqlExecutor> Drop for SemanticTransaction<'_, E> {
    fn drop(&mut self) {
        if self.active {
            if let Some(executor) = self.executor.as_deref_mut() {
                let _ = executor.rollback_transaction();
            }
            self.active = false;
        }
    }
}

impl<E: SemanticSqlExecutor> SemanticSqlExecutor for SemanticTransaction<'_, E> {
    fn execute(&mut self, sql: &str, params: &[SqlParam]) -> SemanticResult<u64> {
        SemanticTransaction::execute(self, sql, params)
    }

    fn query(&mut self, sql: &str, params: &[SqlParam]) -> SemanticResult<SqlRows> {
        SemanticTransaction::query(self, sql, params)
    }
}

#[derive(Debug, Serialize, Deserialize)]
struct PersistedVersions {
    versions: Vec<PinnedRecordVersion>,
}

/// Atomic file-backed pinned record version carrier.
///
/// Pins are immutable: pinning the same record key with a different snapshot /
/// content hash fails closed; identical retries are idempotent.  Persistence is
/// a sidecar JSON file written atomically (temp + fsync + rename), not DDL on
/// business tables.
pub struct FileRecordVersionStore {
    path: PathBuf,
    versions: Mutex<BTreeMap<String, BTreeMap<String, PinnedRecordVersion>>>,
}

impl std::fmt::Debug for FileRecordVersionStore {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FileRecordVersionStore")
            .field("path", &self.path)
            .finish()
    }
}

fn version_err(message: impl Into<String>) -> MetaError {
    MetaError::new(format!("record version store: {}", message.into()))
}

impl FileRecordVersionStore {
    pub fn open(path: impl AsRef<Path>) -> MetaResult<Self> {
        let path = path.as_ref().to_path_buf();
        let versions = if path.exists() {
            let text = fs::read_to_string(&path)
                .map_err(|error| version_err(format!("read {}: {error}", path.display())))?;
            let document: PersistedVersions = serde_json::from_str(&text)
                .map_err(|error| version_err(format!("decode {}: {error}", path.display())))?;
            let mut map: BTreeMap<String, BTreeMap<String, PinnedRecordVersion>> = BTreeMap::new();
            for version in document.versions {
                version.validate().map_err(|error| {
                    version_err(format!("invalid persisted version: {}", error.message))
                })?;
                let records = map.entry(version.object_id.clone()).or_default();
                if let Some(existing) = records.get(&version.record_key) {
                    if existing.snapshot_id != version.snapshot_id
                        || existing.content_hash != version.content_hash
                    {
                        return Err(version_err(format!(
                            "conflicting persisted versions for `{}` key `{}`",
                            version.object_id, version.record_key
                        )));
                    }
                    continue;
                }
                records.insert(version.record_key.clone(), version);
            }
            map
        } else {
            BTreeMap::new()
        };
        Ok(Self {
            path,
            versions: Mutex::new(versions),
        })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    fn lock(
        &self,
    ) -> std::sync::MutexGuard<'_, BTreeMap<String, BTreeMap<String, PinnedRecordVersion>>> {
        self.versions
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn persist(
        &self,
        versions: &BTreeMap<String, BTreeMap<String, PinnedRecordVersion>>,
    ) -> MetaResult<()> {
        let list: Vec<PinnedRecordVersion> = versions
            .values()
            .flat_map(|records| records.values().cloned())
            .collect();
        let bytes = serde_json::to_vec(&PersistedVersions { versions: list })
            .map_err(|error| version_err(format!("encode: {error}")))?;
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent)
                .map_err(|error| version_err(format!("create {}: {error}", parent.display())))?;
        }
        let file_name = self
            .path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("record-versions.json");
        let temp = self.path.with_file_name(format!(
            ".{file_name}.tmp-{}-{}",
            std::process::id(),
            VERSION_TMP_COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temp)
            .map_err(|error| version_err(format!("create {}: {error}", temp.display())))?;
        if let Err(error) = file
            .write_all(&bytes)
            .and_then(|_| file.sync_all())
            .map_err(|error| version_err(format!("write {}: {error}", temp.display())))
        {
            let _ = fs::remove_file(&temp);
            return Err(error);
        }
        drop(file);
        if let Err(error) = fs::rename(&temp, &self.path) {
            let _ = fs::remove_file(&temp);
            return Err(version_err(format!(
                "commit {}: {error}",
                self.path.display()
            )));
        }
        if let Ok(dir) = fs::File::open(self.path.parent().unwrap_or_else(|| Path::new("."))) {
            let _ = dir.sync_all();
        }
        Ok(())
    }

    pub fn all_versions(&self) -> Vec<PinnedRecordVersion> {
        self.lock()
            .values()
            .flat_map(|records| records.values().cloned())
            .collect()
    }

    pub fn clear(&self) -> MetaResult<()> {
        let mut guard = self.lock();
        let next = BTreeMap::new();
        self.persist(&next)?;
        *guard = next;
        Ok(())
    }
}

impl RecordVersionCarrier for FileRecordVersionStore {
    fn pin_record(&self, version: &PinnedRecordVersion) -> MetaResult<()> {
        version.validate()?;
        let mut guard = self.lock();
        if let Some(existing) = guard
            .get(&version.object_id)
            .and_then(|records| records.get(&version.record_key))
        {
            if existing.snapshot_id == version.snapshot_id
                && existing.content_hash == version.content_hash
            {
                return Ok(());
            }
            return Err(version_err(format!(
                "record `{}` key `{}` is already pinned to snapshot `{}` (cannot silently repin to `{}`)",
                version.object_id,
                version.record_key,
                existing.snapshot_id,
                version.snapshot_id
            )));
        }
        let mut next = guard.clone();
        next.entry(version.object_id.clone())
            .or_default()
            .insert(version.record_key.clone(), version.clone());
        self.persist(&next)?;
        *guard = next;
        Ok(())
    }

    fn record_version(
        &self,
        object_id: &str,
        record_key: &str,
    ) -> MetaResult<Option<PinnedRecordVersion>> {
        Ok(self
            .lock()
            .get(object_id)
            .and_then(|records| records.get(record_key))
            .cloned())
    }

    fn record_versions(&self, object_id: &str) -> MetaResult<Vec<PinnedRecordVersion>> {
        Ok(self
            .lock()
            .get(object_id)
            .map(|records| records.values().cloned().collect())
            .unwrap_or_default())
    }

    fn unpin_record(&self, object_id: &str, record_key: &str) -> MetaResult<bool> {
        let mut guard = self.lock();
        let Some(records) = guard.get(object_id) else {
            return Ok(false);
        };
        if !records.contains_key(record_key) {
            return Ok(false);
        }
        let mut next = guard.clone();
        if let Some(records) = next.get_mut(object_id) {
            records.remove(record_key);
            if records.is_empty() {
                next.remove(object_id);
            }
        }
        self.persist(&next)?;
        *guard = next;
        Ok(true)
    }
}
