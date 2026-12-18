//! File-backed persistent draft store reference implementation.
//!
//! Persists `DraftManager` drafts/committed aggregate overlays into an atomic
//! JSON sidecar (`drafts.json`) guarded by a cross-process PID lock
//! (`drafts.lock`).  Every mutation reloads the latest persisted state under
//! the lock, applies the operation, and commits via temp+fsync+rename, so
//! separate processes/handles observe each other and crashes leave either the
//! old or new complete state (stale temp files and stale locks are recovered
//! explicitly).  No business-table DDL is ever emitted.

use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use dendro_ir::channel::Dialect;
use dendro_aef::semantic::{
    DraftStatus, DraftStoreRecoveryPolicy, DraftStoreRecoveryReport, DraftStoreStatus,
    DraftTransactionBoundary, DraftViewRow, SemanticAccessContext, SemanticCatalogSnapshot,
};
use serde::{Deserialize, Serialize};

use crate::draft::CommittedAggregateRecord;
use crate::draft::{DraftManager, DraftManagerState};
use crate::error::{SemanticError, SemanticResult};

pub const DRAFT_STORE_STATE_FILE: &str = "drafts.json";
pub const DRAFT_STORE_LOCK_FILE: &str = "drafts.lock";
pub const DRAFT_STORE_FORMAT_VERSION: u32 = 1;

static DRAFT_STORE_TMP_COUNTER: AtomicU64 = AtomicU64::new(0);

fn store_err(message: impl Into<String>) -> SemanticError {
    SemanticError::new("semantic_draft_store", message)
}

fn locked_err(path: &Path) -> SemanticError {
    SemanticError::new(
        "semantic_draft_locked",
        format!("draft store is locked: {}", path.display()),
    )
}

#[derive(Debug)]
struct DraftLockGuard {
    path: PathBuf,
}

impl Drop for DraftLockGuard {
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

fn acquire_lock(root: &Path) -> SemanticResult<(DraftLockGuard, bool)> {
    let lock = root.join(DRAFT_STORE_LOCK_FILE);
    let mut recovered = false;
    for attempt in 0..2 {
        match OpenOptions::new().write(true).create_new(true).open(&lock) {
            Ok(mut file) => {
                let write_result =
                    write!(file, "{}", std::process::id()).and_then(|_| file.sync_all());
                if let Err(error) = write_result {
                    drop(file);
                    let _ = fs::remove_file(&lock);
                    return Err(store_err(format!(
                        "write lock file {}: {error}",
                        lock.display()
                    )));
                }
                return Ok((DraftLockGuard { path: lock }, recovered));
            }
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
                if attempt == 0 && lock_is_stale(&lock) {
                    let _ = fs::remove_file(&lock);
                    recovered = true;
                    continue;
                }
                return Err(locked_err(&lock));
            }
            Err(error) => {
                return Err(store_err(format!(
                    "create lock file {}: {error}",
                    lock.display()
                )))
            }
        }
    }
    Err(locked_err(&lock))
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct PersistedDraftStore {
    format_version: u32,
    store_revision: u64,
    state: DraftManagerState,
}

impl PersistedDraftStore {
    fn empty(snapshot: &SemanticCatalogSnapshot) -> Self {
        Self {
            format_version: DRAFT_STORE_FORMAT_VERSION,
            store_revision: 0,
            state: DraftManagerState {
                snapshot_id: snapshot.snapshot_id.clone(),
                committed: Vec::new(),
                drafts: Default::default(),
                next_id: 1,
            },
        }
    }

    fn validate_format(&self, path: &Path) -> SemanticResult<()> {
        if self.format_version != DRAFT_STORE_FORMAT_VERSION {
            return Err(store_err(format!(
                "unsupported draft store format version {} in {} (expected {})",
                self.format_version,
                path.display(),
                DRAFT_STORE_FORMAT_VERSION
            )));
        }
        Ok(())
    }
}

fn sync_directory(path: &Path) {
    if let Ok(dir) = File::open(path) {
        let _ = dir.sync_all();
    }
}

fn read_persisted(root: &Path) -> SemanticResult<Option<PersistedDraftStore>> {
    let path = root.join(DRAFT_STORE_STATE_FILE);
    if !path.exists() {
        return Ok(None);
    }
    let bytes =
        fs::read(&path).map_err(|error| store_err(format!("read {}: {error}", path.display())))?;
    let persisted: PersistedDraftStore = serde_json::from_slice(&bytes)
        .map_err(|error| store_err(format!("decode {}: {error}", path.display())))?;
    persisted.validate_format(&path)?;
    Ok(Some(persisted))
}

fn persist_locked(root: &Path, persisted: &PersistedDraftStore) -> SemanticResult<()> {
    let path = root.join(DRAFT_STORE_STATE_FILE);
    let bytes = serde_json::to_vec(persisted)
        .map_err(|error| store_err(format!("encode draft state: {error}")))?;
    let temp = root.join(format!(
        ".{DRAFT_STORE_STATE_FILE}.tmp-{}-{}",
        std::process::id(),
        DRAFT_STORE_TMP_COUNTER.fetch_add(1, Ordering::Relaxed)
    ));
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temp)
        .map_err(|error| store_err(format!("create {}: {error}", temp.display())))?;
    if let Err(error) = file
        .write_all(&bytes)
        .and_then(|_| file.sync_all())
        .map_err(|error| store_err(format!("write {}: {error}", temp.display())))
    {
        let _ = fs::remove_file(&temp);
        return Err(error);
    }
    drop(file);
    if let Err(error) = fs::rename(&temp, &path) {
        let _ = fs::remove_file(&temp);
        return Err(store_err(format!(
            "commit draft state {}: {error}",
            path.display()
        )));
    }
    sync_directory(root);
    Ok(())
}

fn cleanup_temp_files(root: &Path) -> SemanticResult<usize> {
    let prefix = format!(".{DRAFT_STORE_STATE_FILE}.tmp-");
    let mut removed = 0usize;
    let entries = fs::read_dir(root)
        .map_err(|error| store_err(format!("read draft store {}: {error}", root.display())))?;
    for entry in entries {
        let entry = entry.map_err(|error| store_err(format!("draft store entry: {error}")))?;
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name.starts_with(&prefix) && entry.path().is_file() {
            fs::remove_file(entry.path()).map_err(|error| {
                store_err(format!(
                    "remove stale temp file {}: {error}",
                    entry.path().display()
                ))
            })?;
            removed += 1;
        }
    }
    Ok(removed)
}

fn state_counts(state: &DraftManagerState) -> (usize, usize, usize) {
    let active = state
        .drafts
        .values()
        .filter(|draft| !draft.boundary.status.is_terminal())
        .count();
    let terminal = state.drafts.len() - active;
    (active, terminal, state.committed.len())
}

fn restore_manager(
    snapshot: &SemanticCatalogSnapshot,
    state: &DraftManagerState,
) -> SemanticResult<DraftManager> {
    DraftManager::restore_state(snapshot.clone(), state.clone())
        .map_err(|error| store_err(format!("restore draft state: {}", error.message)))
}

fn handle_snapshot_mismatch(
    policy: DraftStoreRecoveryPolicy,
    snapshot: &SemanticCatalogSnapshot,
    persisted: &mut PersistedDraftStore,
) -> SemanticResult<Option<usize>> {
    if persisted.state.snapshot_id == snapshot.snapshot_id {
        return Ok(None);
    }
    match policy {
        DraftStoreRecoveryPolicy::FailOnSnapshotMismatch => Err(SemanticError::new(
            "semantic_draft_snapshot_mismatch",
            format!(
                "persisted draft store snapshot `{}` does not match `{}`; use DraftStoreRecoveryPolicy::DiscardIncompatibleDrafts to explicitly discard old drafts",
                persisted.state.snapshot_id, snapshot.snapshot_id
            ),
        )),
        DraftStoreRecoveryPolicy::DiscardIncompatibleDrafts => {
            let mut discarded = 0usize;
            for draft in persisted.state.drafts.values_mut() {
                if !draft.boundary.status.is_terminal()
                    && draft.boundary.snapshot_id != snapshot.snapshot_id
                {
                    draft.boundary.status = DraftStatus::Discarded;
                    discarded += 1;
                }
            }
            persisted.state.snapshot_id = snapshot.snapshot_id.clone();
            persisted.store_revision = persisted.store_revision.saturating_add(1);
            Ok(Some(discarded))
        }
    }
}

fn recover_locked(
    root: &Path,
    snapshot: &SemanticCatalogSnapshot,
    policy: DraftStoreRecoveryPolicy,
    stale_lock_recovered: bool,
) -> SemanticResult<(PersistedDraftStore, DraftStoreRecoveryReport)> {
    let removed_temp_files = cleanup_temp_files(root)?;
    let mut persisted =
        read_persisted(root)?.unwrap_or_else(|| PersistedDraftStore::empty(snapshot));
    let discarded = handle_snapshot_mismatch(policy, snapshot, &mut persisted)?;
    if let Some(_) = discarded {
        persist_locked(root, &persisted)?;
    }
    let manager = restore_manager(snapshot, &persisted.state)?;
    drop(manager);
    let (active_drafts, terminal_drafts, committed) = state_counts(&persisted.state);
    let report = DraftStoreRecoveryReport {
        policy,
        snapshot_id: snapshot.snapshot_id.clone(),
        store_revision: persisted.store_revision,
        active_draft_count: active_drafts,
        terminal_draft_count: terminal_drafts,
        committed_aggregate_count: committed,
        removed_temp_files,
        stale_lock_recovered,
        incompatible_drafts_discarded: discarded.unwrap_or(0),
    };
    Ok((persisted, report))
}

/// Persistent file-backed draft store.
#[derive(Debug)]
pub struct FileDraftStore {
    root: PathBuf,
    snapshot: Arc<SemanticCatalogSnapshot>,
    policy: DraftStoreRecoveryPolicy,
    last_revision: u64,
}

impl FileDraftStore {
    /// Open/create a draft store, failing closed on snapshot mismatch.
    pub fn open(root: impl AsRef<Path>, snapshot: SemanticCatalogSnapshot) -> SemanticResult<Self> {
        Self::open_with_policy(
            root,
            snapshot,
            DraftStoreRecoveryPolicy::FailOnSnapshotMismatch,
        )
    }

    /// Open/create a draft store with an explicit snapshot-mismatch policy.
    pub fn open_with_policy(
        root: impl AsRef<Path>,
        snapshot: SemanticCatalogSnapshot,
        policy: DraftStoreRecoveryPolicy,
    ) -> SemanticResult<Self> {
        Self::open_with_report(root, snapshot, policy).map(|(store, _)| store)
    }

    /// Open/create a draft store and return the recovery report.
    pub fn open_with_report(
        root: impl AsRef<Path>,
        snapshot: SemanticCatalogSnapshot,
        policy: DraftStoreRecoveryPolicy,
    ) -> SemanticResult<(Self, DraftStoreRecoveryReport)> {
        let root = root.as_ref().to_path_buf();
        fs::create_dir_all(&root)
            .map_err(|error| store_err(format!("create {}: {error}", root.display())))?;
        let (_guard, stale_lock_recovered) = acquire_lock(&root)?;
        let (persisted, report) = recover_locked(&root, &snapshot, policy, stale_lock_recovered)?;
        let store = Self {
            root,
            snapshot: Arc::new(snapshot),
            policy,
            last_revision: persisted.store_revision,
        };
        Ok((store, report))
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn snapshot(&self) -> &SemanticCatalogSnapshot {
        &self.snapshot
    }

    /// Re-run recovery under the store's configured snapshot policy.
    pub fn recover(&mut self) -> SemanticResult<DraftStoreRecoveryReport> {
        let (_guard, stale_lock_recovered) = acquire_lock(&self.root)?;
        let (persisted, report) = recover_locked(
            &self.root,
            &self.snapshot,
            self.policy,
            stale_lock_recovered,
        )?;
        self.last_revision = persisted.store_revision;
        Ok(report)
    }

    pub fn status(&self) -> SemanticResult<DraftStoreStatus> {
        self.read(|_manager, persisted| {
            let (active, terminal, committed) = state_counts(&persisted.state);
            Ok(DraftStoreStatus {
                snapshot_id: persisted.state.snapshot_id.clone(),
                store_revision: persisted.store_revision,
                active_draft_count: active,
                terminal_draft_count: terminal,
                committed_aggregate_count: committed,
            })
        })
    }

    pub fn store_revision(&self) -> SemanticResult<u64> {
        Ok(self.status()?.store_revision)
    }

    fn load_for_operation(&self) -> SemanticResult<PersistedDraftStore> {
        let persisted = read_persisted(&self.root)?
            .unwrap_or_else(|| PersistedDraftStore::empty(&self.snapshot));
        if persisted.state.snapshot_id != self.snapshot.snapshot_id {
            return Err(SemanticError::new(
                "semantic_draft_snapshot_mismatch",
                format!(
                    "persisted draft store snapshot `{}` does not match `{}`",
                    persisted.state.snapshot_id, self.snapshot.snapshot_id
                ),
            ));
        }
        Ok(persisted)
    }

    fn read<R>(
        &self,
        f: impl FnOnce(&DraftManager, &PersistedDraftStore) -> SemanticResult<R>,
    ) -> SemanticResult<R> {
        let (_guard, _stale) = acquire_lock(&self.root)?;
        let persisted = self.load_for_operation()?;
        let manager = restore_manager(&self.snapshot, &persisted.state)?;
        f(&manager, &persisted)
    }

    fn mutate<R>(
        &mut self,
        f: impl FnOnce(&mut DraftManager, &PersistedDraftStore) -> SemanticResult<R>,
    ) -> SemanticResult<R> {
        let (_guard, _stale) = acquire_lock(&self.root)?;
        let mut persisted = self.load_for_operation()?;
        let mut manager = restore_manager(&self.snapshot, &persisted.state)?;
        let result = f(&mut manager, &persisted)?;
        persisted.store_revision = persisted.store_revision.saturating_add(1);
        persisted.state = manager.export_state();
        persisted.state.snapshot_id = self.snapshot.snapshot_id.clone();
        persist_locked(&self.root, &persisted)?;
        self.last_revision = persisted.store_revision;
        Ok(result)
    }

    pub fn draft_boundary(&self, draft_id: &str) -> SemanticResult<DraftTransactionBoundary> {
        self.read(|manager, _| manager.draft_boundary(draft_id).cloned())
    }

    pub fn put_committed(&mut self, record: CommittedAggregateRecord) -> SemanticResult<()> {
        self.mutate(|manager, _| manager.put_committed(record))
    }

    pub fn committed_record(
        &self,
        aggregate_id: &str,
        root_record_key: &str,
    ) -> SemanticResult<Option<CommittedAggregateRecord>> {
        self.read(|manager, _| {
            Ok(manager
                .committed_record(aggregate_id, root_record_key)
                .cloned())
        })
    }

    pub fn begin_aggregate_draft(
        &mut self,
        aggregate_id: &str,
        root_record_key: &str,
    ) -> SemanticResult<DraftTransactionBoundary> {
        self.mutate(|manager, _| manager.begin_aggregate_draft(aggregate_id, root_record_key))
    }

    pub fn set_root_field(
        &mut self,
        draft_id: &str,
        field_id: &str,
        value: serde_json::Value,
        access: &SemanticAccessContext,
    ) -> SemanticResult<()> {
        self.mutate(|manager, _| manager.set_root_field(draft_id, field_id, value, access))
    }

    pub fn set_member_field(
        &mut self,
        draft_id: &str,
        entity_id: &str,
        member_key: &str,
        field_id: &str,
        value: serde_json::Value,
        access: &SemanticAccessContext,
    ) -> SemanticResult<()> {
        self.mutate(|manager, _| {
            manager.set_member_field(draft_id, entity_id, member_key, field_id, value, access)
        })
    }

    pub fn remove_member(
        &mut self,
        draft_id: &str,
        entity_id: &str,
        member_key: &str,
        access: &SemanticAccessContext,
    ) -> SemanticResult<bool> {
        self.mutate(|manager, _| manager.remove_member(draft_id, entity_id, member_key, access))
    }

    pub fn validate_draft(
        &mut self,
        draft_id: &str,
        access: &SemanticAccessContext,
    ) -> SemanticResult<()> {
        self.mutate(|manager, _| manager.validate_draft(draft_id, access))
    }

    pub fn commit_draft(
        &mut self,
        draft_id: &str,
        access: &SemanticAccessContext,
    ) -> SemanticResult<CommittedAggregateRecord> {
        self.mutate(|manager, _| manager.commit_draft(draft_id, access))
    }

    /// Commit with explicit store-revision and aggregate base-revision CAS.
    pub fn commit_draft_cas(
        &mut self,
        draft_id: &str,
        expected_store_revision: u64,
        expected_base_revision: u64,
        access: &SemanticAccessContext,
    ) -> SemanticResult<CommittedAggregateRecord> {
        self.mutate(|manager, persisted| {
            if persisted.store_revision != expected_store_revision {
                return Err(SemanticError::new(
                    "semantic_draft_store_conflict",
                    format!(
                        "draft store revision mismatch: expected {expected_store_revision}, actual {}",
                        persisted.store_revision
                    ),
                ));
            }
            let boundary = manager.draft_boundary(draft_id)?.clone();
            if boundary.base_revision != expected_base_revision {
                return Err(SemanticError::new(
                    "semantic_draft_revision_conflict",
                    format!(
                        "draft `{draft_id}` base revision is {}, expected {expected_base_revision}",
                        boundary.base_revision
                    ),
                ));
            }
            let current = manager
                .committed_record(&boundary.aggregate_id, &boundary.root_record_key)
                .map(|record| record.revision)
                .unwrap_or(0);
            if current != expected_base_revision {
                return Err(SemanticError::new(
                    "semantic_draft_revision_conflict",
                    format!(
                        "aggregate `{}` record `{}` current committed revision {current} does not match expected base revision {expected_base_revision}",
                        boundary.aggregate_id, boundary.root_record_key
                    ),
                ));
            }
            manager.commit_draft(draft_id, access)
        })
    }

    pub fn discard_draft(&mut self, draft_id: &str) -> SemanticResult<()> {
        self.mutate(|manager, _| manager.discard_draft(draft_id))
    }

    /// Explicitly remove terminal drafts from persisted state while preserving
    /// committed aggregate records.
    pub fn prune_terminal_drafts(&mut self) -> SemanticResult<usize> {
        self.mutate(|manager, _| Ok(manager.prune_terminal_drafts()))
    }

    pub fn read_draft_bo_view(
        &self,
        draft_id: &str,
        view_id: &str,
        dialect: Dialect,
        access: &SemanticAccessContext,
    ) -> SemanticResult<Option<DraftViewRow>> {
        self.read(|manager, _| manager.read_draft_bo_view(draft_id, view_id, dialect, access))
    }

    pub fn read_committed_bo_view(
        &self,
        aggregate_id: &str,
        root_record_key: &str,
        view_id: &str,
        dialect: Dialect,
        access: &SemanticAccessContext,
    ) -> SemanticResult<Option<DraftViewRow>> {
        self.read(|manager, _| {
            manager.read_committed_bo_view(aggregate_id, root_record_key, view_id, dialect, access)
        })
    }
}
