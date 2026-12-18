//! Transactional file-backed semantic meta storage.
//!
//! This is the driver-free reference storage adapter for semantic snapshots:
//! immutable content-addressed snapshot documents plus per-scope activation
//! pointers, a crash-recovery journal, and an append-only audit log.  It is
//! intentionally independent from `dendro-gateway` (wire only) and from SQL
//! business tables (never executes DDL against them).
//!
//! Layout under the store root:
//!
//! ```text
//! snapshots/<hex(snapshot_id)>.json    immutable snapshot document
//! scopes/<hex(scope)>.json             active pointer (snapshot/epoch/time)
//! txn/<txid>.json                      committed write-ahead journal
//! audit.jsonl                          append-only publish/activate audit
//! .lock                                writer lock
//! ```
//!
//! A sync/activate mutation writes a transaction record to a temp file and
//! atomically renames it into `txn/` (the commit point); snapshot/pointer/audit
//! materialization then runs idempotently and the journal entry is removed.
//! Every operation recovers committed journal entries first, so a crash before
//! materialization cannot lose an activation.

use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use dendro_aef::semantic::SemanticCatalogSnapshot;
use serde::{Deserialize, Serialize};

use crate::compat::check_snapshot_compatibility;
use crate::error::{SemanticError, SemanticResult};
use crate::provider::InMemorySemanticProvider;

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);
static TXID_COUNTER: AtomicU64 = AtomicU64::new(0);

/// Result of syncing/activating a snapshot in the file store.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StorageSyncOutcome {
    pub scope: String,
    pub snapshot_id: String,
    pub content_hash: String,
    pub inserted: bool,
    pub activated: bool,
    pub epoch: i64,
    pub active_snapshot_id: Option<String>,
}

/// Active pointer record for one scope.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StorageActiveRecord {
    pub scope: String,
    pub snapshot_id: String,
    pub content_hash: String,
    pub epoch: i64,
    pub activated_at: String,
}

/// Summary of an immutable stored snapshot.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SnapshotSummary {
    pub snapshot_id: String,
    pub scope: String,
    pub content_hash: String,
    pub entities: usize,
    pub aggregates: usize,
    pub views: usize,
    pub extensions: usize,
    pub bindings: usize,
    pub policies: usize,
    pub types: usize,
}

impl SnapshotSummary {
    fn from_snapshot(snapshot: &SemanticCatalogSnapshot) -> Self {
        Self {
            snapshot_id: snapshot.snapshot_id.clone(),
            scope: snapshot.scope.clone(),
            content_hash: snapshot.content_hash.clone(),
            entities: snapshot.entities.len(),
            aggregates: snapshot.aggregates.len(),
            views: snapshot.views.len(),
            extensions: snapshot.extensions.len(),
            bindings: snapshot.bindings.len(),
            policies: snapshot.policies.len(),
            types: snapshot.types.len(),
        }
    }
}

/// One append-only audit event (publish and/or activation).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyncAuditEvent {
    pub txid: String,
    pub scope: String,
    pub snapshot_id: String,
    pub content_hash: String,
    pub action: String,
    pub inserted: bool,
    pub activated: bool,
    pub epoch: i64,
    pub timestamp: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct ActivePointer {
    scope: String,
    snapshot_id: String,
    content_hash: String,
    epoch: i64,
    activated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct StorageTransaction {
    txid: String,
    #[serde(default)]
    snapshot: Option<SemanticCatalogSnapshot>,
    #[serde(default)]
    active: Option<ActivePointer>,
    audit: SyncAuditEvent,
}

struct LockGuard {
    path: PathBuf,
}

impl Drop for LockGuard {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

fn io_error(context: impl AsRef<str>, error: impl std::fmt::Display) -> SemanticError {
    SemanticError::new("semantic_storage", format!("{}: {error}", context.as_ref()))
}

fn verify_snapshot_identity(snapshot: &SemanticCatalogSnapshot) -> SemanticResult<()> {
    if snapshot.snapshot_id.trim().is_empty() || snapshot.content_hash.trim().is_empty() {
        return Err(SemanticError::new(
            "semantic_storage",
            "snapshot must carry snapshot_id and content_hash",
        ));
    }
    let recomputed = crate::compile::snapshot_content_hash(snapshot);
    if recomputed != snapshot.content_hash
        || snapshot.snapshot_id != format!("snap_{recomputed}")
    {
        return Err(SemanticError::new(
            "semantic_storage",
            format!(
                "snapshot `{}` failed content-address verification (declared hash `{}`, recomputed `{recomputed}`)",
                snapshot.snapshot_id, snapshot.content_hash
            ),
        ));
    }
    Ok(())
}

fn key_hex(text: &str) -> String {
    let mut out = String::with_capacity(text.len() * 2);
    for byte in text.as_bytes() {
        use std::fmt::Write as _;
        let _ = write!(out, "{byte:02x}");
    }
    out
}

fn atomic_write(path: &Path, bytes: &[u8]) -> SemanticResult<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|error| io_error(format!("create directory {}", parent.display()), error))?;
    }
    let file_name = path
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| SemanticError::new("semantic_storage", "invalid target file path"))?;
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or(0);
    let counter = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let temp = path.with_file_name(format!(
        ".{file_name}.tmp-{}-{nanos}-{counter}",
        std::process::id()
    ));
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temp)
        .map_err(|error| io_error(format!("create temp file {}", temp.display()), error))?;
    if let Err(error) = file
        .write_all(bytes)
        .and_then(|_| file.sync_all())
        .map_err(|error| io_error(format!("write temp file {}", temp.display()), error))
    {
        let _ = fs::remove_file(&temp);
        return Err(error);
    }
    drop(file);
    fs::rename(&temp, path)
        .map_err(|error| io_error(format!("commit file {}", path.display()), error))?;
    sync_directory(path.parent().unwrap_or_else(|| Path::new(".")))?;
    Ok(())
}

fn atomic_write_json<T: Serialize>(path: &Path, value: &T) -> SemanticResult<()> {
    let bytes = serde_json::to_vec(value)
        .map_err(|error| SemanticError::new("semantic_storage", format!("encode journal: {error}")))?;
    atomic_write(path, &bytes)
}

fn sync_directory(path: &Path) -> SemanticResult<()> {
    // Directory fsync is best-effort on platforms that disallow opening dirs;
    // it is available on Linux and gives rename durability.
    if let Ok(dir) = File::open(path) {
        let _ = dir.sync_all();
    }
    Ok(())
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

fn acquire_lock(root: &Path) -> SemanticResult<LockGuard> {
    let lock = root.join("store.lock");
    for attempt in 0..2 {
        match OpenOptions::new().write(true).create_new(true).open(&lock) {
            Ok(mut file) => {
                let _ = write!(file, "{}", std::process::id());
                let _ = file.sync_all();
                return Ok(LockGuard { path: lock });
            }
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
                if attempt == 0 && lock_is_stale(&lock) {
                    let _ = fs::remove_file(&lock);
                    continue;
                }
                return Err(SemanticError::new(
                    "semantic_storage_locked",
                    format!("semantic storage is locked: {}", lock.display()),
                ));
            }
            Err(error) => {
                return Err(io_error(
                    format!("create lock file {}", lock.display()),
                    error,
                ))
            }
        }
    }
    Err(SemanticError::new(
        "semantic_storage_locked",
        format!("semantic storage is locked: {}", lock.display()),
    ))
}

fn make_txid() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or(0);
    let counter = TXID_COUNTER.fetch_add(1, Ordering::Relaxed);
    format!("tx-{nanos:020}-{:08}-{counter:06}", std::process::id())
}

/// Transactional driver-free semantic meta storage reference adapter.
#[derive(Debug, Clone)]
pub struct SemanticStorageAdapter {
    root: PathBuf,
}

impl SemanticStorageAdapter {
    /// Open/create a storage root and recover any committed transactions.
    pub fn open(root: impl AsRef<Path>) -> SemanticResult<Self> {
        let root = root.as_ref().to_path_buf();
        for dir in ["snapshots", "scopes", "txn"] {
            let path = root.join(dir);
            fs::create_dir_all(&path)
                .map_err(|error| io_error(format!("create store directory {}", path.display()), error))?;
        }
        let adapter = Self { root };
        adapter.with_lock(|adapter| adapter.recover_unlocked())?;
        Ok(adapter)
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    fn with_lock<T>(
        &self,
        operation: impl FnOnce(&Self) -> SemanticResult<T>,
    ) -> SemanticResult<T> {
        let _guard = acquire_lock(&self.root)?;
        operation(self)
    }

    fn snapshot_path(&self, snapshot_id: &str) -> PathBuf {
        self.root
            .join("snapshots")
            .join(format!("snapshot_{}.json", key_hex(snapshot_id)))
    }

    fn active_path(&self, scope: &str) -> PathBuf {
        self.root
            .join("scopes")
            .join(format!("scope_{}.json", key_hex(scope)))
    }

    fn txn_dir(&self) -> PathBuf {
        self.root.join("txn")
    }

    fn audit_path(&self) -> PathBuf {
        self.root.join("audit.jsonl")
    }

    fn load_snapshot_unlocked(
        &self,
        snapshot_id: &str,
    ) -> SemanticResult<Option<SemanticCatalogSnapshot>> {
        if snapshot_id.is_empty() {
            return Err(SemanticError::new(
                "semantic_storage",
                "snapshot_id must be non-empty",
            ));
        }
        let path = self.snapshot_path(snapshot_id);
        if !path.exists() {
            return Ok(None);
        }
        let text = fs::read_to_string(&path)
            .map_err(|error| io_error(format!("read snapshot {}", path.display()), error))?;
        let snapshot: SemanticCatalogSnapshot = serde_json::from_str(&text).map_err(|error| {
            SemanticError::new(
                "semantic_storage",
                format!("decode snapshot `{snapshot_id}`: {error}"),
            )
        })?;
        if snapshot.snapshot_id != snapshot_id {
            return Err(SemanticError::new(
                "semantic_storage",
                format!(
                    "snapshot file `{}` contains id `{}` instead of `{snapshot_id}`",
                    path.display(),
                    snapshot.snapshot_id
                ),
            ));
        }
        verify_snapshot_identity(&snapshot)?;
        Ok(Some(snapshot))
    }

    fn active_pointer_unlocked(&self, scope: &str) -> SemanticResult<Option<ActivePointer>> {
        if scope.is_empty() {
            return Err(SemanticError::new(
                "semantic_storage",
                "scope must be non-empty",
            ));
        }
        let path = self.active_path(scope);
        if !path.exists() {
            return Ok(None);
        }
        let text = fs::read_to_string(&path)
            .map_err(|error| io_error(format!("read active pointer {}", path.display()), error))?;
        let pointer: ActivePointer = serde_json::from_str(&text).map_err(|error| {
            SemanticError::new(
                "semantic_storage",
                format!("decode active pointer for `{scope}`: {error}"),
            )
        })?;
        if pointer.scope != scope {
            return Err(SemanticError::new(
                "semantic_storage",
                format!(
                    "active pointer `{}` contains scope `{}` instead of `{scope}`",
                    path.display(),
                    pointer.scope
                ),
            ));
        }
        Ok(Some(pointer))
    }

    fn active_snapshot_unlocked(
        &self,
        scope: &str,
    ) -> SemanticResult<Option<(ActivePointer, SemanticCatalogSnapshot)>> {
        let Some(pointer) = self.active_pointer_unlocked(scope)? else {
            return Ok(None);
        };
        let Some(snapshot) = self.load_snapshot_unlocked(&pointer.snapshot_id)? else {
            return Err(SemanticError::new(
                "semantic_storage",
                format!(
                    "active snapshot `{}` for scope `{scope}` is missing",
                    pointer.snapshot_id
                ),
            ));
        };
        if snapshot.scope != pointer.scope {
            return Err(SemanticError::new(
                "semantic_storage",
                format!(
                    "active snapshot `{}` scope `{}` does not match pointer scope `{}`",
                    pointer.snapshot_id, snapshot.scope, pointer.scope
                ),
            ));
        }
        if snapshot.content_hash != pointer.content_hash {
            return Err(SemanticError::new(
                "semantic_storage",
                format!(
                    "active snapshot `{}` content hash mismatch for scope `{scope}`",
                    pointer.snapshot_id
                ),
            ));
        }
        Ok(Some((pointer, snapshot)))
    }

    fn audit_contains(&self, txid: &str) -> SemanticResult<bool> {
        let path = self.audit_path();
        if !path.exists() {
            return Ok(false);
        }
        let text = fs::read_to_string(&path)
            .map_err(|error| io_error(format!("read audit log {}", path.display()), error))?;
        for line in text.lines() {
            if line.trim().is_empty() {
                continue;
            }
            if let Ok(event) = serde_json::from_str::<SyncAuditEvent>(line) {
                if event.txid == txid {
                    return Ok(true);
                }
            }
        }
        Ok(false)
    }

    fn append_audit(&self, event: &SyncAuditEvent) -> SemanticResult<()> {
        if self.audit_contains(&event.txid)? {
            return Ok(());
        }
        let path = self.audit_path();
        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)
            .map_err(|error| io_error(format!("open audit log {}", path.display()), error))?;
        let line = serde_json::to_string(event).map_err(|error| {
            SemanticError::new("semantic_storage", format!("encode audit event: {error}"))
        })?;
        file.write_all(line.as_bytes())
            .and_then(|_| file.write_all(b"\n"))
            .and_then(|_| file.sync_all())
            .map_err(|error| io_error(format!("append audit log {}", path.display()), error))?;
        sync_directory(&self.root)?;
        Ok(())
    }

    fn apply_transaction_unlocked(&self, transaction: &StorageTransaction) -> SemanticResult<()> {
        if let Some(snapshot) = &transaction.snapshot {
            if snapshot.snapshot_id.is_empty()
                || snapshot.content_hash.is_empty()
                || snapshot.scope.is_empty()
            {
                return Err(SemanticError::new(
                    "semantic_storage",
                    "transaction snapshot identity/scope must be non-empty",
                ));
            }
            let path = self.snapshot_path(&snapshot.snapshot_id);
            if path.exists() {
                let existing = self
                    .load_snapshot_unlocked(&snapshot.snapshot_id)?
                    .expect("snapshot path exists");
                if existing.content_hash != snapshot.content_hash {
                    return Err(SemanticError::new(
                        "semantic_store",
                        format!(
                            "snapshot `{}` already exists with different hash `{}`",
                            snapshot.snapshot_id, existing.content_hash
                        ),
                    ));
                }
            } else {
                atomic_write_json(&path, snapshot)?;
            }
        }
        if let Some(pointer) = &transaction.active {
            if pointer.scope.is_empty()
                || pointer.snapshot_id.is_empty()
                || pointer.content_hash.is_empty()
                || pointer.epoch < 1
            {
                return Err(SemanticError::new(
                    "semantic_storage",
                    "active pointer identity/epoch must be valid",
                ));
            }
            let Some(snapshot) = self.load_snapshot_unlocked(&pointer.snapshot_id)? else {
                return Err(SemanticError::new(
                    "semantic_storage",
                    format!(
                        "active pointer references missing snapshot `{}`",
                        pointer.snapshot_id
                    ),
                ));
            };
            if snapshot.scope != pointer.scope || snapshot.content_hash != pointer.content_hash {
                return Err(SemanticError::new(
                    "semantic_storage",
                    format!(
                        "snapshot `{}` does not match active pointer for scope `{}`",
                        pointer.snapshot_id, pointer.scope
                    ),
                ));
            }
            let current = self.active_pointer_unlocked(&pointer.scope)?;
            match current {
                Some(current) if current.epoch > pointer.epoch => {}
                Some(current)
                    if current.epoch == pointer.epoch
                        && current.snapshot_id == pointer.snapshot_id
                        && current.content_hash == pointer.content_hash => {}
                Some(current) if current.epoch == pointer.epoch => {
                    return Err(SemanticError::new(
                        "semantic_storage",
                        format!(
                            "conflicting activation epoch {} for scope `{}`: `{}` vs `{}`",
                            pointer.epoch, pointer.scope, current.snapshot_id, pointer.snapshot_id
                        ),
                    ));
                }
                _ => atomic_write_json(&self.active_path(&pointer.scope), pointer)?,
            }
        }
        self.append_audit(&transaction.audit)?;
        Ok(())
    }

    fn commit_transaction_locked(&self, transaction: &StorageTransaction) -> SemanticResult<()> {
        let journal = self.txn_dir().join(format!("{}.json", transaction.txid));
        atomic_write_json(&journal, transaction)?;
        self.apply_transaction_unlocked(transaction)?;
        if journal.exists() {
            fs::remove_file(&journal)
                .map_err(|error| io_error(format!("remove journal {}", journal.display()), error))?;
            sync_directory(&self.txn_dir())?;
        }
        Ok(())
    }

    fn recover_unlocked(&self) -> SemanticResult<()> {
        let txn_dir = self.txn_dir();
        let mut paths = Vec::new();
        for entry in fs::read_dir(&txn_dir)
            .map_err(|error| io_error(format!("read txn dir {}", txn_dir.display()), error))?
        {
            let path = entry
                .map_err(|error| io_error("read txn entry", error))?
                .path();
            if path.extension().and_then(|ext| ext.to_str()) == Some("json") {
                paths.push(path);
            }
        }
        paths.sort();
        for path in paths {
            let text = fs::read_to_string(&path)
                .map_err(|error| io_error(format!("read journal {}", path.display()), error))?;
            let transaction: StorageTransaction = serde_json::from_str(&text).map_err(|error| {
                SemanticError::new(
                    "semantic_storage",
                    format!("decode journal `{}`: {error}", path.display()),
                )
            })?;
            self.apply_transaction_unlocked(&transaction)?;
            fs::remove_file(&path)
                .map_err(|error| io_error(format!("remove journal {}", path.display()), error))?;
        }
        sync_directory(&txn_dir)?;
        Ok(())
    }

    fn validate_snapshot_identity(snapshot: &SemanticCatalogSnapshot) -> SemanticResult<()> {
        if snapshot.scope.trim().is_empty() || snapshot.scope.len() > 128 {
            return Err(SemanticError::new(
                "semantic_storage",
                "snapshot scope must be 1..=128 characters",
            ));
        }
        verify_snapshot_identity(snapshot)
    }

    fn check_activation_compatibility_unlocked(
        &self,
        scope: &str,
        snapshot: &SemanticCatalogSnapshot,
        migration: Option<&crate::migration::MigrationExecutionReceipt>,
    ) -> SemanticResult<()> {
        let Some((pointer, active)) = self.active_snapshot_unlocked(scope)? else {
            if migration.is_some() {
                return Err(SemanticError::new(
                    "semantic_migration",
                    "migration execution receipt requires an active previous snapshot",
                ));
            }
            return Ok(());
        };
        if pointer.snapshot_id == snapshot.snapshot_id
            && pointer.content_hash == snapshot.content_hash
        {
            return Ok(());
        }
        let report = check_snapshot_compatibility(&active, snapshot);
        if !report.compatible() {
            if let Some(receipt) = migration {
                crate::migration::validate_migration_receipt(&active, snapshot, receipt)?;
            } else {
                return Err(SemanticError::new(
                    "semantic_compat",
                    format!(
                        "breaking semantic changes prevent activating snapshot `{}` over `{}`: {}",
                        snapshot.snapshot_id,
                        active.snapshot_id,
                        report.summary()
                    ),
                ));
            }
        } else if let Some(receipt) = migration {
            crate::migration::validate_migration_receipt(&active, snapshot, receipt)?;
        }
        Ok(())
    }

    /// Compile a declaration directory and transactionally publish/activate it.
    pub fn sync_directory(
        &self,
        directory: impl AsRef<Path>,
        scope: &str,
        activate: bool,
        timestamp: &str,
    ) -> SemanticResult<StorageSyncOutcome> {
        let snapshot = crate::compile_directory(directory, scope)?;
        self.sync_snapshot(&snapshot, activate, timestamp)
    }

    /// Compile a declaration directory and explicitly authorize breaking-change
    /// activation with a migration execution receipt.
    pub fn sync_directory_with_migration(
        &self,
        directory: impl AsRef<Path>,
        scope: &str,
        migration: &crate::migration::MigrationExecutionReceipt,
        activate: bool,
        timestamp: &str,
    ) -> SemanticResult<StorageSyncOutcome> {
        let snapshot = crate::compile_directory(directory, scope)?;
        self.sync_snapshot_with_migration(&snapshot, migration, activate, timestamp)
    }

    /// Transactionally publish (and optionally activate) a compiled snapshot.
    pub fn sync_snapshot(
        &self,
        snapshot: &SemanticCatalogSnapshot,
        activate: bool,
        timestamp: &str,
    ) -> SemanticResult<StorageSyncOutcome> {
        self.sync_snapshot_inner(snapshot, activate, timestamp, None)
    }

    /// Transactionally publish/activate a compiled snapshot with an explicit
    /// migration execution receipt authorizing breaking changes.
    pub fn sync_snapshot_with_migration(
        &self,
        snapshot: &SemanticCatalogSnapshot,
        migration: &crate::migration::MigrationExecutionReceipt,
        activate: bool,
        timestamp: &str,
    ) -> SemanticResult<StorageSyncOutcome> {
        self.sync_snapshot_inner(snapshot, activate, timestamp, Some(migration))
    }

    fn sync_snapshot_inner(
        &self,
        snapshot: &SemanticCatalogSnapshot,
        activate: bool,
        timestamp: &str,
        migration: Option<&crate::migration::MigrationExecutionReceipt>,
    ) -> SemanticResult<StorageSyncOutcome> {
        if migration.is_some() && !activate {
            return Err(SemanticError::new(
                "semantic_migration",
                "migration execution receipt requires activate=true",
            ));
        }
        Self::validate_snapshot_identity(snapshot)?;
        self.with_lock(|adapter| {
            adapter.recover_unlocked()?;
            let scope = snapshot.scope.clone();
            if activate {
                adapter.check_activation_compatibility_unlocked(&scope, snapshot, migration)?;
            }
            let existing = adapter.load_snapshot_unlocked(&snapshot.snapshot_id)?;
            let inserted = if let Some(existing) = existing {
                if existing.content_hash != snapshot.content_hash {
                    return Err(SemanticError::new(
                        "semantic_store",
                        format!(
                            "snapshot `{}` already exists with different hash `{}`",
                            snapshot.snapshot_id, existing.content_hash
                        ),
                    ));
                }
                false
            } else {
                true
            };
            let current_active = adapter.active_pointer_unlocked(&scope)?;
            let already_active = current_active.as_ref().is_some_and(|pointer| {
                pointer.snapshot_id == snapshot.snapshot_id
                    && pointer.content_hash == snapshot.content_hash
            });
            let (activated, epoch, active_snapshot_id) = if activate && !already_active {
                let epoch = current_active
                    .as_ref()
                    .map(|pointer| pointer.epoch + 1)
                    .unwrap_or(1);
                (true, epoch, Some(snapshot.snapshot_id.clone()))
            } else {
                (
                    false,
                    current_active
                        .as_ref()
                        .map(|pointer| pointer.epoch)
                        .unwrap_or(0),
                    current_active
                        .as_ref()
                        .map(|pointer| pointer.snapshot_id.clone()),
                )
            };
            if inserted || activated {
                let txid = make_txid();
                let action = match (inserted, activated, migration.is_some()) {
                    (true, true, true) => "publish_activate_migrated",
                    (false, true, true) => "activate_migrated",
                    (true, true, false) => "publish_activate",
                    (true, false, _) => "publish",
                    (false, true, false) => "activate",
                    (false, false, _) => "noop",
                };
                let active_pointer = if activated {
                    Some(ActivePointer {
                        scope: scope.clone(),
                        snapshot_id: snapshot.snapshot_id.clone(),
                        content_hash: snapshot.content_hash.clone(),
                        epoch,
                        activated_at: timestamp.to_string(),
                    })
                } else {
                    None
                };
                let transaction = StorageTransaction {
                    txid: txid.clone(),
                    snapshot: if inserted { Some(snapshot.clone()) } else { None },
                    active: active_pointer,
                    audit: SyncAuditEvent {
                        txid,
                        scope: scope.clone(),
                        snapshot_id: snapshot.snapshot_id.clone(),
                        content_hash: snapshot.content_hash.clone(),
                        action: action.to_string(),
                        inserted,
                        activated,
                        epoch,
                        timestamp: timestamp.to_string(),
                    },
                };
                adapter.commit_transaction_locked(&transaction)?;
            }
            Ok(StorageSyncOutcome {
                scope,
                snapshot_id: snapshot.snapshot_id.clone(),
                content_hash: snapshot.content_hash.clone(),
                inserted,
                activated,
                epoch,
                active_snapshot_id,
            })
        })
    }

    /// Activate an already-published snapshot for a scope (with compatibility
    /// check against the current active snapshot).
    pub fn activate_snapshot(
        &self,
        scope: &str,
        snapshot_id: &str,
        timestamp: &str,
    ) -> SemanticResult<StorageSyncOutcome> {
        self.activate_snapshot_inner(scope, snapshot_id, timestamp, None)
    }

    /// Activate an already-published snapshot with an explicit migration
    /// execution receipt authorizing breaking changes.
    pub fn activate_snapshot_with_migration(
        &self,
        scope: &str,
        snapshot_id: &str,
        timestamp: &str,
        migration: &crate::migration::MigrationExecutionReceipt,
    ) -> SemanticResult<StorageSyncOutcome> {
        self.activate_snapshot_inner(scope, snapshot_id, timestamp, Some(migration))
    }

    fn activate_snapshot_inner(
        &self,
        scope: &str,
        snapshot_id: &str,
        timestamp: &str,
        migration: Option<&crate::migration::MigrationExecutionReceipt>,
    ) -> SemanticResult<StorageSyncOutcome> {
        if scope.trim().is_empty() || scope.len() > 128 {
            return Err(SemanticError::new(
                "semantic_storage",
                "scope must be 1..=128 characters",
            ));
        }
        self.with_lock(|adapter| {
            adapter.recover_unlocked()?;
            let snapshot = adapter.load_snapshot_unlocked(snapshot_id)?.ok_or_else(|| {
                SemanticError::new(
                    "semantic_storage",
                    format!("snapshot `{snapshot_id}` not found"),
                )
            })?;
            if snapshot.scope != scope {
                return Err(SemanticError::new(
                    "semantic_storage",
                    format!(
                        "snapshot `{snapshot_id}` belongs to scope `{}` not `{scope}`",
                        snapshot.scope
                    ),
                ));
            }
            let current_active = adapter.active_pointer_unlocked(scope)?;
            if current_active.as_ref().is_some_and(|pointer| {
                pointer.snapshot_id == snapshot.snapshot_id
                    && pointer.content_hash == snapshot.content_hash
            }) {
                return Ok(StorageSyncOutcome {
                    scope: scope.to_string(),
                    snapshot_id: snapshot.snapshot_id.clone(),
                    content_hash: snapshot.content_hash.clone(),
                    inserted: false,
                    activated: false,
                    epoch: current_active.map(|pointer| pointer.epoch).unwrap_or(0),
                    active_snapshot_id: Some(snapshot.snapshot_id.clone()),
                });
            }
            adapter.check_activation_compatibility_unlocked(scope, &snapshot, migration)?;
            let epoch = current_active
                .as_ref()
                .map(|pointer| pointer.epoch + 1)
                .unwrap_or(1);
            let txid = make_txid();
            let transaction = StorageTransaction {
                txid: txid.clone(),
                snapshot: None,
                active: Some(ActivePointer {
                    scope: scope.to_string(),
                    snapshot_id: snapshot.snapshot_id.clone(),
                    content_hash: snapshot.content_hash.clone(),
                    epoch,
                    activated_at: timestamp.to_string(),
                }),
                audit: SyncAuditEvent {
                    txid,
                    scope: scope.to_string(),
                    snapshot_id: snapshot.snapshot_id.clone(),
                    content_hash: snapshot.content_hash.clone(),
                    action: if migration.is_some() {
                        "activate_migrated".to_string()
                    } else {
                        "activate".to_string()
                    },
                    inserted: false,
                    activated: true,
                    epoch,
                    timestamp: timestamp.to_string(),
                },
            };
            adapter.commit_transaction_locked(&transaction)?;
            Ok(StorageSyncOutcome {
                scope: scope.to_string(),
                snapshot_id: snapshot.snapshot_id.clone(),
                content_hash: snapshot.content_hash.clone(),
                inserted: false,
                activated: true,
                epoch,
                active_snapshot_id: Some(snapshot.snapshot_id),
            })
        })
    }

    /// Load the active snapshot for a scope.
    pub fn load_active_snapshot(&self, scope: &str) -> SemanticResult<Option<SemanticCatalogSnapshot>> {
        self.with_lock(|adapter| {
            adapter.recover_unlocked()?;
            Ok(adapter
                .active_snapshot_unlocked(scope)?
                .map(|(_, snapshot)| snapshot))
        })
    }

    /// Load the active snapshot record for a scope.
    pub fn active_record(&self, scope: &str) -> SemanticResult<Option<StorageActiveRecord>> {
        self.with_lock(|adapter| {
            adapter.recover_unlocked()?;
            Ok(adapter
                .active_pointer_unlocked(scope)?
                .map(|pointer| StorageActiveRecord {
                    scope: pointer.scope,
                    snapshot_id: pointer.snapshot_id,
                    content_hash: pointer.content_hash,
                    epoch: pointer.epoch,
                    activated_at: pointer.activated_at,
                }))
        })
    }

    /// Load an immutable snapshot by id.
    pub fn load_snapshot(&self, snapshot_id: &str) -> SemanticResult<Option<SemanticCatalogSnapshot>> {
        self.with_lock(|adapter| {
            adapter.recover_unlocked()?;
            adapter.load_snapshot_unlocked(snapshot_id)
        })
    }

    /// Build an in-memory semantic provider backed by the active snapshot of
    /// a scope, plus every retained immutable snapshot of that scope so
    /// pinned record reads can resolve historical history by snapshot id.
    pub fn active_provider(
        &self,
        scope: &str,
    ) -> SemanticResult<Option<InMemorySemanticProvider>> {
        let Some(active) = self.load_active_snapshot(scope)? else {
            return Ok(None);
        };
        let active_id = active.snapshot_id.clone();
        let mut provider = InMemorySemanticProvider::new(active);
        for summary in self.list_snapshots(Some(scope))? {
            if summary.snapshot_id == active_id {
                continue;
            }
            if let Some(snapshot) = self.load_snapshot(&summary.snapshot_id)? {
                provider = provider.with_snapshot(snapshot);
            }
        }
        Ok(Some(provider))
    }

    /// List every scope that has an active snapshot.
    pub fn list_scopes(&self) -> SemanticResult<Vec<StorageActiveRecord>> {
        self.with_lock(|adapter| {
            adapter.recover_unlocked()?;
            let dir = adapter.root.join("scopes");
            let mut records = Vec::new();
            for entry in fs::read_dir(&dir)
                .map_err(|error| io_error(format!("read scopes dir {}", dir.display()), error))?
            {
                let path = entry
                    .map_err(|error| io_error("read scope entry", error))?
                    .path();
                if path.extension().and_then(|ext| ext.to_str()) != Some("json") {
                    continue;
                }
                let text = fs::read_to_string(&path)
                    .map_err(|error| io_error(format!("read scope file {}", path.display()), error))?;
                let pointer: ActivePointer = serde_json::from_str(&text).map_err(|error| {
                    SemanticError::new(
                        "semantic_storage",
                        format!("decode scope file {}: {error}", path.display()),
                    )
                })?;
                records.push(StorageActiveRecord {
                    scope: pointer.scope,
                    snapshot_id: pointer.snapshot_id,
                    content_hash: pointer.content_hash,
                    epoch: pointer.epoch,
                    activated_at: pointer.activated_at,
                });
            }
            records.sort_by(|a, b| a.scope.cmp(&b.scope));
            Ok(records)
        })
    }

    /// List immutable snapshots, optionally filtered by scope.
    pub fn list_snapshots(
        &self,
        scope: Option<&str>,
    ) -> SemanticResult<Vec<SnapshotSummary>> {
        self.with_lock(|adapter| {
            adapter.recover_unlocked()?;
            let dir = adapter.root.join("snapshots");
            let mut summaries = Vec::new();
            for entry in fs::read_dir(&dir)
                .map_err(|error| io_error(format!("read snapshots dir {}", dir.display()), error))?
            {
                let path = entry
                    .map_err(|error| io_error("read snapshot entry", error))?
                    .path();
                if path.extension().and_then(|ext| ext.to_str()) != Some("json") {
                    continue;
                }
                let text = fs::read_to_string(&path)
                    .map_err(|error| io_error(format!("read snapshot file {}", path.display()), error))?;
                let snapshot: SemanticCatalogSnapshot = serde_json::from_str(&text).map_err(|error| {
                    SemanticError::new(
                        "semantic_storage",
                        format!("decode snapshot file {}: {error}", path.display()),
                    )
                })?;
                if scope.is_some_and(|wanted| snapshot.scope != wanted) {
                    continue;
                }
                summaries.push(SnapshotSummary::from_snapshot(&snapshot));
            }
            summaries.sort_by(|a, b| a.snapshot_id.cmp(&b.snapshot_id));
            Ok(summaries)
        })
    }

    /// Read the append-only audit log, optionally filtered by scope.
    pub fn audit_log(&self, scope: Option<&str>) -> SemanticResult<Vec<SyncAuditEvent>> {
        self.with_lock(|adapter| {
            adapter.recover_unlocked()?;
            let path = adapter.audit_path();
            if !path.exists() {
                return Ok(Vec::new());
            }
            let text = fs::read_to_string(&path)
                .map_err(|error| io_error(format!("read audit log {}", path.display()), error))?;
            let mut events = Vec::new();
            for (index, line) in text.lines().enumerate() {
                let line = line.trim();
                if line.is_empty() {
                    continue;
                }
                let event: SyncAuditEvent = serde_json::from_str(line).map_err(|error| {
                    SemanticError::new(
                        "semantic_storage",
                        format!("decode audit line {}: {error}", index + 1),
                    )
                })?;
                if scope.is_some_and(|wanted| event.scope != wanted) {
                    continue;
                }
                events.push(event);
            }
            Ok(events)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_root(name: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "dendro_semantic_storage_{name}_{}_{nanos}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).expect("temp dir");
        dir
    }

    #[test]
    fn committed_journal_recovers_snapshot_active_and_audit_idempotently() {
        let root = temp_root("recover");
        let adapter = SemanticStorageAdapter::open(&root).expect("open store");
        let mut snapshot = SemanticCatalogSnapshot {
            scope: "tenant-a".into(),
            ..Default::default()
        };
        snapshot.content_hash = crate::compile::snapshot_content_hash(&snapshot);
        snapshot.snapshot_id = format!("snap_{}", snapshot.content_hash);
        let snapshot_id = snapshot.snapshot_id.clone();
        let content_hash = snapshot.content_hash.clone();
        let transaction = StorageTransaction {
            txid: "tx-crash-1".into(),
            snapshot: Some(snapshot.clone()),
            active: Some(ActivePointer {
                scope: "tenant-a".into(),
                snapshot_id: snapshot_id.clone(),
                content_hash: content_hash.clone(),
                epoch: 1,
                activated_at: "t0".into(),
            }),
            audit: SyncAuditEvent {
                txid: "tx-crash-1".into(),
                scope: "tenant-a".into(),
                snapshot_id: snapshot_id.clone(),
                content_hash: content_hash.clone(),
                action: "publish_activate".into(),
                inserted: true,
                activated: true,
                epoch: 1,
                timestamp: "t0".into(),
            },
        };
        // Simulate a process crash after the journal commit rename but before
        // materializing snapshot/active/audit.
        let journal = adapter.txn_dir().join("tx-crash-1.json");
        atomic_write_json(&journal, &transaction).expect("write committed journal");

        let reopened = SemanticStorageAdapter::open(&root).expect("recover store");
        let active = reopened
            .load_active_snapshot("tenant-a")
            .expect("load active")
            .expect("active exists");
        assert_eq!(active.snapshot_id, snapshot_id);
        let record = reopened
            .active_record("tenant-a")
            .expect("record")
            .expect("active record");
        assert_eq!(record.epoch, 1);
        assert_eq!(record.activated_at, "t0");
        let events = reopened.audit_log(Some("tenant-a")).expect("audit");
        assert_eq!(events.len(), 1);
        assert!(!journal.exists(), "journal removed after materialization");

        // Simulate a crash after materialization but before journal removal:
        // replay must be idempotent and must not duplicate audit events.
        atomic_write_json(&journal, &transaction).expect("reinsert journal");
        let reopened_again = SemanticStorageAdapter::open(&root).expect("recover again");
        let events = reopened_again.audit_log(Some("tenant-a")).expect("audit");
        assert_eq!(events.len(), 1);
        let active = reopened_again
            .active_record("tenant-a")
            .expect("record")
            .expect("active record");
        assert_eq!(active.epoch, 1);

        // Tampering with an immutable snapshot file is detected on load.
        let path = reopened_again.snapshot_path(&snapshot_id);
        let mut tampered = snapshot;
        tampered.scope = "tenant-tampered".into();
        atomic_write_json(&path, &tampered).expect("write tampered snapshot");
        let error = reopened_again
            .load_snapshot(&snapshot_id)
            .expect_err("tampered snapshot must fail content-address check");
        assert!(error.to_string().contains("content-address"), "{error}");
        let _ = fs::remove_dir_all(root);
    }
}
