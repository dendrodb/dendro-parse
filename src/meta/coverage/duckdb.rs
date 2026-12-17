//! DuckDB comprehensive metadata + observability coverage.
//!
//! Supplements the core DuckDB introspection in [`crate::meta::unified`] with
//! catalog facts exposed by DuckDB's table functions (`duckdb_*()`), plus the
//! runtime observability surface that DuckDB can actually report from SQL.
//!
//! Boundaries / limitations (verified against DuckDB v2.0.1):
//! - DuckDB has no `duckdb_macros()` table function; SQL macros are exposed
//!   through `duckdb_functions()` with `function_type` = `macro` or
//!   `table_macro`.
//! - DuckDB has no `pragma_index_list` / `pragma_foreign_key_list` functions
//!   or table functions; `PRAGMA table_info`, `PRAGMA database_list` and
//!   `SHOW ALL TABLES` are kept as optional compatibility queries.
//! - `duckdb_indexes()` carries only catalog definitions (no runtime usage
//!   counters), so `runtime_index_stats` stays `false`; no index observations
//!   are fabricated.
//! - DuckDB does not expose `pg_stat_activity` / lock catalog views. Live
//!   session/lock/statement-stat/fingerprint observation stays unsupported
//!   (`sessions_activity`, `locks`, `query_feedback`, `statement_stats` false).
//! - `EXPLAIN ANALYZE` profiling is per-query, not a catalog query.  The
//!   capabilities advertise DuckDB's `EXPLAIN`/`EXPLAIN ANALYZE` JSON support
//!   (`explain_estimates`, `explain_analyze`, `execution_profiles` true), but
//!   the static catalog collector does not execute arbitrary query plans; a
//!   separate API is expected to run `EXPLAIN (ANALYZE, FORMAT JSON)` and
//!   decode `explain_key`/`explain_value` or the `physical_plan` /
//!   `analyzed_plan` JSON payloads.
//! - `duckdb_tables().estimated_size` is an optimizer estimate, not a live
//!   counter.  Relation observations carry `estimated_rows` and
//!   `duckdb.estimated_size`, while live runtime relation/index counters stay
//!   unavailable (`runtime_relation_stats` / `runtime_index_stats` false).
//! - `duckdb_live_query_metrics()`, `duckdb_connection_count()`,
//!   `duckdb_variables()` and `duckdb_profiling_settings()` are
//!   version-dependent and optional; when present their rows are exposed as
//!   `duckdb.*` server status/setting keys.
//! - No raw SQL text is collected into observability observations (catalog
//!   `sql` columns may appear in metadata snapshots, never in runtime
//!   observation fields).

use std::collections::BTreeMap;

use dendro_ir::meta::{
    insert_dialect_attr, CatalogObjectMetadata, ColumnDialectAttrs, ColumnMetadata,
    ConstraintDialectAttrs, ConstraintKind, ConstraintMetadata, DuckdbColumnAttrs,
    DuckdbConstraintAttrs, DuckdbIndexAttrs, DuckdbRelationAttrs, DuckdbRelationStatsAttrs,
    DuckdbSchemaAttrs, DuckdbTriggerAttrs, ExtensionMetadata, ForeignKeyMetadata,
    IndexColumnMetadata, IndexDialectAttrs, IndexMetadata, IndexMethod, MetaResult, MetaValue,
    MetadataSnapshot, Nullable, NullsOrder, ObjectName, ReferentialAction, RelationDialectAttrs,
    RelationKind, RelationMeta, RelationMetadata, RelationStatistics,
    RelationStatisticsDialectAttrs, RoutineKind, RoutineMetadata, SchemaDialectAttrs, SchemaMeta,
    SequenceMetadata, SortOrder, SqlType, TriggerDialectAttrs, TriggerMetadata, TypeMetadata,
    TypeObjectKind,
};
use dendro_ir::observe::{
    InMemoryObservability, ObservabilityCapabilities, RelationObservation,
};

use crate::meta::unified::{
    IntrospectRequest, MetadataQuery, MetadataQueryKind, MetadataResultSet,
};

const NS: &str = "duckdb";

// ---------------------------------------------------------------------------
// SQL / result helpers
// ---------------------------------------------------------------------------

fn quote_literal(s: &str) -> String {
    format!("'{}'", s.replace('\'', "''"))
}

fn and_eq(column: &str, value: Option<&str>) -> String {
    value
        .map(|v| format!(" AND {column} = {}", quote_literal(v)))
        .unwrap_or_default()
}

fn results_of<'a>(
    results: &'a [(MetadataQueryKind, MetadataResultSet)],
    kind: MetadataQueryKind,
) -> impl Iterator<Item = &'a MetadataResultSet> {
    results
        .iter()
        .filter(move |(k, _)| *k == kind)
        .map(|(_, rs)| rs)
}

fn prefixed_key(key: &str) -> String {
    let lower = key.to_ascii_lowercase();
    if lower.starts_with("duckdb.") {
        key.to_string()
    } else {
        format!("duckdb.{key}")
    }
}

fn insert_row_string_attrs(
    out: &mut BTreeMap<String, String>,
    rs: &MetadataResultSet,
    row: usize,
    skip: &[&str],
) {
    for (ci, column) in rs.columns.iter().enumerate() {
        if skip.iter().any(|s| s.eq_ignore_ascii_case(column)) {
            continue;
        }
        if let Some(Some(value)) = rs.rows.get(row).and_then(|r| r.get(ci)) {
            out.insert(prefixed_key(column), value.clone());
        }
    }
}

fn insert_source_attrs(
    out: &mut BTreeMap<String, MetaValue>,
    rs: &MetadataResultSet,
    row: usize,
    skip: &[&str],
) {
    for (ci, column) in rs.columns.iter().enumerate() {
        if skip.iter().any(|s| s.eq_ignore_ascii_case(column)) {
            continue;
        }
        let value = match rs
            .rows
            .get(row)
            .and_then(|r| r.get(ci))
            .and_then(|v| v.as_deref())
        {
            Some(text) => MetaValue::Text(text.to_string()),
            None => MetaValue::Null,
        };
        insert_dialect_attr(out, NS, column, value);
    }
}

fn row_source_attrs(
    rs: &MetadataResultSet,
    row: usize,
    skip: &[&str],
) -> BTreeMap<String, MetaValue> {
    let mut attrs = BTreeMap::new();
    insert_source_attrs(&mut attrs, rs, row, skip);
    attrs
}

fn add_row_attrs_to_object(
    object: &mut CatalogObjectMetadata,
    rs: &MetadataResultSet,
    row: usize,
    skip: &[&str],
) {
    for (ci, column) in rs.columns.iter().enumerate() {
        if skip.iter().any(|s| s.eq_ignore_ascii_case(column)) {
            continue;
        }
        let value = match rs
            .rows
            .get(row)
            .and_then(|r| r.get(ci))
            .and_then(|v| v.as_deref())
        {
            Some(text) => MetaValue::Text(text.to_string()),
            None => MetaValue::Null,
        };
        object.insert_attr(column, value);
    }
}

fn push_global_object(
    snapshot: &mut MetadataSnapshot,
    object: CatalogObjectMetadata,
    also_dialect_attributes: bool,
) {
    if also_dialect_attributes {
        snapshot.dialect_attributes.push(object.clone());
    }
    snapshot.catalog_objects.push(object);
}

fn catalog_matches(stored: &Option<String>, wanted: Option<&str>) -> bool {
    match (stored.as_deref(), wanted) {
        (_, None) => true,
        (Some(a), Some(b)) => a.eq_ignore_ascii_case(b),
        (None, Some(_)) => false,
    }
}

fn find_relation_idx(
    snapshot: &MetadataSnapshot,
    catalog: Option<&str>,
    schema: Option<&str>,
    name: &str,
) -> Option<usize> {
    snapshot.relations.iter().position(|rel| {
        rel.relation.name.name.eq_ignore_ascii_case(name)
            && catalog_matches(&rel.relation.name.catalog, catalog)
            && catalog_matches(&rel.relation.name.schema, schema)
    })
}

fn ensure_relation(
    snapshot: &mut MetadataSnapshot,
    catalog: Option<&str>,
    schema: Option<&str>,
    name: &str,
    kind: RelationKind,
) -> usize {
    if let Some(idx) = find_relation_idx(snapshot, catalog, schema, name) {
        return idx;
    }
    let idx = snapshot.relations.len();
    snapshot.relations.push(RelationMetadata {
        relation: RelationMeta {
            name: ObjectName {
                catalog: catalog.map(str::to_string),
                schema: schema.map(str::to_string),
                name: name.to_string(),
            },
            kind,
            ..Default::default()
        },
        columns: Vec::new(),
        constraints: Vec::new(),
        indexes: Vec::new(),
        triggers: Vec::new(),
        statistics: None,
        sources: Vec::new(),
        options: BTreeMap::new(),
    });
    idx
}

fn set_source(rel: &mut RelationMetadata) {
    let source = "introspect:duckdb".to_string();
    if !rel.sources.contains(&source) {
        rel.sources.push(source);
    }
}

fn push_unique(list: &mut Vec<String>, value: String) {
    if !value.is_empty() && !list.iter().any(|x| x.eq_ignore_ascii_case(&value)) {
        list.push(value);
    }
}

fn find_or_ensure_row_relation(
    snapshot: &mut MetadataSnapshot,
    rs: &MetadataResultSet,
    row: usize,
    table: &str,
) -> usize {
    let catalog = rs.nonempty(row, "database_name").or_else(|| rs.nonempty(row, "catalog_name"));
    let schema = rs.nonempty(row, "schema_name");
    ensure_relation(
        snapshot,
        catalog.as_deref(),
        schema.as_deref(),
        table,
        RelationKind::Table,
    )
}

// ---------------------------------------------------------------------------
// Type / text parsing helpers
// ---------------------------------------------------------------------------

fn split_top_level(input: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::new();
    let mut depth = 0usize;
    let mut quote: Option<char> = None;
    let mut chars = input.chars().peekable();
    while let Some(c) = chars.next() {
        if let Some(q) = quote {
            current.push(c);
            if c == q {
                if chars.peek() == Some(&q) {
                    current.push(chars.next().unwrap_or(q));
                } else {
                    quote = None;
                }
            }
            continue;
        }
        match c {
            '\'' | '"' => {
                quote = Some(c);
                current.push(c);
            }
            '(' | '[' | '{' => {
                depth += 1;
                current.push(c);
            }
            ')' | ']' | '}' => {
                depth = depth.saturating_sub(1);
                current.push(c);
            }
            ',' if depth == 0 => {
                out.push(current.trim().to_string());
                current.clear();
            }
            _ => current.push(c),
        }
    }
    if !current.trim().is_empty() {
        out.push(current.trim().to_string());
    }
    out.into_iter().filter(|s| !s.is_empty()).collect()
}

fn enum_values_from(inner: &str) -> Vec<String> {
    split_top_level(inner)
        .into_iter()
        .map(|item| {
            let trimmed = item.trim();
            let stripped = trimmed.strip_prefix('\'').unwrap_or(trimmed);
            let stripped = stripped.strip_suffix('\'').unwrap_or(stripped);
            stripped.replace("''", "'")
        })
        .collect()
}

fn parse_duckdb_type(raw: &str) -> SqlType {
    let t = raw.trim();
    if t.is_empty() {
        return SqlType::Other {
            raw: String::new(),
        };
    }
    let lower = t.to_ascii_lowercase();
    if lower.starts_with("enum(") && t.ends_with(')') {
        return SqlType::Enum {
            name: None,
            values: enum_values_from(&t[5..t.len() - 1]),
        };
    }
    if t.ends_with(']') {
        if let Some(open) = t.rfind('[') {
            let elem_raw = t[..open].trim();
            if !elem_raw.is_empty() {
                return SqlType::Array {
                    elem: Box::new(parse_duckdb_type(elem_raw)),
                };
            }
        }
    }
    if lower.starts_with("list(") && t.ends_with(')') {
        return SqlType::Array {
            elem: Box::new(parse_duckdb_type(t[5..t.len() - 1].trim())),
        };
    }
    if (lower.starts_with("decimal(") || lower.starts_with("numeric(")) && t.ends_with(')') {
        if let Some(open) = t.find('(') {
            let args = split_top_level(&t[open + 1..t.len() - 1]);
            let p = args.first().and_then(|s| s.trim().parse::<u8>().ok());
            let s = args.get(1).and_then(|s| s.trim().parse::<i8>().ok());
            return SqlType::Decimal { p, s };
        }
    }
    crate::meta::introspect::parse_sql_type(
        crate::meta::introspect::IntrospectDialect::Duckdb,
        t,
    )
}

fn enrich_type_attrs(extra: &mut BTreeMap<String, String>, raw: &str) {
    let t = raw.trim();
    let lower = t.to_ascii_lowercase();
    for kind in ["struct", "map", "union"] {
        let prefix = format!("{kind}(");
        if lower.starts_with(&prefix) && t.ends_with(')') {
            extra.insert("duckdb.type_kind".to_string(), kind.to_string());
            extra.insert(
                "duckdb.type_fields".to_string(),
                t[prefix.len()..t.len() - 1].trim().to_string(),
            );
        }
    }
    if lower.starts_with("enum(") && t.ends_with(')') {
        extra.insert("duckdb.type_kind".to_string(), "enum".to_string());
    }
    if t.ends_with(']') {
        if let Some(open) = t.rfind('[') {
            let inner = t[open + 1..t.len() - 1].trim();
            if !inner.is_empty() && inner.chars().all(|c| c.is_ascii_digit()) {
                extra.insert("duckdb.array_size".to_string(), inner.to_string());
            }
        }
    }
}

fn duckdb_constraint_kind(raw: &str) -> ConstraintKind {
    let upper = raw.trim().to_ascii_uppercase();
    if upper.contains("PRIMARY") {
        ConstraintKind::PrimaryKey
    } else if upper.contains("FOREIGN") {
        ConstraintKind::ForeignKey
    } else if upper.contains("UNIQUE") {
        ConstraintKind::Unique
    } else if upper.contains("CHECK") {
        ConstraintKind::Check
    } else if upper.contains("NOT NULL") {
        ConstraintKind::NotNull
    } else {
        ConstraintKind::Other { raw: raw.to_string() }
    }
}

fn extract_constraint_name(text: &str) -> Option<String> {
    let upper = text.to_ascii_uppercase();
    let pos = upper.find("CONSTRAINT ")?;
    let rest = &text[pos + "CONSTRAINT ".len()..];
    let name: String = rest
        .chars()
        .take_while(|c| !c.is_whitespace() && *c != '(' && *c != ',')
        .collect();
    if name.is_empty() {
        None
    } else {
        Some(name.trim_matches('"').to_string())
    }
}

fn split_qualified_name(raw: &str) -> (Option<String>, String) {
    let trimmed = raw.trim().trim_matches('"');
    if let Some((schema, name)) = trimmed.rsplit_once('.') {
        (
            Some(schema.trim_matches('"').to_string()),
            name.trim_matches('"').to_string(),
        )
    } else {
        (None, trimmed.to_string())
    }
}

fn parse_fk_text(text: &str) -> Option<ForeignKeyMetadata> {
    let upper = text.to_ascii_uppercase();
    let ref_pos = upper.find("REFERENCES")?;
    let rest = text[ref_pos + "REFERENCES".len()..].trim();
    let table_end = rest
        .find(|c: char| c.is_whitespace() || c == '(')
        .unwrap_or(rest.len());
    let raw_table = rest[..table_end].trim().trim_matches('"').trim_matches('`');
    let (schema, ref_name) = split_qualified_name(raw_table);
    let mut referenced_columns = Vec::new();
    if let Some(open) = rest.find('(') {
        if let Some(close) = rest[open + 1..].find(')') {
            referenced_columns = split_top_level(&rest[open + 1..open + 1 + close])
                .into_iter()
                .map(|s| s.trim().trim_matches('"').to_string())
                .filter(|s| !s.is_empty())
                .collect();
        }
    }
    Some(ForeignKeyMetadata {
        name: None,
        columns: Vec::new(),
        referenced_relation: ObjectName {
            catalog: None,
            schema,
            name: ref_name,
        },
        referenced_columns,
        on_update: ReferentialAction::NoAction,
        on_delete: ReferentialAction::NoAction,
        match_type: None,
        deferrable: false,
        initially_deferred: false,
    })
}

fn extract_where_clause(sql: &str) -> Option<String> {
    let upper = sql.to_ascii_uppercase();
    let pos = upper.rfind(" WHERE ")?;
    let rest = sql[pos + 7..].trim();
    if rest.is_empty() {
        None
    } else {
        Some(rest.to_string())
    }
}

fn parse_index_columns_from_sql(sql: &str) -> Vec<String> {
    let Some(open) = sql.find('(') else {
        return Vec::new();
    };
    let mut depth = 0usize;
    let mut close = None;
    for (i, ch) in sql[open..].char_indices() {
        match ch {
            '(' => depth += 1,
            ')' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    close = Some(open + i);
                    break;
                }
            }
            _ => {}
        }
    }
    let Some(close) = close else {
        return Vec::new();
    };
    split_top_level(&sql[open + 1..close])
        .into_iter()
        .map(|item| item.trim().trim_matches('"').to_string())
        .filter(|s| !s.is_empty())
        .collect()
}

fn extract_view_select(sql: &str) -> Option<String> {
    let upper = sql.to_ascii_uppercase();
    let pos = upper.find(" AS ")?;
    let rest = sql[pos + 4..].trim();
    if rest.is_empty() {
        None
    } else {
        Some(rest.to_string())
    }
}

// ---------------------------------------------------------------------------
// Supplemental catalog queries
// ---------------------------------------------------------------------------

pub fn supplemental_queries(request: &IntrospectRequest<'_>) -> Vec<MetadataQuery> {
    let cat = and_eq("database_name", request.catalog);
    let sch = and_eq("schema_name", request.schema);
    let tbl_rel = and_eq("table_name", request.relation);
    let view_rel = and_eq("view_name", request.relation);

    let mut out = Vec::new();

    // Databases, schemas, tables, views, columns, constraints and indexes.
    out.push(MetadataQuery::new(
        MetadataQueryKind::CatalogObjects,
        format!(
            "SELECT 'database' AS object_kind, * FROM duckdb_databases() \
             WHERE TRUE{cat} AND NOT internal ORDER BY database_name"
        ),
    ));
    out.push(MetadataQuery::new(
        MetadataQueryKind::CatalogObjects,
        format!(
            "SELECT 'schema' AS object_kind, * FROM duckdb_schemas() \
             WHERE TRUE{cat}{sch} AND database_name <> 'system' \
             ORDER BY database_name, schema_name"
        ),
    ));
    // Tables/views extra facts use the Relations kind without a `relation_name`
    // column so the core `decode_duckdb` loop skips them; the supplemental
    // decoder enriches the already-decoded relations by table_name/view_name.
    out.push(MetadataQuery::new(
        MetadataQueryKind::Relations,
        format!(
            "SELECT 'table' AS object_kind, * FROM duckdb_tables() \
             WHERE TRUE{cat}{sch}{tbl_rel} AND NOT internal \
             ORDER BY database_name, schema_name, table_name"
        ),
    ));
    out.push(MetadataQuery::new(
        MetadataQueryKind::Relations,
        format!(
            "SELECT 'view' AS object_kind, * FROM duckdb_views() \
             WHERE TRUE{cat}{sch}{view_rel} AND NOT internal \
             ORDER BY database_name, schema_name, view_name"
        ),
    ));
    out.push(MetadataQuery::new(
        MetadataQueryKind::CatalogObjects,
        format!(
            "SELECT 'column' AS object_kind, * FROM duckdb_columns() \
             WHERE TRUE{cat}{sch}{tbl_rel} AND NOT internal \
             ORDER BY database_name, schema_name, table_name, column_index"
        ),
    ));
    out.push(MetadataQuery::new(
        MetadataQueryKind::CatalogObjects,
        format!(
            "SELECT 'constraint' AS object_kind, * FROM duckdb_constraints() \
             WHERE TRUE{cat}{sch}{tbl_rel} \
             ORDER BY database_name, schema_name, table_name, constraint_index"
        ),
    ));
    out.push(MetadataQuery::new(
        MetadataQueryKind::CatalogObjects,
        format!(
            "SELECT 'index' AS object_kind, * FROM duckdb_indexes() \
             WHERE TRUE{cat}{sch}{tbl_rel} \
             ORDER BY database_name, schema_name, table_name, index_name"
        ),
    ));

    // Sequences, types and routines/macros (optional: catalog surface grew
    // across DuckDB releases).
    out.push(
        MetadataQuery::new(
            MetadataQueryKind::Sequences,
            format!(
                "SELECT * FROM duckdb_sequences() WHERE TRUE{cat}{sch} \
                 ORDER BY database_name, schema_name, sequence_name"
            ),
        )
        .optional(),
    );
    out.push(
        MetadataQuery::new(
            MetadataQueryKind::Types,
            format!(
                "SELECT * FROM duckdb_types() WHERE TRUE{cat}{sch} AND NOT internal \
                 ORDER BY database_name, schema_name, type_name"
            ),
        )
        .optional(),
    );
    out.push(
        MetadataQuery::new(
            MetadataQueryKind::Routines,
            format!(
                "SELECT * FROM duckdb_functions() WHERE TRUE{cat}{sch} AND NOT internal \
                 ORDER BY database_name, schema_name, function_name, function_type"
            ),
        )
        .optional(),
    );
    out.push(
        MetadataQuery::new(
            MetadataQueryKind::Triggers,
            format!(
                "SELECT * FROM duckdb_triggers() WHERE TRUE{cat}{sch}{tbl_rel} \
                 ORDER BY database_name, schema_name, table_name, trigger_name"
            ),
        )
        .optional(),
    );
    out.push(
        MetadataQuery::new(
            MetadataQueryKind::Extensions,
            "SELECT * FROM duckdb_extensions() ORDER BY extension_name".to_string(),
        )
        .optional(),
    );

    // Dialect-wide catalog/settings facts.  These are decoded into
    // CatalogObjectMetadata and mirrored into `dialect_attributes`.
    out.push(
        MetadataQuery::new(
            MetadataQueryKind::CatalogObjects,
            "SELECT 'setting' AS object_kind, * FROM duckdb_settings() ORDER BY name".to_string(),
        )
        .optional(),
    );
    out.push(
        MetadataQuery::new(
            MetadataQueryKind::CatalogObjects,
            "SELECT 'keyword' AS object_kind, * FROM duckdb_keywords() ORDER BY keyword_name"
                .to_string(),
        )
        .optional(),
    );
    out.push(
        MetadataQuery::new(
            MetadataQueryKind::CatalogObjects,
            "SELECT 'optimizer' AS object_kind, * FROM duckdb_optimizers() ORDER BY name"
                .to_string(),
        )
        .optional(),
    );
    out.push(
        MetadataQuery::new(
            MetadataQueryKind::CatalogObjects,
            "SELECT 'memory' AS object_kind, * FROM duckdb_memory() ORDER BY tag".to_string(),
        )
        .optional(),
    );
    out.push(
        MetadataQuery::new(
            MetadataQueryKind::CatalogObjects,
            "SELECT 'temporary_file' AS object_kind, * FROM duckdb_temporary_files()"
                .to_string(),
        )
        .optional(),
    );

    // Compatibility queries: DuckDB does not implement pragma index_list /
    // foreign_key_list, so only the existing pragma/SHOW forms are included.
    out.push(
        MetadataQuery::new(
            MetadataQueryKind::CatalogObjects,
            "PRAGMA database_list".to_string(),
        )
        .optional(),
    );
    if let Some(relation) = request.relation {
        let qualified = match request.schema {
            Some(schema) => format!("{schema}.{relation}"),
            None => relation.to_string(),
        };
        out.push(
            MetadataQuery::new(
                MetadataQueryKind::CatalogObjects,
                format!(
                    "SELECT 'table_info' AS object_kind, {} AS relation_name, \
                     * FROM pragma_table_info({})",
                    quote_literal(&qualified),
                    quote_literal(&qualified)
                ),
            )
            .optional(),
        );
    }
    out.push(
        MetadataQuery::new(
            MetadataQueryKind::CatalogObjects,
            "SHOW ALL TABLES".to_string(),
        )
        .optional(),
    );

    out
}

// ---------------------------------------------------------------------------
// Supplemental catalog decoding
// ---------------------------------------------------------------------------

pub fn decode_supplemental(
    snapshot: &mut MetadataSnapshot,
    results: &[(MetadataQueryKind, MetadataResultSet)],
) -> MetaResult<()> {
    for rs in results_of(results, MetadataQueryKind::Relations) {
        decode_relation_extras(snapshot, rs);
    }
    for rs in results_of(results, MetadataQueryKind::CatalogObjects) {
        decode_catalog_objects(snapshot, rs);
    }
    for rs in results_of(results, MetadataQueryKind::Sequences) {
        decode_sequences(snapshot, rs);
    }
    for rs in results_of(results, MetadataQueryKind::Types) {
        decode_types(snapshot, rs);
    }
    for rs in results_of(results, MetadataQueryKind::Routines) {
        decode_routines(snapshot, rs);
    }
    for rs in results_of(results, MetadataQueryKind::Extensions) {
        decode_extensions(snapshot, rs);
    }
    for rs in results_of(results, MetadataQueryKind::Triggers) {
        decode_triggers(snapshot, rs);
    }
    Ok(())
}

fn decode_relation_extras(snapshot: &mut MetadataSnapshot, rs: &MetadataResultSet) {
    if rs.column_index("object_kind").is_none() {
        return;
    }
    for row in 0..rs.rows.len() {
        let kind = rs
            .cell(row, "object_kind")
            .unwrap_or("")
            .trim()
            .to_ascii_lowercase();
        match kind.as_str() {
            "table" => {
                let Some(name) = rs
                    .nonempty(row, "table_name")
                    .or_else(|| rs.nonempty(row, "relation_name"))
                else {
                    continue;
                };
                let catalog = rs
                    .nonempty(row, "database_name")
                    .or_else(|| rs.nonempty(row, "catalog_name"));
                let schema = rs.nonempty(row, "schema_name");
                let temporary = rs.boolish(row, "temporary").unwrap_or(false);
                let initial_kind = if temporary {
                    RelationKind::TemporaryTable
                } else {
                    RelationKind::Table
                };
                let idx = ensure_relation(
                    snapshot,
                    catalog.as_deref(),
                    schema.as_deref(),
                    &name,
                    initial_kind,
                );
                let rel = &mut snapshot.relations[idx];
                if temporary && matches!(rel.relation.kind, RelationKind::Table) {
                    rel.relation.kind = RelationKind::TemporaryTable;
                }
                if let Some(comment) = rs.nonempty(row, "comment") {
                    rel.relation.comment = Some(comment);
                }
                let sql = rs
                    .nonempty(row, "sql")
                    .or_else(|| rs.nonempty(row, "create_sql"));
                let internal = rs.boolish(row, "internal");
                match &mut rel.relation.dialect {
                    Some(RelationDialectAttrs::Duckdb(attrs)) => {
                        if sql.is_some() {
                            attrs.sql = sql.clone();
                        }
                        if internal.is_some() {
                            attrs.internal = internal;
                        }
                    }
                    _ => {
                        rel.relation.dialect =
                            Some(RelationDialectAttrs::Duckdb(DuckdbRelationAttrs {
                                sql: sql.clone(),
                                internal,
                            }));
                    }
                }
                if let Some(estimated) = rs.u64(row, "estimated_size") {
                    rel.relation.row_count_estimate = Some(estimated);
                    let stats = rel
                        .statistics
                        .get_or_insert_with(RelationStatistics::default);
                    stats.row_count = stats.row_count.or(Some(estimated));
                    stats.dialect = Some(RelationStatisticsDialectAttrs::Duckdb(
                        DuckdbRelationStatsAttrs {
                            estimated_size: Some(estimated),
                        },
                    ));
                }
                insert_row_string_attrs(
                    &mut rel.relation.options,
                    rs,
                    row,
                    &["object_kind"],
                );
                insert_row_string_attrs(&mut rel.options, rs, row, &["object_kind"]);
                set_source(rel);
            }
            "view" => {
                let Some(name) = rs
                    .nonempty(row, "view_name")
                    .or_else(|| rs.nonempty(row, "relation_name"))
                else {
                    continue;
                };
                let catalog = rs
                    .nonempty(row, "database_name")
                    .or_else(|| rs.nonempty(row, "catalog_name"));
                let schema = rs.nonempty(row, "schema_name");
                let idx = ensure_relation(
                    snapshot,
                    catalog.as_deref(),
                    schema.as_deref(),
                    &name,
                    RelationKind::View,
                );
                let rel = &mut snapshot.relations[idx];
                if let Some(comment) = rs.nonempty(row, "comment") {
                    rel.relation.comment = Some(comment);
                }
                let sql = rs
                    .nonempty(row, "sql")
                    .or_else(|| rs.nonempty(row, "create_sql"));
                if rel.relation.view_definition.is_none() {
                    if let Some(sql) = &sql {
                        rel.relation.view_definition =
                            extract_view_select(sql).or_else(|| Some(sql.clone()));
                    }
                }
                let internal = rs.boolish(row, "internal");
                match &mut rel.relation.dialect {
                    Some(RelationDialectAttrs::Duckdb(attrs)) => {
                        if sql.is_some() {
                            attrs.sql = sql.clone();
                        }
                        if internal.is_some() {
                            attrs.internal = internal;
                        }
                    }
                    _ => {
                        rel.relation.dialect =
                            Some(RelationDialectAttrs::Duckdb(DuckdbRelationAttrs {
                                sql: sql.clone(),
                                internal,
                            }));
                    }
                }
                insert_row_string_attrs(
                    &mut rel.relation.options,
                    rs,
                    row,
                    &["object_kind"],
                );
                insert_row_string_attrs(&mut rel.options, rs, row, &["object_kind"]);
                set_source(rel);
            }
            _ => {}
        }
    }
}

fn detect_catalog_kind(rs: &MetadataResultSet) -> String {
    let has = |name: &str| rs.column_index(name).is_some();
    if has("database") && has("schema") && has("column_names") {
        "show_all_tables".to_string()
    } else if has("seq") && has("name") && has("file") {
        "database_list".to_string()
    } else if has("cid") && has("name") && has("type") && has("pk") {
        "table_info".to_string()
    } else if has("tag") && has("memory_usage_bytes") {
        "memory".to_string()
    } else if has("path") && has("size") && !has("name") {
        "temporary_file".to_string()
    } else if has("database_name") && has("type") {
        "database".to_string()
    } else if has("name") && has("value") && has("scope") {
        "setting".to_string()
    } else if has("keyword_name") {
        "keyword".to_string()
    } else if has("extension_name") {
        "extension".to_string()
    } else if has("function_name") {
        "function".to_string()
    } else if has("type_name") {
        "type".to_string()
    } else if has("sequence_name") {
        "sequence".to_string()
    } else if has("index_name") {
        "index".to_string()
    } else if has("column_name") {
        "column".to_string()
    } else if has("constraint_type") {
        "constraint".to_string()
    } else if has("table_name") {
        "table".to_string()
    } else if has("view_name") {
        "view".to_string()
    } else {
        String::new()
    }
}

fn decode_catalog_objects(snapshot: &mut MetadataSnapshot, rs: &MetadataResultSet) {
    let marker = rs.column_index("object_kind").is_some();
    for row in 0..rs.rows.len() {
        let kind = if marker {
            let raw = rs.cell(row, "object_kind").unwrap_or("").trim();
            if raw.is_empty() {
                detect_catalog_kind(rs)
            } else {
                raw.to_ascii_lowercase()
            }
        } else {
            detect_catalog_kind(rs)
        };
        match kind.as_str() {
            "database" => decode_database_object(snapshot, rs, row),
            "schema" => decode_schema_extra(snapshot, rs, row),
            "column" => decode_column_extra(snapshot, rs, row),
            "constraint" => decode_constraint_extra(snapshot, rs, row),
            "index" => decode_index_extra(snapshot, rs, row),
            "setting" | "keyword" | "optimizer" | "memory" | "temporary_file" => {
                decode_global_object(snapshot, rs, row, &kind)
            }
            "database_list" => decode_database_list_object(snapshot, rs, row),
            "table_info" => decode_table_info_object(snapshot, rs, row),
            "show_all_tables" => decode_show_all_tables_object(snapshot, rs, row),
            other => decode_generic_object(
                snapshot,
                rs,
                row,
                if other.is_empty() {
                    "catalog_object"
                } else {
                    other
                },
            ),
        }
    }
}

fn decode_database_object(snapshot: &mut MetadataSnapshot, rs: &MetadataResultSet, row: usize) {
    let name = rs
        .nonempty(row, "database_name")
        .or_else(|| rs.nonempty(row, "name"))
        .unwrap_or_else(|| "database".to_string());
    let mut object = CatalogObjectMetadata {
        namespace: NS.to_string(),
        kind: "database".to_string(),
        name: ObjectName::simple(name),
        parent: None,
        definition: None,
        attributes: BTreeMap::new(),
    };
    add_row_attrs_to_object(&mut object, rs, row, &["object_kind"]);
    push_global_object(snapshot, object, true);
}

fn decode_global_object(
    snapshot: &mut MetadataSnapshot,
    rs: &MetadataResultSet,
    row: usize,
    kind: &str,
) {
    let name = match kind {
        "setting" => rs
            .nonempty(row, "name")
            .or_else(|| rs.nonempty(row, "setting_name")),
        "keyword" => rs
            .nonempty(row, "keyword_name")
            .or_else(|| rs.nonempty(row, "name")),
        "optimizer" => rs.nonempty(row, "name"),
        "memory" => rs
            .nonempty(row, "tag")
            .or_else(|| rs.nonempty(row, "name")),
        "temporary_file" => rs
            .nonempty(row, "path")
            .or_else(|| rs.nonempty(row, "name"))
            .or_else(|| Some(format!("temp_file_{row}"))),
        _ => rs.nonempty(row, "name"),
    }
    .unwrap_or_else(|| format!("{kind}_{row}"));
    let mut object = CatalogObjectMetadata {
        namespace: NS.to_string(),
        kind: kind.to_string(),
        name: ObjectName::simple(name),
        parent: None,
        definition: None,
        attributes: BTreeMap::new(),
    };
    add_row_attrs_to_object(&mut object, rs, row, &["object_kind"]);
    push_global_object(snapshot, object, true);
}

fn decode_database_list_object(
    snapshot: &mut MetadataSnapshot,
    rs: &MetadataResultSet,
    row: usize,
) {
    let name = rs
        .nonempty(row, "name")
        .unwrap_or_else(|| format!("database_{row}"));
    let mut object = CatalogObjectMetadata {
        namespace: NS.to_string(),
        kind: "database_list".to_string(),
        name: ObjectName::simple(name),
        parent: None,
        definition: rs.nonempty(row, "file"),
        attributes: BTreeMap::new(),
    };
    add_row_attrs_to_object(&mut object, rs, row, &["object_kind"]);
    push_global_object(snapshot, object, true);
}

fn decode_table_info_object(
    snapshot: &mut MetadataSnapshot,
    rs: &MetadataResultSet,
    row: usize,
) {
    let relation = rs.nonempty(row, "relation_name");
    let column = rs
        .nonempty(row, "name")
        .or_else(|| rs.nonempty(row, "column_name"));
    let name = match (&relation, &column) {
        (Some(rel), Some(col)) => ObjectName::simple(format!("{rel}.{col}")),
        (Some(rel), None) => ObjectName::simple(rel.clone()),
        (None, Some(col)) => ObjectName::simple(col.clone()),
        (None, None) => ObjectName::simple(format!("column_{row}")),
    };
    let parent = relation.map(ObjectName::simple);
    let mut object = CatalogObjectMetadata {
        namespace: NS.to_string(),
        kind: "table_info".to_string(),
        name,
        parent,
        definition: None,
        attributes: BTreeMap::new(),
    };
    add_row_attrs_to_object(&mut object, rs, row, &["object_kind"]);
    push_global_object(snapshot, object, false);
}

fn decode_show_all_tables_object(
    snapshot: &mut MetadataSnapshot,
    rs: &MetadataResultSet,
    row: usize,
) {
    let name = ObjectName {
        catalog: rs.nonempty(row, "database"),
        schema: rs.nonempty(row, "schema"),
        name: rs
            .nonempty(row, "name")
            .unwrap_or_else(|| format!("table_{row}")),
    };
    let mut object = CatalogObjectMetadata {
        namespace: NS.to_string(),
        kind: "show_all_tables".to_string(),
        name,
        parent: None,
        definition: None,
        attributes: BTreeMap::new(),
    };
    add_row_attrs_to_object(&mut object, rs, row, &["object_kind"]);
    push_global_object(snapshot, object, false);
}

fn decode_generic_object(
    snapshot: &mut MetadataSnapshot,
    rs: &MetadataResultSet,
    row: usize,
    kind: &str,
) {
    let name = rs
        .nonempty(row, "name")
        .or_else(|| rs.nonempty(row, "table_name"))
        .or_else(|| rs.nonempty(row, "view_name"))
        .or_else(|| rs.nonempty(row, "sequence_name"))
        .or_else(|| rs.nonempty(row, "type_name"))
        .or_else(|| rs.nonempty(row, "function_name"))
        .or_else(|| rs.nonempty(row, "index_name"))
        .or_else(|| rs.nonempty(row, "extension_name"))
        .or_else(|| rs.nonempty(row, "keyword_name"))
        .or_else(|| rs.nonempty(row, "tag"))
        .or_else(|| rs.nonempty(row, "path"))
        .unwrap_or_else(|| format!("{kind}_{row}"));
    let mut object = CatalogObjectMetadata {
        namespace: NS.to_string(),
        kind: kind.to_string(),
        name: ObjectName::simple(name),
        parent: None,
        definition: None,
        attributes: BTreeMap::new(),
    };
    add_row_attrs_to_object(&mut object, rs, row, &["object_kind"]);
    push_global_object(snapshot, object, false);
}

fn decode_schema_extra(snapshot: &mut MetadataSnapshot, rs: &MetadataResultSet, row: usize) {
    let Some(name) = rs
        .nonempty(row, "schema_name")
        .or_else(|| rs.nonempty(row, "name"))
    else {
        return;
    };
    let catalog = rs
        .nonempty(row, "database_name")
        .or_else(|| rs.nonempty(row, "catalog_name"));
    let idx = snapshot
        .schemas
        .iter()
        .position(|s| s.name.eq_ignore_ascii_case(&name) && catalog_matches(&s.catalog, catalog.as_deref()));
    let idx = match idx {
        Some(idx) => idx,
        None => {
            let idx = snapshot.schemas.len();
            let internal = rs.boolish(row, "internal").unwrap_or(false);
            snapshot.schemas.push(SchemaMeta {
                catalog: catalog.clone(),
                name: name.clone(),
                is_system: internal
                    || name.eq_ignore_ascii_case("information_schema")
                    || name.eq_ignore_ascii_case("pg_catalog"),
                ..Default::default()
            });
            idx
        }
    };
    let schema = &mut snapshot.schemas[idx];
    if let Some(internal) = rs.boolish(row, "internal") {
        if internal {
            schema.is_system = true;
        }
    }
    if let Some(comment) = rs.nonempty(row, "comment") {
        schema.comment = Some(comment);
    }
    let sql = rs
        .nonempty(row, "sql")
        .or_else(|| rs.nonempty(row, "schema_sql"));
    match &mut schema.dialect {
        Some(SchemaDialectAttrs::Duckdb(attrs)) => {
            if sql.is_some() {
                attrs.sql = sql.clone();
            }
        }
        _ => {
            schema.dialect = Some(SchemaDialectAttrs::Duckdb(DuckdbSchemaAttrs { sql }));
        }
    }
    insert_row_string_attrs(&mut schema.options, rs, row, &["object_kind"]);
}

fn decode_column_extra(snapshot: &mut MetadataSnapshot, rs: &MetadataResultSet, row: usize) {
    let Some(table) = rs.nonempty(row, "table_name") else {
        return;
    };
    let Some(name) = rs
        .nonempty(row, "column_name")
        .or_else(|| rs.nonempty(row, "name"))
    else {
        return;
    };
    let rel_idx = find_or_ensure_row_relation(snapshot, rs, row, &table);
    let raw_type = rs.text(row, "data_type").unwrap_or_default();
    let parsed_type = parse_duckdb_type(&raw_type);
    let nullable = match rs.boolish(row, "is_nullable") {
        Some(true) => Nullable::Yes,
        Some(false) => Nullable::No,
        None => Nullable::Unknown,
    };
    let generated = rs.boolish(row, "is_generated").unwrap_or(false);
    let generation_expression = rs.nonempty(row, "generation_expression");
    let internal = rs.boolish(row, "internal");
    let comment = rs.nonempty(row, "comment");
    let default = rs.nonempty(row, "column_default");
    let mut extra = BTreeMap::new();
    insert_row_string_attrs(&mut extra, rs, row, &["object_kind"]);
    enrich_type_attrs(&mut extra, &raw_type);

    let existing = snapshot.relations[rel_idx]
        .columns
        .iter()
        .position(|c| c.name.eq_ignore_ascii_case(&name));
    let ordinal = rs
        .u64(row, "column_index")
        .or_else(|| rs.u64(row, "ordinal"))
        .map(|value| value.saturating_sub(1) as u32);
    let rel = &mut snapshot.relations[rel_idx];
    if let Some(col_idx) = existing {
        let col = &mut rel.columns[col_idx];
        if let Some(ordinal) = ordinal {
            col.ordinal = ordinal;
        }
        if !raw_type.is_empty() {
            col.raw_type = raw_type.clone();
            col.data_type = parsed_type;
        }
        col.nullable = nullable;
        if default.is_some() {
            col.default = default;
        }
        if comment.is_some() {
            col.comment = comment;
        }
        if rs.boolish(row, "is_generated").is_some() {
            col.generated = generated;
        }
        if generation_expression.is_some() {
            col.generation_expression = generation_expression;
        }
        if internal.is_some() {
            col.dialect = Some(ColumnDialectAttrs::Duckdb(DuckdbColumnAttrs {
                internal,
            }));
        }
        for (key, value) in extra {
            col.extra.insert(key, value);
        }
    } else {
        rel.columns.push(ColumnMetadata {
            name,
            ordinal: ordinal.unwrap_or(0),
            data_type: parsed_type,
            raw_type,
            nullable,
            default,
            generated,
            generation_expression,
            identity: None,
            auto_increment: false,
            collation: None,
            charset: None,
            comment,
            hidden: false,
            primary_key: false,
            dialect: Some(ColumnDialectAttrs::Duckdb(DuckdbColumnAttrs {
                internal,
            })),
            extra,
        });
    }
    set_source(rel);
}

fn decode_constraint_extra(snapshot: &mut MetadataSnapshot, rs: &MetadataResultSet, row: usize) {
    let Some(table) = rs.nonempty(row, "table_name") else {
        return;
    };
    let rel_idx = find_or_ensure_row_relation(snapshot, rs, row, &table);
    let kind_raw = rs.text(row, "constraint_type").unwrap_or_default();
    let kind = duckdb_constraint_kind(&kind_raw);
    let con_text = rs.nonempty(row, "constraint_text").unwrap_or_default();
    let con_index = rs.u64(row, "constraint_index");
    let con_name =
        rs.nonempty(row, "constraint_name").or_else(|| extract_constraint_name(&con_text));

    let mut cols = rs.list(row, "constraint_column_names");
    if cols.is_empty() {
        let indexes: Vec<usize> = rs
            .list(row, "constraint_column_indexes")
            .iter()
            .filter_map(|s| s.parse::<usize>().ok())
            .collect();
        cols = indexes
            .into_iter()
            .filter_map(|i| {
                snapshot.relations[rel_idx]
                    .columns
                    .get(i)
                    .map(|c| c.name.clone())
            })
            .collect();
    }

    let referenced = if matches!(&kind, ConstraintKind::ForeignKey) {
        if let Some(ref_table) = rs.nonempty(row, "referenced_table") {
            let (ref_schema, ref_name) = split_qualified_name(&ref_table);
            let rel_schema = snapshot.relations[rel_idx].relation.name.schema.clone();
            let rel_catalog = snapshot.relations[rel_idx].relation.name.catalog.clone();
            Some(ForeignKeyMetadata {
                name: con_name.clone(),
                columns: cols.clone(),
                referenced_relation: ObjectName {
                    catalog: rel_catalog,
                    schema: ref_schema.or(rel_schema),
                    name: ref_name,
                },
                referenced_columns: rs.list(row, "referenced_column_names"),
                on_update: ReferentialAction::NoAction,
                on_delete: ReferentialAction::NoAction,
                match_type: None,
                deferrable: false,
                initially_deferred: false,
            })
        } else {
            parse_fk_text(&con_text)
        }
    } else {
        None
    };

    let expression = match &kind {
        ConstraintKind::Check | ConstraintKind::Other { .. } => rs
            .nonempty(row, "expression")
            .or_else(|| (!con_text.is_empty()).then(|| con_text.clone())),
        _ => None,
    };

    if matches!(&kind, ConstraintKind::PrimaryKey) {
        for col in &cols {
            if let Some(ci) = snapshot.relations[rel_idx]
                .columns
                .iter()
                .position(|c| c.name.eq_ignore_ascii_case(col))
            {
                snapshot.relations[rel_idx].columns[ci].primary_key = true;
            }
        }
    }

    let existing = snapshot.relations[rel_idx]
        .constraints
        .iter()
        .position(|c| {
            if let Some(ci) = con_index {
                if let Some(ConstraintDialectAttrs::Duckdb(attrs)) = &c.dialect {
                    if attrs.constraint_index == Some(ci) && c.kind == kind {
                        return true;
                    }
                }
            }
            if let (Some(expected), Some(actual)) = (con_name.as_deref(), c.name.as_deref()) {
                if expected.eq_ignore_ascii_case(actual) && c.kind == kind {
                    return true;
                }
            }
            if !con_text.is_empty() {
                if let Some(ConstraintDialectAttrs::Duckdb(attrs)) = &c.dialect {
                    if attrs.constraint_text.as_deref() == Some(con_text.as_str())
                        && c.kind == kind
                    {
                        return true;
                    }
                }
            }
            false
        });

    let mut options = BTreeMap::new();
    insert_row_string_attrs(&mut options, rs, row, &["object_kind"]);

    let pos = if let Some(pos) = existing {
        pos
    } else {
        let pos = snapshot.relations[rel_idx].constraints.len();
        snapshot.relations[rel_idx]
            .constraints
            .push(ConstraintMetadata {
                name: con_name.clone(),
                kind: kind.clone(),
                columns: Vec::new(),
                referenced: None,
                expression: None,
                deferrable: false,
                initially_deferred: false,
                enforced: Some(true),
                validated: Some(true),
                comment: rs.nonempty(row, "comment"),
                dialect: Some(ConstraintDialectAttrs::Duckdb(DuckdbConstraintAttrs {
                    constraint_index: con_index,
                    constraint_text: (!con_text.is_empty()).then(|| con_text.clone()),
                })),
                options: BTreeMap::new(),
            });
        pos
    };

    let rel = &mut snapshot.relations[rel_idx];
    let con = &mut rel.constraints[pos];
    if con.name.is_none() {
        con.name = con_name;
    }
    for col in cols {
        push_unique(&mut con.columns, col);
    }
    if let Some(fk) = referenced {
        match con.referenced.as_mut() {
            Some(existing) => {
                if existing.referenced_relation.name.eq_ignore_ascii_case(&fk.referenced_relation.name)
                {
                    if existing.referenced_relation.schema.is_none() {
                        existing.referenced_relation.schema = fk.referenced_relation.schema;
                    }
                    if existing.referenced_relation.catalog.is_none() {
                        existing.referenced_relation.catalog = fk.referenced_relation.catalog;
                    }
                } else {
                    existing.referenced_relation = fk.referenced_relation;
                }
                for col in fk.columns {
                    push_unique(&mut existing.columns, col);
                }
                for col in fk.referenced_columns {
                    push_unique(&mut existing.referenced_columns, col);
                }
                if existing.name.is_none() {
                    existing.name = fk.name;
                }
            }
            None => con.referenced = Some(fk),
        }
    }
    if let Some(expr) = expression {
        con.expression = Some(expr);
    }
    if con.dialect.is_none() {
        con.dialect = Some(ConstraintDialectAttrs::Duckdb(DuckdbConstraintAttrs {
            constraint_index: con_index,
            constraint_text: (!con_text.is_empty()).then(|| con_text.clone()),
        }));
    } else if let Some(ConstraintDialectAttrs::Duckdb(attrs)) = &mut con.dialect {
        if attrs.constraint_index.is_none() {
            attrs.constraint_index = con_index;
        }
        if attrs.constraint_text.is_none() && !con_text.is_empty() {
            attrs.constraint_text = Some(con_text);
        }
    }
    for (key, value) in options {
        con.options.insert(key, value);
    }
    set_source(&mut snapshot.relations[rel_idx]);
}

fn decode_index_extra(snapshot: &mut MetadataSnapshot, rs: &MetadataResultSet, row: usize) {
    let Some(table) = rs.nonempty(row, "table_name") else {
        return;
    };
    let Some(name) = rs.nonempty(row, "index_name") else {
        return;
    };
    let rel_idx = find_or_ensure_row_relation(snapshot, rs, row, &table);
    let sql = rs.nonempty(row, "sql");
    let is_unique = rs.boolish(row, "is_unique");
    let is_primary = rs.boolish(row, "is_primary");
    let comment = rs.nonempty(row, "comment");
    let dialect_attrs = DuckdbIndexAttrs {
        database_oid: rs.u64(row, "database_oid"),
        schema_oid: rs.u64(row, "schema_oid"),
        table_oid: rs.u64(row, "table_oid"),
        index_oid: rs.u64(row, "index_oid"),
    };
    let mut options = BTreeMap::new();
    insert_row_string_attrs(&mut options, rs, row, &["object_kind"]);

    let mut expressions = rs.list(row, "expressions");
    if expressions.is_empty() {
        expressions = sql
            .as_deref()
            .map(parse_index_columns_from_sql)
            .unwrap_or_default();
    }
    let column_names: Vec<String> = snapshot.relations[rel_idx]
        .columns
        .iter()
        .map(|c| c.name.clone())
        .collect();
    let existing = snapshot.relations[rel_idx]
        .indexes
        .iter()
        .position(|idx| idx.name.eq_ignore_ascii_case(&name));
    if let Some(pos) = existing {
        let rel = &mut snapshot.relations[rel_idx];
        let index = &mut rel.indexes[pos];
        if index.comment.is_none() {
            index.comment = comment;
        }
        if index.definition.is_none() {
            index.definition = sql.clone();
        }
        if sql.is_some() {
            index.method = duckdb_index_method(sql.as_deref());
        }
        if index.columns.is_empty() && !expressions.is_empty() {
            index.columns = build_index_columns(expressions, &column_names);
        }
        if let Some(unique) = is_unique {
            index.unique = unique;
        }
        if let Some(primary) = is_primary {
            index.primary = primary;
        }
        match &mut index.dialect {
            Some(IndexDialectAttrs::Duckdb(attrs)) => {
                attrs.database_oid = attrs.database_oid.or(dialect_attrs.database_oid);
                attrs.schema_oid = attrs.schema_oid.or(dialect_attrs.schema_oid);
                attrs.table_oid = attrs.table_oid.or(dialect_attrs.table_oid);
                attrs.index_oid = attrs.index_oid.or(dialect_attrs.index_oid);
            }
            _ => index.dialect = Some(IndexDialectAttrs::Duckdb(dialect_attrs)),
        }
        for (key, value) in options {
            index.options.insert(key, value);
        }
    } else {
        let relation_name = snapshot.relations[rel_idx].relation.name.clone();
        let columns = build_index_columns(expressions, &column_names);
        let predicate = sql.as_deref().and_then(extract_where_clause);
        snapshot.relations[rel_idx].indexes.push(IndexMetadata {
            name,
            relation: relation_name,
            method: duckdb_index_method(sql.as_deref()),
            unique: is_unique.unwrap_or(false),
            primary: is_primary.unwrap_or(false),
            columns,
            include_columns: Vec::new(),
            predicate,
            tablespace: None,
            comment,
            valid: true,
            ready: true,
            origin: None,
            definition: sql,
            dialect: Some(IndexDialectAttrs::Duckdb(dialect_attrs)),
            options,
        });
    }
    set_source(&mut snapshot.relations[rel_idx]);
}

fn decode_sequences(snapshot: &mut MetadataSnapshot, rs: &MetadataResultSet) {
    for row in 0..rs.rows.len() {
        let Some(name) = rs
            .nonempty(row, "sequence_name")
            .or_else(|| rs.nonempty(row, "name"))
        else {
            continue;
        };
        let raw_type = rs
            .nonempty(row, "data_type")
            .or_else(|| rs.nonempty(row, "type"))
            .unwrap_or_else(|| "BIGINT".to_string());
        let data_type = parse_duckdb_type(&raw_type);
        let dialect_attrs = row_source_attrs(rs, row, &[]);
        snapshot.sequences.push(SequenceMetadata {
            name: ObjectName {
                catalog: rs.nonempty(row, "database_name"),
                schema: rs.nonempty(row, "schema_name"),
                name,
            },
            data_type,
            raw_type,
            start: rs
                .i64(row, "start_value")
                .or_else(|| rs.i64(row, "start")),
            increment: rs
                .i64(row, "increment_by")
                .or_else(|| rs.i64(row, "increment")),
            min: rs.i64(row, "min_value"),
            max: rs.i64(row, "max_value"),
            cache: rs
                .i64(row, "cache_size")
                .or_else(|| rs.i64(row, "cache")),
            cycle: rs.boolish(row, "cycle").unwrap_or(false),
            owned_by: None,
            comment: rs.nonempty(row, "comment"),
            dialect_attrs,
        });
    }
}

fn decode_types(snapshot: &mut MetadataSnapshot, rs: &MetadataResultSet) {
    for row in 0..rs.rows.len() {
        let Some(type_name) = rs
            .nonempty(row, "type_name")
            .or_else(|| rs.nonempty(row, "name"))
        else {
            continue;
        };
        let logical_type = rs.text(row, "logical_type").unwrap_or_default();
        let type_category = rs.text(row, "type_category").unwrap_or_default();
        let mut enum_values = rs.list(row, "labels");
        if enum_values.is_empty() {
            let lower = logical_type.to_ascii_lowercase();
            if lower.starts_with("enum(") && logical_type.ends_with(')') {
                enum_values = enum_values_from(&logical_type[5..logical_type.len() - 1]);
            }
        }
        let upper_logical = logical_type.to_ascii_uppercase();
        let upper_category = type_category.to_ascii_uppercase();
        let kind = if upper_logical == "ENUM" || !enum_values.is_empty() {
            TypeObjectKind::Enum
        } else if matches!(
            upper_logical.as_str(),
            "STRUCT" | "LIST" | "MAP" | "UNION" | "ARRAY" | "TUPLE"
        ) || upper_category == "COMPOSITE"
        {
            TypeObjectKind::Composite
        } else if upper_logical == "DOMAIN" {
            TypeObjectKind::Domain
        } else if upper_logical == "ALIAS" {
            TypeObjectKind::Alias
        } else if upper_logical == "RANGE" {
            TypeObjectKind::Range
        } else if upper_logical == "MULTIRANGE" {
            TypeObjectKind::Multirange
        } else if !upper_logical.is_empty() {
            TypeObjectKind::Base
        } else {
            TypeObjectKind::Other {
                raw: logical_type.clone(),
            }
        };
        let raw_type = if !logical_type.is_empty() {
            Some(logical_type.clone())
        } else {
            Some(type_name.clone())
        };
        let base_type = if matches!(&kind, TypeObjectKind::Enum | TypeObjectKind::Composite) {
            None
        } else {
            let source = if !logical_type.is_empty() {
                logical_type.as_str()
            } else {
                type_name.as_str()
            };
            let parsed = parse_duckdb_type(source);
            if matches!(parsed, SqlType::Other { .. }) {
                None
            } else {
                Some(parsed)
            }
        };
        let dialect_attrs = row_source_attrs(rs, row, &[]);
        snapshot.types.push(TypeMetadata {
            name: ObjectName {
                catalog: rs.nonempty(row, "database_name"),
                schema: rs.nonempty(row, "schema_name"),
                name: type_name,
            },
            kind,
            raw_type,
            base_type,
            enum_values,
            domain_constraints: Vec::new(),
            comment: rs.nonempty(row, "comment"),
            dialect_attrs,
        });
    }
}

fn decode_routines(snapshot: &mut MetadataSnapshot, rs: &MetadataResultSet) {
    for row in 0..rs.rows.len() {
        let Some(function_name) = rs
            .nonempty(row, "function_name")
            .or_else(|| rs.nonempty(row, "name"))
        else {
            continue;
        };
        let function_type = rs.text(row, "function_type").unwrap_or_default();
        let lower_type = function_type.to_ascii_lowercase();
        let macro_definition = rs.nonempty(row, "macro_definition");
        let kind = match lower_type.as_str() {
            "scalar" | "table" | "function" | "table_function" => RoutineKind::Function,
            "aggregate" => RoutineKind::Aggregate,
            "window" => RoutineKind::Window,
            "macro" | "table_macro" => RoutineKind::Macro,
            "pragma" => RoutineKind::Other {
                raw: "pragma".to_string(),
            },
            "" if macro_definition.is_some() => RoutineKind::Macro,
            other => RoutineKind::Other {
                raw: other.to_string(),
            },
        };
        let parameters = rs.list(row, "parameters");
        let arguments = if parameters.is_empty() {
            None
        } else {
            Some(parameters.join(", "))
        };
        let arg_types = rs.list(row, "parameter_types");
        let stability = rs.nonempty(row, "stability");
        let deterministic = stability.as_ref().map(|value| {
            value.eq_ignore_ascii_case("CONSISTENT")
                || value.eq_ignore_ascii_case("CONSISTENT_WITHIN_QUERY")
        });
        let volatility = stability.as_ref().map(|value| value.to_ascii_lowercase());
        let language = if matches!(kind, RoutineKind::Macro) {
            Some("SQL".to_string())
        } else {
            None
        };
        let dialect_attrs = row_source_attrs(rs, row, &[]);
        snapshot.routines.push(RoutineMetadata {
            name: ObjectName {
                catalog: rs.nonempty(row, "database_name"),
                schema: rs.nonempty(row, "schema_name"),
                name: function_name,
            },
            kind,
            language,
            arguments,
            arg_types,
            return_type: rs.nonempty(row, "return_type"),
            returns_set: matches!(lower_type.as_str(), "table" | "table_macro"),
            volatility,
            deterministic,
            strict: None,
            security_definer: None,
            definition: macro_definition,
            comment: rs.nonempty(row, "comment"),
            dialect_attrs,
        });
    }
}

fn decode_extensions(snapshot: &mut MetadataSnapshot, rs: &MetadataResultSet) {
    for row in 0..rs.rows.len() {
        let Some(name) = rs
            .nonempty(row, "extension_name")
            .or_else(|| rs.nonempty(row, "name"))
        else {
            continue;
        };
        let version = rs
            .nonempty(row, "extension_version")
            .or_else(|| rs.nonempty(row, "version"))
            .filter(|v| !v.trim().is_empty());
        let dialect_attrs = row_source_attrs(rs, row, &[]);
        snapshot.extensions.push(ExtensionMetadata {
            name,
            schema: rs.nonempty(row, "schema_name"),
            version,
            relocatable: rs.boolish(row, "relocatable"),
            description: rs.nonempty(row, "description"),
            comment: rs.nonempty(row, "comment"),
            dialect_attrs,
        });
    }
}

fn decode_triggers(snapshot: &mut MetadataSnapshot, rs: &MetadataResultSet) {
    for row in 0..rs.rows.len() {
        let Some(name) = rs
            .nonempty(row, "trigger_name")
            .or_else(|| rs.nonempty(row, "name"))
        else {
            continue;
        };
        let Some(table) = rs.nonempty(row, "table_name") else {
            continue;
        };
        let rel_idx = find_or_ensure_row_relation(snapshot, rs, row, &table);
        let relation = snapshot.relations[rel_idx].relation.name.clone();
        let event_raw = rs.text(row, "event_manipulation").unwrap_or_default();
        let events = if event_raw.trim_start().starts_with('[') {
            rs.list(row, "event_manipulation")
        } else {
            split_top_level(&event_raw)
                .into_iter()
                .map(|s| s.trim().trim_matches('"').to_string())
                .filter(|s| !s.is_empty())
                .collect()
        };
        let mut options = BTreeMap::new();
        insert_row_string_attrs(&mut options, rs, row, &[]);
        let trigger = TriggerMetadata {
            name: name.clone(),
            relation,
            timing: rs.nonempty(row, "action_timing"),
            events,
            definition: rs.nonempty(row, "sql").unwrap_or_default(),
            enabled: None,
            comment: rs.nonempty(row, "comment"),
            dialect: Some(TriggerDialectAttrs::Duckdb(DuckdbTriggerAttrs::default())),
            options,
        };
        let rel = &mut snapshot.relations[rel_idx];
        if let Some(pos) = rel
            .triggers
            .iter()
            .position(|existing| existing.name.eq_ignore_ascii_case(&name))
        {
            rel.triggers[pos] = trigger;
        } else {
            rel.triggers.push(trigger);
        }
        set_source(rel);
    }
}

fn duckdb_index_method(sql: Option<&str>) -> IndexMethod {
    if let Some(sql) = sql {
        let upper = sql.to_ascii_uppercase();
        if let Some(pos) = upper.find(" USING ") {
            let rest = &sql[pos + " USING ".len()..];
            let name = rest
                .split_whitespace()
                .next()
                .unwrap_or("ART")
                .trim_matches('"');
            if !name.is_empty() {
                return IndexMethod::Other {
                    raw: name.to_string(),
                };
            }
        }
    }
    IndexMethod::Other {
        raw: "ART".to_string(),
    }
}

fn build_index_columns(
    expressions: Vec<String>,
    column_names: &[String],
) -> Vec<IndexColumnMetadata> {
    expressions
        .into_iter()
        .enumerate()
        .map(|(i, expr)| {
            let is_simple = column_names
                .iter()
                .any(|name| name.eq_ignore_ascii_case(&expr));
            IndexColumnMetadata {
                ordinal: i as u32,
                column: is_simple.then(|| expr.clone()),
                expression: (!is_simple).then(|| expr),
                order: SortOrder::Asc,
                nulls: NullsOrder::Default,
                collation: None,
                opclass: None,
                prefix_length: None,
                included: false,
                extra: BTreeMap::new(),
            }
        })
        .collect()
}

// ---------------------------------------------------------------------------
// Observability queries + decoding
// ---------------------------------------------------------------------------

pub fn observability_queries(request: &IntrospectRequest<'_>) -> Vec<MetadataQuery> {
    let cat = and_eq("database_name", request.catalog);
    let sch = and_eq("schema_name", request.schema);
    let tbl_rel = and_eq("table_name", request.relation);

    let mut out = Vec::new();
    out.push(MetadataQuery::new(
        MetadataQueryKind::ServerInfo,
        "SELECT version() AS version, current_database() AS database, current_user AS user",
    ));
    out.push(
        MetadataQuery::new(
            MetadataQueryKind::Settings,
            "SELECT * FROM duckdb_settings() ORDER BY name",
        )
        .optional(),
    );
    out.push(
        MetadataQuery::new(
            MetadataQueryKind::Settings,
            "SELECT * FROM duckdb_profiling_settings() ORDER BY name",
        )
        .optional(),
    );
    out.push(
        MetadataQuery::new(
            MetadataQueryKind::RelationObservations,
            format!(
                "SELECT * FROM duckdb_tables() WHERE TRUE{cat}{sch}{tbl_rel} \
                 ORDER BY database_name, schema_name, table_name"
            ),
        )
        .optional(),
    );
    out.push(
        MetadataQuery::new(
            MetadataQueryKind::ServerStatus,
            format!(
                "SELECT 'database' AS status_kind, * FROM duckdb_databases() \
                 WHERE TRUE{cat} AND NOT internal ORDER BY database_name"
            ),
        )
        .optional(),
    );
    out.push(
        MetadataQuery::new(
            MetadataQueryKind::ServerStatus,
            "SELECT 'memory' AS status_kind, * FROM duckdb_memory() ORDER BY tag",
        )
        .optional(),
    );
    out.push(
        MetadataQuery::new(
            MetadataQueryKind::ServerStatus,
            "SELECT 'temporary_file' AS status_kind, * FROM duckdb_temporary_files()",
        )
        .optional(),
    );
    out.push(
        MetadataQuery::new(
            MetadataQueryKind::ServerStatus,
            "SELECT 'connection_count' AS status_kind, * FROM duckdb_connection_count()",
        )
        .optional(),
    );
    out.push(
        MetadataQuery::new(
            MetadataQueryKind::ServerStatus,
            "SELECT 'variable' AS status_kind, * FROM duckdb_variables() ORDER BY name",
        )
        .optional(),
    );
    out.push(
        MetadataQuery::new(
            MetadataQueryKind::ServerStatus,
            "SELECT 'live_query_metric' AS status_kind, * FROM duckdb_live_query_metrics()",
        )
        .optional(),
    );
    out.push(
        MetadataQuery::new(
            MetadataQueryKind::ServerStatus,
            "SELECT 'version_info' AS status_kind, * FROM pragma_version()",
        )
        .optional(),
    );
    out
}

pub fn decode_observability(
    observability: &mut InMemoryObservability,
    results: &[(MetadataQueryKind, MetadataResultSet)],
) -> MetaResult<()> {
    let mut server_version: Option<String> = None;

    for rs in results_of(results, MetadataQueryKind::ServerInfo) {
        let row = 0;
        if row >= rs.rows.len() {
            continue;
        }
        if let Some(version) = rs.nonempty(row, "version") {
            server_version = Some(version.clone());
            observability.set_server_status("duckdb.server.version", version);
        }
        if let Some(database) = rs.nonempty(row, "database") {
            observability.set_server_status("duckdb.server.database", database);
        }
        if let Some(user) = rs.nonempty(row, "user") {
            observability.set_server_status("duckdb.server.user", user);
        }
        for (ci, column) in rs.columns.iter().enumerate() {
            if matches!(
                column.to_ascii_lowercase().as_str(),
                "version" | "database" | "user"
            ) {
                continue;
            }
            if let Some(Some(value)) = rs.rows.get(row).and_then(|r| r.get(ci)) {
                observability
                    .set_server_status(format!("duckdb.server.{}", column), value.clone());
            }
        }
    }

    for rs in results_of(results, MetadataQueryKind::Settings) {
        for row in 0..rs.rows.len() {
            let Some(name) = rs
                .nonempty(row, "name")
                .or_else(|| rs.nonempty(row, "setting_name"))
            else {
                continue;
            };
            let value = rs.cell(row, "value").unwrap_or("");
            let exact = format!("duckdb.{name}");
            let lower = format!("duckdb.{}", name.to_ascii_lowercase());
            observability.set_setting(exact.clone(), value);
            if lower != exact {
                observability.set_setting(lower, value);
            }
            for (ci, column) in rs.columns.iter().enumerate() {
                if column.eq_ignore_ascii_case("name") || column.eq_ignore_ascii_case("value") {
                    continue;
                }
                if let Some(Some(extra)) = rs.rows.get(row).and_then(|r| r.get(ci)) {
                    observability.set_setting(format!("{exact}.{column}"), extra.clone());
                }
            }
        }
    }

    for rs in results_of(results, MetadataQueryKind::RelationObservations) {
        for row in 0..rs.rows.len() {
            let Some(name) = rs
                .nonempty(row, "table_name")
                .or_else(|| rs.nonempty(row, "relation_name"))
            else {
                continue;
            };
            let relation = ObjectName {
                catalog: rs
                    .nonempty(row, "database_name")
                    .or_else(|| rs.nonempty(row, "catalog_name")),
                schema: rs.nonempty(row, "schema_name"),
                name,
            };
            let estimated = rs
                .u64(row, "estimated_size")
                .or_else(|| rs.u64(row, "estimated_rows"));
            let mut extra = BTreeMap::new();
            for (ci, column) in rs.columns.iter().enumerate() {
                if matches!(
                    column.to_ascii_lowercase().as_str(),
                    "sql" | "create_sql" | "query" | "statement" | "query_text"
                ) {
                    continue;
                }
                if let Some(Some(value)) = rs.rows.get(row).and_then(|r| r.get(ci)) {
                    extra.insert(prefixed_key(column), value.clone());
                }
            }
            if let Some(estimated) = estimated {
                extra.insert("duckdb.estimated_size".to_string(), estimated.to_string());
            }
            observability.record_relation(RelationObservation {
                relation,
                estimated_rows: estimated,
                live_rows: None,
                dead_rows: None,
                inserts: None,
                updates: None,
                deletes: None,
                sequential_scans: None,
                sequential_tuples_read: None,
                index_scans: None,
                index_tuples_fetched: None,
                hot_updates: None,
                last_analyzed: None,
                last_autoanalyzed: None,
                last_vacuum: None,
                last_autovacuum: None,
                stats_reset: None,
                stats_freshness: None,
                extra,
            });
        }
    }

    for rs in results_of(results, MetadataQueryKind::ServerStatus) {
        let marker = rs.column_index("status_kind");
        let first_kind = marker
            .and_then(|idx| rs.rows.first().and_then(|row| row.get(idx)))
            .and_then(|v| v.as_deref())
            .map(|v| v.trim().to_ascii_lowercase())
            .filter(|v| !v.is_empty());
        let kind = first_kind.unwrap_or_else(|| detect_status_kind(rs));
        match kind.as_str() {
            "database" => {
                observability.set_server_status(
                    "duckdb.databases.count",
                    rs.rows.len().to_string(),
                );
                for row in 0..rs.rows.len() {
                    let name = rs
                        .nonempty(row, "database_name")
                        .unwrap_or_else(|| format!("database_{row}"));
                    for (ci, column) in rs.columns.iter().enumerate() {
                        if column.eq_ignore_ascii_case("status_kind") {
                            continue;
                        }
                        if let Some(Some(value)) = rs.rows.get(row).and_then(|r| r.get(ci)) {
                            observability.set_server_status(
                                format!("duckdb.database.{name}.{column}"),
                                value.clone(),
                            );
                        }
                    }
                }
            }
            "memory" => {
                for row in 0..rs.rows.len() {
                    let tag = rs
                        .nonempty(row, "tag")
                        .unwrap_or_else(|| format!("tag_{row}"));
                    for (ci, column) in rs.columns.iter().enumerate() {
                        if column.eq_ignore_ascii_case("status_kind")
                            || column.eq_ignore_ascii_case("tag")
                        {
                            continue;
                        }
                        if let Some(Some(value)) = rs.rows.get(row).and_then(|r| r.get(ci)) {
                            observability.set_server_status(
                                format!("duckdb.memory.{tag}.{column}"),
                                value.clone(),
                            );
                        }
                    }
                }
            }
            "temporary_file" => {
                observability.set_server_status(
                    "duckdb.temporary_files.count",
                    rs.rows.len().to_string(),
                );
                for row in 0..rs.rows.len() {
                    for (ci, column) in rs.columns.iter().enumerate() {
                        if column.eq_ignore_ascii_case("status_kind") {
                            continue;
                        }
                        if let Some(Some(value)) = rs.rows.get(row).and_then(|r| r.get(ci)) {
                            observability.set_server_status(
                                format!("duckdb.temporary_file.{row}.{column}"),
                                value.clone(),
                            );
                        }
                    }
                }
            }
            "connection_count" => {
                for row in 0..rs.rows.len() {
                    let value = rs
                        .cell(row, "count")
                        .or_else(|| {
                            rs.columns
                                .iter()
                                .enumerate()
                                .find(|(_, col)| !col.eq_ignore_ascii_case("status_kind"))
                                .and_then(|(ci, _)| {
                                    rs.rows
                                        .get(row)
                                        .and_then(|r| r.get(ci))
                                        .and_then(|v| v.as_deref())
                                })
                        })
                        .unwrap_or("");
                    observability.set_server_status("duckdb.connection_count", value);
                    for (ci, column) in rs.columns.iter().enumerate() {
                        if column.eq_ignore_ascii_case("status_kind")
                            || column.eq_ignore_ascii_case("count")
                        {
                            continue;
                        }
                        if let Some(Some(extra)) = rs.rows.get(row).and_then(|r| r.get(ci)) {
                            observability.set_server_status(
                                format!("duckdb.connection_count.{column}"),
                                extra.clone(),
                            );
                        }
                    }
                }
            }
            "variable" => {
                for row in 0..rs.rows.len() {
                    let Some(name) = rs.nonempty(row, "name") else {
                        continue;
                    };
                    for (ci, column) in rs.columns.iter().enumerate() {
                        if column.eq_ignore_ascii_case("status_kind")
                            || column.eq_ignore_ascii_case("name")
                        {
                            continue;
                        }
                        if let Some(Some(value)) = rs.rows.get(row).and_then(|r| r.get(ci)) {
                            observability.set_server_status(
                                format!("duckdb.variable.{name}.{column}"),
                                value.clone(),
                            );
                        }
                    }
                }
            }
            "live_query_metric" => {
                for row in 0..rs.rows.len() {
                    let connection = rs
                        .nonempty(row, "connection_id")
                        .unwrap_or_else(|| "0".to_string());
                    let metric = rs
                        .nonempty(row, "metric_name")
                        .unwrap_or_else(|| format!("metric_{row}"));
                    for (ci, column) in rs.columns.iter().enumerate() {
                        if matches!(
                            column.to_ascii_lowercase().as_str(),
                            "status_kind" | "connection_id" | "metric_name" | "metric_value"
                        ) {
                            continue;
                        }
                        if let Some(Some(value)) = rs.rows.get(row).and_then(|r| r.get(ci)) {
                            observability.set_server_status(
                                format!(
                                    "duckdb.live_metrics.{connection}.{metric}.{column}"
                                ),
                                value.clone(),
                            );
                        }
                    }
                    if let Some(Some(value)) = rs
                        .column_index("metric_value")
                        .and_then(|ci| rs.rows.get(row).and_then(|r| r.get(ci)))
                    {
                        observability.set_server_status(
                            format!("duckdb.live_metrics.{connection}.{metric}"),
                            value.clone(),
                        );
                    }
                }
            }
            "version_info" => {
                for row in 0..rs.rows.len() {
                    for (ci, column) in rs.columns.iter().enumerate() {
                        if column.eq_ignore_ascii_case("status_kind") {
                            continue;
                        }
                        if let Some(Some(value)) = rs.rows.get(row).and_then(|r| r.get(ci)) {
                            observability.set_server_status(
                                format!("duckdb.version.{column}"),
                                value.clone(),
                            );
                        }
                    }
                }
            }
            other => {
                for row in 0..rs.rows.len() {
                    for (ci, column) in rs.columns.iter().enumerate() {
                        if column.eq_ignore_ascii_case("status_kind") {
                            continue;
                        }
                        if let Some(Some(value)) = rs.rows.get(row).and_then(|r| r.get(ci)) {
                            observability.set_server_status(
                                format!("duckdb.server_status.{other}.{row}.{column}"),
                                value.clone(),
                            );
                        }
                    }
                }
            }
        }
    }

    let capabilities = ObservabilityCapabilities {
        server_version,
        // DuckDB exposes EXPLAIN (FORMAT JSON) estimates and EXPLAIN
        // (ANALYZE, FORMAT JSON) profiling per query, via a separate API; the
        // static collector only queries catalog functions.
        execution_profiles: true,
        query_feedback: false,
        // duckdb_tables().estimated_size is a catalog estimate, not runtime
        // counters; relation observations carry estimated_rows only.
        runtime_relation_stats: false,
        runtime_index_stats: false,
        explain_estimates: true,
        explain_analyze: true,
        server_settings: true,
        sessions_activity: false,
        locks: false,
        server_status: true,
        statement_stats: false,
    };
    observability.set_capabilities(capabilities);
    Ok(())
}

fn detect_status_kind(rs: &MetadataResultSet) -> String {
    let has = |name: &str| rs.column_index(name).is_some();
    if has("tag") && has("memory_usage_bytes") {
        "memory".to_string()
    } else if has("path") && has("size") && !has("database_name") {
        "temporary_file".to_string()
    } else if has("database_name") && (has("type") || has("readonly") || has("internal")) {
        "database".to_string()
    } else if has("connection_id") && has("metric_name") {
        "live_query_metric".to_string()
    } else if has("count") && rs.columns.len() == 1 {
        "connection_count".to_string()
    } else if has("name") && has("value") && has("type") {
        "variable".to_string()
    } else {
        "unknown".to_string()
    }
}
