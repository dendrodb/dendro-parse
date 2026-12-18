//! Provider composition and transaction-fixed snapshot reference types.
//!
//! Combines multiple semantic providers (e.g. file-backed storage snapshot +
//! extension snapshot), multiple observability providers, and the physical
//! metadata provider into a runtime bundle.  `RuntimeProviderComposition`
//! begins transactions that pin every semantic layer's active snapshot, so
//! later active-snapshot switches never affect an already-started transaction
//! (including historical pinned-record policy overlays).

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::sync::Arc;

use dendro_ir::channel::Dialect;
use dendro_ir::feedback::{FeedbackKey, FeedbackObservation};
use dendro_ir::meta::{MetaError, MetaProvider, MetaResult, ObjectName};
use dendro_ir::observe::{
    ExecutionProfile,
    IndexObservation,
    ObservabilityCapabilities,
    ObservabilityProvider,
    QueryObservation,
    RelationObservation,
    SessionObservation,
};
use dendro_aef::RewriteContext;
use dendro_aef::semantic::{
    ResolvedSemanticRelation, SemanticCatalogSnapshot, SemanticProvider, SemanticScopeContext,
    TransactionSnapshotPin,
};

use crate::error::{SemanticError, SemanticResult};
use crate::provider::InMemorySemanticProvider;
use crate::storage::SemanticStorageAdapter;

fn composition_err(code: &'static str, message: impl Into<String>) -> SemanticError {
    SemanticError::new(code, message)
}

fn map_meta_error(error: SemanticError) -> MetaError {
    MetaError::new(error.message)
}

/// Immutable semantic provider pinned to one snapshot/epoch.  Used as the
/// transaction snapshot boundary; base provider history remains accessible for
/// explicit pinned-record resolution while current policies stay fixed to the
/// pinned snapshot.
pub struct FixedSnapshotSemanticProvider {
    base: Arc<dyn SemanticProvider>,
    snapshot: Arc<SemanticCatalogSnapshot>,
    pin: TransactionSnapshotPin,
}

impl fmt::Debug for FixedSnapshotSemanticProvider {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FixedSnapshotSemanticProvider")
            .field("pin", &self.pin)
            .finish()
    }
}

impl FixedSnapshotSemanticProvider {
    /// Pin the base provider's current active snapshot/epoch.
    pub fn begin(base: Arc<dyn SemanticProvider>) -> SemanticResult<Self> {
        let epoch = base.epoch();
        let snapshot = base
            .active_snapshot()
            .map_err(|error| composition_err("semantic_provider_composition", error.message))?
            .ok_or_else(|| {
                composition_err(
                    "semantic_provider_composition",
                    "cannot begin transaction snapshot: active semantic snapshot is unavailable",
                )
            })?;
        Self::from_snapshot(base, snapshot, epoch)
    }

    /// Pin an explicit snapshot id from the base provider (active or history).
    pub fn begin_at(base: Arc<dyn SemanticProvider>, snapshot_id: &str) -> SemanticResult<Self> {
        if snapshot_id.trim().is_empty() {
            return Err(composition_err(
                "semantic_provider_composition",
                "transaction snapshot id must be non-empty",
            ));
        }
        let snapshot = base
            .snapshot(snapshot_id)
            .map_err(|error| composition_err("semantic_provider_composition", error.message))?
            .ok_or_else(|| {
                composition_err(
                    "semantic_provider_composition",
                    format!("semantic snapshot `{snapshot_id}` is not available"),
                )
            })?;
        let epoch = base.epoch();
        Self::from_snapshot(base, snapshot, epoch)
    }

    fn from_snapshot(
        base: Arc<dyn SemanticProvider>,
        snapshot: Arc<SemanticCatalogSnapshot>,
        epoch: u64,
    ) -> SemanticResult<Self> {
        if snapshot.snapshot_id.trim().is_empty() || snapshot.content_hash.trim().is_empty() {
            return Err(composition_err(
                "semantic_provider_composition",
                "transaction snapshot requires non-empty snapshot_id and content_hash",
            ));
        }
        let pin = TransactionSnapshotPin {
            snapshot_id: snapshot.snapshot_id.clone(),
            content_hash: snapshot.content_hash.clone(),
            epoch,
        };
        Ok(Self {
            base,
            snapshot,
            pin,
        })
    }

    pub fn pin(&self) -> &TransactionSnapshotPin {
        &self.pin
    }

    pub fn pinned_snapshot(&self) -> &SemanticCatalogSnapshot {
        &self.snapshot
    }

    pub fn base(&self) -> &Arc<dyn SemanticProvider> {
        &self.base
    }
}

impl SemanticProvider for FixedSnapshotSemanticProvider {
    fn epoch(&self) -> u64 {
        self.pin.epoch
    }

    fn active_snapshot(&self) -> MetaResult<Option<Arc<SemanticCatalogSnapshot>>> {
        Ok(Some(self.snapshot.clone()))
    }

    fn snapshot(&self, snapshot_id: &str) -> MetaResult<Option<Arc<SemanticCatalogSnapshot>>> {
        if snapshot_id == self.snapshot.snapshot_id {
            Ok(Some(self.snapshot.clone()))
        } else {
            self.base.snapshot(snapshot_id)
        }
    }

    fn resolve_relation(
        &self,
        name: &str,
        dialect: Dialect,
    ) -> MetaResult<Option<ResolvedSemanticRelation>> {
        self.snapshot.resolve_relation(name, dialect)
    }

    fn resolve_relation_in_scope(
        &self,
        name: &str,
        scope: &SemanticScopeContext,
    ) -> MetaResult<Option<ResolvedSemanticRelation>> {
        self.snapshot.resolve_relation_in_scope(name, scope)
    }

    fn resolve_relation_at_snapshot(
        &self,
        name: &str,
        dialect: Dialect,
        snapshot_id: &str,
    ) -> MetaResult<Option<ResolvedSemanticRelation>> {
        if snapshot_id.trim().is_empty() {
            return Err(MetaError::new(
                "pinned semantic resolution requires a non-empty snapshot_id",
            ));
        }
        let Some(historical) = <Self as SemanticProvider>::snapshot(self, snapshot_id)? else {
            return Err(MetaError::new(format!(
                "pinned semantic snapshot `{snapshot_id}` is not available"
            )));
        };
        if historical.snapshot_id == self.snapshot.snapshot_id {
            historical.resolve_relation(name, dialect)
        } else {
            // Current policies are fixed to the transaction-start snapshot.
            historical.resolve_relation_with_policy_snapshot(name, dialect, self.snapshot.as_ref())
        }
    }
}

/// Named semantic provider layer in a [`CompositeSemanticProvider`].
#[derive(Clone)]
pub struct SemanticProviderLayer {
    pub name: String,
    pub provider: Arc<dyn SemanticProvider>,
}

impl fmt::Debug for SemanticProviderLayer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SemanticProviderLayer")
            .field("name", &self.name)
            .field("epoch", &self.provider.epoch())
            .finish()
    }
}

/// Composite semantic provider resolving names across ordered layers.
///
/// Resolution consults every layer; matching equivalent resolutions are
/// accepted, while divergent/conflicting resolutions fail closed.  Earlier
/// layers provide the primary active snapshot; `semantic_names` is the union.
#[derive(Debug, Clone)]
pub struct CompositeSemanticProvider {
    layers: Vec<SemanticProviderLayer>,
}

impl CompositeSemanticProvider {
    pub fn new(layers: Vec<SemanticProviderLayer>) -> SemanticResult<Self> {
        if layers.is_empty() {
            return Err(composition_err(
                "semantic_provider_composition",
                "composite semantic provider requires at least one layer",
            ));
        }
        let mut names = BTreeSet::new();
        for layer in &layers {
            if layer.name.trim().is_empty() {
                return Err(composition_err(
                    "semantic_provider_composition",
                    "semantic provider layer name must be non-empty",
                ));
            }
            if !names.insert(layer.name.clone()) {
                return Err(composition_err(
                    "semantic_provider_composition",
                    format!("duplicate semantic provider layer `{}`", layer.name),
                ));
            }
        }
        Ok(Self { layers })
    }

    pub fn with_single(
        name: impl Into<String>,
        provider: Arc<dyn SemanticProvider>,
    ) -> SemanticResult<Self> {
        Self::new(vec![SemanticProviderLayer {
            name: name.into(),
            provider,
        }])
    }

    pub fn layers(&self) -> &[SemanticProviderLayer] {
        &self.layers
    }

    pub fn layer_names(&self) -> Vec<&str> {
        self.layers
            .iter()
            .map(|layer| layer.name.as_str())
            .collect()
    }

    fn combine_matches(
        matches: Vec<(String, ResolvedSemanticRelation)>,
        name: &str,
    ) -> MetaResult<Option<ResolvedSemanticRelation>> {
        if matches.is_empty() {
            return Ok(None);
        }
        let (_, first) = &matches[0];
        if matches.iter().all(|(_, candidate)| candidate == first) {
            return Ok(Some(first.clone()));
        }
        let layers: Vec<String> = matches.iter().map(|(layer, _)| layer.clone()).collect();
        Err(MetaError::new(format!(
            "composite semantic provider conflict resolving `{name}` across layers [{}]",
            layers.join(", ")
        )))
    }

    /// Pin every layer's current active snapshot for a transaction.  Later
    /// active-snapshot switches in any layer cannot affect the returned
    /// provider.
    pub fn pin_transaction(&self) -> SemanticResult<PinnedCompositeSemanticProvider> {
        let mut layers = Vec::with_capacity(self.layers.len());
        let mut pins = Vec::with_capacity(self.layers.len());
        for layer in &self.layers {
            let fixed = FixedSnapshotSemanticProvider::begin(layer.provider.clone())?;
            pins.push((layer.name.clone(), fixed.pin().clone()));
            layers.push(SemanticProviderLayer {
                name: layer.name.clone(),
                provider: Arc::new(fixed),
            });
        }
        let provider = CompositeSemanticProvider::new(layers)?;
        Ok(PinnedCompositeSemanticProvider { provider, pins })
    }
}

impl SemanticProvider for CompositeSemanticProvider {
    fn epoch(&self) -> u64 {
        let mut acc = 0xcbf2_9ce4_8422_2325u64;
        for layer in &self.layers {
            acc ^= layer.provider.epoch();
            acc = acc.wrapping_mul(0x0000_0100_0000_01b3);
        }
        acc
    }

    fn active_snapshot(&self) -> MetaResult<Option<Arc<SemanticCatalogSnapshot>>> {
        for layer in &self.layers {
            if let Some(snapshot) = layer.provider.active_snapshot()? {
                return Ok(Some(snapshot));
            }
        }
        Ok(None)
    }

    fn snapshot(&self, snapshot_id: &str) -> MetaResult<Option<Arc<SemanticCatalogSnapshot>>> {
        let mut matches: Vec<(String, Arc<SemanticCatalogSnapshot>)> = Vec::new();
        for layer in &self.layers {
            if let Some(snapshot) = layer.provider.snapshot(snapshot_id)? {
                matches.push((layer.name.clone(), snapshot));
            }
        }
        if matches.is_empty() {
            return Ok(None);
        }
        let first = matches[0].1.clone();
        if matches.iter().all(|(_, snapshot)| snapshot == &first) {
            return Ok(Some(first));
        }
        let layers: Vec<String> = matches.iter().map(|(layer, _)| layer.clone()).collect();
        Err(MetaError::new(format!(
            "composite semantic provider conflict for snapshot `{snapshot_id}` across layers [{}]",
            layers.join(", ")
        )))
    }

    fn resolve_relation(
        &self,
        name: &str,
        dialect: Dialect,
    ) -> MetaResult<Option<ResolvedSemanticRelation>> {
        let mut matches = Vec::new();
        for layer in &self.layers {
            if let Some(resolved) = layer.provider.resolve_relation(name, dialect)? {
                matches.push((layer.name.clone(), resolved));
            }
        }
        Self::combine_matches(matches, name)
    }

    fn resolve_relation_in_scope(
        &self,
        name: &str,
        scope: &SemanticScopeContext,
    ) -> MetaResult<Option<ResolvedSemanticRelation>> {
        let mut matches = Vec::new();
        for layer in &self.layers {
            if let Some(resolved) = layer.provider.resolve_relation_in_scope(name, scope)? {
                matches.push((layer.name.clone(), resolved));
            }
        }
        Self::combine_matches(matches, name)
    }

    fn resolve_relation_at_snapshot(
        &self,
        name: &str,
        dialect: Dialect,
        snapshot_id: &str,
    ) -> MetaResult<Option<ResolvedSemanticRelation>> {
        if snapshot_id.trim().is_empty() {
            return Err(MetaError::new(
                "pinned semantic resolution requires a non-empty snapshot_id",
            ));
        }
        let current = self.active_snapshot()?;
        let mut found_snapshot = false;
        let mut matches = Vec::new();
        for layer in &self.layers {
            let Some(historical) = layer.provider.snapshot(snapshot_id)? else {
                continue;
            };
            found_snapshot = true;
            let resolved = match &current {
                Some(current) if current.snapshot_id != historical.snapshot_id => historical
                    .resolve_relation_with_policy_snapshot(name, dialect, current.as_ref()),
                _ => historical.resolve_relation(name, dialect),
            }?;
            if let Some(resolved) = resolved {
                matches.push((layer.name.clone(), resolved));
            }
        }
        if !found_snapshot {
            return Err(MetaError::new(format!(
                "pinned semantic snapshot `{snapshot_id}` is not available"
            )));
        }
        Self::combine_matches(matches, name)
    }

    fn semantic_names(&self) -> MetaResult<BTreeSet<String>> {
        let mut names = BTreeSet::new();
        for layer in &self.layers {
            names.extend(layer.provider.semantic_names()?);
        }
        Ok(names)
    }
}

/// Transaction-pinned composite semantic provider plus the captured pins.
#[derive(Debug, Clone)]
pub struct PinnedCompositeSemanticProvider {
    provider: CompositeSemanticProvider,
    pins: Vec<(String, TransactionSnapshotPin)>,
}

impl PinnedCompositeSemanticProvider {
    pub fn provider(&self) -> &CompositeSemanticProvider {
        &self.provider
    }

    pub fn pins(&self) -> &[(String, TransactionSnapshotPin)] {
        &self.pins
    }

    pub fn primary_pin(&self) -> &TransactionSnapshotPin {
        &self.pins[0].1
    }
}

impl SemanticProvider for PinnedCompositeSemanticProvider {
    fn epoch(&self) -> u64 {
        self.provider.epoch()
    }

    fn active_snapshot(&self) -> MetaResult<Option<Arc<SemanticCatalogSnapshot>>> {
        self.provider.active_snapshot()
    }

    fn snapshot(&self, snapshot_id: &str) -> MetaResult<Option<Arc<SemanticCatalogSnapshot>>> {
        self.provider.snapshot(snapshot_id)
    }

    fn resolve_relation(
        &self,
        name: &str,
        dialect: Dialect,
    ) -> MetaResult<Option<ResolvedSemanticRelation>> {
        self.provider.resolve_relation(name, dialect)
    }

    fn resolve_relation_in_scope(
        &self,
        name: &str,
        scope: &SemanticScopeContext,
    ) -> MetaResult<Option<ResolvedSemanticRelation>> {
        self.provider.resolve_relation_in_scope(name, scope)
    }

    fn resolve_relation_at_snapshot(
        &self,
        name: &str,
        dialect: Dialect,
        snapshot_id: &str,
    ) -> MetaResult<Option<ResolvedSemanticRelation>> {
        self.provider
            .resolve_relation_at_snapshot(name, dialect, snapshot_id)
    }

    fn semantic_names(&self) -> MetaResult<BTreeSet<String>> {
        self.provider.semantic_names()
    }
}

/// Named observability provider layer in a [`CompositeObservabilityProvider`].
#[derive(Clone)]
pub struct ObservabilityProviderLayer {
    pub name: String,
    pub provider: Arc<dyn ObservabilityProvider>,
}

impl fmt::Debug for ObservabilityProviderLayer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ObservabilityProviderLayer")
            .field("name", &self.name)
            .field("epoch", &self.provider.epoch())
            .finish()
    }
}

/// Composite observability provider.  Earlier layers take precedence for
/// scalar/relation/index/query observations; settings/server-status maps merge
/// first-wins; list collections aggregate across layers with first-wins dedup;
/// capability flags OR together.
#[derive(Debug, Clone)]
pub struct CompositeObservabilityProvider {
    layers: Vec<ObservabilityProviderLayer>,
}

impl CompositeObservabilityProvider {
    pub fn new(layers: Vec<ObservabilityProviderLayer>) -> SemanticResult<Self> {
        if layers.is_empty() {
            return Err(composition_err(
                "semantic_provider_composition",
                "composite observability provider requires at least one layer",
            ));
        }
        let mut names = BTreeSet::new();
        for layer in &layers {
            if layer.name.trim().is_empty() {
                return Err(composition_err(
                    "semantic_provider_composition",
                    "observability provider layer name must be non-empty",
                ));
            }
            if !names.insert(layer.name.clone()) {
                return Err(composition_err(
                    "semantic_provider_composition",
                    format!("duplicate observability provider layer `{}`", layer.name),
                ));
            }
        }
        Ok(Self { layers })
    }

    pub fn layers(&self) -> &[ObservabilityProviderLayer] {
        &self.layers
    }

    pub fn layer_names(&self) -> Vec<&str> {
        self.layers
            .iter()
            .map(|layer| layer.name.as_str())
            .collect()
    }

    fn merge_settings(&self, settings: bool) -> BTreeMap<String, String> {
        let mut out = BTreeMap::new();
        for layer in &self.layers {
            let entries = if settings {
                layer.provider.settings()
            } else {
                layer.provider.server_status()
            };
            for (key, value) in entries {
                out.entry(key).or_insert(value);
            }
        }
        out
    }

    fn relation_key(relation: &ObjectName) -> String {
        format!(
            "{}.{}.{}",
            relation.catalog.as_deref().unwrap_or(""),
            relation.schema.as_deref().unwrap_or(""),
            relation.name.to_ascii_lowercase()
        )
    }
}

impl ObservabilityProvider for CompositeObservabilityProvider {
    fn epoch(&self) -> u64 {
        let mut acc = 0xcbf2_9ce4_8422_2325u64;
        for layer in &self.layers {
            acc ^= layer.provider.epoch();
            acc = acc.wrapping_mul(0x0000_0100_0000_01b3);
        }
        acc
    }

    fn capabilities(&self) -> ObservabilityCapabilities {
        let mut out = ObservabilityCapabilities::default();
        for layer in &self.layers {
            let caps = layer.provider.capabilities();
            if out.server_version.is_none() {
                out.server_version = caps.server_version.clone();
            }
            out.execution_profiles |= caps.execution_profiles;
            out.query_feedback |= caps.query_feedback;
            out.runtime_relation_stats |= caps.runtime_relation_stats;
            out.runtime_index_stats |= caps.runtime_index_stats;
            out.explain_estimates |= caps.explain_estimates;
            out.explain_analyze |= caps.explain_analyze;
            out.server_settings |= caps.server_settings;
            out.sessions_activity |= caps.sessions_activity;
            out.locks |= caps.locks;
            out.server_status |= caps.server_status;
            out.statement_stats |= caps.statement_stats;
        }
        out
    }

    fn settings(&self) -> BTreeMap<String, String> {
        self.merge_settings(true)
    }

    fn server_status(&self) -> BTreeMap<String, String> {
        self.merge_settings(false)
    }

    fn query_observation(&self, plan_hash: u64) -> Option<QueryObservation> {
        self.layers
            .iter()
            .find_map(|layer| layer.provider.query_observation(plan_hash))
    }

    fn query_observation_by_fingerprint(&self, fingerprint: &str) -> Option<QueryObservation> {
        self.layers
            .iter()
            .find_map(|layer| layer.provider.query_observation_by_fingerprint(fingerprint))
    }

    fn latest_profile(&self, plan_hash: u64) -> Option<ExecutionProfile> {
        self.layers
            .iter()
            .find_map(|layer| layer.provider.latest_profile(plan_hash))
    }

    fn feedback(&self, key: &FeedbackKey) -> Option<FeedbackObservation> {
        self.layers
            .iter()
            .find_map(|layer| layer.provider.feedback(key))
    }

    fn relation(&self, name: &ObjectName) -> Option<RelationObservation> {
        self.layers
            .iter()
            .find_map(|layer| layer.provider.relation(name))
    }

    fn index(&self, relation: &ObjectName, index: &str) -> Option<IndexObservation> {
        self.layers
            .iter()
            .find_map(|layer| layer.provider.index(relation, index))
    }

    fn relations(&self) -> Vec<RelationObservation> {
        let mut seen = BTreeSet::new();
        let mut out = Vec::new();
        for layer in &self.layers {
            for observation in layer.provider.relations() {
                if seen.insert(Self::relation_key(&observation.relation)) {
                    out.push(observation);
                }
            }
        }
        out
    }

    fn indexes(&self) -> Vec<IndexObservation> {
        let mut seen = BTreeSet::new();
        let mut out = Vec::new();
        for layer in &self.layers {
            for observation in layer.provider.indexes() {
                let key = format!(
                    "{}#{}",
                    Self::relation_key(&observation.relation),
                    observation.index.to_ascii_lowercase()
                );
                if seen.insert(key) {
                    out.push(observation);
                }
            }
        }
        out
    }

    fn query_observations(&self) -> Vec<QueryObservation> {
        self.layers
            .iter()
            .flat_map(|layer| layer.provider.query_observations())
            .collect()
    }

    fn sessions(&self) -> Vec<SessionObservation> {
        self.layers
            .iter()
            .flat_map(|layer| layer.provider.sessions())
            .collect()
    }

    fn locks(&self) -> Vec<dendro_ir::observe::LockObservation> {
        self.layers
            .iter()
            .flat_map(|layer| layer.provider.locks())
            .collect()
    }
}

/// File-backed semantic provider that follows the storage adapter's active
/// snapshot pointer (as opposed to snapshot-bound `active_provider`).
#[derive(Debug, Clone)]
pub struct StorageSemanticProvider {
    adapter: SemanticStorageAdapter,
    scope: String,
}

impl StorageSemanticProvider {
    pub fn new(adapter: SemanticStorageAdapter, scope: impl Into<String>) -> Self {
        Self {
            adapter,
            scope: scope.into(),
        }
    }

    pub fn scope(&self) -> &str {
        &self.scope
    }

    pub fn adapter(&self) -> &SemanticStorageAdapter {
        &self.adapter
    }
}

impl SemanticProvider for StorageSemanticProvider {
    fn epoch(&self) -> u64 {
        self.adapter
            .active_record(&self.scope)
            .ok()
            .flatten()
            .map(|record| record.epoch.max(0) as u64)
            .unwrap_or(0)
    }

    fn active_snapshot(&self) -> MetaResult<Option<Arc<SemanticCatalogSnapshot>>> {
        self.adapter
            .load_active_snapshot(&self.scope)
            .map(|snapshot| snapshot.map(Arc::new))
            .map_err(map_meta_error)
    }

    fn snapshot(&self, snapshot_id: &str) -> MetaResult<Option<Arc<SemanticCatalogSnapshot>>> {
        self.adapter
            .load_snapshot(snapshot_id)
            .map(|snapshot| snapshot.map(Arc::new))
            .map_err(map_meta_error)
    }
}

/// Runtime provider composition bundle: physical metadata + composite
/// semantic layers + composite observability.
#[derive(Clone)]
pub struct RuntimeProviderComposition {
    metadata: Arc<dyn MetaProvider>,
    observability: Arc<dyn ObservabilityProvider>,
    semantic: Arc<CompositeSemanticProvider>,
}

impl fmt::Debug for RuntimeProviderComposition {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RuntimeProviderComposition")
            .field("metadata_epoch", &self.metadata.epoch())
            .field("observability_epoch", &self.observability.epoch())
            .field("semantic_layers", &self.semantic.layer_names())
            .finish()
    }
}

impl RuntimeProviderComposition {
    pub fn new(
        metadata: Arc<dyn MetaProvider>,
        observability: Arc<dyn ObservabilityProvider>,
        semantic_layers: Vec<SemanticProviderLayer>,
    ) -> SemanticResult<Self> {
        let semantic = Arc::new(CompositeSemanticProvider::new(semantic_layers)?);
        Ok(Self {
            metadata,
            observability,
            semantic,
        })
    }

    pub fn with_single_semantic(
        metadata: Arc<dyn MetaProvider>,
        observability: Arc<dyn ObservabilityProvider>,
        semantic: Arc<dyn SemanticProvider>,
    ) -> SemanticResult<Self> {
        let semantic = Arc::new(CompositeSemanticProvider::with_single(
            "semantic", semantic,
        )?);
        Ok(Self {
            metadata,
            observability,
            semantic,
        })
    }

    pub fn metadata(&self) -> &dyn MetaProvider {
        self.metadata.as_ref()
    }

    pub fn observability(&self) -> &dyn ObservabilityProvider {
        self.observability.as_ref()
    }

    pub fn semantic(&self) -> &CompositeSemanticProvider {
        self.semantic.as_ref()
    }

    /// Begin a transaction-fixed provider view: every semantic layer pins its
    /// active snapshot and epoch; metadata/observability providers are shared.
    pub fn begin_transaction(&self) -> SemanticResult<RuntimeProviderTransaction> {
        let semantic = self.semantic.pin_transaction()?;
        Ok(RuntimeProviderTransaction {
            metadata: self.metadata.clone(),
            observability: self.observability.clone(),
            semantic,
        })
    }
}

/// Snapshot-fixed provider view for one transaction/query session.
#[derive(Clone)]
pub struct RuntimeProviderTransaction {
    metadata: Arc<dyn MetaProvider>,
    observability: Arc<dyn ObservabilityProvider>,
    semantic: PinnedCompositeSemanticProvider,
}

impl fmt::Debug for RuntimeProviderTransaction {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RuntimeProviderTransaction")
            .field("pins", &self.semantic.pins())
            .finish()
    }
}

impl RuntimeProviderTransaction {
    pub fn metadata(&self) -> &dyn MetaProvider {
        self.metadata.as_ref()
    }

    pub fn observability(&self) -> &dyn ObservabilityProvider {
        self.observability.as_ref()
    }

    pub fn semantic(&self) -> &PinnedCompositeSemanticProvider {
        &self.semantic
    }

    pub fn semantic_provider(&self) -> &dyn SemanticProvider {
        &self.semantic
    }

    pub fn pins(&self) -> &[(String, TransactionSnapshotPin)] {
        self.semantic.pins()
    }

    pub fn primary_pin(&self) -> &TransactionSnapshotPin {
        self.semantic.primary_pin()
    }

    pub fn rewrite_context(&self) -> RewriteContext<'_> {
        RewriteContext::with_observability_and_semantic(
            self.metadata(),
            self.observability(),
            self.semantic_provider(),
        )
    }
}

/// Convenience: snapshot-fixed provider for a single provider (also exposed
/// through [`CompositeSemanticProvider::pin_transaction`]).
pub fn begin_fixed_snapshot_provider(
    provider: Arc<dyn SemanticProvider>,
) -> SemanticResult<FixedSnapshotSemanticProvider> {
    FixedSnapshotSemanticProvider::begin(provider)
}

/// Convenience: in-memory provider wrapped as a single-layer composite.
pub fn single_semantic_layer(
    name: impl Into<String>,
    snapshot: SemanticCatalogSnapshot,
) -> SemanticResult<CompositeSemanticProvider> {
    CompositeSemanticProvider::with_single(name, Arc::new(InMemorySemanticProvider::new(snapshot)))
}
