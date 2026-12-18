//! Logical index hint provenance against physical metadata.
//!
//! The contract types and resolution logic live in
//! `dendro_aef::semantic` so both semantic declaration tooling and SQL
//! optimizer lowering share the exact same `IndexHintProvenance` structure.
//! Semantic `indexHints` remain advisory: they never become physical DDL and
//! a logical `unique: true` hint is not a correctness guarantee.

use dendro_ir::channel::Dialect;
use dendro_ir::meta::{MetaProvider, MetadataSnapshot};
use dendro_aef::semantic::{SemanticCatalogSnapshot, SemanticScopeContext};

pub use dendro_aef::semantic::{IndexHintProvenance, PhysicalIndexProvenance};

use crate::error::{SemanticError, SemanticResult};

fn map_error(error: dendro_ir::meta::MetaError) -> SemanticError {
    SemanticError::new("semantic_index", format!("index hint resolution: {}", error.message))
}

/// Resolve all semantic index hints on entities/extensions in `snapshot`
/// through `dialect` bindings and the supplied physical metadata snapshot.
pub fn resolve_index_hints(
    snapshot: &SemanticCatalogSnapshot,
    dialect: Dialect,
    metadata: &MetadataSnapshot,
) -> SemanticResult<Vec<IndexHintProvenance>> {
    dendro_aef::semantic::resolve_index_hints(snapshot, dialect, metadata).map_err(map_error)
}

/// Resolve all semantic index hints through an independent `MetaProvider`.
pub fn resolve_index_hints_from_provider(
    snapshot: &SemanticCatalogSnapshot,
    dialect: Dialect,
    provider: &dyn MetaProvider,
) -> SemanticResult<Vec<IndexHintProvenance>> {
    dendro_aef::semantic::resolve_index_hints_from_provider(snapshot, dialect, provider)
        .map_err(map_error)
}

/// Resolve index hints for one entity through an independent `MetaProvider`.
pub fn resolve_entity_index_hints_from_provider(
    snapshot: &SemanticCatalogSnapshot,
    entity_id: &str,
    dialect: Dialect,
    provider: &dyn MetaProvider,
) -> SemanticResult<Vec<IndexHintProvenance>> {
    dendro_aef::semantic::resolve_entity_index_hints_from_provider(
        snapshot, entity_id, dialect, provider,
    )
    .map_err(map_error)
}

/// Resolve index hints for one entity in an explicit runtime binding scope.
pub fn resolve_entity_index_hints_in_scope_from_provider(
    snapshot: &SemanticCatalogSnapshot,
    entity_id: &str,
    scope: &SemanticScopeContext,
    provider: &dyn MetaProvider,
) -> SemanticResult<Vec<IndexHintProvenance>> {
    dendro_aef::semantic::resolve_entity_index_hints_in_scope_from_provider(
        snapshot, entity_id, scope, provider,
    )
    .map_err(map_error)
}
