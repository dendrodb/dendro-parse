//! Comprehensive per-dialect metadata and runtime observability coverage.
//!
//! Core query-validation/rewrite metadata and common observability types live
//! in `dendro-ir`; this module owns the exhaustive dialect-owned catalog and
//! runtime-observability plans/decoders.  Dialect modules are isolated so
//! their query/decoder coverage can evolve independently while exposing one
//! uniform API through [`super::unified`] and [`super::mod`].

pub mod duckdb;
pub mod mysql;
pub mod pg;
pub mod sqlite;

use dendro_ir::channel::Dialect;
use dendro_ir::meta::MetaResult;
use dendro_ir::observe::InMemoryObservability;

use super::unified::{
    IntrospectRequest, MetadataExecutor, MetadataQuery, MetadataQueryKind, MetadataResultSet,
};

// 供各 dialect coverage 模块按 kind 过滤结果集；当前尚未有调用方。
#[allow(dead_code)]
pub(crate) fn results_of(
    results: &[(MetadataQueryKind, MetadataResultSet)],
    kind: MetadataQueryKind,
) -> impl Iterator<Item = &MetadataResultSet> {
    results
        .iter()
        .filter(move |(result_kind, _)| *result_kind == kind)
        .map(|(_, result)| result)
}

/// Supplemental catalog metadata queries (sequences, types, routines, ...).
pub fn supplemental_queries(request: &IntrospectRequest<'_>) -> Vec<MetadataQuery> {
    match request.dialect {
        Dialect::Pg => pg::supplemental_queries(request),
        Dialect::Mysql => mysql::supplemental_queries(request),
        Dialect::Sqlite => sqlite::supplemental_queries(request),
        Dialect::Duckdb => duckdb::supplemental_queries(request),
    }
}

/// Decode supplemental catalog results into an existing snapshot.
pub fn decode_supplemental(
    dialect: Dialect,
    snapshot: &mut dendro_ir::meta::MetadataSnapshot,
    results: &[(MetadataQueryKind, MetadataResultSet)],
) -> MetaResult<()> {
    match dialect {
        Dialect::Pg => pg::decode_supplemental(snapshot, results),
        Dialect::Mysql => mysql::decode_supplemental(snapshot, results),
        Dialect::Sqlite => sqlite::decode_supplemental(snapshot, results),
        Dialect::Duckdb => duckdb::decode_supplemental(snapshot, results),
    }
}

/// Runtime observability collection queries for one dialect.
pub fn observability_queries(request: &IntrospectRequest<'_>) -> Vec<MetadataQuery> {
    match request.dialect {
        Dialect::Pg => pg::observability_queries(request),
        Dialect::Mysql => mysql::observability_queries(request),
        Dialect::Sqlite => sqlite::observability_queries(request),
        Dialect::Duckdb => duckdb::observability_queries(request),
    }
}

/// Decode collected observability query results into an in-memory provider.
pub fn decode_observability(
    dialect: Dialect,
    results: &[(MetadataQueryKind, MetadataResultSet)],
) -> MetaResult<InMemoryObservability> {
    let mut obs = InMemoryObservability::new();
    match dialect {
        Dialect::Pg => pg::decode_observability(&mut obs, results)?,
        Dialect::Mysql => mysql::decode_observability(&mut obs, results)?,
        Dialect::Sqlite => sqlite::decode_observability(&mut obs, results)?,
        Dialect::Duckdb => duckdb::decode_observability(&mut obs, results)?,
    }
    Ok(obs)
}

/// Execute observability queries (skipping failed optional queries) and decode.
pub fn collect_observability(
    executor: &mut dyn MetadataExecutor,
    request: &IntrospectRequest<'_>,
) -> MetaResult<InMemoryObservability> {
    let mut results = Vec::new();
    for query in observability_queries(request) {
        match executor.query_metadata(&query) {
            Ok(result) => results.push((query.kind, result)),
            Err(_) if query.optional => {}
            Err(err) => return Err(err),
        }
    }
    decode_observability(request.dialect, &results)
}
