//! Unified dialect metadata introspection (PostgreSQL / MySQL / SQLite / DuckDB).
//!
//! The contract types live in `dendro_ir::meta`:
//! - [`MetadataSnapshot`] / [`RelationMetadata`] / [`ColumnMetadata`] /
//!   [`IndexMetadata`] / [`ConstraintMetadata`] / [`RelationStatistics`]
//! - [`dendro_ir::meta::MetadataProvider`] for validation / rewrite / optimizer
//!
//! This module provides:
//! - [`MetadataExecutor`] abstraction: the caller executes SQL and returns rows
//!   as text cells (`MetadataResultSet`);
//! - [`introspection_queries`]: dialect-specific catalog SQL plans (tables,
//!   views, columns, constraints, indexes, triggers and statistics);
//! - [`introspect`]: execute the plan and build a [`MetadataSnapshot`];
//! - [`decode_snapshot`]: decode already collected rows (offline/unit tests).
//!
//! All four dialects expose almost all metadata needed for query validation,
//! rewriting and optimization: column details, PK/unique/FK/check/not-null
//! constraints, full index details (expressions, direction, null order,
//! include columns, predicate, method, opclass/collation/prefix/options) and
//! statistics.

use std::collections::{BTreeMap, HashMap};

use dendro_ir::channel::Dialect;
use dendro_ir::meta::{
    ColumnDialectAttrs, ColumnMetadata, ColumnStatisticsDialectAttrs, ConstraintDialectAttrs,
    ConstraintKind, ConstraintMetadata, DuckdbColumnAttrs, DuckdbConstraintAttrs,
    DuckdbIndexAttrs, DuckdbRelationAttrs, DuckdbRelationStatsAttrs, DuckdbSchemaAttrs,
    ForeignKeyMetadata,
    IdentityGeneration, IdentitySpec, IndexColumnMetadata, IndexDialectAttrs, IndexMetadata,
    IndexMethod, MetaError, MetaResult, MetadataSnapshot, MysqlColumnAttrs, MysqlColumnStatsAttrs,
    MysqlConstraintAttrs, MysqlIndexAttrs, MysqlRelationAttrs, MysqlTriggerAttrs, Nullable,
    NullsOrder, ObjectName, PgColumnAttrs, PgColumnStatsAttrs,
    PgConstraintAttrs, PgIndexAttrs, PgRelationAttrs, PgRelationStatsAttrs, PgTriggerAttrs,
    RelationDialectAttrs, RelationKind, RelationMeta, RelationMetadata, RelationStatistics,
    RelationStatisticsDialectAttrs, SchemaDialectAttrs, SchemaMeta, SortOrder, SqliteColumnAttrs,
    SqliteConstraintAttrs, SqliteIndexAttrs, SqliteRelationAttrs, SqliteRelationStatsAttrs,
    SqliteSchemaAttrs, SqliteStat1Entry, TriggerDialectAttrs, TriggerMetadata,
};

use super::introspect::{index_method, parse_sql_type, IntrospectDialect};

// ---------------------------------------------------------------------------
// Result rows + executor abstraction
// ---------------------------------------------------------------------------

/// Result of one metadata query. Cells are text/NULL; decoders parse numbers,
/// booleans and lists so the interface works with PG/MySQL/SQLite/DuckDB
/// drivers without coupling to their native value types.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MetadataResultSet {
    pub columns: Vec<String>,
    pub rows: Vec<Vec<Option<String>>>,
}

impl MetadataResultSet {
    pub fn empty() -> Self {
        Self::default()
    }

    pub fn new(columns: impl IntoIterator<Item = impl Into<String>>) -> Self {
        Self {
            columns: columns.into_iter().map(Into::into).collect(),
            rows: Vec::new(),
        }
    }

    pub fn from_rows(
        columns: impl IntoIterator<Item = impl Into<String>>,
        rows: Vec<Vec<Option<String>>>,
    ) -> Self {
        Self {
            columns: columns.into_iter().map(Into::into).collect(),
            rows,
        }
    }

    pub fn column_index(&self, name: &str) -> Option<usize> {
        self.columns
            .iter()
            .position(|c| c.eq_ignore_ascii_case(name))
    }

    pub fn cell(&self, row: usize, name: &str) -> Option<&str> {
        let col = self.column_index(name)?;
        self.rows.get(row)?.get(col)?.as_deref()
    }

    pub fn text(&self, row: usize, name: &str) -> Option<String> {
        self.cell(row, name).map(|s| s.to_string())
    }

    pub fn nonempty(&self, row: usize, name: &str) -> Option<String> {
        self.cell(row, name)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| s.to_string())
    }

    pub fn u64(&self, row: usize, name: &str) -> Option<u64> {
        let raw = self.cell(row, name)?.trim();
        if raw.is_empty() || raw.eq_ignore_ascii_case("null") {
            return None;
        }
        raw.parse::<u64>()
            .ok()
            .or_else(|| raw.parse::<i64>().ok().and_then(|v| u64::try_from(v).ok()))
            .or_else(|| {
                raw.parse::<f64>()
                    .ok()
                    .filter(|v| *v >= 0.0)
                    .map(|v| v as u64)
            })
    }

    pub fn i64(&self, row: usize, name: &str) -> Option<i64> {
        let raw = self.cell(row, name)?.trim();
        if raw.is_empty() || raw.eq_ignore_ascii_case("null") {
            return None;
        }
        raw.parse::<i64>()
            .ok()
            .or_else(|| raw.parse::<f64>().ok().map(|v| v as i64))
    }

    pub fn f64(&self, row: usize, name: &str) -> Option<f64> {
        let raw = self.cell(row, name)?.trim();
        if raw.is_empty() || raw.eq_ignore_ascii_case("null") {
            return None;
        }
        raw.parse::<f64>().ok()
    }

    pub fn boolish(&self, row: usize, name: &str) -> Option<bool> {
        let raw = self.cell(row, name)?.trim();
        if raw.is_empty() {
            return None;
        }
        match raw.to_ascii_lowercase().as_str() {
            "t" | "true" | "1" | "yes" | "y" | "on" => Some(true),
            "f" | "false" | "0" | "no" | "n" | "off" => Some(false),
            _ => raw.parse::<f64>().ok().map(|v| v != 0.0),
        }
    }

    pub fn list(&self, row: usize, name: &str) -> Vec<String> {
        self.cell(row, name).map(parse_text_list).unwrap_or_default()
    }
}

/// Executes metadata SQL generated by this module.
pub trait MetadataExecutor {
    fn query_metadata(&mut self, query: &MetadataQuery) -> Result<MetadataResultSet, MetaError>;
}

impl<F> MetadataExecutor for F
where
    F: FnMut(&MetadataQuery) -> Result<MetadataResultSet, MetaError>,
{
    fn query_metadata(&mut self, query: &MetadataQuery) -> Result<MetadataResultSet, MetaError> {
        self(query)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum MetadataQueryKind {
    Schemas,
    Relations,
    Views,
    Columns,
    Constraints,
    Indexes,
    IndexList,
    IndexColumns,
    Triggers,
    Statistics,
    // Comprehensive catalog objects (supplemental metadata coverage).
    Sequences,
    Types,
    TypeMembers,
    Routines,
    RoutineParameters,
    Operators,
    Casts,
    Extensions,
    Policies,
    Partitions,
    Inheritance,
    Privileges,
    Tablespaces,
    ExtendedStatistics,
    Collations,
    CatalogObjects,
    // Runtime observability queries (consumed by meta::observability).
    ServerInfo,
    RelationObservations,
    IndexObservations,
    Settings,
    ServerStatus,
    Sessions,
    Locks,
    QueryObservations,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MetadataQuery {
    pub kind: MetadataQueryKind,
    pub sql: String,
    /// Optional metadata (e.g. `sqlite_stat1`) may fail if the stats table is
    /// not present; callers/decoders treat failure as an empty result.
    pub optional: bool,
}

impl MetadataQuery {
    pub fn new(kind: MetadataQueryKind, sql: impl Into<String>) -> Self {
        Self {
            kind,
            sql: sql.into(),
            optional: false,
        }
    }

    pub fn optional(mut self) -> Self {
        self.optional = true;
        self
    }
}

/// Request for metadata introspection.
#[derive(Debug, Clone, Copy)]
pub struct IntrospectRequest<'a> {
    pub dialect: Dialect,
    pub catalog: Option<&'a str>,
    pub schema: Option<&'a str>,
    pub relation: Option<&'a str>,
}

impl<'a> IntrospectRequest<'a> {
    pub fn new(dialect: Dialect) -> Self {
        Self {
            dialect,
            catalog: None,
            schema: None,
            relation: None,
        }
    }

    pub fn with_catalog(mut self, catalog: &'a str) -> Self {
        self.catalog = Some(catalog);
        self
    }

    pub fn with_schema(mut self, schema: &'a str) -> Self {
        self.schema = Some(schema);
        self
    }

    pub fn with_relation(mut self, relation: &'a str) -> Self {
        self.relation = Some(relation);
        self
    }
}

// ---------------------------------------------------------------------------
// Text/list/SQL helpers
// ---------------------------------------------------------------------------

fn parse_text_list(raw: &str) -> Vec<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("null") {
        return Vec::new();
    }
    let inner = if (trimmed.starts_with('{') && trimmed.ends_with('}'))
        || (trimmed.starts_with('[') && trimmed.ends_with(']'))
        || (trimmed.starts_with('(') && trimmed.ends_with(')'))
    {
        &trimmed[1..trimmed.len() - 1]
    } else {
        trimmed
    };
    if inner.trim().is_empty() {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut current = String::new();
    let mut quote: Option<char> = None;
    let mut depth = 0usize;
    let mut chars = inner.chars().peekable();
    while let Some(c) = chars.next() {
        if let Some(q) = quote {
            if c == q {
                if chars.peek() == Some(&q) {
                    current.push(c);
                    let _ = chars.next();
                } else {
                    quote = None;
                    current.push(c);
                }
            } else {
                current.push(c);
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
                out.push(clean_list_item(&current));
                current.clear();
            }
            _ => current.push(c),
        }
    }
    out.push(clean_list_item(&current));
    out.into_iter().filter(|s| !s.is_empty()).collect()
}

fn clean_list_item(item: &str) -> String {
    let t = item.trim();
    if t.len() >= 2
        && ((t.starts_with('\'') && t.ends_with('\''))
            || (t.starts_with('"') && t.ends_with('"')))
    {
        t[1..t.len() - 1].replace("''", "'").replace("\"\"", "\"")
    } else {
        t.to_string()
    }
}

fn quote_ident(dialect: Dialect, ident: &str) -> String {
    let q = match dialect {
        Dialect::Mysql => '`',
        _ => '"',
    };
    let mut out = String::with_capacity(ident.len() + 2);
    out.push(q);
    for c in ident.chars() {
        if c == q {
            out.push(q);
        }
        out.push(c);
    }
    out.push(q);
    out
}

fn quote_literal(dialect: Dialect, s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('\'');
    for c in s.chars() {
        if c == '\'' {
            out.push('\'');
            out.push('\'');
        } else if c == '\\' && dialect == Dialect::Mysql {
            out.push('\\');
            out.push('\\');
        } else {
            out.push(c);
        }
    }
    out.push('\'');
    out
}

fn dialect_introspect(dialect: Dialect) -> IntrospectDialect {
    IntrospectDialect::from_ir(dialect)
}

fn parse_type(dialect: Dialect, raw: &str) -> dendro_ir::meta::SqlType {
    parse_sql_type(dialect_introspect(dialect), raw)
}

fn and_if(sql: &mut String, condition: String) {
    if !condition.is_empty() {
        sql.push_str(" AND ");
        sql.push_str(&condition);
    }
}

fn filter_eq(dialect: Dialect, column: &str, value: Option<&str>) -> String {
    value
        .map(|v| format!("{column} = {}", quote_literal(dialect, v)))
        .unwrap_or_default()
}

// ---------------------------------------------------------------------------
// Query plans
// ---------------------------------------------------------------------------

/// Build the dialect-specific introspection SQL plan.
///
/// For SQLite, per-relation PRAGMA-style queries (columns/indexes/FKs) are
/// returned when `request.relation` is set; `introspect` dynamically expands
/// per-relation queries for all relations when no relation filter is given.
pub fn introspection_queries(
    dialect: Dialect,
    request: &IntrospectRequest<'_>,
) -> Vec<MetadataQuery> {
    let mut queries = match dialect {
        Dialect::Pg => pg_queries(request),
        Dialect::Mysql => mysql_queries(request),
        Dialect::Duckdb => duckdb_queries(request),
        Dialect::Sqlite => sqlite_plan(request),
    };
    queries.extend(super::coverage::supplemental_queries(request));
    queries
}

fn pg_queries(request: &IntrospectRequest<'_>) -> Vec<MetadataQuery> {
    let d = Dialect::Pg;
    let schema_filter = filter_eq(d, "n.nspname", request.schema);
    let rel_filter = filter_eq(d, "c.relname", request.relation);
    let not_system = "n.nspname NOT IN ('pg_catalog','information_schema')";
    let mut w = not_system.to_string();
    and_if(&mut w, schema_filter.clone());
    let mut out = Vec::new();

    out.push(MetadataQuery::new(
        MetadataQueryKind::Schemas,
        format!(
            "SELECT current_database() AS catalog_name, n.nspname AS schema_name, \
             pg_get_userbyid(n.nspowner) AS owner, \
             obj_description(n.oid, 'pg_namespace') AS comment \
             FROM pg_namespace n WHERE TRUE{} ORDER BY n.nspname",
            if schema_filter.is_empty() {
                String::new()
            } else {
                format!(" AND {schema_filter}")
            }
        ),
    ));

    out.push(MetadataQuery::new(
        MetadataQueryKind::Relations,
        format!(
            "SELECT current_database() AS catalog_name, n.nspname AS schema_name, \
             c.relname AS relation_name, c.relkind::text AS relkind, \
             pg_get_userbyid(c.relowner) AS owner, \
             obj_description(c.oid, 'pg_class') AS comment, \
             c.reltuples::bigint AS row_estimate, c.relpages::bigint AS page_count, \
             c.relpersistence::text AS persistence, t.spcname AS tablespace, \
             c.reloptions::text AS reloptions, c.relispartition AS is_partition, \
             c.relrowsecurity AS row_security_enabled, c.relreplident::text AS replica_identity, \
             c.relforcerowsecurity AS force_row_security, c.relispopulated AS is_populated, \
             c.relhasindex AS has_index, c.relisshared AS is_shared, \
             c.relhastriggers AS has_triggers, c.relhassubclass AS has_subclass, \
             c.relallvisible AS all_visible, c.relnatts AS natts, c.relchecks AS checks, \
             CASE WHEN c.relkind IN ('v','m') THEN pg_get_viewdef(c.oid, true) ELSE NULL END AS view_definition \
             FROM pg_class c JOIN pg_namespace n ON n.oid = c.relnamespace \
             LEFT JOIN pg_tablespace t ON t.oid = c.reltablespace \
             WHERE c.relkind IN ('r','p','v','m','f') AND {w}{} \
             ORDER BY n.nspname, c.relname",
            if rel_filter.is_empty() {
                String::new()
            } else {
                format!(" AND {rel_filter}")
            }
        ),
    ));

    let mut wc = not_system.to_string();
    and_if(&mut wc, schema_filter.clone());
    and_if(&mut wc, rel_filter.clone());
    out.push(MetadataQuery::new(
        MetadataQueryKind::Columns,
        format!(
            "SELECT current_database() AS catalog_name, n.nspname AS schema_name, \
             c.relname AS table_name, (a.attnum - 1)::int AS ordinal, \
             a.attname AS column_name, format_type(a.atttypid, a.atttypmod) AS raw_type, \
             NOT a.attnotnull AS is_nullable, \
             pg_get_expr(ad.adbin, ad.adrelid) AS column_default, \
             a.attgenerated::text AS generated_kind, \
             a.attidentity::text AS identity_kind, \
             a.attstorage::text AS attstorage, a.attcompression::text AS attcompression, \
             a.attstattarget AS attstattarget, a.attndims AS attndims, \
             a.attbyval AS attbyval, a.attalign::text AS attalign, a.attlen AS attlen, \
             a.atttypmod AS atttypmod, a.atthasmissing AS atthasmissing, \
             a.attislocal AS attislocal, a.attinhcount AS attinhcount, \
             a.attoptions::text AS attoptions, a.attfdwoptions::text AS attfdwoptions, \
             co.collname AS collation_name, \
             col_description(a.attrelid, a.attnum) AS comment, \
             a.attisdropped AS dropped \
             FROM pg_attribute a JOIN pg_class c ON c.oid = a.attrelid \
             JOIN pg_namespace n ON n.oid = c.relnamespace \
             LEFT JOIN pg_attrdef ad ON ad.adrelid = a.attrelid AND ad.adnum = a.attnum \
             LEFT JOIN pg_collation co ON co.oid = a.attcollation \
             WHERE a.attnum > 0 AND NOT a.attisdropped \
               AND c.relkind IN ('r','p','v','m','f') AND {wc} \
             ORDER BY n.nspname, c.relname, a.attnum"
        ),
    ));

    let mut wk = not_system.to_string();
    and_if(&mut wk, schema_filter.clone());
    and_if(&mut wk, rel_filter.clone());
    out.push(MetadataQuery::new(
        MetadataQueryKind::Constraints,
        format!(
            "SELECT current_database() AS catalog_name, n.nspname AS schema_name, \
             c.relname AS table_name, con.conname AS constraint_name, \
             con.contype::text AS constraint_type, con.condeferrable AS is_deferrable, \
             con.condeferred AS initially_deferred, con.convalidated AS is_validated, \
             con.connoinherit AS no_inherit, con.conislocal AS is_local, \
             con.coninhcount AS inh_count, \
             pg_get_constraintdef(con.oid, true) AS constraint_def, \
             obj_description(con.oid, 'pg_constraint') AS comment, \
             a.attname AS column_name, k.ord AS column_ordinal, \
             fn.nspname AS ref_schema_name, fc.relname AS ref_table_name, \
             fa.attname AS ref_column_name, con.confupdtype::text AS on_update, \
             con.confdeltype::text AS on_delete, con.confmatchtype::text AS match_type \
             FROM pg_constraint con JOIN pg_class c ON c.oid = con.conrelid \
             JOIN pg_namespace n ON n.oid = c.relnamespace \
             LEFT JOIN LATERAL unnest(con.conkey) WITH ORDINALITY AS k(attnum, ord) ON true \
             LEFT JOIN pg_attribute a ON a.attrelid = con.conrelid AND a.attnum = k.attnum \
             LEFT JOIN LATERAL unnest(con.confkey) WITH ORDINALITY AS fk(attnum, ord) ON fk.ord = k.ord \
             LEFT JOIN pg_class fc ON fc.oid = con.confrelid \
             LEFT JOIN pg_namespace fn ON fn.oid = fc.relnamespace \
             LEFT JOIN pg_attribute fa ON fa.attrelid = con.confrelid AND fa.attnum = fk.attnum \
             WHERE con.contype IN ('p','u','f','c','x','n') AND {wk} \
             ORDER BY n.nspname, c.relname, con.conname, k.ord"
        ),
    ));

    let mut wi = not_system.to_string();
    and_if(&mut wi, schema_filter.clone());
    and_if(&mut wi, rel_filter.clone());
    out.push(MetadataQuery::new(
        MetadataQueryKind::Indexes,
        format!(
            "SELECT current_database() AS catalog_name, n.nspname AS schema_name, \
             c.relname AS table_name, i.relname AS index_name, am.amname AS method, \
             ix.indisunique AS is_unique, ix.indisprimary AS is_primary, \
             ix.indisvalid AS is_valid, ix.indisready AS is_ready, \
             ix.indisclustered AS is_clustered, ix.indisreplident AS is_replident, \
             ix.indimmediate AS is_immediate, ix.indisexclusion AS is_exclusion, \
             ix.indislive AS is_live, ix.indcheckxmin AS check_xmin, \
             ix.indnkeyatts AS key_count, ix.indnullsnotdistinct AS nulls_not_distinct, \
             k.ord AS key_ordinal, \
             ia.attname AS column_name, \
             CASE WHEN k.attnum = 0 THEN pg_get_indexdef(ix.indexrelid, k.ord::int, true) ELSE NULL END AS key_expression, \
             ((opt.optval & 1) <> 0) AS is_desc, \
             ((opt.optval & 2) <> 0) AS nulls_first, \
             co.collname AS collation_name, opc.opcname AS opclass_name, \
             pg_get_expr(ix.indpred, ix.indrelid) AS predicate, \
             ts.spcname AS tablespace, obj_description(i.oid, 'pg_class') AS comment, \
             pg_get_indexdef(ix.indexrelid) AS index_def \
             FROM pg_index ix JOIN pg_class i ON i.oid = ix.indexrelid \
             JOIN pg_class c ON c.oid = ix.indrelid \
             JOIN pg_namespace n ON n.oid = c.relnamespace \
             JOIN pg_am am ON am.oid = i.relam \
             LEFT JOIN pg_tablespace ts ON ts.oid = i.reltablespace \
             JOIN LATERAL unnest(ix.indkey) WITH ORDINALITY AS k(attnum, ord) ON true \
             LEFT JOIN LATERAL unnest(ix.indoption) WITH ORDINALITY AS opt(optval, ord) ON opt.ord = k.ord \
             LEFT JOIN LATERAL unnest(ix.indclass) WITH ORDINALITY AS ic(class_oid, ord) ON ic.ord = k.ord \
             LEFT JOIN LATERAL unnest(ix.indcollation) WITH ORDINALITY AS coll(coll_oid, ord) ON coll.ord = k.ord \
             LEFT JOIN pg_attribute ia ON ia.attrelid = c.oid AND ia.attnum = k.attnum \
             LEFT JOIN pg_opclass opc ON opc.oid = ic.class_oid \
             LEFT JOIN pg_collation co ON co.oid = coll.coll_oid \
             WHERE c.relkind IN ('r','p','m','f') AND {wi} \
             ORDER BY n.nspname, c.relname, i.relname, k.ord"
        ),
    ));

    let mut wt = not_system.to_string();
    and_if(&mut wt, schema_filter.clone());
    and_if(&mut wt, rel_filter.clone());
    out.push(MetadataQuery::new(
        MetadataQueryKind::Triggers,
        format!(
            "SELECT current_database() AS catalog_name, n.nspname AS schema_name, \
             c.relname AS table_name, t.tgname AS trigger_name, \
             pg_get_triggerdef(t.oid, true) AS trigger_def, \
             t.tgenabled::text AS enabled_code, \
             t.tgtype AS tgtype, (t.tgtype & 1) <> 0 AS is_row, \
             t.tgisinternal AS is_internal, t.tgdeferrable AS is_deferrable, \
             t.tginitdeferred AS initially_deferred, \
             CASE t.tgenabled WHEN 'D' THEN false ELSE true END AS enabled, \
             obj_description(t.oid, 'pg_trigger') AS comment \
             FROM pg_trigger t JOIN pg_class c ON c.oid = t.tgrelid \
             JOIN pg_namespace n ON n.oid = c.relnamespace \
             WHERE NOT t.tgisinternal AND {wt} \
             ORDER BY n.nspname, c.relname, t.tgname"
        ),
    ));

    let mut ws = not_system.to_string();
    and_if(&mut ws, schema_filter);
    and_if(&mut ws, rel_filter);
    out.push(
        MetadataQuery::new(
            MetadataQueryKind::Statistics,
            format!(
                "SELECT current_database() AS catalog_name, n.nspname AS schema_name, \
                 c.relname AS table_name, c.reltuples::bigint AS row_estimate, \
                 c.relpages::bigint AS page_count, \
                 st.last_analyze::text AS last_analyzed, \
                 st.last_autoanalyze::text AS last_autoanalyze, \
                 s.attname AS column_name, s.null_frac, s.n_distinct, s.avg_width, \
                 s.most_common_vals::text AS most_common_vals, \
                 s.most_common_freqs::text AS most_common_freqs, \
                 s.histogram_bounds::text AS histogram_bounds, s.correlation \
                 FROM pg_class c JOIN pg_namespace n ON n.oid = c.relnamespace \
                 LEFT JOIN pg_stat_user_tables st ON st.relid = c.oid \
                 LEFT JOIN pg_stats s ON s.schemaname = n.nspname AND s.tablename = c.relname \
                 WHERE c.relkind IN ('r','p','m','f') AND {ws} \
                 ORDER BY n.nspname, c.relname, s.attname"
            ),
        )
        .optional(),
    );

    out
}

fn mysql_queries(request: &IntrospectRequest<'_>) -> Vec<MetadataQuery> {
    let d = Dialect::Mysql;
    let mut out = Vec::new();
    let schema_filter = request
        .schema
        .map(|s| format!("TABLE_SCHEMA = {}", quote_literal(d, s)))
        .unwrap_or_default();
    let rel_filter = request
        .relation
        .map(|s| format!("TABLE_NAME = {}", quote_literal(d, s)))
        .unwrap_or_default();
    let schema_name_filter = request
        .schema
        .map(|s| format!("SCHEMA_NAME = {}", quote_literal(d, s)))
        .unwrap_or_default();

    out.push(MetadataQuery::new(
        MetadataQueryKind::Schemas,
        format!(
            "SELECT SCHEMA_NAME AS schema_name, DEFAULT_CHARACTER_SET_NAME AS default_charset, \
             DEFAULT_COLLATION_NAME AS default_collation \
             FROM information_schema.SCHEMATA WHERE TRUE{} ORDER BY SCHEMA_NAME",
            if schema_name_filter.is_empty() {
                String::new()
            } else {
                format!(" AND {schema_name_filter}")
            }
        ),
    ));

    let table_where = {
        let mut w = "TRUE".to_string();
        if !schema_filter.is_empty() {
            w.push_str(&format!(" AND {schema_filter}"));
        }
        if !rel_filter.is_empty() {
            w.push_str(&format!(" AND {rel_filter}"));
        }
        w
    };
    out.push(MetadataQuery::new(
        MetadataQueryKind::Relations,
        format!(
            "SELECT TABLE_SCHEMA AS schema_name, TABLE_NAME AS relation_name, \
             TABLE_TYPE AS table_type, ENGINE AS engine, TABLE_ROWS AS row_estimate, \
             AVG_ROW_LENGTH AS avg_row_length, DATA_LENGTH AS data_length, \
             INDEX_LENGTH AS index_length, DATA_FREE AS data_free, \
             MAX_DATA_LENGTH AS max_data_length, MAX_INDEX_LENGTH AS max_index_length, \
             CHECK_TIME AS check_time, \
             TABLE_COLLATION AS table_collation, TABLE_COMMENT AS comment, \
             VERSION AS version, ROW_FORMAT AS row_format, \
             AUTO_INCREMENT AS auto_increment, CHECKSUM AS checksum, \
             CREATE_OPTIONS AS create_options, \
             CREATE_TIME AS created_at, UPDATE_TIME AS updated_at \
             FROM information_schema.TABLES WHERE {table_where} \
             ORDER BY TABLE_SCHEMA, TABLE_NAME"
        ),
    ));

    out.push(MetadataQuery::new(
        MetadataQueryKind::Views,
        format!(
            "SELECT TABLE_SCHEMA AS schema_name, TABLE_NAME AS relation_name, \
             VIEW_DEFINITION AS view_definition, CHECK_OPTION AS check_option, \
             IS_UPDATABLE AS is_updatable, DEFINER AS definer, SECURITY_TYPE AS security_type \
             FROM information_schema.VIEWS WHERE {table_where} \
             ORDER BY TABLE_SCHEMA, TABLE_NAME"
        ),
    ));

    out.push(MetadataQuery::new(
        MetadataQueryKind::Columns,
        format!(
            "SELECT TABLE_SCHEMA AS schema_name, TABLE_NAME AS table_name, \
             (ORDINAL_POSITION - 1) AS ordinal, COLUMN_NAME AS column_name, \
             COLUMN_TYPE AS raw_type, DATA_TYPE AS data_type, \
             IS_NULLABLE AS is_nullable, COLUMN_DEFAULT AS column_default, \
             EXTRA AS extra, CHARACTER_SET_NAME AS charset_name, \
             COLLATION_NAME AS collation_name, COLUMN_COMMENT AS comment, \
             GENERATION_EXPRESSION AS generation_expression, COLUMN_KEY AS column_key, \
             NUMERIC_PRECISION AS numeric_precision, NUMERIC_SCALE AS numeric_scale, \
             CHARACTER_MAXIMUM_LENGTH AS character_max_length, \
             CHARACTER_OCTET_LENGTH AS character_octet_length, \
             DATETIME_PRECISION AS datetime_precision, PRIVILEGES AS privileges \
             FROM information_schema.COLUMNS WHERE {table_where} \
             ORDER BY TABLE_SCHEMA, TABLE_NAME, ORDINAL_POSITION"
        ),
    ));

    let constraint_where = {
        let mut w = "TRUE".to_string();
        if let Some(s) = request.schema {
            w.push_str(&format!(" AND tc.TABLE_SCHEMA = {}", quote_literal(d, s)));
        }
        if let Some(r) = request.relation {
            w.push_str(&format!(" AND tc.TABLE_NAME = {}", quote_literal(d, r)));
        }
        w
    };
    out.push(MetadataQuery::new(
        MetadataQueryKind::Constraints,
        format!(
            "SELECT tc.TABLE_SCHEMA AS schema_name, tc.TABLE_NAME AS table_name, \
             tc.CONSTRAINT_NAME AS constraint_name, tc.CONSTRAINT_TYPE AS constraint_type, \
             tc.ENFORCED AS enforced, kcu.COLUMN_NAME AS column_name, \
             kcu.ORDINAL_POSITION AS ordinal, \
             kcu.REFERENCED_TABLE_SCHEMA AS ref_schema_name, \
             kcu.REFERENCED_TABLE_NAME AS ref_table_name, \
             kcu.REFERENCED_COLUMN_NAME AS ref_column_name, \
             rc.UPDATE_RULE AS on_update, rc.DELETE_RULE AS on_delete, \
             rc.MATCH_OPTION AS match_option, cc.CHECK_CLAUSE AS check_clause \
             FROM information_schema.TABLE_CONSTRAINTS tc \
             LEFT JOIN information_schema.KEY_COLUMN_USAGE kcu \
               ON kcu.CONSTRAINT_SCHEMA = tc.CONSTRAINT_SCHEMA \
              AND kcu.CONSTRAINT_NAME = tc.CONSTRAINT_NAME \
              AND kcu.TABLE_SCHEMA = tc.TABLE_SCHEMA AND kcu.TABLE_NAME = tc.TABLE_NAME \
             LEFT JOIN information_schema.REFERENTIAL_CONSTRAINTS rc \
               ON rc.CONSTRAINT_SCHEMA = tc.CONSTRAINT_SCHEMA \
              AND rc.CONSTRAINT_NAME = tc.CONSTRAINT_NAME AND rc.TABLE_NAME = tc.TABLE_NAME \
             LEFT JOIN information_schema.CHECK_CONSTRAINTS cc \
               ON cc.CONSTRAINT_SCHEMA = tc.CONSTRAINT_SCHEMA \
              AND cc.CONSTRAINT_NAME = tc.CONSTRAINT_NAME \
             WHERE {constraint_where} ORDER BY tc.TABLE_SCHEMA, tc.TABLE_NAME, tc.CONSTRAINT_NAME, kcu.ORDINAL_POSITION"
        ),
    ));

    out.push(MetadataQuery::new(
        MetadataQueryKind::Indexes,
        format!(
            "SELECT TABLE_SCHEMA AS schema_name, TABLE_NAME AS table_name, \
             INDEX_NAME AS index_name, NON_UNIQUE AS non_unique, \
             (SEQ_IN_INDEX - 1) AS ordinal, COLUMN_NAME AS column_name, \
             EXPRESSION AS key_expression, COLLATION AS collation_code, \
             SUB_PART AS prefix_length, NULLABLE AS nullable, PACKED AS packed, \
             INDEX_TYPE AS method, INDEX_COMMENT AS comment, \
             IS_VISIBLE AS is_visible, CARDINALITY AS cardinality \
             FROM information_schema.STATISTICS WHERE {table_where} \
             ORDER BY TABLE_SCHEMA, TABLE_NAME, INDEX_NAME, SEQ_IN_INDEX"
        ),
    ));

    let trigger_where = {
        let mut w = "TRUE".to_string();
        if let Some(s) = request.schema {
            w.push_str(&format!(" AND TRIGGER_SCHEMA = {}", quote_literal(d, s)));
        }
        if let Some(r) = request.relation {
            w.push_str(&format!(
                " AND EVENT_OBJECT_TABLE = {}",
                quote_literal(d, r)
            ));
        }
        w
    };
    out.push(MetadataQuery::new(
        MetadataQueryKind::Triggers,
        format!(
            "SELECT TRIGGER_SCHEMA AS schema_name, EVENT_OBJECT_TABLE AS table_name, \
             TRIGGER_NAME AS trigger_name, ACTION_TIMING AS timing, \
             EVENT_MANIPULATION AS event, ACTION_STATEMENT AS definition, \
             ACTION_ORDER AS ordinal, ACTION_ORIENTATION AS orientation, \
             ACTION_CONDITION AS action_condition, \
             ACTION_REFERENCE_OLD_TABLE AS action_reference_old_table, \
             ACTION_REFERENCE_NEW_TABLE AS action_reference_new_table, \
             ACTION_REFERENCE_OLD_ROW AS action_reference_old_row, \
             ACTION_REFERENCE_NEW_ROW AS action_reference_new_row, \
             CREATED AS created, SQL_MODE AS sql_mode, DEFINER AS definer, \
             CHARACTER_SET_CLIENT AS character_set_client, \
             COLLATION_CONNECTION AS collation_connection, \
             DATABASE_COLLATION AS database_collation \
             FROM information_schema.TRIGGERS WHERE {trigger_where} \
             ORDER BY TRIGGER_SCHEMA, EVENT_OBJECT_TABLE, ACTION_ORDER"
        ),
    ));

    out.push(
        MetadataQuery::new(
            MetadataQueryKind::Statistics,
            format!(
                "SELECT TABLE_SCHEMA AS schema_name, TABLE_NAME AS table_name, \
                 COLUMN_NAME AS column_name, HISTOGRAM AS histogram_json \
                 FROM information_schema.COLUMN_STATISTICS WHERE {table_where} \
                 ORDER BY TABLE_SCHEMA, TABLE_NAME, COLUMN_NAME"
            ),
        )
        .optional(),
    );
    out
}

fn duckdb_queries(request: &IntrospectRequest<'_>) -> Vec<MetadataQuery> {
    let d = Dialect::Duckdb;
    let mut out = Vec::new();
    let mut schema_filter = String::new();
    if let Some(cat) = request.catalog {
        schema_filter.push_str(&format!(" AND database_name = {}", quote_literal(d, cat)));
    }
    if let Some(schema) = request.schema {
        schema_filter.push_str(&format!(" AND schema_name = {}", quote_literal(d, schema)));
    }
    out.push(MetadataQuery::new(
        MetadataQueryKind::Schemas,
        format!(
            "SELECT database_name AS catalog_name, schema_name AS schema_name, \
             internal AS is_system, sql AS schema_sql FROM duckdb_schemas() \
             WHERE TRUE{schema_filter} ORDER BY database_name, schema_name"
        ),
    ));

    let mut table_filter = String::new();
    let mut view_filter = String::new();
    if let Some(cat) = request.catalog {
        table_filter.push_str(&format!(" AND database_name = {}", quote_literal(d, cat)));
        view_filter.push_str(&format!(" AND database_name = {}", quote_literal(d, cat)));
    }
    if let Some(schema) = request.schema {
        table_filter.push_str(&format!(" AND schema_name = {}", quote_literal(d, schema)));
        view_filter.push_str(&format!(" AND schema_name = {}", quote_literal(d, schema)));
    }
    if let Some(rel) = request.relation {
        table_filter.push_str(&format!(" AND table_name = {}", quote_literal(d, rel)));
        view_filter.push_str(&format!(" AND view_name = {}", quote_literal(d, rel)));
    }
    out.push(MetadataQuery::new(
        MetadataQueryKind::Relations,
        format!(
            "SELECT 'table' AS relation_kind, database_name AS catalog_name, \
             schema_name AS schema_name, table_name AS relation_name, \
             internal AS internal, sql AS create_sql FROM duckdb_tables() \
             WHERE TRUE{table_filter} \
             UNION ALL \
             SELECT 'view' AS relation_kind, database_name AS catalog_name, \
             schema_name AS schema_name, view_name AS relation_name, \
             internal AS internal, sql AS create_sql FROM duckdb_views() \
             WHERE TRUE{view_filter} \
             ORDER BY catalog_name, schema_name, relation_name"
        ),
    ));

    let mut rel_filter = String::new();
    if let Some(cat) = request.catalog {
        rel_filter.push_str(&format!(" AND database_name = {}", quote_literal(d, cat)));
    }
    if let Some(schema) = request.schema {
        rel_filter.push_str(&format!(" AND schema_name = {}", quote_literal(d, schema)));
    }
    if let Some(rel) = request.relation {
        rel_filter.push_str(&format!(" AND table_name = {}", quote_literal(d, rel)));
    }
    out.push(MetadataQuery::new(
        MetadataQueryKind::Columns,
        format!(
            "SELECT database_name AS catalog_name, schema_name AS schema_name, \
             table_name AS table_name, (column_index - 1) AS ordinal, column_name AS column_name, \
             data_type AS raw_type, is_nullable AS is_nullable, \
             column_default AS column_default, comment AS comment, internal AS internal \
             FROM duckdb_columns() WHERE TRUE{rel_filter} \
             ORDER BY database_name, schema_name, table_name, column_index"
        ),
    ));

    out.push(MetadataQuery::new(
        MetadataQueryKind::Constraints,
        format!(
            "SELECT * FROM duckdb_constraints() WHERE TRUE{rel_filter} \
             ORDER BY database_name, schema_name, table_name, constraint_index"
        ),
    ));

    out.push(MetadataQuery::new(
        MetadataQueryKind::Indexes,
        format!(
            "SELECT * FROM duckdb_indexes() WHERE TRUE{rel_filter} \
             ORDER BY database_name, schema_name, table_name, index_name"
        ),
    ));

    out.push(
        MetadataQuery::new(
            MetadataQueryKind::Statistics,
            format!(
                "SELECT database_name AS catalog_name, schema_name AS schema_name, \
                 table_name AS table_name, estimated_size AS estimated_size \
                 FROM duckdb_tables() WHERE TRUE{rel_filter}"
            ),
        )
        .optional(),
    );
    out
}

fn sqlite_plan(request: &IntrospectRequest<'_>) -> Vec<MetadataQuery> {
    let mut out = Vec::new();
    out.push(MetadataQuery::new(
        MetadataQueryKind::Schemas,
        "PRAGMA database_list".to_string(),
    ));
    let schema = request.schema.unwrap_or("main");
    out.push(sqlite_relations_query(schema, request.relation));

    if let Some(relation) = request.relation {
        out.extend(sqlite_relation_queries(schema, relation));
        out.push(sqlite_statistics_query(schema, relation));
    }
    out
}

fn sqlite_relations_query(schema: &str, relation: Option<&str>) -> MetadataQuery {
    let d = Dialect::Sqlite;
    let mut rel = format!(
        "SELECT {} AS schema_name, type, name, tbl_name, sql FROM {}.sqlite_schema \
         WHERE type IN ('table','view')",
        quote_literal(d, schema),
        quote_ident(d, schema)
    );
    if let Some(r) = relation {
        rel.push_str(&format!(" AND name = {}", quote_literal(d, r)));
    }
    rel.push_str(" ORDER BY type, name");
    MetadataQuery::new(MetadataQueryKind::Relations, rel)
}

fn sqlite_relation_queries(schema: &str, relation: &str) -> Vec<MetadataQuery> {
    let d = Dialect::Sqlite;
    let s = quote_literal(d, schema);
    let r = quote_literal(d, relation);
    vec![
        MetadataQuery::new(
            MetadataQueryKind::Columns,
            format!(
                "SELECT {s} AS schema_name, {r} AS table_name, * FROM pragma_table_xinfo({r}, {s})"
            ),
        ),
        MetadataQuery::new(
            MetadataQueryKind::Constraints,
            format!(
                "SELECT {s} AS schema_name, {r} AS table_name, * FROM pragma_foreign_key_list({r}, {s})"
            ),
        ),
        MetadataQuery::new(
            MetadataQueryKind::IndexList,
            format!(
                "SELECT {s} AS schema_name, {r} AS table_name, * FROM pragma_index_list({r}, {s})"
            ),
        ),
        MetadataQuery::new(
            MetadataQueryKind::Indexes,
            format!(
                "SELECT {s} AS schema_name, {r} AS table_name, name, sql FROM {}.sqlite_schema \
                 WHERE type = 'index' AND tbl_name = {r}",
                quote_ident(d, schema)
            ),
        ),
        MetadataQuery::new(
            MetadataQueryKind::Triggers,
            format!(
                "SELECT {s} AS schema_name, {r} AS table_name, name, sql FROM {}.sqlite_schema \
                 WHERE type = 'trigger' AND tbl_name = {r}",
                quote_ident(d, schema)
            ),
        ),
    ]
}

fn sqlite_statistics_query(schema: &str, relation: &str) -> MetadataQuery {
    let d = Dialect::Sqlite;
    MetadataQuery::new(
        MetadataQueryKind::Statistics,
        format!(
            "SELECT {} AS schema_name, {} AS table_name, tbl, idx, stat FROM {}.sqlite_stat1 \
             WHERE tbl = {}",
            quote_literal(d, schema),
            quote_literal(d, relation),
            quote_ident(d, schema),
            quote_literal(d, relation)
        ),
    )
    .optional()
}

fn sqlite_index_columns_query(schema: &str, index: &str) -> MetadataQuery {
    let d = Dialect::Sqlite;
    MetadataQuery::new(
        MetadataQueryKind::IndexColumns,
        format!(
            "SELECT {} AS schema_name, {} AS index_name, * FROM pragma_index_xinfo({}, {})",
            quote_literal(d, schema),
            quote_literal(d, index),
            quote_literal(d, index),
            quote_literal(d, schema)
        ),
    )
}

// ---------------------------------------------------------------------------
// High-level introspect
// ---------------------------------------------------------------------------

/// Run introspection queries and decode a complete metadata snapshot.
pub fn introspect(
    executor: &mut dyn MetadataExecutor,
    request: &IntrospectRequest<'_>,
) -> MetaResult<MetadataSnapshot> {
    let mut results: Vec<(MetadataQueryKind, MetadataResultSet)> = Vec::new();
    if request.dialect == Dialect::Sqlite {
        let schemas_q = MetadataQuery::new(MetadataQueryKind::Schemas, "PRAGMA database_list");
        let schemas_rs = run_query(executor, &schemas_q)?;
        let mut schemas: Vec<String> = schemas_rs
            .column_index("name")
            .map(|col| {
                schemas_rs
                    .rows
                    .iter()
                    .filter_map(|row| {
                        row.get(col)
                            .and_then(|v| v.as_deref())
                            .map(str::trim)
                            .filter(|s| !s.is_empty())
                            .map(str::to_string)
                    })
                    .collect()
            })
            .unwrap_or_default();
        results.push((MetadataQueryKind::Schemas, schemas_rs));
        if let Some(wanted) = request.schema {
            schemas = vec![wanted.to_string()];
        } else if schemas.is_empty() {
            schemas.push("main".to_string());
        }

        for schema in schemas {
            let rel_q = sqlite_relations_query(&schema, request.relation);
            let relations_rs = run_query(executor, &rel_q)?;
            let schema_col = relations_rs.column_index("schema_name");
            let name_col = relations_rs.column_index("name");
            let type_col = relations_rs.column_index("type");
            let mut pending: Vec<(String, String)> = Vec::new();
            if let Some(name_col) = name_col {
                for row in &relations_rs.rows {
                    let name = row
                        .get(name_col)
                        .and_then(|v| v.as_deref())
                        .unwrap_or("")
                        .trim();
                    if name.is_empty() {
                        continue;
                    }
                    let kind = type_col
                        .and_then(|c| row.get(c))
                        .and_then(|v| v.as_deref())
                        .unwrap_or("table");
                    if kind == "index" || kind == "trigger" {
                        continue;
                    }
                    let row_schema = schema_col
                        .and_then(|c| row.get(c))
                        .and_then(|v| v.as_deref())
                        .unwrap_or(&schema)
                        .to_string();
                    pending.push((row_schema, name.to_string()));
                }
            }
            results.push((MetadataQueryKind::Relations, relations_rs));

            for (rel_schema, relation) in pending {
                for q in sqlite_relation_queries(&rel_schema, &relation) {
                    let rs = run_query(executor, &q)?;
                    if q.kind == MetadataQueryKind::IndexList {
                        let index_names: Vec<(String, String)> = rs
                            .column_index("name")
                            .map(|col| {
                                rs.rows
                                    .iter()
                                    .filter_map(|row| {
                                        row.get(col)
                                            .and_then(|v| v.as_deref())
                                            .map(|n| (rel_schema.clone(), n.to_string()))
                                    })
                                    .collect()
                            })
                            .unwrap_or_default();
                        results.push((q.kind, rs));
                        for (idx_schema, index) in index_names {
                            let iq = sqlite_index_columns_query(&idx_schema, &index);
                            results.push((iq.kind, run_query(executor, &iq)?));
                        }
                    } else {
                        results.push((q.kind, rs));
                    }
                }
                let stats = sqlite_statistics_query(&rel_schema, &relation);
                if let Ok(rs) = run_query(executor, &stats) {
                    results.push((stats.kind, rs));
                }
            }
        }
        for q in super::coverage::supplemental_queries(request) {
            match run_query(executor, &q) {
                Ok(rs) => results.push((q.kind, rs)),
                Err(_) if q.optional => {}
                Err(err) => return Err(err),
            }
        }
    } else {
        for q in introspection_queries(request.dialect, request) {
            match run_query(executor, &q) {
                Ok(rs) => results.push((q.kind, rs)),
                Err(_) if q.optional => {}
                Err(err) => return Err(err),
            }
        }
    }
    decode_snapshot(request.dialect, &results)
}

fn run_query(
    executor: &mut dyn MetadataExecutor,
    query: &MetadataQuery,
) -> MetaResult<MetadataResultSet> {
    executor.query_metadata(query)
}

/// Decode already collected query results into a [`MetadataSnapshot`].
pub fn decode_snapshot(
    dialect: Dialect,
    results: &[(MetadataQueryKind, MetadataResultSet)],
) -> MetaResult<MetadataSnapshot> {
    let mut snapshot = MetadataSnapshot::new(dialect);
    match dialect {
        Dialect::Pg => decode_pg(&mut snapshot, results)?,
        Dialect::Mysql => decode_mysql(&mut snapshot, results)?,
        Dialect::Duckdb => decode_duckdb(&mut snapshot, results)?,
        Dialect::Sqlite => decode_sqlite(&mut snapshot, results)?,
    }
    super::coverage::decode_supplemental(dialect, &mut snapshot, results)?;
    Ok(snapshot)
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

// ---------------------------------------------------------------------------
// Relation lookup helpers
// ---------------------------------------------------------------------------

fn find_relation_idx(
    snapshot: &MetadataSnapshot,
    catalog: Option<&str>,
    schema: Option<&str>,
    name: &str,
) -> Option<usize> {
    snapshot.relations.iter().position(|r| {
        r.relation.name.name.eq_ignore_ascii_case(name)
            && schema.is_none_or(|s| {
                r.relation
                    .name
                    .schema
                    .as_deref()
                    .is_some_and(|x| x.eq_ignore_ascii_case(s))
            })
            && catalog.is_none_or(|c| {
                r.relation
                    .name
                    .catalog
                    .as_deref()
                    .is_some_and(|x| x.eq_ignore_ascii_case(c))
            })
    })
}

fn ensure_relation(
    snapshot: &mut MetadataSnapshot,
    catalog: Option<&str>,
    schema: Option<&str>,
    name: &str,
    kind: RelationKind,
) -> usize {
    if let Some(i) = find_relation_idx(snapshot, catalog, schema, name) {
        return i;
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

fn set_source(rel: &mut RelationMetadata, dialect: Dialect) {
    let source = format!("introspect:{}", dialect.name());
    if !rel.sources.contains(&source) {
        rel.sources.push(source);
    }
}

fn column_index_in(rel: &RelationMetadata, name: &str) -> Option<u32> {
    rel.columns
        .iter()
        .position(|c| c.name.eq_ignore_ascii_case(name))
        .map(|i| i as u32)
}

fn push_unique(list: &mut Vec<String>, value: String) {
    if !value.is_empty() && !list.iter().any(|x| x.eq_ignore_ascii_case(&value)) {
        list.push(value);
    }
}

fn mysql_relation_attrs(rel: &mut RelationMeta) -> &mut MysqlRelationAttrs {
    if !matches!(rel.dialect, Some(RelationDialectAttrs::Mysql(_))) {
        rel.dialect = Some(RelationDialectAttrs::Mysql(MysqlRelationAttrs::default()));
    }
    match &mut rel.dialect {
        Some(RelationDialectAttrs::Mysql(attrs)) => attrs,
        _ => unreachable!("mysql dialect attrs just ensured"),
    }
}

fn sqlite_relation_attrs(rel: &mut RelationMeta) -> &mut SqliteRelationAttrs {
    if !matches!(rel.dialect, Some(RelationDialectAttrs::Sqlite(_))) {
        rel.dialect = Some(RelationDialectAttrs::Sqlite(SqliteRelationAttrs::default()));
    }
    match &mut rel.dialect {
        Some(RelationDialectAttrs::Sqlite(attrs)) => attrs,
        _ => unreachable!("sqlite dialect attrs just ensured"),
    }
}

// ---------------------------------------------------------------------------
// PostgreSQL decoding
// ---------------------------------------------------------------------------

fn decode_pg(
    snapshot: &mut MetadataSnapshot,
    results: &[(MetadataQueryKind, MetadataResultSet)],
) -> MetaResult<()> {
    for rs in results_of(results, MetadataQueryKind::Schemas) {
        for row in 0..rs.rows.len() {
            if let Some(name) = rs.nonempty(row, "schema_name") {
                snapshot.schemas.push(SchemaMeta {
                    catalog: rs.nonempty(row, "catalog_name"),
                    is_system: name.starts_with("pg_")
                        || name.eq_ignore_ascii_case("information_schema"),
                    name,
                    owner: rs.nonempty(row, "owner"),
                    comment: rs.nonempty(row, "comment"),
                    ..Default::default()
                });
            }
        }
    }

    for rs in results_of(results, MetadataQueryKind::Relations) {
        for row in 0..rs.rows.len() {
            let Some(name) = rs.nonempty(row, "relation_name") else {
                continue;
            };
            let catalog = rs.nonempty(row, "catalog_name");
            let schema = rs.nonempty(row, "schema_name");
            let kind_code = rs.text(row, "relkind").unwrap_or_default();
            let kind = match kind_code.as_str() {
                "r" => RelationKind::Table,
                "p" => RelationKind::PartitionedTable,
                "v" => RelationKind::View,
                "m" => RelationKind::MaterializedView,
                "f" => RelationKind::ForeignTable,
                _ => RelationKind::Other {
                    raw: kind_code.clone(),
                },
            };
            let idx = ensure_relation(
                snapshot,
                catalog.as_deref(),
                schema.as_deref(),
                &name,
                kind,
            );
            let rel = &mut snapshot.relations[idx];
            rel.relation.owner = rs.nonempty(row, "owner");
            rel.relation.comment = rs.nonempty(row, "comment");
            rel.relation.view_definition = rs.nonempty(row, "view_definition");
            rel.relation.row_count_estimate = rs.u64(row, "row_estimate");
            rel.relation.page_count = rs.u64(row, "page_count");
            rel.relation.persistence = rs.nonempty(row, "persistence");
            rel.relation.tablespace = rs.nonempty(row, "tablespace");
            rel.relation.dialect = Some(RelationDialectAttrs::Pg(PgRelationAttrs {
                reloptions: rs.nonempty(row, "reloptions"),
                replica_identity: rs.nonempty(row, "replica_identity"),
                is_partition: rs.boolish(row, "is_partition"),
                row_security_enabled: rs.boolish(row, "row_security_enabled"),
                force_row_security: rs.boolish(row, "force_row_security"),
                is_populated: rs.boolish(row, "is_populated"),
                has_index: rs.boolish(row, "has_index"),
                is_shared: rs.boolish(row, "is_shared"),
                has_triggers: rs.boolish(row, "has_triggers"),
                has_subclass: rs.boolish(row, "has_subclass"),
                all_visible: rs.u64(row, "all_visible"),
                natts: rs.u64(row, "natts").map(|value| value as u32),
                checks: rs.u64(row, "checks").map(|value| value as u32),
            }));
            set_source(rel, Dialect::Pg);
        }
    }

    for rs in results_of(results, MetadataQueryKind::Columns) {
        for row in 0..rs.rows.len() {
            if rs.boolish(row, "dropped") == Some(true) {
                continue;
            }
            let Some(table) = rs.nonempty(row, "table_name") else {
                continue;
            };
            let Some(column) = rs.nonempty(row, "column_name") else {
                continue;
            };
            let Some(idx) = find_relation_idx(
                snapshot,
                rs.nonempty(row, "catalog_name").as_deref(),
                rs.nonempty(row, "schema_name").as_deref(),
                &table,
            ) else {
                continue;
            };
            let raw_type = rs.text(row, "raw_type").unwrap_or_default();
            let generated_kind = rs.text(row, "generated_kind").unwrap_or_default();
            let identity_kind = rs.text(row, "identity_kind").unwrap_or_default();
            let default = rs.nonempty(row, "column_default");
            let generated = !generated_kind.is_empty();
            let identity = match identity_kind.as_str() {
                "a" => Some(IdentitySpec {
                    generation: IdentityGeneration::Always,
                    start: None,
                    increment: None,
                    min: None,
                    max: None,
                    cycle: false,
                }),
                "d" => Some(IdentitySpec {
                    generation: IdentityGeneration::ByDefault,
                    start: None,
                    increment: None,
                    min: None,
                    max: None,
                    cycle: false,
                }),
                _ => None,
            };
            let dialect = Some(ColumnDialectAttrs::Pg(PgColumnAttrs {
                attgenerated_code: (!generated_kind.is_empty()).then(|| generated_kind.clone()),
                attidentity_code: (!identity_kind.is_empty()).then(|| identity_kind.clone()),
                attstorage: rs.nonempty(row, "attstorage"),
                attcompression: rs.nonempty(row, "attcompression"),
                attstattarget: rs.i64(row, "attstattarget").map(|value| value as i32),
                attndims: rs.i64(row, "attndims").map(|value| value as i32),
                attbyval: rs.boolish(row, "attbyval"),
                attalign: rs.nonempty(row, "attalign"),
                attlen: rs.i64(row, "attlen").map(|value| value as i32),
                atttypmod: rs.i64(row, "atttypmod").map(|value| value as i32),
                atthasmissing: rs.boolish(row, "atthasmissing"),
                attislocal: rs.boolish(row, "attislocal"),
                attinhcount: rs.i64(row, "attinhcount").map(|value| value as i32),
                attoptions: rs.nonempty(row, "attoptions"),
                attfdwoptions: rs.nonempty(row, "attfdwoptions"),
            }));
            let col = ColumnMetadata {
                name: column,
                ordinal: rs.u64(row, "ordinal").unwrap_or(0) as u32,
                data_type: parse_type(Dialect::Pg, &raw_type),
                raw_type,
                nullable: if rs.boolish(row, "is_nullable").unwrap_or(true) {
                    Nullable::Yes
                } else {
                    Nullable::No
                },
                default: if generated { None } else { default.clone() },
                generated,
                generation_expression: if generated { default } else { None },
                identity,
                auto_increment: identity_kind == "a" || identity_kind == "d",
                collation: rs.nonempty(row, "collation_name"),
                charset: None,
                comment: rs.nonempty(row, "comment"),
                hidden: false,
                primary_key: false,
                dialect,
                extra: BTreeMap::new(),
            };
            let rel = &mut snapshot.relations[idx];
            if rel
                .columns
                .iter()
                .any(|c| c.name.eq_ignore_ascii_case(&col.name))
            {
                continue;
            }
            rel.columns.push(col);
        }
    }

    for rs in results_of(results, MetadataQueryKind::Constraints) {
        let mut by_key: HashMap<String, usize> = HashMap::new();
        for row in 0..rs.rows.len() {
            let Some(table) = rs.nonempty(row, "table_name") else {
                continue;
            };
            let Some(con_name) = rs.nonempty(row, "constraint_name") else {
                continue;
            };
            let Some(idx) = find_relation_idx(
                snapshot,
                rs.nonempty(row, "catalog_name").as_deref(),
                rs.nonempty(row, "schema_name").as_deref(),
                &table,
            ) else {
                continue;
            };
            let kind_code = rs.text(row, "constraint_type").unwrap_or_default();
            let kind = match kind_code.as_str() {
                "p" => ConstraintKind::PrimaryKey,
                "u" => ConstraintKind::Unique,
                "f" => ConstraintKind::ForeignKey,
                "c" => ConstraintKind::Check,
                "x" => ConstraintKind::Exclusion,
                "n" => ConstraintKind::NotNull,
                other => ConstraintKind::Other {
                    raw: other.to_string(),
                },
            };
            let key = format!("{}|{}|{}", idx, con_name, kind_code);
            let pos = if let Some(pos) = by_key.get(&key).copied() {
                pos
            } else {
                let definition = rs.nonempty(row, "constraint_def");
                let expression = if matches!(kind, ConstraintKind::Check | ConstraintKind::Exclusion)
                {
                    definition.clone()
                } else {
                    None
                };
                let match_type = rs.nonempty(row, "match_type");
                let pos = snapshot.relations[idx].constraints.len();
                snapshot.relations[idx]
                    .constraints
                    .push(ConstraintMetadata {
                        name: Some(con_name.clone()),
                        kind,
                        columns: Vec::new(),
                        referenced: None,
                        expression,
                        deferrable: rs.boolish(row, "is_deferrable").unwrap_or(false),
                        initially_deferred: rs.boolish(row, "initially_deferred").unwrap_or(false),
                        enforced: rs
                            .boolish(row, "conenforced")
                            .or_else(|| rs.boolish(row, "is_enforced"))
                            .or(Some(true)),
                        validated: rs.boolish(row, "is_validated"),
                        comment: rs.nonempty(row, "comment"),
                        dialect: Some(ConstraintDialectAttrs::Pg(PgConstraintAttrs {
                            definition,
                            match_type,
                            no_inherit: rs.boolish(row, "no_inherit"),
                            is_local: rs.boolish(row, "is_local"),
                            inh_count: rs.i64(row, "inh_count").map(|value| value as i32),
                        })),
                        options: BTreeMap::new(),
                    });
                by_key.insert(key, pos);
                pos
            };
            if let Some(col) = rs.nonempty(row, "column_name") {
                push_unique(
                    &mut snapshot.relations[idx].constraints[pos].columns,
                    col.clone(),
                );
                if matches!(
                    snapshot.relations[idx].constraints[pos].kind,
                    ConstraintKind::PrimaryKey
                ) {
                    if let Some(ci) = column_index_in(&snapshot.relations[idx], &col) {
                        snapshot.relations[idx].columns[ci as usize].primary_key = true;
                    }
                }
            }
            if matches!(
                snapshot.relations[idx].constraints[pos].kind,
                ConstraintKind::ForeignKey
            ) {
                let ref_table = rs.nonempty(row, "ref_table_name").unwrap_or_default();
                let ref_schema = rs.nonempty(row, "ref_schema_name");
                let constraint = &mut snapshot.relations[idx].constraints[pos];
                let deferrable = constraint.deferrable;
                let initially_deferred = constraint.initially_deferred;
                let fk = constraint
                    .referenced
                    .get_or_insert_with(|| ForeignKeyMetadata {
                        name: Some(con_name.clone()),
                        columns: Vec::new(),
                        referenced_relation: ObjectName {
                            catalog: None,
                            schema: ref_schema.clone(),
                            name: ref_table.clone(),
                        },
                        referenced_columns: Vec::new(),
                        on_update: dendro_ir::meta::ReferentialAction::NoAction,
                        on_delete: dendro_ir::meta::ReferentialAction::NoAction,
                        match_type: None,
                        deferrable,
                        initially_deferred,
                    });
                fk.name.get_or_insert_with(|| con_name.clone());
                if !ref_table.is_empty() {
                    fk.referenced_relation = ObjectName {
                        catalog: None,
                        schema: ref_schema,
                        name: ref_table,
                    };
                }
                if let Some(col) = rs.nonempty(row, "column_name") {
                    push_unique(&mut fk.columns, col);
                }
                if let Some(col) = rs.nonempty(row, "ref_column_name") {
                    push_unique(&mut fk.referenced_columns, col);
                }
                if let Some(code) = rs.nonempty(row, "on_update") {
                    fk.on_update = pg_action(&code);
                }
                if let Some(code) = rs.nonempty(row, "on_delete") {
                    fk.on_delete = pg_action(&code);
                }
                if let Some(code) = rs.nonempty(row, "match_type") {
                    fk.match_type = Some(pg_match_type(&code));
                }
            }
        }
    }

    for rs in results_of(results, MetadataQueryKind::Indexes) {
        let mut by_key: HashMap<String, usize> = HashMap::new();
        for row in 0..rs.rows.len() {
            let Some(table) = rs.nonempty(row, "table_name") else {
                continue;
            };
            let Some(index_name) = rs.nonempty(row, "index_name") else {
                continue;
            };
            let Some(idx) = find_relation_idx(
                snapshot,
                rs.nonempty(row, "catalog_name").as_deref(),
                rs.nonempty(row, "schema_name").as_deref(),
                &table,
            ) else {
                continue;
            };
            let key = format!("{}|{}", idx, index_name);
            let pos = if let Some(pos) = by_key.get(&key).copied() {
                pos
            } else {
                let key_count = rs.u64(row, "key_count").unwrap_or(0) as u32;
                let relation_name = snapshot.relations[idx].relation.name.clone();
                let pos = snapshot.relations[idx].indexes.len();
                snapshot.relations[idx].indexes.push(IndexMetadata {
                    name: index_name.clone(),
                    relation: relation_name,
                    method: index_method(&rs.text(row, "method").unwrap_or_default()),
                    unique: rs.boolish(row, "is_unique").unwrap_or(false),
                    primary: rs.boolish(row, "is_primary").unwrap_or(false),
                    columns: Vec::new(),
                    include_columns: Vec::new(),
                    predicate: rs.nonempty(row, "predicate"),
                    tablespace: rs.nonempty(row, "tablespace"),
                    comment: rs.nonempty(row, "comment"),
                    valid: rs.boolish(row, "is_valid").unwrap_or(true),
                    ready: rs.boolish(row, "is_ready").unwrap_or(true),
                    origin: None,
                    definition: rs.nonempty(row, "index_def"),
                    dialect: Some(IndexDialectAttrs::Pg(PgIndexAttrs {
                        key_count: Some(key_count),
                        is_clustered: rs.boolish(row, "is_clustered"),
                        is_replident: rs.boolish(row, "is_replident"),
                        is_immediate: rs.boolish(row, "is_immediate"),
                        is_exclusion: rs.boolish(row, "is_exclusion"),
                        is_live: rs.boolish(row, "is_live"),
                        check_xmin: rs.boolish(row, "check_xmin"),
                        nulls_not_distinct: rs.boolish(row, "nulls_not_distinct"),
                    })),
                    options: BTreeMap::new(),
                });
                by_key.insert(key, pos);
                pos
            };
            let key_ordinal = rs.u64(row, "key_ordinal").unwrap_or(0) as u32;
            let key_count = rs.u64(row, "key_count").unwrap_or(0) as u32;
            let included = key_count > 0 && key_ordinal > key_count;
            let column = rs.nonempty(row, "column_name");
            let expression = rs.nonempty(row, "key_expression");
            let is_desc = rs.boolish(row, "is_desc").unwrap_or(false);
            let nulls_first = rs.boolish(row, "nulls_first");
            let index = &mut snapshot.relations[idx].indexes[pos];
            if included {
                if let Some(col) = column.clone() {
                    push_unique(&mut index.include_columns, col);
                }
            }
            index.columns.push(IndexColumnMetadata {
                ordinal: key_ordinal.saturating_sub(1),
                column,
                expression,
                order: if is_desc {
                    SortOrder::Desc
                } else {
                    SortOrder::Asc
                },
                nulls: match nulls_first {
                    Some(true) => NullsOrder::First,
                    Some(false) => NullsOrder::Last,
                    None => NullsOrder::Default,
                },
                collation: rs.nonempty(row, "collation_name"),
                opclass: rs.nonempty(row, "opclass_name"),
                prefix_length: None,
                included,
                extra: BTreeMap::new(),
            });
        }
    }

    for rs in results_of(results, MetadataQueryKind::Triggers) {
        for row in 0..rs.rows.len() {
            let Some(table) = rs.nonempty(row, "table_name") else {
                continue;
            };
            let Some(name) = rs.nonempty(row, "trigger_name") else {
                continue;
            };
            let Some(idx) = find_relation_idx(
                snapshot,
                rs.nonempty(row, "catalog_name").as_deref(),
                rs.nonempty(row, "schema_name").as_deref(),
                &table,
            ) else {
                continue;
            };
            let relation_name = snapshot.relations[idx].relation.name.clone();
            let tgtype = rs.i64(row, "tgtype");
            let (timing, events) = match tgtype {
                Some(bits) => {
                    let timing = if bits & 64 != 0 {
                        "INSTEAD OF"
                    } else if bits & 2 != 0 {
                        "BEFORE"
                    } else {
                        "AFTER"
                    };
                    let mut events = Vec::new();
                    if bits & 4 != 0 {
                        events.push("INSERT".to_string());
                    }
                    if bits & 8 != 0 {
                        events.push("DELETE".to_string());
                    }
                    if bits & 16 != 0 {
                        events.push("UPDATE".to_string());
                    }
                    if bits & 32 != 0 {
                        events.push("TRUNCATE".to_string());
                    }
                    (Some(timing.to_string()), events)
                }
                None => (None, Vec::new()),
            };
            snapshot.relations[idx].triggers.push(TriggerMetadata {
                name,
                relation: relation_name,
                timing,
                events,
                definition: rs.nonempty(row, "trigger_def").unwrap_or_default(),
                enabled: rs.boolish(row, "enabled"),
                comment: rs.nonempty(row, "comment"),
                dialect: Some(TriggerDialectAttrs::Pg(PgTriggerAttrs {
                    enabled_code: rs.nonempty(row, "enabled_code"),
                    tgtype,
                    is_row: rs.boolish(row, "is_row"),
                    is_internal: rs.boolish(row, "is_internal"),
                    deferrable: rs.boolish(row, "is_deferrable"),
                    initially_deferred: rs.boolish(row, "initially_deferred"),
                })),
                options: BTreeMap::new(),
            });
        }
    }

    for rs in results_of(results, MetadataQueryKind::Statistics) {
        for row in 0..rs.rows.len() {
            let Some(table) = rs.nonempty(row, "table_name") else {
                continue;
            };
            let Some(idx) = find_relation_idx(
                snapshot,
                rs.nonempty(row, "catalog_name").as_deref(),
                rs.nonempty(row, "schema_name").as_deref(),
                &table,
            ) else {
                continue;
            };
            let rel = &mut snapshot.relations[idx];
            let stats = rel
                .statistics
                .get_or_insert_with(RelationStatistics::default);
            if let Some(r) = rs.u64(row, "row_estimate") {
                stats.row_count = Some(r);
                rel.relation.row_count_estimate = Some(r);
            }
            if let Some(p) = rs.u64(row, "page_count") {
                stats.page_count = Some(p);
                rel.relation.page_count = Some(p);
            }
            stats.dialect = Some(RelationStatisticsDialectAttrs::Pg(PgRelationStatsAttrs {
                last_autoanalyze: rs.nonempty(row, "last_autoanalyze"),
            }));
            if let Some(t) = rs.nonempty(row, "last_analyzed") {
                stats.last_analyzed = Some(t);
            }
            if let Some(col) = rs.nonempty(row, "column_name") {
                let n_distinct_raw = rs.nonempty(row, "n_distinct");
                let most_common_vals = rs.list(row, "most_common_vals");
                let most_common_freqs = rs.list(row, "most_common_freqs");
                let histogram_bounds = rs.list(row, "histogram_bounds");
                let cs = stats.columns.entry(col).or_default();
                cs.null_fraction = rs.f64(row, "null_frac");
                cs.average_width = rs.u64(row, "avg_width").map(|v| v as u32);
                cs.correlation = rs.f64(row, "correlation");
                if let Some(n) = rs.f64(row, "n_distinct") {
                    if n >= 0.0 {
                        cs.distinct_count = Some(n.round() as u64);
                    } else if let Some(rows_n) = stats.row_count {
                        cs.distinct_count = Some(((rows_n as f64) * n.abs()).round() as u64);
                    }
                }
                if let (Some(min), Some(max)) =
                    (histogram_bounds.first(), histogram_bounds.last())
                {
                    cs.min_value = Some(min.clone());
                    cs.max_value = Some(max.clone());
                }
                cs.dialect = Some(ColumnStatisticsDialectAttrs::Pg(PgColumnStatsAttrs {
                    n_distinct_raw,
                    most_common_vals,
                    most_common_freqs,
                    histogram_bounds,
                }));
            }
        }
    }
    Ok(())
}

fn pg_action(code: &str) -> dendro_ir::meta::ReferentialAction {
    match code.trim() {
        "r" => dendro_ir::meta::ReferentialAction::Restrict,
        "c" => dendro_ir::meta::ReferentialAction::Cascade,
        "n" => dendro_ir::meta::ReferentialAction::SetNull,
        "d" => dendro_ir::meta::ReferentialAction::SetDefault,
        _ => dendro_ir::meta::ReferentialAction::NoAction,
    }
}

fn pg_match_type(code: &str) -> String {
    match code.trim() {
        "f" => "FULL".to_string(),
        "p" => "PARTIAL".to_string(),
        "s" => "SIMPLE".to_string(),
        other => other.to_string(),
    }
}

// ---------------------------------------------------------------------------
// MySQL decoding
// ---------------------------------------------------------------------------

fn decode_mysql(
    snapshot: &mut MetadataSnapshot,
    results: &[(MetadataQueryKind, MetadataResultSet)],
) -> MetaResult<()> {
    for rs in results_of(results, MetadataQueryKind::Schemas) {
        for row in 0..rs.rows.len() {
            if let Some(name) = rs.nonempty(row, "schema_name") {
                snapshot.schemas.push(SchemaMeta {
                    catalog: None,
                    is_system: matches!(
                        name.to_ascii_lowercase().as_str(),
                        "mysql" | "information_schema" | "performance_schema" | "sys"
                    ),
                    name,
                    default_charset: rs.nonempty(row, "default_charset"),
                    default_collation: rs.nonempty(row, "default_collation"),
                    ..Default::default()
                });
            }
        }
    }

    for rs in results_of(results, MetadataQueryKind::Relations) {
        for row in 0..rs.rows.len() {
            let Some(name) = rs.nonempty(row, "relation_name") else {
                continue;
            };
            let schema = rs.nonempty(row, "schema_name");
            let table_type = rs.text(row, "table_type").unwrap_or_default();
            let kind = match table_type.to_ascii_uppercase().as_str() {
                "BASE TABLE" => RelationKind::Table,
                "VIEW" | "SYSTEM VIEW" => RelationKind::View,
                "" => RelationKind::Table,
                _ => RelationKind::Other { raw: table_type },
            };
            let idx = ensure_relation(snapshot, None, schema.as_deref(), &name, kind);
            let rel = &mut snapshot.relations[idx];
            rel.relation.comment = rs.nonempty(row, "comment");
            rel.relation.row_count_estimate = rs.u64(row, "row_estimate");
            rel.relation.avg_row_length = rs.u64(row, "avg_row_length");
            let size = rs.u64(row, "data_length").unwrap_or(0)
                + rs.u64(row, "index_length").unwrap_or(0);
            if size > 0 {
                rel.relation.size_bytes = Some(size);
            }
            rel.relation.dialect = Some(RelationDialectAttrs::Mysql(MysqlRelationAttrs {
                engine: rs.nonempty(row, "engine"),
                row_format: rs.nonempty(row, "row_format"),
                auto_increment: rs.u64(row, "auto_increment"),
                version: rs.u64(row, "version"),
                checksum: rs.u64(row, "checksum"),
                create_options: rs.nonempty(row, "create_options"),
                table_collation: rs.nonempty(row, "table_collation"),
                data_free: rs.u64(row, "data_free"),
                max_data_length: rs.u64(row, "max_data_length"),
                max_index_length: rs.u64(row, "max_index_length"),
                check_time: rs.nonempty(row, "check_time"),
                created_at: rs.nonempty(row, "created_at"),
                updated_at: rs.nonempty(row, "updated_at"),
                ..Default::default()
            }));
            set_source(rel, Dialect::Mysql);
        }
    }

    for rs in results_of(results, MetadataQueryKind::Views) {
        for row in 0..rs.rows.len() {
            let Some(table) = rs.nonempty(row, "relation_name") else {
                continue;
            };
            let Some(idx) = find_relation_idx(
                snapshot,
                None,
                rs.nonempty(row, "schema_name").as_deref(),
                &table,
            ) else {
                continue;
            };
            let rel = &mut snapshot.relations[idx];
            rel.relation.view_definition = rs.nonempty(row, "view_definition");
            let attrs = mysql_relation_attrs(&mut rel.relation);
            attrs.view_check_option = rs.nonempty(row, "check_option");
            attrs.view_is_updatable = rs.nonempty(row, "is_updatable");
            attrs.view_definer = rs.nonempty(row, "definer");
            attrs.view_security_type = rs.nonempty(row, "security_type");
        }
    }

    for rs in results_of(results, MetadataQueryKind::Columns) {
        for row in 0..rs.rows.len() {
            let Some(table) = rs.nonempty(row, "table_name") else {
                continue;
            };
            let Some(name) = rs.nonempty(row, "column_name") else {
                continue;
            };
            let Some(idx) = find_relation_idx(
                snapshot,
                None,
                rs.nonempty(row, "schema_name").as_deref(),
                &table,
            ) else {
                continue;
            };
            let raw_type = rs.text(row, "raw_type").unwrap_or_default();
            let extra_text = rs.text(row, "extra").unwrap_or_default();
            let extra_lower = extra_text.to_ascii_lowercase();
            let gen_expr = rs.nonempty(row, "generation_expression");
            let generated = extra_lower.contains("virtual generated")
                || extra_lower.contains("stored generated");
            let hidden = extra_lower
                .split(|c: char| !c.is_ascii_alphanumeric() && c != '_')
                .any(|token| token.eq_ignore_ascii_case("invisible"));
            let auto_increment = extra_lower.contains("auto_increment");
            let data_type = rs.nonempty(row, "data_type");
            let column_key = rs.nonempty(row, "column_key");
            let dialect = Some(ColumnDialectAttrs::Mysql(MysqlColumnAttrs {
                data_type,
                column_key: column_key.clone(),
                extra: (!extra_text.is_empty()).then_some(extra_text),
                numeric_precision: rs.u64(row, "numeric_precision"),
                numeric_scale: rs.i64(row, "numeric_scale"),
                character_max_length: rs.u64(row, "character_max_length"),
                character_octet_length: rs.u64(row, "character_octet_length"),
                datetime_precision: rs.u64(row, "datetime_precision"),
                privileges: rs.nonempty(row, "privileges"),
            }));
            let col = ColumnMetadata {
                name,
                ordinal: rs.u64(row, "ordinal").unwrap_or(0) as u32,
                data_type: parse_type(Dialect::Mysql, &raw_type),
                raw_type,
                nullable: if rs.boolish(row, "is_nullable").unwrap_or(true) {
                    Nullable::Yes
                } else {
                    Nullable::No
                },
                default: rs.nonempty(row, "column_default"),
                generated,
                generation_expression: if generated { gen_expr } else { None },
                identity: None,
                auto_increment,
                collation: rs.nonempty(row, "collation_name"),
                charset: rs.nonempty(row, "charset_name"),
                comment: rs.nonempty(row, "comment"),
                hidden,
                primary_key: column_key
                    .as_deref()
                    .is_some_and(|k| k.eq_ignore_ascii_case("PRI")),
                dialect,
                extra: BTreeMap::new(),
            };
            let rel = &mut snapshot.relations[idx];
            if rel
                .columns
                .iter()
                .any(|c| c.name.eq_ignore_ascii_case(&col.name))
            {
                continue;
            }
            rel.columns.push(col);
        }
    }

    for rs in results_of(results, MetadataQueryKind::Constraints) {
        let mut by_key: HashMap<String, usize> = HashMap::new();
        for row in 0..rs.rows.len() {
            let Some(table) = rs.nonempty(row, "table_name") else {
                continue;
            };
            let Some(con_name) = rs.nonempty(row, "constraint_name") else {
                continue;
            };
            let Some(idx) = find_relation_idx(
                snapshot,
                None,
                rs.nonempty(row, "schema_name").as_deref(),
                &table,
            ) else {
                continue;
            };
            let con_type = rs.text(row, "constraint_type").unwrap_or_default();
            let kind = match con_type.to_ascii_uppercase().as_str() {
                "PRIMARY KEY" => ConstraintKind::PrimaryKey,
                "UNIQUE" => ConstraintKind::Unique,
                "FOREIGN KEY" => ConstraintKind::ForeignKey,
                "CHECK" => ConstraintKind::Check,
                other => ConstraintKind::Other {
                    raw: other.to_string(),
                },
            };
            let key = format!("{}|{}|{}", idx, con_name, con_type);
            let pos = if let Some(pos) = by_key.get(&key).copied() {
                pos
            } else {
                let position = snapshot.relations[idx].constraints.len();
                snapshot.relations[idx]
                    .constraints
                    .push(ConstraintMetadata {
                        name: Some(con_name.clone()),
                        kind,
                        columns: Vec::new(),
                        referenced: None,
                        expression: rs.nonempty(row, "check_clause"),
                        deferrable: false,
                        initially_deferred: false,
                        enforced: rs.boolish(row, "enforced"),
                        validated: rs.boolish(row, "enforced"),
                        comment: None,
                        dialect: Some(ConstraintDialectAttrs::Mysql(MysqlConstraintAttrs {
                            enforced_raw: rs.nonempty(row, "enforced"),
                        })),
                        options: BTreeMap::new(),
                    });
                by_key.insert(key, position);
                position
            };
            if let Some(col) = rs.nonempty(row, "column_name") {
                push_unique(
                    &mut snapshot.relations[idx].constraints[pos].columns,
                    col.clone(),
                );
                if matches!(
                    snapshot.relations[idx].constraints[pos].kind,
                    ConstraintKind::PrimaryKey
                ) {
                    if let Some(ci) = column_index_in(&snapshot.relations[idx], &col) {
                        snapshot.relations[idx].columns[ci as usize].primary_key = true;
                    }
                }
            }
            if matches!(
                snapshot.relations[idx].constraints[pos].kind,
                ConstraintKind::ForeignKey
            ) {
                let ref_schema = rs.nonempty(row, "ref_schema_name");
                let ref_table = rs.nonempty(row, "ref_table_name").unwrap_or_default();
                let constraint = &mut snapshot.relations[idx].constraints[pos];
                let fk = constraint
                    .referenced
                    .get_or_insert_with(|| ForeignKeyMetadata {
                        name: Some(con_name.clone()),
                        columns: Vec::new(),
                        referenced_relation: ObjectName {
                            catalog: None,
                            schema: ref_schema.clone(),
                            name: ref_table.clone(),
                        },
                        referenced_columns: Vec::new(),
                        on_update: dendro_ir::meta::ReferentialAction::NoAction,
                        on_delete: dendro_ir::meta::ReferentialAction::NoAction,
                        match_type: None,
                        deferrable: false,
                        initially_deferred: false,
                    });
                if !ref_table.is_empty() {
                    fk.referenced_relation = ObjectName {
                        catalog: None,
                        schema: ref_schema,
                        name: ref_table,
                    };
                }
                if let Some(col) = rs.nonempty(row, "column_name") {
                    push_unique(&mut fk.columns, col);
                }
                if let Some(col) = rs.nonempty(row, "ref_column_name") {
                    push_unique(&mut fk.referenced_columns, col);
                }
                if let Some(v) = rs.nonempty(row, "match_option") {
                    fk.match_type = Some(v);
                }
                if let Some(v) = rs.nonempty(row, "on_update") {
                    fk.on_update = dendro_ir::meta::ReferentialAction::from_name(&v);
                }
                if let Some(v) = rs.nonempty(row, "on_delete") {
                    fk.on_delete = dendro_ir::meta::ReferentialAction::from_name(&v);
                }
            }
        }
    }

    for rs in results_of(results, MetadataQueryKind::Indexes) {
        let mut by_key: HashMap<String, usize> = HashMap::new();
        for row in 0..rs.rows.len() {
            let Some(table) = rs.nonempty(row, "table_name") else {
                continue;
            };
            let Some(index_name) = rs.nonempty(row, "index_name") else {
                continue;
            };
            let Some(idx) = find_relation_idx(
                snapshot,
                None,
                rs.nonempty(row, "schema_name").as_deref(),
                &table,
            ) else {
                continue;
            };
            let key = format!("{}|{}", idx, index_name);
            let pos = if let Some(pos) = by_key.get(&key).copied() {
                pos
            } else {
                let relation_name = snapshot.relations[idx].relation.name.clone();
                let pos = snapshot.relations[idx].indexes.len();
                snapshot.relations[idx].indexes.push(IndexMetadata {
                    name: index_name.clone(),
                    relation: relation_name,
                    method: index_method(&rs.text(row, "method").unwrap_or_default()),
                    unique: rs.u64(row, "non_unique").unwrap_or(1) == 0,
                    primary: index_name.eq_ignore_ascii_case("PRIMARY"),
                    columns: Vec::new(),
                    include_columns: Vec::new(),
                    predicate: None,
                    tablespace: None,
                    comment: rs.nonempty(row, "comment"),
                    valid: true,
                    ready: true,
                    origin: None,
                    definition: None,
                    dialect: Some(IndexDialectAttrs::Mysql(MysqlIndexAttrs {
                        is_visible: rs.boolish(row, "is_visible"),
                        cardinality: rs.u64(row, "cardinality"),
                        nullable: rs.boolish(row, "nullable"),
                        packed: rs.nonempty(row, "packed"),
                    })),
                    options: BTreeMap::new(),
                });
                by_key.insert(key, pos);
                pos
            };
            let coll = rs.text(row, "collation_code").unwrap_or_default();
            let order = match coll.to_ascii_uppercase().as_str() {
                "D" => SortOrder::Desc,
                "A" => SortOrder::Asc,
                _ => SortOrder::Default,
            };
            let column = rs.nonempty(row, "column_name");
            let expression = rs.nonempty(row, "key_expression");
            let prefix = rs.u64(row, "prefix_length").map(|v| v as u32);
            let ordinal = rs.u64(row, "ordinal").unwrap_or(0) as u32;
            let index = &mut snapshot.relations[idx].indexes[pos];
            index.columns.push(IndexColumnMetadata {
                ordinal,
                column,
                expression,
                order,
                nulls: NullsOrder::Default,
                collation: None,
                opclass: None,
                prefix_length: prefix,
                included: false,
                extra: BTreeMap::new(),
            });
        }
    }

    for rs in results_of(results, MetadataQueryKind::Triggers) {
        for row in 0..rs.rows.len() {
            let Some(table) = rs.nonempty(row, "table_name") else {
                continue;
            };
            let Some(name) = rs.nonempty(row, "trigger_name") else {
                continue;
            };
            let Some(idx) = find_relation_idx(
                snapshot,
                None,
                rs.nonempty(row, "schema_name").as_deref(),
                &table,
            ) else {
                continue;
            };
            let relation_name = snapshot.relations[idx].relation.name.clone();
            snapshot.relations[idx].triggers.push(TriggerMetadata {
                name,
                relation: relation_name,
                timing: rs.nonempty(row, "timing"),
                events: rs.nonempty(row, "event").into_iter().collect(),
                definition: rs.nonempty(row, "definition").unwrap_or_default(),
                enabled: None,
                comment: None,
                dialect: Some(TriggerDialectAttrs::Mysql(MysqlTriggerAttrs {
                    orientation: rs.nonempty(row, "orientation"),
                    action_order: rs.u64(row, "ordinal"),
                    action_condition: rs.nonempty(row, "action_condition"),
                    action_reference_old_table: rs.nonempty(row, "action_reference_old_table"),
                    action_reference_new_table: rs.nonempty(row, "action_reference_new_table"),
                    action_reference_old_row: rs.nonempty(row, "action_reference_old_row"),
                    action_reference_new_row: rs.nonempty(row, "action_reference_new_row"),
                    created: rs.nonempty(row, "created"),
                    sql_mode: rs.nonempty(row, "sql_mode"),
                    definer: rs.nonempty(row, "definer"),
                    character_set_client: rs.nonempty(row, "character_set_client"),
                    collation_connection: rs.nonempty(row, "collation_connection"),
                    database_collation: rs.nonempty(row, "database_collation"),
                })),
                options: BTreeMap::new(),
            });
        }
    }

    for rs in results_of(results, MetadataQueryKind::Statistics) {
        for row in 0..rs.rows.len() {
            let Some(table) = rs.nonempty(row, "table_name") else {
                continue;
            };
            let Some(col) = rs.nonempty(row, "column_name") else {
                continue;
            };
            let Some(idx) = find_relation_idx(
                snapshot,
                None,
                rs.nonempty(row, "schema_name").as_deref(),
                &table,
            ) else {
                continue;
            };
            let rel = &mut snapshot.relations[idx];
            let stats = rel
                .statistics
                .get_or_insert_with(RelationStatistics::default);
            let cs = stats.columns.entry(col).or_default();
            cs.dialect =
                Some(ColumnStatisticsDialectAttrs::Mysql(MysqlColumnStatsAttrs {
                    histogram_json: rs.nonempty(row, "histogram_json"),
                }));
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// DuckDB decoding
// ---------------------------------------------------------------------------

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

fn decode_duckdb(
    snapshot: &mut MetadataSnapshot,
    results: &[(MetadataQueryKind, MetadataResultSet)],
) -> MetaResult<()> {
    for rs in results_of(results, MetadataQueryKind::Schemas) {
        for row in 0..rs.rows.len() {
            let Some(name) = rs.nonempty(row, "schema_name") else {
                continue;
            };
            snapshot.schemas.push(SchemaMeta {
                catalog: rs.nonempty(row, "catalog_name"),
                is_system: rs.boolish(row, "is_system").unwrap_or(false)
                    || name.eq_ignore_ascii_case("information_schema")
                    || name.eq_ignore_ascii_case("pg_catalog"),
                name,
                dialect: Some(SchemaDialectAttrs::Duckdb(DuckdbSchemaAttrs {
                    sql: rs.nonempty(row, "schema_sql"),
                })),
                ..Default::default()
            });
        }
    }

    for rs in results_of(results, MetadataQueryKind::Relations) {
        for row in 0..rs.rows.len() {
            let Some(name) = rs.nonempty(row, "relation_name") else {
                continue;
            };
            let schema = rs.nonempty(row, "schema_name");
            let catalog = rs.nonempty(row, "catalog_name");
            let kind_raw = rs.text(row, "relation_kind").unwrap_or_default();
            let kind = match kind_raw.to_ascii_lowercase().as_str() {
                "table" => RelationKind::Table,
                "view" => RelationKind::View,
                other => RelationKind::Other {
                    raw: other.to_string(),
                },
            };
            let idx = ensure_relation(
                snapshot,
                catalog.as_deref(),
                schema.as_deref(),
                &name,
                kind.clone(),
            );
            let rel = &mut snapshot.relations[idx];
            let sql = rs.nonempty(row, "create_sql");
            if let Some(sql) = &sql {
                if matches!(kind, RelationKind::View) {
                    rel.relation.view_definition = extract_view_select(sql).or(Some(sql.clone()));
                }
            }
            rel.relation.dialect = Some(RelationDialectAttrs::Duckdb(DuckdbRelationAttrs {
                sql,
                internal: rs.boolish(row, "internal"),
            }));
            set_source(rel, Dialect::Duckdb);
        }
    }

    for rs in results_of(results, MetadataQueryKind::Columns) {
        for row in 0..rs.rows.len() {
            let Some(table) = rs.nonempty(row, "table_name") else {
                continue;
            };
            let Some(name) = rs.nonempty(row, "column_name") else {
                continue;
            };
            let Some(idx) = find_relation_idx(
                snapshot,
                rs.nonempty(row, "catalog_name").as_deref(),
                rs.nonempty(row, "schema_name").as_deref(),
                &table,
            ) else {
                continue;
            };
            let raw_type = rs.text(row, "raw_type").unwrap_or_default();
            let dialect = Some(ColumnDialectAttrs::Duckdb(DuckdbColumnAttrs {
                internal: rs.boolish(row, "internal"),
            }));
            let col = ColumnMetadata {
                name,
                ordinal: rs.u64(row, "ordinal").unwrap_or(0) as u32,
                data_type: parse_type(Dialect::Duckdb, &raw_type),
                raw_type,
                nullable: if rs.boolish(row, "is_nullable").unwrap_or(true) {
                    Nullable::Yes
                } else {
                    Nullable::No
                },
                default: rs.nonempty(row, "column_default"),
                generated: false,
                generation_expression: None,
                identity: None,
                auto_increment: false,
                collation: None,
                charset: None,
                comment: rs.nonempty(row, "comment"),
                hidden: false,
                primary_key: false,
                dialect,
                extra: BTreeMap::new(),
            };
            let rel = &mut snapshot.relations[idx];
            if rel
                .columns
                .iter()
                .any(|c| c.name.eq_ignore_ascii_case(&col.name))
            {
                continue;
            }
            rel.columns.push(col);
        }
    }

    for rs in results_of(results, MetadataQueryKind::Constraints) {
        let mut by_key: HashMap<String, usize> = HashMap::new();
        for row in 0..rs.rows.len() {
            let Some(table) = rs.nonempty(row, "table_name") else {
                continue;
            };
            let Some(idx) = find_relation_idx(
                snapshot,
                rs.nonempty(row, "database_name")
                    .or_else(|| rs.nonempty(row, "catalog_name"))
                    .as_deref(),
                rs.nonempty(row, "schema_name").as_deref(),
                &table,
            ) else {
                continue;
            };
            let con_text = rs.nonempty(row, "constraint_text").unwrap_or_default();
            let con_type = rs.nonempty(row, "constraint_type").unwrap_or_default();
            let kind = duckdb_constraint_kind(&con_type);
            let con_index = rs
                .nonempty(row, "constraint_index")
                .unwrap_or_else(|| con_text.clone());
            let key = format!("{}|{}|{}", idx, con_index, con_type);
            let pos = if let Some(pos) = by_key.get(&key).copied() {
                pos
            } else {
                let name = rs
                    .nonempty(row, "constraint_name")
                    .or_else(|| extract_constraint_name(&con_text));
                let expression =
                    if matches!(kind, ConstraintKind::Check | ConstraintKind::Other { .. }) {
                        Some(con_text.clone())
                    } else {
                        None
                    };
                let referenced = if matches!(kind, ConstraintKind::ForeignKey) {
                    parse_fk_text(&con_text)
                } else {
                    None
                };
                let position = snapshot.relations[idx].constraints.len();
                snapshot.relations[idx]
                    .constraints
                    .push(ConstraintMetadata {
                        name,
                        kind,
                        columns: Vec::new(),
                        referenced,
                        expression,
                        deferrable: false,
                        initially_deferred: false,
                        enforced: Some(true),
                        validated: Some(true),
                        comment: None,
                        dialect: Some(ConstraintDialectAttrs::Duckdb(DuckdbConstraintAttrs {
                            constraint_index: rs.u64(row, "constraint_index"),
                            constraint_text: (!con_text.is_empty()).then(|| con_text.clone()),
                        })),
                        options: BTreeMap::new(),
                    });
                by_key.insert(key, position);
                position
            };
            let cols = rs.list(row, "constraint_column_names");
            let cols = if cols.is_empty() {
                let idx_list: Vec<usize> = rs
                    .list(row, "constraint_column_indexes")
                    .iter()
                    .filter_map(|s| s.parse::<usize>().ok())
                    .collect();
                idx_list
                    .into_iter()
                    .filter_map(|i| snapshot.relations[idx].columns.get(i).map(|c| c.name.clone()))
                    .collect()
            } else {
                cols
            };
            let is_pk = matches!(
                snapshot.relations[idx].constraints[pos].kind,
                ConstraintKind::PrimaryKey
            );
            for col in cols {
                push_unique(
                    &mut snapshot.relations[idx].constraints[pos].columns,
                    col.clone(),
                );
                if is_pk {
                    if let Some(ci) = column_index_in(&snapshot.relations[idx], &col) {
                        snapshot.relations[idx].columns[ci as usize].primary_key = true;
                    }
                }
            }
            let constraint = &mut snapshot.relations[idx].constraints[pos];
            if let Some(fk) = constraint.referenced.as_mut() {
                for col in constraint.columns.clone() {
                    push_unique(&mut fk.columns, col);
                }
            }
        }
    }

    for rs in results_of(results, MetadataQueryKind::Indexes) {
        for row in 0..rs.rows.len() {
            let Some(table) = rs.nonempty(row, "table_name") else {
                continue;
            };
            let Some(index_name) = rs.nonempty(row, "index_name") else {
                continue;
            };
            let Some(idx) = find_relation_idx(
                snapshot,
                rs.nonempty(row, "database_name")
                    .or_else(|| rs.nonempty(row, "catalog_name"))
                    .as_deref(),
                rs.nonempty(row, "schema_name").as_deref(),
                &table,
            ) else {
                continue;
            };
            let sql = rs.nonempty(row, "sql");
            let raw_expressions = rs.list(row, "expressions");
            let parsed_index = sql.as_deref().and_then(parse_duckdb_index_def);
            let columns = if raw_expressions.is_empty() {
                parsed_index
                    .as_ref()
                    .map(|p| p.columns.clone())
                    .unwrap_or_default()
            } else {
                raw_expressions
            };
            let predicate = parsed_index
                .as_ref()
                .and_then(|p| p.predicate.clone())
                .or_else(|| sql.as_deref().and_then(extract_where_clause));
            let unique = rs
                .boolish(row, "is_unique")
                .or_else(|| {
                    sql.as_deref()
                        .map(|s| s.to_ascii_uppercase().contains("UNIQUE INDEX"))
                })
                .unwrap_or(false);
            let primary = rs.boolish(row, "is_primary").unwrap_or(false);
            let relation_name = snapshot.relations[idx].relation.name.clone();
            let index_cols: Vec<IndexColumnMetadata> = columns
                .into_iter()
                .enumerate()
                .map(|(i, value)| {
                    let (expr, order, nulls) = if let Some(parsed) = &parsed_index {
                        let key = parsed
                            .keys
                            .get(i)
                            .map(|k| (k.expression.clone(), k.order, k.nulls))
                            .unwrap_or((value.clone(), SortOrder::Asc, NullsOrder::Default));
                        key
                    } else {
                        (value.clone(), SortOrder::Asc, NullsOrder::Default)
                    };
                    let is_simple = snapshot.relations[idx]
                        .columns
                        .iter()
                        .any(|c| c.name.eq_ignore_ascii_case(&expr));
                    IndexColumnMetadata {
                        ordinal: i as u32,
                        column: if is_simple { Some(expr.clone()) } else { None },
                        expression: if is_simple { None } else { Some(expr) },
                        order,
                        nulls,
                        collation: None,
                        opclass: None,
                        prefix_length: None,
                        included: false,
                        extra: BTreeMap::new(),
                    }
                })
                .collect();
            snapshot.relations[idx].indexes.push(IndexMetadata {
                name: index_name,
                relation: relation_name,
                method: IndexMethod::BTree,
                unique,
                primary,
                columns: index_cols,
                include_columns: Vec::new(),
                predicate,
                tablespace: None,
                comment: None,
                valid: true,
                ready: true,
                origin: None,
                definition: sql,
                dialect: Some(IndexDialectAttrs::Duckdb(DuckdbIndexAttrs {
                    database_oid: rs.u64(row, "database_oid"),
                    schema_oid: rs.u64(row, "schema_oid"),
                    table_oid: rs.u64(row, "table_oid"),
                    index_oid: rs.u64(row, "index_oid"),
                })),
                options: BTreeMap::new(),
            });
        }
    }

    for rs in results_of(results, MetadataQueryKind::Statistics) {
        for row in 0..rs.rows.len() {
            let Some(table) = rs.nonempty(row, "table_name") else {
                continue;
            };
            let Some(idx) = find_relation_idx(
                snapshot,
                rs.nonempty(row, "catalog_name").as_deref(),
                rs.nonempty(row, "schema_name").as_deref(),
                &table,
            ) else {
                continue;
            };
            let rel = &mut snapshot.relations[idx];
            let stats = rel
                .statistics
                .get_or_insert_with(RelationStatistics::default);
            stats.dialect = Some(RelationStatisticsDialectAttrs::Duckdb(
                DuckdbRelationStatsAttrs {
                    estimated_size: rs.u64(row, "estimated_size"),
                },
            ));
            if let Some(rows) = rs
                .u64(row, "row_count")
                .or_else(|| rs.u64(row, "estimated_size"))
            {
                stats.row_count = Some(rows);
                rel.relation.row_count_estimate = Some(rows);
            }
            if let Some(bytes) = rs.u64(row, "total_bytes") {
                stats.total_bytes = Some(bytes);
            }
        }
    }
    Ok(())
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

#[derive(Debug, Clone)]
struct ParsedIndexKey {
    expression: String,
    order: SortOrder,
    nulls: NullsOrder,
}

#[derive(Debug, Clone, Default)]
struct ParsedIndexDef {
    columns: Vec<String>,
    keys: Vec<ParsedIndexKey>,
    predicate: Option<String>,
}

fn parse_duckdb_index_def(sql: &str) -> Option<ParsedIndexDef> {
    let open = sql.find('(')?;
    let mut depth = 0usize;
    let mut close = None;
    for (i, ch) in sql[open..].char_indices() {
        match ch {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    close = Some(open + i);
                    break;
                }
            }
            _ => {}
        }
    }
    let close = close?;
    let raw = parse_text_list(&sql[open + 1..close]);
    let mut columns = Vec::new();
    let mut keys = Vec::new();
    for item in raw {
        let item = item.trim().to_string();
        let (expr, order, nulls) = parse_key_tail(&item);
        let expr = expr.trim().to_string();
        if !expr.is_empty() {
            columns.push(expr.clone());
            keys.push(ParsedIndexKey {
                expression: expr,
                order,
                nulls,
            });
        }
    }
    Some(ParsedIndexDef {
        columns,
        keys,
        predicate: extract_where_clause(sql),
    })
}

fn parse_key_tail(item: &str) -> (String, SortOrder, NullsOrder) {
    let tokens: Vec<&str> = item.split_whitespace().collect();
    let mut order = SortOrder::Asc;
    let mut nulls = NullsOrder::Default;
    let mut end = tokens.len();
    let upper: Vec<String> = tokens.iter().map(|t| t.to_ascii_uppercase()).collect();
    if end >= 2 && upper[end - 2] == "NULLS" {
        match upper[end - 1].as_str() {
            "FIRST" => nulls = NullsOrder::First,
            "LAST" => nulls = NullsOrder::Last,
            _ => {}
        }
        end -= 2;
    }
    if end >= 1 {
        match upper[end - 1].as_str() {
            "DESC" => {
                order = SortOrder::Desc;
                end -= 1;
            }
            "ASC" => {
                order = SortOrder::Asc;
                end -= 1;
            }
            _ => {}
        }
    }
    let expr = tokens[..end].join(" ");
    if expr.ends_with(')') {
        (item.to_string(), SortOrder::Asc, NullsOrder::Default)
    } else {
        (expr, order, nulls)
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
    let ref_table = raw_table.rsplit('.').next().unwrap_or(raw_table).trim_matches('"');
    let mut referenced_columns = Vec::new();
    if let Some(open) = rest.find('(') {
        if let Some(close) = rest[open + 1..].find(')') {
            referenced_columns = parse_text_list(&rest[open + 1..open + 1 + close]);
        }
    }
    let tail = rest[table_end..].to_ascii_uppercase();
    let on_delete = if let Some(pos) = tail.find("ON DELETE") {
        let after = rest[table_end + pos + "ON DELETE".len()..].trim();
        let action: String = after
            .split_whitespace()
            .take(2)
            .collect::<Vec<_>>()
            .join(" ");
        dendro_ir::meta::ReferentialAction::from_name(&action)
    } else {
        dendro_ir::meta::ReferentialAction::NoAction
    };
    let on_update = if let Some(pos) = tail.find("ON UPDATE") {
        let after = rest[table_end + pos + "ON UPDATE".len()..].trim();
        let action: String = after
            .split_whitespace()
            .take(2)
            .collect::<Vec<_>>()
            .join(" ");
        dendro_ir::meta::ReferentialAction::from_name(&action)
    } else {
        dendro_ir::meta::ReferentialAction::NoAction
    };
    Some(ForeignKeyMetadata {
        name: None,
        columns: Vec::new(),
        referenced_relation: ObjectName::simple(ref_table),
        referenced_columns,
        on_update,
        on_delete,
        match_type: None,
        deferrable: false,
        initially_deferred: false,
    })
}

// ---------------------------------------------------------------------------
// SQLite decoding
// ---------------------------------------------------------------------------

fn sqlite_relation_kind(raw: &str, sql: Option<&str>, schema: Option<&str>) -> RelationKind {
    let is_temp = schema.is_some_and(|s| s.eq_ignore_ascii_case("temp"));
    match raw.trim().to_ascii_lowercase().as_str() {
        "table" => {
            if sql.is_some_and(|s| {
                s.trim_start()
                    .to_ascii_uppercase()
                    .starts_with("CREATE VIRTUAL TABLE")
            }) {
                RelationKind::VirtualTable
            } else if is_temp {
                RelationKind::TemporaryTable
            } else {
                RelationKind::Table
            }
        }
        "view" => RelationKind::View,
        "virtual table" => RelationKind::VirtualTable,
        other => RelationKind::Other {
            raw: other.to_string(),
        },
    }
}

fn decode_sqlite(
    snapshot: &mut MetadataSnapshot,
    results: &[(MetadataQueryKind, MetadataResultSet)],
) -> MetaResult<()> {
    for rs in results_of(results, MetadataQueryKind::Schemas) {
        let name_col = rs.column_index("name");
        for row in 0..rs.rows.len() {
            if let Some(name) = name_col
                .and_then(|c| rs.rows.get(row).and_then(|r| r.get(c)))
                .and_then(|v| v.as_deref())
            {
                snapshot.schemas.push(SchemaMeta {
                    name: name.to_string(),
                    is_system: name == "temp",
                    dialect: Some(SchemaDialectAttrs::Sqlite(SqliteSchemaAttrs {
                        file: rs.nonempty(row, "file"),
                    })),
                    ..Default::default()
                });
            }
        }
    }

    for rs in results_of(results, MetadataQueryKind::Relations) {
        for row in 0..rs.rows.len() {
            let Some(name) = rs.nonempty(row, "name") else {
                continue;
            };
            let schema = rs.nonempty(row, "schema_name");
            let type_raw = rs.text(row, "type").unwrap_or_default();
            let sql = rs.nonempty(row, "sql");
            let kind = sqlite_relation_kind(&type_raw, sql.as_deref(), schema.as_deref());
            let idx = ensure_relation(snapshot, None, schema.as_deref(), &name, kind.clone());
            let rel = &mut snapshot.relations[idx];
            if kind == RelationKind::View {
                rel.relation.view_definition = sql.clone();
            }
            rel.relation.dialect = Some(RelationDialectAttrs::Sqlite(SqliteRelationAttrs {
                sql,
                without_rowid: None,
                strict: None,
            }));
            set_source(rel, Dialect::Sqlite);
        }
    }

    for rs in results_of(results, MetadataQueryKind::Columns) {
        for row in 0..rs.rows.len() {
            let Some(table) = rs.nonempty(row, "table_name") else {
                continue;
            };
            let Some(name) = rs
                .nonempty(row, "name")
                .or_else(|| rs.nonempty(row, "column_name"))
            else {
                continue;
            };
            let Some(idx) = find_relation_idx(
                snapshot,
                None,
                rs.nonempty(row, "schema_name").as_deref(),
                &table,
            ) else {
                continue;
            };
            let raw_type = rs.text(row, "type").unwrap_or_default();
            let hidden = rs.i64(row, "hidden").unwrap_or(0);
            let generated = hidden == 2 || hidden == 3;
            let pk = rs.i64(row, "pk").unwrap_or(0);
            let dialect = Some(ColumnDialectAttrs::Sqlite(SqliteColumnAttrs {
                hidden_code: Some(hidden),
                pk_position: Some(pk),
            }));
            let col = ColumnMetadata {
                name,
                ordinal: rs.u64(row, "cid").unwrap_or(0) as u32,
                data_type: parse_type(Dialect::Sqlite, &raw_type),
                raw_type,
                nullable: if rs.i64(row, "notnull").unwrap_or(0) == 0 {
                    Nullable::Yes
                } else {
                    Nullable::No
                },
                default: rs.nonempty(row, "dflt_value"),
                generated,
                generation_expression: None,
                identity: None,
                auto_increment: false,
                collation: None,
                charset: None,
                comment: None,
                hidden: hidden == 1,
                primary_key: pk > 0,
                dialect,
                extra: BTreeMap::new(),
            };
            let rel = &mut snapshot.relations[idx];
            if rel
                .columns
                .iter()
                .any(|c| c.name.eq_ignore_ascii_case(&col.name))
            {
                continue;
            }
            rel.columns.push(col);
        }
    }

    // Enrich from CREATE TABLE DDL now that columns are known (constraints,
    // collation, generated expressions, autoincrement, check expressions).
    for rel in &mut snapshot.relations {
        let sql = match &rel.relation.dialect {
            Some(RelationDialectAttrs::Sqlite(attrs)) => attrs.sql.clone(),
            _ => None,
        };
        if let Some(sql) = sql {
            enrich_sqlite_ddl(rel, &sql);
        }
    }

    // Primary key constraint from table_xinfo pk ordering when DDL was absent.
    for rel in &mut snapshot.relations {
        if !rel
            .constraints
            .iter()
            .any(|c| matches!(c.kind, ConstraintKind::PrimaryKey))
        {
            let mut pk_cols: Vec<(i64, String)> = rel
                .columns
                .iter()
                .filter(|c| c.primary_key)
                .map(|c| {
                    let order = match &c.dialect {
                        Some(ColumnDialectAttrs::Sqlite(attrs)) => attrs.pk_position,
                        _ => None,
                    }
                    .unwrap_or(c.ordinal as i64 + 1);
                    (order, c.name.clone())
                })
                .collect();
            if !pk_cols.is_empty() {
                pk_cols.sort_by_key(|(p, _)| *p);
                rel.constraints.push(ConstraintMetadata {
                    name: Some("PRIMARY".into()),
                    kind: ConstraintKind::PrimaryKey,
                    columns: pk_cols.into_iter().map(|(_, n)| n).collect(),
                    referenced: None,
                    expression: None,
                    deferrable: false,
                    initially_deferred: false,
                    enforced: Some(true),
                    validated: Some(true),
                    comment: None,
                    dialect: None,
                    options: BTreeMap::new(),
                });
            }
        }
    }

    defer_sqlite_foreign_keys(snapshot, results);

    let mut index_sql_by_key: HashMap<(String, String), String> = HashMap::new();
    for rs in results_of(results, MetadataQueryKind::Indexes) {
        for row in 0..rs.rows.len() {
            let Some(table) = rs.nonempty(row, "table_name") else {
                continue;
            };
            let Some(name) = rs.nonempty(row, "name") else {
                continue;
            };
            let schema = rs.nonempty(row, "schema_name").unwrap_or_default();
            if let Some(sql) = rs.nonempty(row, "sql") {
                index_sql_by_key.insert((format!("{}|{}", schema, table), name), sql);
            }
        }
    }

    #[derive(Clone)]
    struct IndexColumnRow {
        seqno: usize,
        name: Option<String>,
        desc: bool,
        collation: Option<String>,
        included: bool,
    }
    let mut index_columns_by_name: HashMap<String, Vec<IndexColumnRow>> = HashMap::new();
    for rs in results_of(results, MetadataQueryKind::IndexColumns) {
        for row in 0..rs.rows.len() {
            let Some(index_name) = rs.nonempty(row, "index_name") else {
                continue;
            };
            let schema = rs.nonempty(row, "schema_name").unwrap_or_default();
            let seqno = rs.u64(row, "seqno").unwrap_or(0) as usize;
            let key = format!("{}|{}", schema, index_name);
            let is_key = rs.i64(row, "key").unwrap_or(1) != 0;
            index_columns_by_name
                .entry(key)
                .or_default()
                .push(IndexColumnRow {
                    seqno,
                    name: rs.nonempty(row, "name"),
                    desc: rs.i64(row, "desc").unwrap_or(0) != 0,
                    collation: rs.nonempty(row, "coll"),
                    included: !is_key,
                });
        }
    }

    for rs in results_of(results, MetadataQueryKind::IndexList) {
        for row in 0..rs.rows.len() {
            let Some(table) = rs.nonempty(row, "table_name") else {
                continue;
            };
            let Some(index_name) = rs.nonempty(row, "name") else {
                continue;
            };
            let schema = rs
                .nonempty(row, "schema_name")
                .unwrap_or_else(|| "main".into());
            let Some(idx) = find_relation_idx(snapshot, None, Some(&schema), &table) else {
                continue;
            };
            let origin = rs.text(row, "origin").unwrap_or_default();
            let unique = rs.boolish(row, "unique").unwrap_or(false);
            let partial = rs.boolish(row, "partial").unwrap_or(false);
            let key = format!("{}|{}", schema, index_name);
            let mut cols = index_columns_by_name.remove(&key).unwrap_or_default();
            cols.sort_by_key(|r| r.seqno);
            let include_columns: Vec<String> = cols
                .iter()
                .filter(|r| r.included)
                .filter_map(|r| r.name.clone())
                .collect();
            let key_rows: Vec<IndexColumnRow> = cols.into_iter().filter(|r| !r.included).collect();
            let sql = index_sql_by_key
                .remove(&(format!("{}|{}", schema, table), index_name.clone()));
            let parsed_index = sql.as_deref().and_then(parse_sqlite_index_def);
            let predicate = parsed_index
                .as_ref()
                .and_then(|p| p.predicate.clone())
                .or_else(|| {
                    if partial {
                        sql.as_deref().and_then(extract_where_clause)
                    } else {
                        None
                    }
                });
            let index_cols: Vec<IndexColumnMetadata> = key_rows
                .into_iter()
                .enumerate()
                .map(|(pos, r)| {
                    let parsed_key = parsed_index
                        .as_ref()
                        .and_then(|p| p.keys.get(pos))
                        .cloned();
                    let expression = if r.name.is_none() {
                        parsed_key
                            .as_ref()
                            .map(|k| k.expression.clone())
                            .or_else(|| {
                                parsed_index
                                    .as_ref()
                                    .and_then(|p| p.columns.get(pos).cloned())
                            })
                    } else {
                        None
                    };
                    let order = if r.desc {
                        SortOrder::Desc
                    } else {
                        parsed_key
                            .as_ref()
                            .map(|k| k.order)
                            .unwrap_or(SortOrder::Asc)
                    };
                    let nulls = parsed_key
                        .as_ref()
                        .map(|k| k.nulls)
                        .unwrap_or(NullsOrder::Default);
                    IndexColumnMetadata {
                        ordinal: pos as u32,
                        column: r.name,
                        expression,
                        order,
                        nulls,
                        collation: r.collation,
                        opclass: None,
                        prefix_length: None,
                        included: false,
                        extra: BTreeMap::new(),
                    }
                })
                .collect();
            let relation_name = snapshot.relations[idx].relation.name.clone();
            let is_primary = origin == "pk";
            let is_unique_constraint = origin == "u";
            let constraint_columns: Vec<String> = index_cols
                .iter()
                .filter_map(|c| c.column.clone())
                .collect();
            snapshot.relations[idx].indexes.push(IndexMetadata {
                name: index_name.clone(),
                relation: relation_name,
                method: IndexMethod::BTree,
                unique,
                primary: is_primary,
                columns: index_cols,
                include_columns,
                predicate,
                tablespace: None,
                comment: None,
                valid: true,
                ready: true,
                origin: Some(origin),
                definition: sql,
                dialect: Some(IndexDialectAttrs::Sqlite(SqliteIndexAttrs {
                    seq: rs.u64(row, "seq"),
                    partial: Some(partial),
                })),
                options: BTreeMap::new(),
            });
            if is_unique_constraint && !constraint_columns.is_empty() {
                let exists = snapshot.relations[idx].constraints.iter().any(|c| {
                    matches!(c.kind, ConstraintKind::Unique)
                        && c.columns == constraint_columns
                });
                if !exists {
                    snapshot.relations[idx]
                        .constraints
                        .push(ConstraintMetadata {
                            name: Some(index_name.clone()),
                            kind: ConstraintKind::Unique,
                            columns: constraint_columns,
                            referenced: None,
                            expression: None,
                            deferrable: false,
                            initially_deferred: false,
                            enforced: Some(true),
                            validated: Some(true),
                            comment: None,
                            dialect: None,
                            options: BTreeMap::new(),
                        });
                }
            }
        }
    }

    for rs in results_of(results, MetadataQueryKind::Triggers) {
        for row in 0..rs.rows.len() {
            let Some(table) = rs.nonempty(row, "table_name") else {
                continue;
            };
            let Some(name) = rs.nonempty(row, "name") else {
                continue;
            };
            let Some(idx) = find_relation_idx(
                snapshot,
                None,
                rs.nonempty(row, "schema_name").as_deref(),
                &table,
            ) else {
                continue;
            };
            let relation_name = snapshot.relations[idx].relation.name.clone();
            snapshot.relations[idx].triggers.push(TriggerMetadata {
                name,
                relation: relation_name,
                timing: None,
                events: Vec::new(),
                definition: rs.nonempty(row, "sql").unwrap_or_default(),
                enabled: None,
                comment: None,
                dialect: None,
                options: BTreeMap::new(),
            });
        }
    }

    for rs in results_of(results, MetadataQueryKind::Statistics) {
        for row in 0..rs.rows.len() {
            let Some(table) = rs
                .nonempty(row, "table_name")
                .or_else(|| rs.nonempty(row, "tbl"))
            else {
                continue;
            };
            let Some(idx) = find_relation_idx(
                snapshot,
                None,
                rs.nonempty(row, "schema_name").as_deref(),
                &table,
            ) else {
                continue;
            };
            let rel = &mut snapshot.relations[idx];
            let stats = rel
                .statistics
                .get_or_insert_with(RelationStatistics::default);
            if let Some(raw) = rs.nonempty(row, "stat") {
                let tokens: Vec<&str> = raw.split_whitespace().collect();
                if let Some(rows) = tokens.first().and_then(|s| s.parse::<u64>().ok()) {
                    stats.row_count.get_or_insert(rows);
                    rel.relation.row_count_estimate.get_or_insert(rows);
                }
                let dialect = stats
                    .dialect
                    .get_or_insert_with(|| {
                        RelationStatisticsDialectAttrs::Sqlite(SqliteRelationStatsAttrs::default())
                    });
                if let RelationStatisticsDialectAttrs::Sqlite(attrs) = dialect {
                    attrs.sqlite_stat1.push(SqliteStat1Entry {
                        index: rs.nonempty(row, "idx"),
                        stat: raw,
                    });
                }
            }
        }
    }
    Ok(())
}

fn defer_sqlite_foreign_keys(
    snapshot: &mut MetadataSnapshot,
    results: &[(MetadataQueryKind, MetadataResultSet)],
) {
    for rs in results_of(results, MetadataQueryKind::Constraints) {
        let mut groups: HashMap<(usize, String), usize> = HashMap::new();
        for row in 0..rs.rows.len() {
            let Some(table) = rs.nonempty(row, "table_name") else {
                continue;
            };
            let Some(idx) = find_relation_idx(
                snapshot,
                None,
                rs.nonempty(row, "schema_name").as_deref(),
                &table,
            ) else {
                continue;
            };
            let id = rs.nonempty(row, "id").unwrap_or_else(|| "0".into());
            let pragma_id = id.parse::<i64>().ok();
            let key = (idx, id);
            let pos = if let Some(pos) = groups.get(&key).copied() {
                pos
            } else {
                let ref_table = rs.nonempty(row, "table").unwrap_or_default();
                let fk = ForeignKeyMetadata {
                    name: None,
                    columns: Vec::new(),
                    referenced_relation: ObjectName::simple(ref_table),
                    referenced_columns: Vec::new(),
                    on_update: dendro_ir::meta::ReferentialAction::from_name(
                        &rs.text(row, "on_update").unwrap_or_default(),
                    ),
                    on_delete: dendro_ir::meta::ReferentialAction::from_name(
                        &rs.text(row, "on_delete").unwrap_or_default(),
                    ),
                    match_type: rs.nonempty(row, "match"),
                    deferrable: false,
                    initially_deferred: false,
                };
                let pos = snapshot.relations[idx].constraints.len();
                snapshot.relations[idx]
                    .constraints
                    .push(ConstraintMetadata {
                        name: None,
                        kind: ConstraintKind::ForeignKey,
                        columns: Vec::new(),
                        referenced: Some(fk),
                        expression: None,
                        deferrable: false,
                        initially_deferred: false,
                        enforced: Some(true),
                        validated: Some(true),
                        comment: None,
                        dialect: Some(ConstraintDialectAttrs::Sqlite(SqliteConstraintAttrs {
                            pragma_id,
                        })),
                        options: BTreeMap::new(),
                    });
                groups.insert(key, pos);
                pos
            };
            let relation_schema = snapshot.relations[idx].relation.name.schema.clone();
            let constraint = &mut snapshot.relations[idx].constraints[pos];
            if let Some(from) = rs.nonempty(row, "from") {
                push_unique(&mut constraint.columns, from.clone());
                if let Some(fk) = constraint.referenced.as_mut() {
                    push_unique(&mut fk.columns, from);
                }
            }
            if let Some(to) = rs.nonempty(row, "to") {
                if let Some(fk) = constraint.referenced.as_mut() {
                    push_unique(&mut fk.referenced_columns, to);
                }
            }
            if let Some(table) = rs.nonempty(row, "table") {
                if let Some(fk) = constraint.referenced.as_mut() {
                    fk.referenced_relation = ObjectName {
                        catalog: None,
                        schema: relation_schema,
                        name: table,
                    };
                }
            }
        }
    }
}

fn parse_sqlite_index_def(sql: &str) -> Option<ParsedIndexDef> {
    let Ok(batch) = crate::dialect::slt::parse(sql) else {
        return None;
    };
    let create = batch.stmts.iter().find_map(|cmd| match cmd {
        crate::dialect::slt::ast::SltCmd::CreateIndex(i) => Some(i),
        _ => None,
    })?;
    let mut columns = Vec::new();
    let mut keys = Vec::new();
    for item in &create.columns.items {
        let expression = crate::dialect::slt::unparse::unparse_expr(&item.expr)
            .trim()
            .to_string();
        if expression.is_empty() {
            continue;
        }
        let order = match item.sort_order {
            Some(crate::dialect::slt::ast::SortDir::Desc) => SortOrder::Desc,
            Some(crate::dialect::slt::ast::SortDir::Asc) => SortOrder::Asc,
            None => SortOrder::Asc,
        };
        let nulls = match item.sort_nulls {
            Some(crate::dialect::slt::ast::NullsSort::First) => NullsOrder::First,
            Some(crate::dialect::slt::ast::NullsSort::Last) => NullsOrder::Last,
            None => NullsOrder::Default,
        };
        columns.push(expression.clone());
        keys.push(ParsedIndexKey {
            expression,
            order,
            nulls,
        });
    }
    Some(ParsedIndexDef {
        columns,
        keys,
        predicate: create
            .where_
            .as_deref()
            .map(crate::dialect::slt::unparse::unparse_expr),
    })
}

fn enrich_sqlite_ddl(rel: &mut RelationMetadata, sql: &str) {
    let Ok(batch) = crate::dialect::slt::parse(sql) else {
        return;
    };
    for cmd in &batch.stmts {
        let crate::dialect::slt::ast::SltCmd::CreateTable(create) = cmd else {
            continue;
        };
        if !create.name.text.eq_ignore_ascii_case(&rel.relation.name.name) {
            continue;
        }
        let attrs = sqlite_relation_attrs(&mut rel.relation);
        if create.without_rowid {
            attrs.without_rowid = Some(true);
        }
        if create.strict {
            attrs.strict = Some(true);
        }
        for elem in &create.body {
            use crate::dialect::slt::ast::{
                ColumnConstraintKind, TableConstraint, TableElem,
            };
            match elem {
                TableElem::Column(col) => {
                    let Some(column) = rel
                        .columns
                        .iter_mut()
                        .find(|c| c.name.eq_ignore_ascii_case(&col.name.text))
                    else {
                        continue;
                    };
                    for constraint in &col.constraints {
                        match &constraint.kind {
                            ColumnConstraintKind::Collate(coll) => {
                                column.collation = Some(coll.text.clone());
                            }
                            ColumnConstraintKind::Generated { expr, .. } => {
                                column.generated = true;
                                column.generation_expression = Some(
                                    crate::dialect::slt::unparse::unparse_expr(expr),
                                );
                            }
                            ColumnConstraintKind::Check(expr) => {
                                let expression =
                                    Some(crate::dialect::slt::unparse::unparse_expr(expr));
                                if !rel.constraints.iter().any(|c| {
                                    matches!(c.kind, ConstraintKind::Check)
                                        && c.expression == expression
                                }) {
                                    rel.constraints.push(ConstraintMetadata {
                                        name: constraint.name.as_ref().map(|n| n.text.clone()),
                                        kind: ConstraintKind::Check,
                                        columns: vec![column.name.clone()],
                                        referenced: None,
                                        expression,
                                        deferrable: false,
                                        initially_deferred: false,
                                        enforced: Some(true),
                                        validated: Some(true),
                                        comment: None,
                                        dialect: None,
                                        options: BTreeMap::new(),
                                    });
                                }
                            }
                            ColumnConstraintKind::Primary { autoincrement, .. } => {
                                column.primary_key = true;
                                if *autoincrement {
                                    column.auto_increment = true;
                                }
                            }
                            ColumnConstraintKind::Unique { .. } => {
                                if !rel.constraints.iter().any(|c| {
                                    matches!(c.kind, ConstraintKind::Unique)
                                        && c.columns == vec![column.name.clone()]
                                }) {
                                    rel.constraints.push(ConstraintMetadata {
                                        name: constraint.name.as_ref().map(|n| n.text.clone()),
                                        kind: ConstraintKind::Unique,
                                        columns: vec![column.name.clone()],
                                        referenced: None,
                                        expression: None,
                                        deferrable: false,
                                        initially_deferred: false,
                                        enforced: Some(true),
                                        validated: Some(true),
                                        comment: None,
                                        dialect: None,
                                        options: BTreeMap::new(),
                                    });
                                }
                            }
                            _ => {}
                        }
                    }
                }
                TableElem::Constraint(tc) => match tc {
                    TableConstraint::Check { name, expr, .. } => {
                        let expression =
                            Some(crate::dialect::slt::unparse::unparse_expr(expr));
                        if !rel.constraints.iter().any(|c| {
                            matches!(c.kind, ConstraintKind::Check)
                                && c.expression == expression
                        }) {
                            rel.constraints.push(ConstraintMetadata {
                                name: name.as_ref().map(|n| n.text.clone()),
                                kind: ConstraintKind::Check,
                                columns: Vec::new(),
                                referenced: None,
                                expression,
                                deferrable: false,
                                initially_deferred: false,
                                enforced: Some(true),
                                validated: Some(true),
                                comment: None,
                                dialect: None,
                                options: BTreeMap::new(),
                            });
                        }
                    }
                    TableConstraint::Unique { name, columns, .. } => {
                        let cols = sqlite_expr_list_names(columns);
                        if !cols.is_empty()
                            && !rel.constraints.iter().any(|c| {
                                matches!(c.kind, ConstraintKind::Unique) && c.columns == cols
                            })
                        {
                            rel.constraints.push(ConstraintMetadata {
                                name: name.as_ref().map(|n| n.text.clone()),
                                kind: ConstraintKind::Unique,
                                columns: cols,
                                referenced: None,
                                expression: None,
                                deferrable: false,
                                initially_deferred: false,
                                enforced: Some(true),
                                validated: Some(true),
                                comment: None,
                                dialect: None,
                                options: BTreeMap::new(),
                            });
                        }
                    }
                    TableConstraint::Primary { name, columns, .. } => {
                        let cols = sqlite_expr_list_names(columns);
                        if !cols.is_empty()
                            && !rel
                                .constraints
                                .iter()
                                .any(|c| matches!(c.kind, ConstraintKind::PrimaryKey))
                        {
                            rel.constraints.push(ConstraintMetadata {
                                name: Some(
                                    name.as_ref()
                                        .map(|n| n.text.clone())
                                        .unwrap_or_else(|| "PRIMARY".into()),
                                ),
                                kind: ConstraintKind::PrimaryKey,
                                columns: cols,
                                referenced: None,
                                expression: None,
                                deferrable: false,
                                initially_deferred: false,
                                enforced: Some(true),
                                validated: Some(true),
                                comment: None,
                                dialect: None,
                                options: BTreeMap::new(),
                            });
                        }
                    }
                    // FKs are sourced from pragma_foreign_key_list (which also
                    // carries exact actions/columns).
                    TableConstraint::ForeignKey { .. } => {}
                },
            }
        }
    }
}

fn sqlite_expr_list_names(list: &crate::dialect::slt::ast::ExprList) -> Vec<String> {
    list.items
        .iter()
        .filter_map(|item| {
            item.expr
                .tok
                .as_ref()
                .map(|t| t.text.trim_matches('"').to_string())
        })
        .collect()
}

// ---------------------------------------------------------------------------
// Tests with synthetic metadata rows
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use dendro_ir::meta::MetadataProvider;

    fn rs(cols: &[&str], rows: Vec<Vec<Option<&str>>>) -> MetadataResultSet {
        MetadataResultSet::from_rows(
            cols.iter().copied(),
            rows.into_iter()
                .map(|r| r.into_iter().map(|c| c.map(str::to_string)).collect())
                .collect(),
        )
    }

    #[test]
    fn pg_decodes_columns_constraints_indexes_and_stats() {
        let results = vec![
            (
                MetadataQueryKind::Schemas,
                rs(
                    &["catalog_name", "schema_name", "owner", "comment"],
                    vec![vec![Some("app"), Some("public"), Some("alice"), Some("schema")]],
                ),
            ),
            (
                MetadataQueryKind::Relations,
                rs(
                    &["catalog_name", "schema_name", "relation_name", "relkind", "row_estimate", "page_count", "view_definition"],
                    vec![vec![Some("app"), Some("public"), Some("orders"), Some("r"), Some("1000"), Some("10"), None]],
                ),
            ),
            (
                MetadataQueryKind::Columns,
                rs(
                    &["schema_name", "table_name", "ordinal", "column_name", "raw_type", "is_nullable", "column_default", "generated_kind", "identity_kind", "collation_name", "comment"],
                    vec![
                        vec![Some("public"), Some("orders"), Some("0"), Some("id"), Some("bigint"), Some("f"), None, Some(""), Some("d"), None, Some("pk")],
                        vec![Some("public"), Some("orders"), Some("1"), Some("total"), Some("numeric(12,2)"), Some("t"), Some("0"), Some(""), Some(""), None, None],
                    ],
                ),
            ),
            (
                MetadataQueryKind::Constraints,
                rs(
                    &["schema_name", "table_name", "constraint_name", "constraint_type", "is_deferrable", "initially_deferred", "is_validated", "constraint_def", "column_name", "column_ordinal", "on_update", "on_delete"],
                    vec![
                        vec![Some("public"), Some("orders"), Some("orders_pkey"), Some("p"), Some("f"), Some("f"), Some("t"), Some("PRIMARY KEY (id)"), Some("id"), Some("1"), None, None],
                        vec![Some("public"), Some("orders"), Some("orders_uid"), Some("u"), Some("f"), Some("f"), Some("t"), Some("UNIQUE (id)"), Some("id"), Some("1"), None, None],
                    ],
                ),
            ),
            (
                MetadataQueryKind::Indexes,
                rs(
                    &["schema_name", "table_name", "index_name", "method", "is_unique", "is_primary", "is_valid", "is_ready", "key_count", "key_ordinal", "column_name", "key_expression", "is_desc", "nulls_first", "collation_name", "opclass_name", "predicate", "index_def"],
                    vec![
                        vec![Some("public"), Some("orders"), Some("orders_pkey"), Some("btree"), Some("t"), Some("t"), Some("t"), Some("t"), Some("1"), Some("1"), Some("id"), None, Some("f"), Some("f"), None, Some("int8_ops"), None, Some("CREATE UNIQUE INDEX orders_pkey ON public.orders USING btree (id)")],
                        vec![Some("public"), Some("orders"), Some("orders_inc"), Some("btree"), Some("f"), Some("f"), Some("t"), Some("t"), Some("1"), Some("1"), Some("id"), None, Some("t"), Some("t"), None, Some("int8_ops"), Some("total > 0"), Some("CREATE INDEX orders_inc ON public.orders USING btree (id DESC NULLS FIRST) INCLUDE (total) WHERE total > 0")],
                        vec![Some("public"), Some("orders"), Some("orders_inc"), Some("btree"), Some("f"), Some("f"), Some("t"), Some("t"), Some("1"), Some("2"), Some("total"), None, Some("f"), Some("f"), None, Some("numeric_ops"), Some("total > 0"), Some("CREATE INDEX orders_inc ON public.orders USING btree (id DESC NULLS FIRST) INCLUDE (total) WHERE total > 0")],
                    ],
                ),
            ),
            (
                MetadataQueryKind::Statistics,
                rs(
                    &["schema_name", "table_name", "row_estimate", "page_count", "last_analyzed", "column_name", "null_frac", "n_distinct", "avg_width", "correlation", "histogram_bounds"],
                    vec![vec![Some("public"), Some("orders"), Some("1000"), Some("10"), Some("2026-01-01"), Some("id"), Some("0"), Some("1000"), Some("8"), Some("1"), Some("{1,1000}")]],
                ),
            ),
        ];
        let snap = decode_snapshot(Dialect::Pg, &results).unwrap();
        assert_eq!(snap.relations.len(), 1);
        let rel = &snap.relations[0];
        assert_eq!(rel.relation.name.name, "orders");
        assert_eq!(rel.columns.len(), 2);
        assert_eq!(
            rel.columns[0].data_type,
            dendro_ir::meta::SqlType::Int {
                bits: 64,
                signed: true
            }
        );
        assert_eq!(
            rel.columns[0]
                .identity
                .as_ref()
                .unwrap()
                .generation,
            IdentityGeneration::ByDefault
        );
        assert!(rel.columns[0].primary_key);
        assert_eq!(rel.primary_key(), vec!["id".to_string()]);
        assert_eq!(rel.constraints.len(), 2);
        assert_eq!(rel.indexes.len(), 2);
        assert_eq!(rel.indexes[0].method, IndexMethod::BTree);
        assert_eq!(rel.indexes[1].columns[0].order, SortOrder::Desc);
        assert_eq!(rel.indexes[1].columns[0].nulls, NullsOrder::First);
        assert!(rel.indexes[1].columns[1].included);
        assert_eq!(rel.indexes[1].include_columns, vec!["total".to_string()]);
        assert_eq!(rel.indexes[1].predicate.as_deref(), Some("total > 0"));
        let stats = rel.statistics.as_ref().unwrap();
        assert_eq!(stats.row_count, Some(1000));
        assert_eq!(stats.columns["id"].distinct_count, Some(1000));
        assert_eq!(stats.columns["id"].min_value.as_deref(), Some("1"));
        assert!(matches!(
            rel.relation.dialect,
            Some(RelationDialectAttrs::Pg(_))
        ));
        assert!(matches!(
            &rel.columns[0].dialect,
            Some(ColumnDialectAttrs::Pg(attrs))
                if attrs.attidentity_code.as_deref() == Some("d")
        ));
        assert!(matches!(
            &rel.constraints[0].dialect,
            Some(ConstraintDialectAttrs::Pg(attrs))
                if attrs.definition.as_deref() == Some("PRIMARY KEY (id)")
        ));
        assert!(matches!(
            &rel.indexes[0].dialect,
            Some(IndexDialectAttrs::Pg(attrs)) if attrs.key_count == Some(1)
        ));
        let col_stats = match &stats.columns["id"].dialect {
            Some(ColumnStatisticsDialectAttrs::Pg(attrs)) => attrs,
            other => panic!("expected PG column stats attrs, got {other:?}"),
        };
        assert_eq!(col_stats.histogram_bounds, vec!["1", "1000"]);
        assert!(matches!(
            stats.dialect,
            Some(RelationStatisticsDialectAttrs::Pg(_))
        ));
        assert!(rel.options.is_empty());
        assert!(rel.columns[0].extra.is_empty());
    }

    #[test]
    fn query_plans_cover_tables_columns_indexes_and_constraints() {
        for dialect in [Dialect::Mysql, Dialect::Duckdb, Dialect::Pg, Dialect::Sqlite] {
            let req = IntrospectRequest::new(dialect)
                .with_relation("orders")
                .with_schema("app");
            let plan = introspection_queries(dialect, &req);
            assert!(!plan.is_empty(), "{dialect:?}");
            let sql = plan
                .iter()
                .map(|q| q.sql.as_str())
                .collect::<Vec<_>>()
                .join("\n");
            let lower = sql.to_ascii_lowercase();
            assert!(
                lower.contains("index") || lower.contains("pragma_index"),
                "{dialect:?} plan must include index metadata: {sql}"
            );
            assert!(
                lower.contains("column") || lower.contains("pragma_table_xinfo"),
                "{dialect:?} plan must include column metadata: {sql}"
            );
            assert!(
                lower.contains("constraint") || lower.contains("pragma_foreign_key_list"),
                "{dialect:?} plan must include constraint metadata: {sql}"
            );
        }
    }

    #[test]
    fn mysql_decodes_index_expressions_and_statistics() {
        let results = vec![
            (
                MetadataQueryKind::Relations,
                rs(
                    &["schema_name", "relation_name", "table_type", "row_estimate", "data_length", "index_length", "comment"],
                    vec![vec![Some("app"), Some("orders"), Some("BASE TABLE"), Some("500"), Some("100"), Some("20"), Some("orders tbl")]],
                ),
            ),
            (
                MetadataQueryKind::Columns,
                rs(
                    &["schema_name", "table_name", "ordinal", "column_name", "raw_type", "is_nullable", "column_default", "extra", "charset_name", "collation_name", "comment", "generation_expression", "column_key"],
                    vec![
                        vec![Some("app"), Some("orders"), Some("0"), Some("id"), Some("bigint unsigned"), Some("NO"), None, Some("auto_increment"), None, None, None, None, Some("PRI")],
                        vec![Some("app"), Some("orders"), Some("1"), Some("name"), Some("varchar(20)"), Some("YES"), None, Some(""), Some("utf8mb4"), Some("utf8mb4_bin"), Some("name col"), None, None],
                    ],
                ),
            ),
            (
                MetadataQueryKind::Constraints,
                rs(
                    &["schema_name", "table_name", "constraint_name", "constraint_type", "enforced", "column_name", "ordinal", "ref_schema_name", "ref_table_name", "ref_column_name", "on_update", "on_delete", "check_clause"],
                    vec![
                        vec![Some("app"), Some("orders"), Some("PRIMARY"), Some("PRIMARY KEY"), Some("YES"), Some("id"), Some("1"), None, None, None, None, None, None],
                        vec![Some("app"), Some("orders"), Some("fk_customer"), Some("FOREIGN KEY"), Some("YES"), Some("name"), Some("1"), Some("app"), Some("customers"), Some("name"), Some("CASCADE"), Some("RESTRICT"), None],
                    ],
                ),
            ),
            (
                MetadataQueryKind::Indexes,
                rs(
                    &["schema_name", "table_name", "index_name", "non_unique", "ordinal", "column_name", "key_expression", "collation_code", "prefix_length", "method", "comment", "is_visible"],
                    vec![
                        vec![Some("app"), Some("orders"), Some("PRIMARY"), Some("0"), Some("0"), Some("id"), None, Some("A"), None, Some("BTREE"), None, Some("YES")],
                        vec![Some("app"), Some("orders"), Some("idx_lower"), Some("1"), Some("0"), None, Some("lower(name)"), Some("D"), Some("10"), Some("BTREE"), Some("expr"), Some("YES")],
                    ],
                ),
            ),
            (
                MetadataQueryKind::Statistics,
                rs(
                    &["schema_name", "table_name", "column_name", "histogram_json"],
                    vec![vec![Some("app"), Some("orders"), Some("id"), Some("{\"buckets\": []}")]],
                ),
            ),
        ];
        let snap = decode_snapshot(Dialect::Mysql, &results).unwrap();
        let rel = &snap.relations[0];
        assert_eq!(rel.relation.kind, RelationKind::Table);
        assert_eq!(rel.relation.size_bytes, Some(120));
        assert_eq!(
            rel.columns[0].data_type,
            dendro_ir::meta::SqlType::Int {
                bits: 64,
                signed: false
            }
        );
        assert!(rel.columns[0].auto_increment);
        assert_eq!(rel.columns[1].collation.as_deref(), Some("utf8mb4_bin"));
        assert_eq!(rel.constraints.len(), 2);
        let fk = rel.constraints[1].referenced.as_ref().unwrap();
        assert_eq!(fk.referenced_relation.name, "customers");
        assert_eq!(
            fk.on_update,
            dendro_ir::meta::ReferentialAction::Cascade
        );
        assert_eq!(rel.indexes.len(), 2);
        assert_eq!(
            rel.indexes[1].columns[0].expression.as_deref(),
            Some("lower(name)")
        );
        assert_eq!(rel.indexes[1].columns[0].order, SortOrder::Desc);
        assert_eq!(rel.indexes[1].columns[0].prefix_length, Some(10));
        assert_eq!(
            rel.statistics.as_ref().unwrap().columns["id"].dialect,
            Some(ColumnStatisticsDialectAttrs::Mysql(MysqlColumnStatsAttrs {
                histogram_json: Some("{\"buckets\": []}".into())
            }))
        );
        assert!(matches!(
            &rel.relation.dialect,
            Some(RelationDialectAttrs::Mysql(_))
        ));
        assert!(matches!(
            &rel.columns[0].dialect,
            Some(ColumnDialectAttrs::Mysql(attrs))
                if attrs.column_key.as_deref() == Some("PRI")
                    && attrs.extra.as_deref() == Some("auto_increment")
        ));
        assert!(matches!(
            &rel.constraints[0].dialect,
            Some(ConstraintDialectAttrs::Mysql(attrs))
                if attrs.enforced_raw.as_deref() == Some("YES")
        ));
        assert!(matches!(
            &rel.indexes[0].dialect,
            Some(IndexDialectAttrs::Mysql(attrs)) if attrs.is_visible == Some(true)
        ));
        assert!(rel.options.is_empty());
        assert!(rel.columns[0].extra.is_empty());
    }

    #[test]
    fn duckdb_decodes_columns_constraints_and_indexes() {
        let results = vec![
            (
                MetadataQueryKind::Schemas,
                rs(
                    &["catalog_name", "schema_name", "is_system"],
                    vec![vec![Some("memory"), Some("main"), Some("f")]],
                ),
            ),
            (
                MetadataQueryKind::Relations,
                rs(
                    &["relation_kind", "catalog_name", "schema_name", "relation_name", "internal", "create_sql"],
                    vec![
                        vec![Some("table"), Some("memory"), Some("main"), Some("orders"), Some("f"), Some("CREATE TABLE orders(id INTEGER, total DECIMAL(10,2))")],
                        vec![Some("view"), Some("memory"), Some("main"), Some("v_orders"), Some("f"), Some("CREATE VIEW v_orders AS SELECT * FROM orders")],
                    ],
                ),
            ),
            (
                MetadataQueryKind::Columns,
                rs(
                    &["catalog_name", "schema_name", "table_name", "ordinal", "column_name", "raw_type", "is_nullable", "column_default", "comment", "internal"],
                    vec![
                        vec![Some("memory"), Some("main"), Some("orders"), Some("0"), Some("id"), Some("INTEGER"), Some("f"), None, None, Some("f")],
                        vec![Some("memory"), Some("main"), Some("orders"), Some("1"), Some("total"), Some("DECIMAL(10,2)"), Some("t"), Some("0.0"), Some("amount"), Some("f")],
                    ],
                ),
            ),
            (
                MetadataQueryKind::Constraints,
                rs(
                    &["database_name", "schema_name", "table_name", "constraint_index", "constraint_type", "constraint_text", "constraint_column_names"],
                    vec![
                        vec![Some("memory"), Some("main"), Some("orders"), Some("0"), Some("PRIMARY KEY"), Some("PRIMARY KEY(id)"), Some("[id]")],
                        vec![Some("memory"), Some("main"), Some("orders"), Some("1"), Some("UNIQUE"), Some("UNIQUE(id)"), Some("[id]")],
                    ],
                ),
            ),
            (
                MetadataQueryKind::Indexes,
                rs(
                    &["database_name", "schema_name", "index_name", "table_name", "sql", "is_unique", "is_primary", "expressions"],
                    vec![vec![Some("memory"), Some("main"), Some("idx_total"), Some("orders"), Some("CREATE INDEX idx_total ON orders(total DESC NULLS LAST) WHERE total > 0"), Some("f"), Some("f"), Some("[total]")]],
                ),
            ),
        ];
        let snap = decode_snapshot(Dialect::Duckdb, &results).unwrap();
        assert_eq!(snap.relations.len(), 2);
        let orders = &snap.relations[0];
        assert_eq!(orders.columns.len(), 2);
        assert_eq!(
            orders.columns[0].data_type,
            dendro_ir::meta::SqlType::Int {
                bits: 32,
                signed: true
            }
        );
        assert_eq!(
            orders.columns[1].data_type,
            dendro_ir::meta::SqlType::Decimal {
                p: Some(10),
                s: Some(2)
            }
        );
        assert_eq!(orders.constraints.len(), 2);
        assert_eq!(orders.primary_key(), vec!["id".to_string()]);
        assert_eq!(
            orders.indexes[0].columns[0].column.as_deref(),
            Some("total")
        );
        assert_eq!(orders.indexes[0].columns[0].order, SortOrder::Desc);
        assert_eq!(orders.indexes[0].columns[0].nulls, NullsOrder::Last);
        assert_eq!(orders.indexes[0].predicate.as_deref(), Some("total > 0"));
        assert!(snap.relations[1]
            .relation
            .view_definition
            .as_deref()
            .unwrap()
            .contains("SELECT"));
        assert!(matches!(
            &snap.schemas[0].dialect,
            Some(SchemaDialectAttrs::Duckdb(_))
        ));
        assert!(matches!(
            &orders.relation.dialect,
            Some(RelationDialectAttrs::Duckdb(attrs))
                if attrs.internal == Some(false) && attrs.sql.is_some()
        ));
        assert!(matches!(
            &orders.columns[0].dialect,
            Some(ColumnDialectAttrs::Duckdb(attrs)) if attrs.internal == Some(false)
        ));
        assert!(matches!(
            &orders.constraints[0].dialect,
            Some(ConstraintDialectAttrs::Duckdb(attrs))
                if attrs.constraint_index == Some(0)
        ));
        assert!(matches!(
            &orders.indexes[0].dialect,
            Some(IndexDialectAttrs::Duckdb(_))
        ));
        assert!(orders.options.is_empty());
        assert!(orders.columns[0].extra.is_empty());
    }

    #[test]
    fn sqlite_decodes_pragmas_and_ddl_constraints() {
        let results = vec![
            (
                MetadataQueryKind::Schemas,
                rs(&["seq", "name", "file"], vec![vec![Some("0"), Some("main"), Some("")]]),
            ),
            (
                MetadataQueryKind::Relations,
                rs(
                    &["schema_name", "type", "name", "tbl_name", "sql"],
                    vec![vec![
                        Some("main"),
                        Some("table"),
                        Some("orders"),
                        Some("orders"),
                        Some("CREATE TABLE orders(id INTEGER PRIMARY KEY AUTOINCREMENT, name TEXT NOT NULL COLLATE NOCASE, total INTEGER CHECK(total >= 0), CONSTRAINT uq_name UNIQUE(name))"),
                    ]],
                ),
            ),
            (
                MetadataQueryKind::Columns,
                rs(
                    &["schema_name", "table_name", "cid", "name", "type", "notnull", "dflt_value", "pk", "hidden"],
                    vec![
                        vec![Some("main"), Some("orders"), Some("0"), Some("id"), Some("INTEGER"), Some("0"), None, Some("1"), Some("0")],
                        vec![Some("main"), Some("orders"), Some("1"), Some("name"), Some("TEXT"), Some("1"), None, Some("0"), Some("0")],
                        vec![Some("main"), Some("orders"), Some("2"), Some("total"), Some("INTEGER"), Some("0"), Some("0"), Some("0"), Some("0")],
                    ],
                ),
            ),
            (
                MetadataQueryKind::Constraints,
                rs(
                    &["schema_name", "table_name", "id", "seq", "table", "from", "to", "on_update", "on_delete", "match"],
                    vec![vec![Some("main"), Some("orders"), Some("7"), Some("0"), Some("customers"), Some("customer_id"), Some("id"), Some("CASCADE"), Some("SET NULL"), Some("NONE")]],
                ),
            ),
            (
                MetadataQueryKind::IndexList,
                rs(
                    &["schema_name", "table_name", "seq", "name", "unique", "origin", "partial"],
                    vec![vec![Some("main"), Some("orders"), Some("0"), Some("sqlite_autoindex_orders_1"), Some("1"), Some("u"), Some("0")]],
                ),
            ),
            (
                MetadataQueryKind::IndexColumns,
                rs(
                    &["schema_name", "index_name", "seqno", "cid", "name", "desc", "coll", "key"],
                    vec![vec![Some("main"), Some("sqlite_autoindex_orders_1"), Some("0"), Some("1"), Some("name"), Some("0"), Some("NOCASE"), Some("1")]],
                ),
            ),
            (
                MetadataQueryKind::Indexes,
                rs(
                    &["schema_name", "table_name", "name", "sql"],
                    vec![vec![Some("main"), Some("orders"), Some("sqlite_autoindex_orders_1"), None]],
                ),
            ),
            (
                MetadataQueryKind::Statistics,
                rs(
                    &["schema_name", "table_name", "tbl", "idx", "stat"],
                    vec![vec![Some("main"), Some("orders"), Some("orders"), None, Some("100 10")]],
                ),
            ),
        ];
        let snap = decode_snapshot(Dialect::Sqlite, &results).unwrap();
        let rel = &snap.relations[0];
        assert_eq!(rel.columns.len(), 3);
        assert_eq!(
            rel.columns[0].data_type,
            dendro_ir::meta::SqlType::Int {
                bits: 64,
                signed: true
            }
        );
        assert!(rel.columns[0].auto_increment);
        assert_eq!(rel.columns[1].collation.as_deref(), Some("NOCASE"));
        assert_eq!(rel.columns[1].nullable, Nullable::No);
        assert_eq!(rel.primary_key(), vec!["id".to_string()]);
        assert!(rel.constraints.iter().any(|c| {
            matches!(c.kind, ConstraintKind::Check)
                && c.expression.as_deref() == Some("total >= 0")
        }));
        assert!(rel
            .constraints
            .iter()
            .any(|c| matches!(c.kind, ConstraintKind::Unique)));
        assert_eq!(rel.indexes.len(), 1);
        assert_eq!(rel.indexes[0].columns[0].column.as_deref(), Some("name"));
        assert_eq!(rel.indexes[0].columns[0].collation.as_deref(), Some("NOCASE"));
        let stats = rel.statistics.as_ref().unwrap();
        assert_eq!(stats.row_count, Some(100));
        assert!(matches!(
            &snap.schemas[0].dialect,
            Some(SchemaDialectAttrs::Sqlite(_))
        ));
        assert!(matches!(
            &rel.relation.dialect,
            Some(RelationDialectAttrs::Sqlite(attrs)) if attrs.sql.is_some()
        ));
        assert!(matches!(
            &rel.columns[0].dialect,
            Some(ColumnDialectAttrs::Sqlite(attrs))
                if attrs.hidden_code == Some(0) && attrs.pk_position == Some(1)
        ));
        assert!(matches!(
            &rel.indexes[0].dialect,
            Some(IndexDialectAttrs::Sqlite(attrs))
                if attrs.seq == Some(0) && attrs.partial == Some(false)
        ));
        assert!(matches!(
            &stats.dialect,
            Some(RelationStatisticsDialectAttrs::Sqlite(attrs))
                if attrs.sqlite_stat1.len() == 1
        ));
        let fk_constraint = rel
            .constraints
            .iter()
            .find(|c| matches!(c.kind, ConstraintKind::ForeignKey))
            .unwrap();
        assert!(matches!(
            &fk_constraint.dialect,
            Some(ConstraintDialectAttrs::Sqlite(attrs)) if attrs.pragma_id == Some(7)
        ));
        let fk = fk_constraint.referenced.as_ref().unwrap();
        assert_eq!(fk.referenced_relation.name, "customers");
        assert_eq!(fk.referenced_columns, vec!["id".to_string()]);
        assert_eq!(
            fk.on_update,
            dendro_ir::meta::ReferentialAction::Cascade
        );
        assert_eq!(
            fk.on_delete,
            dendro_ir::meta::ReferentialAction::SetNull
        );
        assert!(rel.options.is_empty());
        assert!(rel.columns[0].extra.is_empty());
        assert!(stats.extra.is_empty());
    }

    #[test]
    fn sqlite_introspect_expands_relations_with_closure_executor() {
        let mut executor = |q: &MetadataQuery| -> Result<MetadataResultSet, MetaError> {
            let sql = q.sql.to_ascii_lowercase();
            if sql.contains("database_list") {
                return Ok(rs(
                    &["seq", "name", "file"],
                    vec![vec![Some("0"), Some("main"), Some("")]],
                ));
            }
            if sql.contains("pragma_table_xinfo") {
                return Ok(rs(
                    &["schema_name", "table_name", "cid", "name", "type", "notnull", "dflt_value", "pk", "hidden"],
                    vec![
                        vec![Some("main"), Some("orders"), Some("0"), Some("id"), Some("INTEGER"), Some("0"), None, Some("1"), Some("0")],
                        vec![Some("main"), Some("orders"), Some("1"), Some("total"), Some("INTEGER"), Some("0"), None, Some("0"), Some("0")],
                    ],
                ));
            }
            if sql.contains("pragma_foreign_key_list") {
                return Ok(rs(
                    &["schema_name", "table_name", "id", "seq", "table", "from", "to", "on_update", "on_delete", "match"],
                    vec![],
                ));
            }
            if sql.contains("pragma_index_list") {
                return Ok(rs(
                    &["schema_name", "table_name", "seq", "name", "unique", "origin", "partial"],
                    vec![vec![Some("main"), Some("orders"), Some("0"), Some("idx_total"), Some("0"), Some("c"), Some("1")]],
                ));
            }
            if sql.contains("pragma_index_xinfo") {
                return Ok(rs(
                    &["schema_name", "index_name", "seqno", "cid", "name", "desc", "coll", "key"],
                    vec![vec![Some("main"), Some("idx_total"), Some("0"), Some("1"), Some("total"), Some("1"), Some("BINARY"), Some("1")]],
                ));
            }
            if sql.contains("sqlite_schema") && sql.contains("type = 'index'") {
                return Ok(rs(
                    &["schema_name", "table_name", "name", "sql"],
                    vec![vec![Some("main"), Some("orders"), Some("idx_total"), Some("CREATE INDEX idx_total ON orders(total DESC) WHERE total > 0")]],
                ));
            }
            if sql.contains("sqlite_schema") && sql.contains("type = 'trigger'") {
                return Ok(rs(
                    &["schema_name", "table_name", "name", "sql"],
                    vec![],
                ));
            }
            if sql.contains("sqlite_stat1") {
                return Err(MetaError::new("no such table: sqlite_stat1"));
            }
            if sql.contains("sqlite_schema") && sql.contains("type in ('table','view')") {
                return Ok(rs(
                    &["schema_name", "type", "name", "tbl_name", "sql"],
                    vec![vec![
                        Some("main"),
                        Some("table"),
                        Some("orders"),
                        Some("orders"),
                        Some("CREATE TABLE orders(id INTEGER PRIMARY KEY, total INTEGER CHECK(total >= 0))"),
                    ]],
                ));
            }
            Err(MetaError::new(format!("unexpected query: {}", q.sql)))
        };
        let request = IntrospectRequest::new(Dialect::Sqlite).with_relation("orders");
        let snapshot = introspect(&mut executor, &request).unwrap();
        assert_eq!(snapshot.schemas.len(), 1);
        assert_eq!(snapshot.relations.len(), 1);
        let rel = &snapshot.relations[0];
        assert_eq!(rel.relation.name.name, "orders");
        assert_eq!(rel.columns.len(), 2);
        assert_eq!(rel.primary_key(), vec!["id".to_string()]);
        assert_eq!(rel.indexes.len(), 1);
        assert_eq!(rel.indexes[0].columns[0].column.as_deref(), Some("total"));
        assert_eq!(rel.indexes[0].columns[0].order, SortOrder::Desc);
        assert_eq!(rel.indexes[0].predicate.as_deref(), Some("total > 0"));
    }

    #[test]
    fn rich_metadata_converts_to_table_def_and_meta_provider() {
        let results = vec![
            (
                MetadataQueryKind::Relations,
                rs(
                    &["schema_name", "relation_name", "relkind"],
                    vec![vec![Some("public"), Some("t"), Some("r")]],
                ),
            ),
            (
                MetadataQueryKind::Columns,
                rs(
                    &["schema_name", "table_name", "ordinal", "column_name", "raw_type", "is_nullable"],
                    vec![
                        vec![Some("public"), Some("t"), Some("0"), Some("id"), Some("bigint"), Some("f")],
                        vec![Some("public"), Some("t"), Some("1"), Some("name"), Some("text"), Some("t")],
                    ],
                ),
            ),
            (
                MetadataQueryKind::Constraints,
                rs(
                    &["schema_name", "table_name", "constraint_name", "constraint_type", "column_name"],
                    vec![vec![Some("public"), Some("t"), Some("t_pkey"), Some("p"), Some("id")]],
                ),
            ),
            (
                MetadataQueryKind::Indexes,
                rs(
                    &["schema_name", "table_name", "index_name", "method", "is_unique", "is_primary", "key_count", "key_ordinal", "column_name"],
                    vec![vec![Some("public"), Some("t"), Some("t_pkey"), Some("btree"), Some("t"), Some("t"), Some("1"), Some("1"), Some("id")]],
                ),
            ),
        ];
        let snap = decode_snapshot(Dialect::Pg, &results).unwrap();
        let catalog = dendro_ir::meta::InMemoryMetadataCatalog::from_snapshot(snap);
        let rel = catalog
            .relation(&ObjectName::qualified("public", "t"))
            .unwrap()
            .unwrap();
        assert_eq!(rel.relation.name.name, "t");
        let def = dendro_ir::meta::MetadataProvider::table_def(
            &catalog,
            &ObjectName::qualified("public", "t"),
        )
        .unwrap()
        .unwrap();
        assert_eq!(def.columns.len(), 2);
        assert_eq!(def.primary_key, vec!["id".to_string()]);
        let via_compact = dendro_ir::meta::MetaProvider::table(
            &catalog,
            &dendro_ir::meta::TableName::qualified("public", "t"),
        )
        .unwrap()
        .unwrap();
        assert_eq!(via_compact.indexes.len(), 1);
    }
}
