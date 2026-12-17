//! In-memory semantic provider used by parsers/tests and as the runtime view
//! of a snapshot loaded from any storage (database, file, remote service).

use std::sync::Arc;

use dendro_ir::meta::MetaResult;
use dendro_ir::semantic::{SemanticCatalogSnapshot, SemanticProvider};

/// Snapshot-backed [`SemanticProvider`].  Storage location is deliberately
/// independent from this provider: callers can load a snapshot from a local
/// file, a sidecar database, or a remote service.
#[derive(Clone, Debug)]
pub struct InMemorySemanticProvider {
    snapshot: Arc<SemanticCatalogSnapshot>,
    epoch: u64,
}

impl InMemorySemanticProvider {
    pub fn new(snapshot: SemanticCatalogSnapshot) -> Self {
        Self {
            snapshot: Arc::new(snapshot),
            epoch: 1,
        }
    }

    pub fn from_arc(snapshot: Arc<SemanticCatalogSnapshot>) -> Self {
        Self { snapshot, epoch: 1 }
    }

    pub fn with_epoch(mut self, epoch: u64) -> Self {
        self.epoch = epoch;
        self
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
}
