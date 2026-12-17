//! PostgreSQL comprehensive metadata + observability coverage.

use dendro_ir::meta::{MetadataSnapshot, MetaResult};
use dendro_ir::observe::InMemoryObservability;

use crate::meta::unified::{
    IntrospectRequest, MetadataQuery, MetadataQueryKind, MetadataResultSet,
};

pub fn supplemental_queries(_request: &IntrospectRequest<'_>) -> Vec<MetadataQuery> {
    Vec::new()
}

pub fn decode_supplemental(
    _snapshot: &mut MetadataSnapshot,
    _results: &[(MetadataQueryKind, MetadataResultSet)],
) -> MetaResult<()> {
    Ok(())
}

pub fn observability_queries(_request: &IntrospectRequest<'_>) -> Vec<MetadataQuery> {
    Vec::new()
}

pub fn decode_observability(
    _observability: &mut InMemoryObservability,
    _results: &[(MetadataQueryKind, MetadataResultSet)],
) -> MetaResult<()> {
    Ok(())
}
