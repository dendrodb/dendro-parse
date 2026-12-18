//! In-memory semantic provider used by parsers/tests and as the runtime view
//! of a snapshot loaded from any storage (database, file, remote service).

use std::collections::BTreeMap;
use std::sync::Arc;

use dendro_ir::meta::MetaResult;
use dendro_aef::semantic::{
    PinnedRecordVersion, RecordVersioning, SemanticCatalogSnapshot, SemanticProvider,
};

use crate::error::{SemanticError, SemanticResult};

/// Snapshot-backed [`SemanticProvider`].  Storage location is deliberately
/// independent from this provider: callers can load a snapshot from a local
/// file, a sidecar database, or a remote service.
///
/// The provider keeps one active snapshot plus an optional immutable history
/// addressable by `snapshot_id`; pinned record reads resolve historical
/// snapshots through this history while always applying active policies.
#[derive(Clone, Debug)]
pub struct InMemorySemanticProvider {
    snapshot: Arc<SemanticCatalogSnapshot>,
    history: BTreeMap<String, Arc<SemanticCatalogSnapshot>>,
    epoch: u64,
}

impl InMemorySemanticProvider {
    pub fn new(snapshot: SemanticCatalogSnapshot) -> Self {
        Self {
            snapshot: Arc::new(snapshot),
            history: BTreeMap::new(),
            epoch: 1,
        }
    }

    pub fn from_arc(snapshot: Arc<SemanticCatalogSnapshot>) -> Self {
        Self {
            snapshot,
            history: BTreeMap::new(),
            epoch: 1,
        }
    }

    pub fn with_epoch(mut self, epoch: u64) -> Self {
        self.epoch = epoch;
        self
    }

    /// Add (or replace) one immutable historical snapshot addressable via
    /// [`SemanticProvider::snapshot`].  The active snapshot remains unchanged.
    pub fn with_snapshot(mut self, snapshot: SemanticCatalogSnapshot) -> Self {
        self.history
            .insert(snapshot.snapshot_id.clone(), Arc::new(snapshot));
        self
    }

    pub fn with_arc_snapshot(mut self, snapshot: Arc<SemanticCatalogSnapshot>) -> Self {
        self.history.insert(snapshot.snapshot_id.clone(), snapshot);
        self
    }

    /// Number of historical snapshots kept for pinned resolution.
    pub fn history_len(&self) -> usize {
        self.history.len()
    }

    pub fn snapshot(&self) -> &SemanticCatalogSnapshot {
        &self.snapshot
    }

    pub fn snapshot_id(&self) -> &str {
        &self.snapshot.snapshot_id
    }
}

impl From<SemanticCatalogSnapshot> for InMemorySemanticProvider {
    fn from(snapshot: SemanticCatalogSnapshot) -> Self {
        Self::new(snapshot)
    }
}

impl SemanticProvider for InMemorySemanticProvider {
    fn epoch(&self) -> u64 {
        self.epoch
    }

    fn active_snapshot(&self) -> MetaResult<Option<Arc<SemanticCatalogSnapshot>>> {
        Ok(Some(self.snapshot.clone()))
    }

    fn snapshot(
        &self,
        snapshot_id: &str,
    ) -> MetaResult<Option<Arc<SemanticCatalogSnapshot>>> {
        if snapshot_id == self.snapshot.snapshot_id {
            return Ok(Some(self.snapshot.clone()));
        }
        Ok(self.history.get(snapshot_id).cloned())
    }
}

/// Semantic provider view bound to one pinned record version's historical
/// snapshot.
///
/// Structural resolution and bindings come from the immutable write-time
/// snapshot, while policies always come from the base provider's currently
/// active snapshot.  Missing history, a content-hash mismatch, or a pin on a
/// non-`pinned` object fails closed.
pub struct PinnedSemanticProvider {
    base: Arc<dyn SemanticProvider>,
    pinned: Arc<SemanticCatalogSnapshot>,
    active: Arc<SemanticCatalogSnapshot>,
    version: PinnedRecordVersion,
}

impl std::fmt::Debug for PinnedSemanticProvider {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PinnedSemanticProvider")
            .field("pinned_snapshot_id", &self.pinned.snapshot_id)
            .field("active_snapshot_id", &self.active.snapshot_id)
            .field("object_id", &self.version.object_id)
            .field("record_key", &self.version.record_key)
            .finish()
    }
}

impl PinnedSemanticProvider {
    pub fn new(
        base: Arc<dyn SemanticProvider>,
        version: PinnedRecordVersion,
    ) -> SemanticResult<Self> {
        version.validate().map_err(|error| {
            SemanticError::new(
                "semantic_pinned",
                format!("invalid pinned record version: {}", error.message),
            )
        })?;
        let pinned = base
            .snapshot(&version.snapshot_id)
            .map_err(|error| {
                SemanticError::new(
                    "semantic_pinned",
                    format!("load pinned snapshot `{}`: {}", version.snapshot_id, error.message),
                )
            })?
            .ok_or_else(|| {
                SemanticError::new(
                    "semantic_pinned",
                    format!("pinned snapshot `{}` is not available", version.snapshot_id),
                )
            })?;
        if !version.content_hash.is_empty()
            && pinned.content_hash != version.content_hash
        {
            return Err(SemanticError::new(
                "semantic_pinned",
                format!(
                    "pinned snapshot `{}` content hash mismatch: expected `{}`, got `{}`",
                    version.snapshot_id, version.content_hash, pinned.content_hash
                ),
            ));
        }
        let versioning = pinned.record_versioning(&version.object_id);
        if versioning != Some(RecordVersioning::Pinned) {
            return Err(SemanticError::new(
                "semantic_pinned",
                format!(
                    "object `{}` in pinned snapshot `{}` is not declared versioning: pinned",
                    version.object_id, version.snapshot_id
                ),
            ));
        }
        let active = base
            .active_snapshot()
            .map_err(|error| {
                SemanticError::new(
                    "semantic_pinned",
                    format!("load active snapshot for current policies: {}", error.message),
                )
            })?
            .ok_or_else(|| {
                SemanticError::new(
                    "semantic_pinned",
                    "active snapshot is unavailable for current-policy evaluation",
                )
            })?;
        Ok(Self {
            base,
            pinned,
            active,
            version,
        })
    }

    pub fn pinned_snapshot(&self) -> &SemanticCatalogSnapshot {
        &self.pinned
    }

    pub fn active_snapshot(&self) -> &SemanticCatalogSnapshot {
        &self.active
    }

    pub fn version(&self) -> &PinnedRecordVersion {
        &self.version
    }
}

impl SemanticProvider for PinnedSemanticProvider {
    fn epoch(&self) -> u64 {
        self.base.epoch()
    }

    fn active_snapshot(&self) -> MetaResult<Option<Arc<SemanticCatalogSnapshot>>> {
        Ok(Some(self.pinned.clone()))
    }

    fn snapshot(
        &self,
        snapshot_id: &str,
    ) -> MetaResult<Option<Arc<SemanticCatalogSnapshot>>> {
        if snapshot_id == self.pinned.snapshot_id {
            return Ok(Some(self.pinned.clone()));
        }
        if snapshot_id == self.active.snapshot_id {
            return Ok(Some(self.active.clone()));
        }
        self.base.snapshot(snapshot_id)
    }

    fn resolve_relation(
        &self,
        name: &str,
        dialect: dendro_ir::channel::Dialect,
    ) -> MetaResult<Option<dendro_aef::semantic::ResolvedSemanticRelation>> {
        self.resolve_relation_in_scope(
            name,
            &dendro_aef::semantic::SemanticScopeContext::new(dialect),
        )
    }

    fn resolve_relation_in_scope(
        &self,
        name: &str,
        scope: &dendro_aef::semantic::SemanticScopeContext,
    ) -> MetaResult<Option<dendro_aef::semantic::ResolvedSemanticRelation>> {
        if self.pinned.snapshot_id == self.active.snapshot_id {
            self.pinned.resolve_relation_in_scope(name, scope)
        } else {
            self.pinned
                .resolve_relation_in_scope_with_policy_snapshot(name, scope, &self.active)
        }
    }
}
