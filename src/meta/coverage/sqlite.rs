//! SQLite comprehensive metadata + observability coverage.
//!
//! SQLite is a single-file, in-process engine: what is externally observable
//! through SQL is rich for *catalog* metadata (`sqlite_schema`, `PRAGMA`
//! introspection, table-valued pragma functions, `sqlite_stat*`, connection
//! `pragma_*` functions) and deliberately small for *runtime* observability
//! (no processlist, lock table, statement digest or per-relation runtime
//! counters).  Everything below sticks to what the engine actually exposes:
//!
//! * Supplemental catalog queries use table-valued pragma functions
//!   (`pragma_table_list`, `pragma_collation_list`, ...) and `sqlite_schema`,
//!   mark queries optional so older builds / disabled compile options degrade
//!   to "missing surface" instead of failing core introspection, and decode
//!   into `CatalogObjects` / relation, trigger, constraint and index metadata.
//! * All dialect-owned attribute keys carry the `sqlite.` namespace prefix.
//! * Observability only collects the observable facts: `sqlite_version()`,
//!   `sqlite_source_id()` and connection settings (`pragma_<setting>`).
//!   Capability flags for runtime relation/index/query/session/lock counters
//!   stay false because SQLite does not expose them; per-query
//!   `EXPLAIN QUERY PLAN` remains a separate per-statement API.
//!
//! Header introspection notes:
//! * `pragma_table_list` in SQLite 3.46 treats a positional argument as a
//!   table-name filter (not a schema filter), so schema selection uses
//!   `WHERE schema = '...'`.
//! * `pragma_case_sensitive_like` is not exposed as a table-valued pragma in
//!   SQLite 3.46 (`PRAGMA case_sensitive_like` returns no rows); it is not
//!   queried.
//! * `pragma_foreign_key_list.match` reports `NONE` even when the DDL carries
//!   `MATCH ...`; DDL parsing fills `match_type` and `DEFERRABLE` flags.
//! * `sqlite_stat2/3/4` are optional and frequently absent (e.g. builds
//!   without `ENABLE_STAT4`); those queries are optional.

use std::collections::{BTreeMap, BTreeSet};

use dendro_ir::meta::{
    CatalogObjectMetadata, ConstraintDialectAttrs, ConstraintKind, ConstraintMetadata,
    ExtendedStatisticsMetadata, ForeignKeyMetadata, IndexColumnMetadata, IndexDialectAttrs,
    IndexMetadata, IndexMethod, MetaResult, MetaValue, MetadataSnapshot, Nullable, NullsOrder,
    ObjectName, ReferentialAction, RelationDialectAttrs, RelationKind, RelationMetadata,
    RelationStatistics, RelationStatisticsDialectAttrs, RoutineKind, RoutineMetadata,
    SchemaDialectAttrs, SchemaMeta, SortOrder, SqliteConstraintAttrs, SqliteIndexAttrs,
    SqliteRelationAttrs, SqliteRelationStatsAttrs, SqliteSchemaAttrs, SqliteStat1Entry,
    SqliteTriggerAttrs, TriggerDialectAttrs, TriggerMetadata,
};
use dendro_ir::observe::InMemoryObservability;

use crate::dialect::slt::ast::{
    ColumnConstraintKind, CreateIndex, CreateTable, CreateTrigger, CreateView, EOp, FkAct, FkAction,
    FkClause, FkDefer, OnConflictAction, SltCmd, TableConstraint, TableElem,
};use crate::dialect::slt::unparse::unparse_expr;
use crate::meta::unified::{
    IntrospectRequest, MetadataQuery, MetadataQueryKind, MetadataResultSet,
};

// ---------------------------------------------------------------------------
// Small helpers
// ---------------------------------------------------------------------------

fn sql_lit(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 2);
    out.push('\'');
    for c in value.chars() {
        if c == '\'' {
            out.push('\'');
        }
        out.push(c);
    }
    out.push('\'');
    out
}

fn sql_ident(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 2);
    out.push('"');
    for c in value.chars() {
        if c == '"' {
            out.push('"');
        }
        out.push(c);
    }
    out.push('"');
    out
}

/// Enforce the `sqlite.` namespace prefix on a dialect attribute key.
fn sqlite_key(key: &str) -> String {
    if key.starts_with("sqlite.") {
        key.to_string()
    } else {
        format!("sqlite.{key}")
    }
}

fn sqlite_option(options: &mut BTreeMap<String, String>, key: &str, value: impl Into<String>) {
    options.insert(sqlite_key(key), value.into());
}

fn cell_any<'a>(rs: &'a MetadataResultSet, row: usize, names: &[&str]) -> Option<&'a str> {
    for name in names {
        if let Some(value) = rs.cell(row, name) {
            return Some(value);
        }
    }
    None
}

fn nonempty_any(rs: &MetadataResultSet, row: usize, names: &[&str]) -> Option<String> {
    cell_any(rs, row, names)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

fn i64_any(rs: &MetadataResultSet, row: usize, names: &[&str]) -> Option<i64> {
    for name in names {
        if let Some(value) = rs.i64(row, name) {
            return Some(value);
        }
    }
    None
}

fn u64_any(rs: &MetadataResultSet, row: usize, names: &[&str]) -> Option<u64> {
    for name in names {
        if let Some(value) = rs.u64(row, name) {
            return Some(value);
        }
    }
    None
}

fn bool_any(rs: &MetadataResultSet, row: usize, names: &[&str]) -> Option<bool> {
    for name in names {
        if let Some(value) = rs.boolish(row, name) {
            return Some(value);
        }
    }
    None
}

fn find_relation_idx(
    snapshot: &MetadataSnapshot,
    schema: Option<&str>,
    name: &str,
) -> Option<usize> {
    snapshot.relations.iter().position(|rel| {
        rel.relation.name.name.eq_ignore_ascii_case(name)
            && match (schema, rel.relation.name.schema.as_deref()) {
                (Some(wanted), Some(actual)) => wanted.eq_ignore_ascii_case(actual),
                (Some(_), None) => true,
                (None, _) => true,
            }
    })
}

fn sqlite_relation_attrs(rel: &mut dendro_ir::meta::RelationMeta) -> &mut SqliteRelationAttrs {
    if !matches!(rel.dialect, Some(RelationDialectAttrs::Sqlite(_))) {
        rel.dialect = Some(RelationDialectAttrs::Sqlite(SqliteRelationAttrs::default()));
    }
    match &mut rel.dialect {
        Some(RelationDialectAttrs::Sqlite(attrs)) => attrs,
        _ => unreachable!("sqlite relation attrs just ensured"),
    }
}

fn set_relation_source(rel: &mut RelationMetadata) {
    let source = "introspect:sqlite".to_string();
    if !rel.sources.contains(&source) {
        rel.sources.push(source);
    }
}

fn ensure_relation(
    snapshot: &mut MetadataSnapshot,
    schema: Option<&str>,
    name: &str,
    kind: RelationKind,
) -> usize {
    if let Some(idx) = find_relation_idx(snapshot, schema, name) {
        return idx;
    }
    let idx = snapshot.relations.len();
    snapshot.relations.push(RelationMetadata {
        relation: dendro_ir::meta::RelationMeta {
            name: ObjectName {
                catalog: None,
                schema: schema.map(str::to_string),
                name: name.to_string(),
            },
            kind,
            dialect: Some(RelationDialectAttrs::Sqlite(SqliteRelationAttrs::default())),
            ..Default::default()
        },
        columns: Vec::new(),
        constraints: Vec::new(),
        indexes: Vec::new(),
        triggers: Vec::new(),
        statistics: None,
        sources: vec!["introspect:sqlite".into()],
        options: BTreeMap::new(),
    });
    idx
}

fn trim_ident(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.len() >= 2 {
        let bytes = trimmed.as_bytes();
        let first = bytes[0] as char;
        let last = bytes[trimmed.len() - 1] as char;
        if (first == '"' && last == '"')
            || (first == '`' && last == '`')
            || (first == '\'' && last == '\'')
            || (first == '[' && last == ']')
        {
            return trimmed[1..trimmed.len() - 1].to_string();
        }
    }
    trimmed.to_string()
}

fn names_eq(left: &[String], right: &[String]) -> bool {
    left.len() == right.len()
        && left
            .iter()
            .zip(right.iter())
            .all(|(a, b)| a.eq_ignore_ascii_case(b))
}

fn sqlite_catalog_object(
    kind: &str,
    schema: Option<&str>,
    name: &str,
    definition: Option<String>,
) -> CatalogObjectMetadata {
    CatalogObjectMetadata {
        namespace: "sqlite".into(),
        kind: kind.to_string(),
        name: ObjectName {
            catalog: None,
            schema: schema.map(str::to_string),
            name: name.to_string(),
        },
        parent: None,
        definition,
        attributes: BTreeMap::new(),
    }
}

fn push_catalog_object(snapshot: &mut MetadataSnapshot, object: CatalogObjectMetadata) {
    if !snapshot.catalog_objects.contains(&object) {
        snapshot.catalog_objects.push(object);
    }
}

/// Merge catalog facts for the same (namespace, kind, name) identity (used
/// for table_list virtual/shadow rows enriched later by schema DDL).
fn upsert_catalog_object(snapshot: &mut MetadataSnapshot, mut object: CatalogObjectMetadata) {
    if let Some(existing) = snapshot.catalog_objects.iter_mut().find(|existing| {
        existing.namespace == object.namespace
            && existing.kind == object.kind
            && existing.name == object.name
    }) {
        if existing.definition.is_none() && object.definition.is_some() {
            existing.definition = object.definition.take();
        }
        for (key, value) in object.attributes {
            existing.attributes.entry(key).or_insert(value);
        }
        return;
    }
    if !snapshot.catalog_objects.contains(&object) {
        snapshot.catalog_objects.push(object);
    }
}

fn push_dialect_attribute(snapshot: &mut MetadataSnapshot, object: CatalogObjectMetadata) {
    if !snapshot.dialect_attributes.contains(&object) {
        snapshot.dialect_attributes.push(object);
    }
}

fn insert_meta_attr<K: Into<String>>(
    attrs: &mut BTreeMap<String, MetaValue>,
    key: K,
    value: MetaValue,
) {
    attrs.insert(sqlite_key(&key.into()), value);
}

fn obj_text(obj: &mut CatalogObjectMetadata, key: &str, value: Option<String>) {
    if let Some(value) = value {
        obj.attributes
            .insert(sqlite_key(key), MetaValue::Text(value));
    }
}

fn obj_bool(obj: &mut CatalogObjectMetadata, key: &str, value: Option<bool>) {
    if let Some(value) = value {
        obj.attributes.insert(sqlite_key(key), MetaValue::Bool(value));
    }
}

fn obj_int(obj: &mut CatalogObjectMetadata, key: &str, value: Option<i64>) {
    if let Some(value) = value {
        obj.attributes.insert(sqlite_key(key), MetaValue::Int(value));
    }
}

// ---------------------------------------------------------------------------
// Supplemental catalog query plan
// ---------------------------------------------------------------------------

/// Supplemental SQLite catalog queries.  Every query is optional: missing
/// stats tables or disabled introspection pragmas must not break core
/// introspection.
pub fn supplemental_queries(request: &IntrospectRequest<'_>) -> Vec<MetadataQuery> {
    let mut out = Vec::new();
    let schema = request.schema.unwrap_or("main");

    // PRAGMA table_list (schema/name/type/ncol/wr/strict).  SQLite treats a
    // positional argument as a table-name filter, so filter with WHERE.
    let mut table_list = String::from(
        "SELECT 'table_list' AS object_kind, schema AS schema_name, name, \
         type AS table_type, ncol, wr AS without_rowid, strict AS is_strict \
         FROM pragma_table_list",
    );
    let mut predicates = Vec::new();
    if let Some(wanted) = request.schema {
        predicates.push(format!("schema = {}", sql_lit(wanted)));
    }
    if let Some(relation) = request.relation {
        predicates.push(format!("name = {}", sql_lit(relation)));
    }
    if !predicates.is_empty() {
        table_list.push_str(" WHERE ");
        table_list.push_str(&predicates.join(" AND "));
    }
    table_list.push_str(" ORDER BY schema, name");
    out.push(MetadataQuery::new(MetadataQueryKind::CatalogObjects, table_list).optional());

    // PRAGMA database_list (seq/name/file).  Core decodes schemas; the
    // supplemental row adds dialect attributes and CatalogObject entries.
    out.push(
        MetadataQuery::new(
            MetadataQueryKind::CatalogObjects,
            "SELECT 'database_list' AS object_kind, seq, name, file \
             FROM pragma_database_list ORDER BY seq",
        )
        .optional(),
    );

    // sqlite_schema for every object type, including triggers with full SQL.
    let schemas: Vec<&str> = match request.schema {
        Some(schema) => vec![schema],
        None => vec!["main", "temp"],
    };
    for schema_name in schemas {
        let mut sql = format!(
            "SELECT 'schema_object' AS object_kind, {} AS schema_name, \
             type, name, tbl_name, sql FROM {}.sqlite_schema",
            sql_lit(schema_name),
            sql_ident(schema_name)
        );
        if let Some(relation) = request.relation {
            sql.push_str(&format!(
                " WHERE tbl_name = {0} OR name = {0}",
                sql_lit(relation)
            ));
        }
        sql.push_str(" ORDER BY type, name");
        out.push(MetadataQuery::new(MetadataQueryKind::CatalogObjects, sql).optional());
    }

    // Connection-level built-in/registered catalog objects.  Table-valued
    // pragma functions for these ignore schema arguments (max 0 args).
    out.push(
        MetadataQuery::new(
            MetadataQueryKind::Collations,
            "SELECT 'collation' AS object_kind, seq, name \
             FROM pragma_collation_list ORDER BY seq, name",
        )
        .optional(),
    );
    out.push(
        MetadataQuery::new(
            MetadataQueryKind::Routines,
            "SELECT 'function' AS object_kind, name, builtin, \
             type AS function_type, enc AS encoding, narg, flags \
             FROM pragma_function_list ORDER BY name, narg, type, encoding",
        )
        .optional(),
    );
    out.push(
        MetadataQuery::new(
            MetadataQueryKind::CatalogObjects,
            "SELECT 'module' AS object_kind, name FROM pragma_module_list ORDER BY name",
        )
        .optional(),
    );
    out.push(
        MetadataQuery::new(
            MetadataQueryKind::CatalogObjects,
            "SELECT 'pragma' AS object_kind, name FROM pragma_pragma_list ORDER BY name",
        )
        .optional(),
    );
    out.push(
        MetadataQuery::new(
            MetadataQueryKind::CatalogObjects,
            "SELECT 'compile_option' AS object_kind, compile_options \
             FROM pragma_compile_options ORDER BY compile_options",
        )
        .optional(),
    );

    // Optional planner statistics tables.  sqlite_stat1 is the always-relevant
    // table; stat2/3/4 exist only in special builds.
    let relation_predicate = request
        .relation
        .map(|relation| format!(" WHERE tbl = {}", sql_lit(relation)))
        .unwrap_or_default();
    let schema_ident = sql_ident(schema);
    let schema_lit = sql_lit(schema);
    out.push(
        MetadataQuery::new(
            MetadataQueryKind::Statistics,
            format!(
                "SELECT 'stat1' AS object_kind, {schema_lit} AS schema_name, \
                 tbl AS table_name, tbl, idx, stat FROM {schema_ident}.sqlite_stat1\
                 {relation_predicate} ORDER BY tbl, idx"
            ),
        )
        .optional(),
    );
    out.push(
        MetadataQuery::new(
            MetadataQueryKind::ExtendedStatistics,
            format!(
                "SELECT 'stat2' AS object_kind, {schema_lit} AS schema_name, \
                 tbl, idx, sampleno, hex(sample) AS sample \
                 FROM {schema_ident}.sqlite_stat2{relation_predicate} \
                 ORDER BY tbl, idx, sampleno"
            ),
        )
        .optional(),
    );
    out.push(
        MetadataQuery::new(
            MetadataQueryKind::ExtendedStatistics,
            format!(
                "SELECT 'stat3' AS object_kind, {schema_lit} AS schema_name, \
                 tbl, idx, nEq AS n_eq, nLt AS n_lt, nDLt AS n_dlt, \
                 hex(sample) AS sample FROM {schema_ident}.sqlite_stat3\
                 {relation_predicate} ORDER BY tbl, idx"
            ),
        )
        .optional(),
    );
    out.push(
        MetadataQuery::new(
            MetadataQueryKind::ExtendedStatistics,
            format!(
                "SELECT 'stat4' AS object_kind, {schema_lit} AS schema_name, \
                 tbl, idx, nEq AS n_eq, nLt AS n_lt, nDLt AS n_dlt, \
                 hex(sample) AS sample FROM {schema_ident}.sqlite_stat4\
                 {relation_predicate} ORDER BY tbl, idx"
            ),
        )
        .optional(),
    );

    out
}

// ---------------------------------------------------------------------------
// Supplemental decode
// ---------------------------------------------------------------------------

pub fn decode_supplemental(
    snapshot: &mut MetadataSnapshot,
    results: &[(MetadataQueryKind, MetadataResultSet)],
) -> MetaResult<()> {
    let mut processed_any = false;

    // Phase 1: table_list / database_list create or extend relations/schemas.
    for (kind, rs) in results {
        if *kind != MetadataQueryKind::CatalogObjects {
            continue;
        }
        for row in 0..rs.rows.len() {
            match cell_any(rs, row, &["object_kind", "kind"]) {
                Some(object_kind) if object_kind.eq_ignore_ascii_case("table_list") => {
                    decode_table_list_row(snapshot, rs, row);
                    processed_any = true;
                }
                Some(object_kind)
                    if object_kind.eq_ignore_ascii_case("database_list")
                        || object_kind.eq_ignore_ascii_case("database") =>
                {
                    decode_database_list_row(snapshot, rs, row);
                    processed_any = true;
                }
                _ => {}
            }
        }
    }

    // Phase 2a: schema objects that define relations (tables/views) first so
    // indexes and triggers can attach to them regardless of row order.
    for (kind, rs) in results {
        if *kind != MetadataQueryKind::CatalogObjects {
            continue;
        }
        for row in 0..rs.rows.len() {
            if !cell_any(rs, row, &["object_kind"])
                .is_some_and(|value| value.eq_ignore_ascii_case("schema_object"))
            {
                continue;
            }
            let object_type = nonempty_any(rs, row, &["type"])
                .unwrap_or_default()
                .to_ascii_lowercase();
            if object_type == "table" || object_type == "view" {
                decode_schema_relation_row(snapshot, rs, row, &object_type);
                processed_any = true;
            }
        }
    }

    // Phase 2b: schema-object indexes/triggers.
    for (kind, rs) in results {
        if *kind != MetadataQueryKind::CatalogObjects {
            continue;
        }
        for row in 0..rs.rows.len() {
            if !cell_any(rs, row, &["object_kind"])
                .is_some_and(|value| value.eq_ignore_ascii_case("schema_object"))
            {
                continue;
            }
            let object_type = nonempty_any(rs, row, &["type"])
                .unwrap_or_default()
                .to_ascii_lowercase();
            if object_type == "index" {
                decode_schema_index_row(snapshot, rs, row);
                processed_any = true;
            } else if object_type == "trigger" {
                decode_schema_trigger_row(snapshot, rs, row);
                processed_any = true;
            }
        }
    }

    // Phase 3: catalog objects, routines, collations and statistics.
    let mut pragma_names: BTreeSet<String> = BTreeSet::new();
    let mut compile_options: BTreeSet<String> = BTreeSet::new();
    for (kind, rs) in results {
        match kind {
            MetadataQueryKind::Collations => {
                for row in 0..rs.rows.len() {
                    decode_collation_row(snapshot, rs, row);
                    processed_any = true;
                }
            }
            MetadataQueryKind::Routines => {
                for row in 0..rs.rows.len() {
                    decode_function_row(snapshot, rs, row);
                    processed_any = true;
                }
            }
            MetadataQueryKind::ExtendedStatistics => {
                for row in 0..rs.rows.len() {
                    decode_stat_row(snapshot, rs, row, None);
                    processed_any = true;
                }
            }
            MetadataQueryKind::Statistics => {
                for row in 0..rs.rows.len() {
                    if nonempty_any(rs, row, &["tbl", "table_name"]).is_some()
                        && nonempty_any(rs, row, &["stat"]).is_some()
                    {
                        decode_stat1_row(snapshot, rs, row);
                        processed_any = true;
                    }
                }
            }
            MetadataQueryKind::CatalogObjects => {
                for row in 0..rs.rows.len() {
                    let Some(object_kind) = cell_any(rs, row, &["object_kind", "kind"]) else {
                        continue;
                    };
                    match object_kind.to_ascii_lowercase().as_str() {
                        "table_list" | "database_list" | "database" | "schema_object" => {}
                        "collation" => {
                            decode_collation_row(snapshot, rs, row);
                            processed_any = true;
                        }
                        "function" => {
                            decode_function_row(snapshot, rs, row);
                            processed_any = true;
                        }
                        "module" => {
                            decode_module_row(snapshot, rs, row);
                            processed_any = true;
                        }
                        "pragma" => {
                            decode_pragma_row(snapshot, rs, row, &mut pragma_names);
                            processed_any = true;
                        }
                        "compile_option" => {
                            decode_compile_option_row(snapshot, rs, row, &mut compile_options);
                            processed_any = true;
                        }
                        "stat1" | "sqlite_stat1" => {
                            decode_stat1_row(snapshot, rs, row);
                            processed_any = true;
                        }
                        "stat2" | "sqlite_stat2" => {
                            decode_stat_row(snapshot, rs, row, Some("sqlite_stat2"));
                            processed_any = true;
                        }
                        "stat3" | "sqlite_stat3" => {
                            decode_stat_row(snapshot, rs, row, Some("sqlite_stat3"));
                            processed_any = true;
                        }
                        "stat4" | "sqlite_stat4" => {
                            decode_stat_row(snapshot, rs, row, Some("sqlite_stat4"));
                            processed_any = true;
                        }
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }

    // Phase 4: enrich existing relations/indexes/triggers from CREATE DDL.
    enrich_sqlite_ddl_snapshot(snapshot);

    // Phase 5: summaries + dedupe.
    if !pragma_names.is_empty() {
        let names: Vec<MetaValue> = pragma_names
            .iter()
            .cloned()
            .map(MetaValue::Text)
            .collect();
        let mut summary = sqlite_catalog_object("pragma_list", None, "pragma_list", None);
        insert_meta_attr(
            &mut summary.attributes,
            "count",
            MetaValue::Int(pragma_names.len() as i64),
        );
        insert_meta_attr(&mut summary.attributes, "names", MetaValue::List(names));
        push_catalog_object(snapshot, summary.clone());
        push_dialect_attribute(snapshot, summary);
    }
    if !compile_options.is_empty() {
        let options: Vec<MetaValue> = compile_options
            .iter()
            .cloned()
            .map(MetaValue::Text)
            .collect();
        let mut summary =
            sqlite_catalog_object("compile_options", None, "compile_options", None);
        insert_meta_attr(
            &mut summary.attributes,
            "count",
            MetaValue::Int(compile_options.len() as i64),
        );
        insert_meta_attr(&mut summary.attributes, "options", MetaValue::List(options));
        push_catalog_object(snapshot, summary.clone());
        push_dialect_attribute(snapshot, summary);
    }
    dedupe_sqlite_stat1(snapshot);

    if processed_any {
        let source = "supplemental:sqlite".to_string();
        if !snapshot.sources.contains(&source) {
            snapshot.sources.push(source);
        }
    }
    Ok(())
}

fn decode_table_list_row(
    snapshot: &mut MetadataSnapshot,
    rs: &MetadataResultSet,
    row: usize,
) {
    let Some(name) = nonempty_any(rs, row, &["name"]) else {
        return;
    };
    let schema = nonempty_any(rs, row, &["schema_name", "schema"]).unwrap_or_else(|| "main".into());
    let table_type = nonempty_any(rs, row, &["table_type", "type"])
        .unwrap_or_else(|| "table".into())
        .to_ascii_lowercase();
    let ncol = u64_any(rs, row, &["ncol"]);
    let without_rowid = bool_any(rs, row, &["without_rowid", "wr"]);
    let strict = bool_any(rs, row, &["is_strict", "strict"]);

    let mapped_kind = match table_type.as_str() {
        "view" => RelationKind::View,
        "virtual" => RelationKind::VirtualTable,
        "shadow" => RelationKind::Other {
            raw: "shadow".into(),
        },
        "table" => {
            if schema.eq_ignore_ascii_case("temp") {
                RelationKind::TemporaryTable
            } else {
                RelationKind::Table
            }
        }
        other => RelationKind::Other {
            raw: other.to_string(),
        },
    };
    let is_internal_schema = name.eq_ignore_ascii_case("sqlite_schema")
        || name.eq_ignore_ascii_case("sqlite_temp_schema");

    let definition = if let Some(idx) = find_relation_idx(snapshot, Some(&schema), &name) {
        let rel = &mut snapshot.relations[idx];
        rel.relation.kind = mapped_kind;
        let attrs = sqlite_relation_attrs(&mut rel.relation);
        if let Some(value) = without_rowid {
            attrs.without_rowid = Some(value);
        }
        if let Some(value) = strict {
            attrs.strict = Some(value);
        }
        let definition = attrs.sql.clone();
        if let Some(value) = ncol {
            sqlite_option(&mut rel.options, "ncol", value.to_string());
        }
        sqlite_option(&mut rel.options, "table_type", table_type.clone());
        set_relation_source(rel);
        definition
    } else if is_internal_schema {
        None
    } else {
        let idx = ensure_relation(snapshot, Some(&schema), &name, mapped_kind);
        let rel = &mut snapshot.relations[idx];
        let attrs = sqlite_relation_attrs(&mut rel.relation);
        attrs.without_rowid = without_rowid;
        attrs.strict = strict;
        let definition = attrs.sql.clone();
        if let Some(value) = ncol {
            sqlite_option(&mut rel.options, "ncol", value.to_string());
        }
        sqlite_option(&mut rel.options, "table_type", table_type.clone());
        set_relation_source(rel);
        definition
    };

    let mut dialect_obj =
        sqlite_catalog_object("table_list", Some(&schema), &name, definition.clone());
    obj_text(&mut dialect_obj, "schema", Some(schema.clone()));
    obj_text(&mut dialect_obj, "name", Some(name.clone()));
    obj_text(&mut dialect_obj, "table_type", Some(table_type.clone()));
    obj_text(&mut dialect_obj, "type", Some(table_type.clone()));
    obj_int(&mut dialect_obj, "ncol", ncol.map(|value| value as i64));
    obj_bool(&mut dialect_obj, "wr", without_rowid);
    obj_bool(&mut dialect_obj, "without_rowid", without_rowid);
    obj_bool(&mut dialect_obj, "strict", strict);
    push_dialect_attribute(snapshot, dialect_obj);

    if table_type == "virtual" || table_type == "shadow" {
        let kind = if table_type == "virtual" {
            "virtual_table"
        } else {
            "shadow_table"
        };
        let mut obj = sqlite_catalog_object(kind, Some(&schema), &name, definition);
        obj_text(&mut obj, "schema", Some(schema));
        obj_text(&mut obj, "name", Some(name));
        obj_text(&mut obj, "table_type", Some(table_type.clone()));
        obj_int(&mut obj, "ncol", ncol.map(|value| value as i64));
        obj_bool(&mut obj, "wr", without_rowid);
        obj_bool(&mut obj, "without_rowid", without_rowid);
        obj_bool(&mut obj, "strict", strict);
        upsert_catalog_object(snapshot, obj);
    }
}

fn decode_database_list_row(
    snapshot: &mut MetadataSnapshot,
    rs: &MetadataResultSet,
    row: usize,
) {
    let Some(name) = nonempty_any(rs, row, &["name"]) else {
        return;
    };
    let seq = i64_any(rs, row, &["seq"]);
    let file = nonempty_any(rs, row, &["file"]);

    if let Some(schema) = snapshot
        .schemas
        .iter_mut()
        .find(|schema| schema.name.eq_ignore_ascii_case(&name))
    {
        let mut updated = false;
        if let Some(SchemaDialectAttrs::Sqlite(attrs)) = &mut schema.dialect {
            if let Some(file) = &file {
                attrs.file = Some(file.clone());
            }
            updated = true;
        }
        if !updated {
            schema.dialect = Some(SchemaDialectAttrs::Sqlite(SqliteSchemaAttrs {
                file: file.clone(),
            }));
        }
        if let Some(seq) = seq {
            sqlite_option(&mut schema.options, "seq", seq.to_string());
        }
        if let Some(file) = &file {
            sqlite_option(&mut schema.options, "file", file.clone());
        }
    } else {
        let mut options = BTreeMap::new();
        if let Some(seq) = seq {
            sqlite_option(&mut options, "seq", seq.to_string());
        }
        if let Some(file) = &file {
            sqlite_option(&mut options, "file", file.clone());
        }
        snapshot.schemas.push(SchemaMeta {
            name: name.clone(),
            is_system: name.eq_ignore_ascii_case("temp"),
            dialect: Some(SchemaDialectAttrs::Sqlite(SqliteSchemaAttrs {
                file: file.clone(),
            })),
            options,
            ..Default::default()
        });
    }

    let mut obj = sqlite_catalog_object("database", None, &name, file.clone());
    obj_text(&mut obj, "name", Some(name.clone()));
    obj_int(&mut obj, "seq", seq);
    obj_text(&mut obj, "file", file.clone());
    push_catalog_object(snapshot, obj.clone());

    let mut attr_obj = sqlite_catalog_object("database_list", None, &name, file);
    obj_text(&mut attr_obj, "name", Some(name));
    obj_int(&mut attr_obj, "seq", seq);
    obj_text(&mut attr_obj, "file", nonempty_any(rs, row, &["file"]));
    push_dialect_attribute(snapshot, attr_obj);
}

fn decode_schema_relation_row(
    snapshot: &mut MetadataSnapshot,
    rs: &MetadataResultSet,
    row: usize,
    object_type: &str,
) {
    let Some(name) = nonempty_any(rs, row, &["name"]) else {
        return;
    };
    let schema = nonempty_any(rs, row, &["schema_name", "schema"]).unwrap_or_else(|| "main".into());
    let sql = nonempty_any(rs, row, &["sql"]);
    let is_virtual = object_type == "table"
        && sql
            .as_deref()
            .is_some_and(|s| s.trim_start().to_ascii_uppercase().starts_with("CREATE VIRTUAL TABLE"));
    let kind = if object_type == "view" {
        RelationKind::View
    } else if is_virtual {
        RelationKind::VirtualTable
    } else if schema.eq_ignore_ascii_case("temp") {
        RelationKind::TemporaryTable
    } else {
        RelationKind::Table
    };
    if name.eq_ignore_ascii_case("sqlite_schema") || name.eq_ignore_ascii_case("sqlite_temp_schema")
    {
        return;
    }
    let idx = ensure_relation(snapshot, Some(&schema), &name, kind.clone());
    let rel = &mut snapshot.relations[idx];
    let keep_shadow = matches!(&rel.relation.kind, RelationKind::Other { raw } if raw.eq_ignore_ascii_case("shadow"))
        && matches!(kind, RelationKind::Table);
    if !keep_shadow {
        rel.relation.kind = kind.clone();
    }
    if object_type == "view" && rel.relation.view_definition.is_none() {
        rel.relation.view_definition = sql.clone();
    }
    if let Some(sql) = &sql {
        let attrs = sqlite_relation_attrs(&mut rel.relation);
        if attrs.sql.is_none() {
            attrs.sql = Some(sql.clone());
        }
    }
    set_relation_source(rel);

    if is_virtual {
        let module = sql.as_deref().and_then(parse_virtual_table_module);
        let mut obj = sqlite_catalog_object("virtual_table", Some(&schema), &name, sql);
        obj_text(&mut obj, "schema", Some(schema));
        obj_text(&mut obj, "name", Some(name));
        obj_text(&mut obj, "table_type", Some("virtual".into()));
        obj_text(&mut obj, "module", module);
        upsert_catalog_object(snapshot, obj);
    }
}

fn decode_schema_index_row(
    snapshot: &mut MetadataSnapshot,
    rs: &MetadataResultSet,
    row: usize,
) {
    let Some(name) = nonempty_any(rs, row, &["name"]) else {
        return;
    };
    let schema = nonempty_any(rs, row, &["schema_name", "schema"]).unwrap_or_else(|| "main".into());
    let table = nonempty_any(rs, row, &["tbl_name", "table_name"]).unwrap_or_default();
    let sql = nonempty_any(rs, row, &["sql"]);
    let Some(idx) = find_relation_idx(snapshot, Some(&schema), &table) else {
        return;
    };
    let rel = &mut snapshot.relations[idx];
    if let Some(index) = rel
        .indexes
        .iter_mut()
        .find(|index| index.name.eq_ignore_ascii_case(&name))
    {
        if index.definition.is_none() {
            index.definition = sql;
        }
        return;
    }
    let Some(sql) = sql else {
        return;
    };
    let relation_name = rel.relation.name.clone();
    rel.indexes.push(IndexMetadata {
        name,
        relation: relation_name,
        method: IndexMethod::BTree,
        unique: false,
        primary: false,
        columns: Vec::new(),
        include_columns: Vec::new(),
        predicate: None,
        tablespace: None,
        comment: None,
        valid: true,
        ready: true,
        origin: Some("c".into()),
        definition: Some(sql),
        dialect: Some(IndexDialectAttrs::Sqlite(SqliteIndexAttrs {
            seq: None,
            partial: None,
        })),
        options: BTreeMap::new(),
    });
}

fn decode_schema_trigger_row(
    snapshot: &mut MetadataSnapshot,
    rs: &MetadataResultSet,
    row: usize,
) {
    let Some(name) = nonempty_any(rs, row, &["name"]) else {
        return;
    };
    let schema = nonempty_any(rs, row, &["schema_name", "schema"]).unwrap_or_else(|| "main".into());
    let table = nonempty_any(rs, row, &["tbl_name", "table_name"]).unwrap_or_default();
    if table.is_empty() {
        return;
    }
    let sql = nonempty_any(rs, row, &["sql"]).unwrap_or_default();
    let idx = ensure_relation(snapshot, Some(&schema), &table, RelationKind::Table);
    let rel = &mut snapshot.relations[idx];
    if let Some(trigger) = rel
        .triggers
        .iter_mut()
        .find(|trigger| trigger.name.eq_ignore_ascii_case(&name))
    {
        if trigger.definition.is_empty() {
            trigger.definition = sql;
        }
        return;
    }
    let relation_name = rel.relation.name.clone();
    rel.triggers.push(TriggerMetadata {
        name,
        relation: relation_name,
        timing: None,
        events: Vec::new(),
        definition: sql,
        enabled: None,
        comment: None,
        dialect: None,
        options: BTreeMap::new(),
    });
    set_relation_source(rel);
}

fn parse_virtual_table_module(sql: &str) -> Option<String> {
    let upper = sql.to_ascii_uppercase();
    let using_pos = upper.find(" USING ")?;
    let rest = sql[using_pos + " USING ".len()..].trim_start();
    let mut token = String::new();
    let mut quote: Option<char> = None;
    for c in rest.chars() {
        if let Some(q) = quote {
            if c == q {
                quote = None;
            } else {
                token.push(c);
            }
            continue;
        }
        match c {
            '"' | '`' | '\'' => quote = Some(c),
            '[' => quote = Some(']'),
            c if c.is_whitespace() || c == '(' => break,
            _ => token.push(c),
        }
    }
    let token = token.trim();
    if token.is_empty() {
        None
    } else {
        Some(token.to_string())
    }
}

fn decode_collation_row(snapshot: &mut MetadataSnapshot, rs: &MetadataResultSet, row: usize) {
    let Some(name) = nonempty_any(rs, row, &["name"]) else {
        return;
    };
    let seq = i64_any(rs, row, &["seq"]);
    let mut obj = sqlite_catalog_object("collation", None, &name, None);
    obj_text(&mut obj, "name", Some(name));
    obj_int(&mut obj, "seq", seq);
    push_catalog_object(snapshot, obj);
}

fn function_attrs(
    rs: &MetadataResultSet,
    row: usize,
    name: &str,
) -> BTreeMap<String, MetaValue> {
    let mut attrs = BTreeMap::new();
    insert_meta_attr(&mut attrs, "name", MetaValue::Text(name.to_string()));
    if let Some(builtin) = bool_any(rs, row, &["builtin"]) {
        insert_meta_attr(&mut attrs, "builtin", MetaValue::Bool(builtin));
    }
    if let Some(function_type) =
        nonempty_any(rs, row, &["function_type", "type"])
    {
        insert_meta_attr(
            &mut attrs,
            "type",
            MetaValue::Text(function_type.clone()),
        );
        insert_meta_attr(
            &mut attrs,
            "function_type",
            MetaValue::Text(function_type),
        );
    }
    if let Some(encoding) = nonempty_any(rs, row, &["encoding", "enc"]) {
        insert_meta_attr(&mut attrs, "encoding", MetaValue::Text(encoding));
    }
    if let Some(narg) = i64_any(rs, row, &["narg"]) {
        insert_meta_attr(&mut attrs, "narg", MetaValue::Int(narg));
    }
    if let Some(flags) = i64_any(rs, row, &["flags"]) {
        insert_meta_attr(&mut attrs, "flags", MetaValue::Int(flags));
    }
    attrs
}

fn decode_function_row(snapshot: &mut MetadataSnapshot, rs: &MetadataResultSet, row: usize) {
    let Some(name) = nonempty_any(rs, row, &["name"]) else {
        return;
    };
    let function_type = nonempty_any(rs, row, &["function_type", "type"]).unwrap_or_default();
    let attrs = function_attrs(rs, row, &name);
    let mut obj = sqlite_catalog_object("function", None, &name, None);
    obj.attributes = attrs.clone();
    push_catalog_object(snapshot, obj);

    let kind = match function_type.to_ascii_lowercase().as_str() {
        "a" => RoutineKind::Aggregate,
        "w" => RoutineKind::Window,
        "s" | "" => RoutineKind::Function,
        other => RoutineKind::Other {
            raw: other.to_string(),
        },
    };
    let routine = RoutineMetadata {
        name: ObjectName::simple(name),
        kind,
        language: Some("sqlite".into()),
        arguments: None,
        arg_types: Vec::new(),
        return_type: None,
        returns_set: false,
        volatility: None,
        deterministic: None,
        strict: None,
        security_definer: None,
        definition: None,
        comment: None,
        dialect_attrs: attrs,
    };
    if !snapshot.routines.contains(&routine) {
        snapshot.routines.push(routine);
    }
}

fn decode_module_row(snapshot: &mut MetadataSnapshot, rs: &MetadataResultSet, row: usize) {
    let Some(name) = nonempty_any(rs, row, &["name"]) else {
        return;
    };
    let mut obj = sqlite_catalog_object("module", None, &name, None);
    obj_text(&mut obj, "name", Some(name.clone()));
    obj_bool(
        &mut obj,
        "pragma_module",
        Some(name.starts_with("pragma_")),
    );
    push_catalog_object(snapshot, obj);
}

fn decode_pragma_row(
    snapshot: &mut MetadataSnapshot,
    rs: &MetadataResultSet,
    row: usize,
    pragma_names: &mut BTreeSet<String>,
) {
    let Some(name) = nonempty_any(rs, row, &["name"]) else {
        return;
    };
    let mut obj = sqlite_catalog_object("pragma", None, &name, None);
    obj_text(&mut obj, "name", Some(name.clone()));
    push_catalog_object(snapshot, obj);
    pragma_names.insert(name);
}

fn decode_compile_option_row(
    snapshot: &mut MetadataSnapshot,
    rs: &MetadataResultSet,
    row: usize,
    compile_options: &mut BTreeSet<String>,
) {
    let Some(full) = nonempty_any(rs, row, &["compile_options", "option", "name"]) else {
        return;
    };
    let (key, value) = match full.split_once('=') {
        Some((key, value)) => (
            key.trim().to_string(),
            Some(value.trim().to_string()),
        ),
        None => (full.clone(), None),
    };
    let object_name = if key.is_empty() { full.clone() } else { key.clone() };
    let mut obj = sqlite_catalog_object("compile_option", None, &object_name, Some(full.clone()));
    obj_text(&mut obj, "option", Some(full.clone()));
    obj_text(&mut obj, "key", Some(key));
    obj_text(&mut obj, "value", value);
    push_catalog_object(snapshot, obj);
    compile_options.insert(full);
}

fn decode_stat1_row(snapshot: &mut MetadataSnapshot, rs: &MetadataResultSet, row: usize) {
    let Some(table) = nonempty_any(rs, row, &["tbl", "table_name", "table"]) else {
        return;
    };
    let Some(stat) = nonempty_any(rs, row, &["stat"]) else {
        return;
    };
    let schema =
        nonempty_any(rs, row, &["schema_name", "schema"]).unwrap_or_else(|| "main".into());
    let index = nonempty_any(rs, row, &["idx", "index_name", "index"]);

    let mut obj = sqlite_catalog_object("sqlite_stat1", Some(&schema), &table, Some(stat.clone()));
    obj_text(&mut obj, "schema", Some(schema.clone()));
    obj_text(&mut obj, "tbl", Some(table.clone()));
    obj_text(&mut obj, "idx", index.clone());
    obj_text(&mut obj, "stat", Some(stat.clone()));
    push_catalog_object(snapshot, obj);

    let Some(idx) = find_relation_idx(snapshot, Some(&schema), &table) else {
        return;
    };
    let rel = &mut snapshot.relations[idx];
    if let Some(rows) = stat
        .split_whitespace()
        .next()
        .and_then(|token| token.parse::<u64>().ok())
    {
        if rel.relation.row_count_estimate.is_none() {
            rel.relation.row_count_estimate = Some(rows);
        }
    }
    let stats = rel
        .statistics
        .get_or_insert_with(RelationStatistics::default);
    if let Some(rows) = stat
        .split_whitespace()
        .next()
        .and_then(|token| token.parse::<u64>().ok())
    {
        if stats.row_count.is_none() {
            stats.row_count = Some(rows);
        }
    }
    if !matches!(
        stats.dialect,
        Some(RelationStatisticsDialectAttrs::Sqlite(_))
    ) {
        stats.dialect = Some(RelationStatisticsDialectAttrs::Sqlite(
            SqliteRelationStatsAttrs::default(),
        ));
    }
    if let Some(RelationStatisticsDialectAttrs::Sqlite(attrs)) = &mut stats.dialect {
        let entry = SqliteStat1Entry {
            index: index.clone(),
            stat: stat.clone(),
        };
        if !attrs
            .sqlite_stat1
            .iter()
            .any(|existing| existing.index == entry.index && existing.stat == entry.stat)
        {
            attrs.sqlite_stat1.push(entry);
        }
    }
}

fn decode_stat_row(
    snapshot: &mut MetadataSnapshot,
    rs: &MetadataResultSet,
    row: usize,
    default_kind: Option<&str>,
) {
    let mut kind = nonempty_any(rs, row, &["object_kind", "kind"])
        .map(|value| {
            let lower = value.to_ascii_lowercase();
            if lower.starts_with("sqlite_stat") {
                lower
            } else if lower.starts_with("stat") {
                format!("sqlite_{lower}")
            } else {
                lower
            }
        });
    if kind.as_deref().is_none_or(|value| !value.starts_with("sqlite_stat")) {
        kind = default_kind.map(str::to_string);
    }
    if kind.is_none() {
        if i64_any(rs, row, &["sampleno"]).is_some() {
            kind = Some("sqlite_stat2".into());
        } else if i64_any(rs, row, &["n_eq", "nEq", "neq"]).is_some() {
            kind = Some("sqlite_stat4".into());
        }
    }
    let Some(kind) = kind else {
        return;
    };
    let Some(table) = nonempty_any(rs, row, &["tbl", "table_name", "table"]) else {
        return;
    };
    let schema =
        nonempty_any(rs, row, &["schema_name", "schema"]).unwrap_or_else(|| "main".into());
    let index = nonempty_any(rs, row, &["idx", "index_name", "index"]);
    let sampleno = i64_any(rs, row, &["sampleno"]);
    let n_eq = i64_any(rs, row, &["n_eq", "nEq", "neq"]);
    let n_lt = i64_any(rs, row, &["n_lt", "nLt", "nlt"]);
    let n_dlt = i64_any(rs, row, &["n_dlt", "nDLt", "ndlt"]);
    let sample = nonempty_any(rs, row, &["sample", "sample_hex"]);

    let mut attrs = BTreeMap::new();
    insert_meta_attr(&mut attrs, "schema", MetaValue::Text(schema.clone()));
    insert_meta_attr(&mut attrs, "tbl", MetaValue::Text(table.clone()));
    if let Some(index) = &index {
        insert_meta_attr(&mut attrs, "idx", MetaValue::Text(index.clone()));
    }
    if let Some(sampleno) = sampleno {
        insert_meta_attr(&mut attrs, "sampleno", MetaValue::Int(sampleno));
    }
    if let Some(value) = n_eq {
        insert_meta_attr(&mut attrs, "n_eq", MetaValue::Int(value));
    }
    if let Some(value) = n_lt {
        insert_meta_attr(&mut attrs, "n_lt", MetaValue::Int(value));
    }
    if let Some(value) = n_dlt {
        insert_meta_attr(&mut attrs, "n_dlt", MetaValue::Int(value));
    }
    if let Some(sample) = &sample {
        insert_meta_attr(&mut attrs, "sample", MetaValue::Text(sample.clone()));
    }

    let mut obj = sqlite_catalog_object(&kind, Some(&schema), &table, None);
    obj.attributes = attrs.clone();
    push_catalog_object(snapshot, obj);

    if kind == "sqlite_stat4" || kind == "sqlite_stat3" || kind == "sqlite_stat2" {
        let name = match &index {
            Some(index) if !index.is_empty() => format!("{table}.{index}"),
            _ => table.clone(),
        };
        let entry = ExtendedStatisticsMetadata {
            name,
            relation: ObjectName {
                catalog: None,
                schema: Some(schema),
                name: table,
            },
            kinds: vec![kind],
            expressions: index.into_iter().collect(),
            definition: None,
            comment: None,
            dialect_attrs: attrs,
        };
        if !snapshot.extended_statistics.contains(&entry) {
            snapshot.extended_statistics.push(entry);
        }
    }
}

fn dedupe_sqlite_stat1(snapshot: &mut MetadataSnapshot) {
    for rel in &mut snapshot.relations {
        if let Some(stats) = &mut rel.statistics {
            if let Some(RelationStatisticsDialectAttrs::Sqlite(attrs)) = &mut stats.dialect {
                let mut seen = BTreeSet::new();
                attrs.sqlite_stat1.retain(|entry| {
                    seen.insert((entry.index.clone(), entry.stat.clone()))
                });
            }
        }
    }
}

// ---------------------------------------------------------------------------
// DDL enrichment (CREATE TABLE / INDEX / VIEW / TRIGGER)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
struct DdlForeignKey {
    name: Option<String>,
    columns: Vec<String>,
    target: String,
    target_columns: Option<Vec<String>>,
    on_update: Option<ReferentialAction>,
    on_delete: Option<ReferentialAction>,
    match_type: Option<String>,
    deferrable: bool,
    initially_deferred: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SqlTokKind {
    Word,
    Ident,
    String,
    LParen,
    RParen,
    Comma,
    Symbol,
}

#[derive(Debug, Clone)]
struct SqlTok {
    kind: SqlTokKind,
    text: String,
}

impl SqlTok {
    fn is_kw(&self, keyword: &str) -> bool {
        self.kind == SqlTokKind::Word && self.text.eq_ignore_ascii_case(keyword)
    }

    fn is_name(&self) -> bool {
        matches!(self.kind, SqlTokKind::Word | SqlTokKind::Ident)
    }

    fn name_text(&self) -> Option<String> {
        if self.is_name() {
            Some(self.text.clone())
        } else {
            None
        }
    }
}

/// Minimal SQLite DDL tokenizer.  It only needs to keep strings/comments and
/// parenthesised expressions intact so CREATE TABLE body elements can be
/// split on top-level commas; identifiers are dequoted.
fn tokenize_sql(sql: &str) -> Vec<SqlTok> {
    let mut tokens = Vec::new();
    let mut chars = sql.chars().peekable();
    while let Some(c) = chars.next() {
        if c.is_whitespace() {
            continue;
        }
        if c == '-' && chars.peek() == Some(&'-') {
            chars.next();
            for next in chars.by_ref() {
                if next == '\n' {
                    break;
                }
            }
            continue;
        }
        if c == '/' && chars.peek() == Some(&'*') {
            chars.next();
            let mut prev = '\0';
            for next in chars.by_ref() {
                if prev == '*' && next == '/' {
                    break;
                }
                prev = next;
            }
            continue;
        }
        match c {
            '(' => tokens.push(SqlTok {
                kind: SqlTokKind::LParen,
                text: "(".into(),
            }),
            ')' => tokens.push(SqlTok {
                kind: SqlTokKind::RParen,
                text: ")".into(),
            }),
            ',' => tokens.push(SqlTok {
                kind: SqlTokKind::Comma,
                text: ",".into(),
            }),
            '\'' | '"' | '`' => {
                let quote = c;
                let mut text = String::new();
                while let Some(next) = chars.next() {
                    if next == quote {
                        if chars.peek() == Some(&quote) {
                            chars.next();
                            text.push(quote);
                        } else {
                            break;
                        }
                    } else {
                        text.push(next);
                    }
                }
                let kind = if quote == '\'' {
                    SqlTokKind::String
                } else {
                    SqlTokKind::Ident
                };
                tokens.push(SqlTok { kind, text });
            }
            '[' => {
                let mut text = String::new();
                for next in chars.by_ref() {
                    if next == ']' {
                        break;
                    }
                    text.push(next);
                }
                tokens.push(SqlTok {
                    kind: SqlTokKind::Ident,
                    text,
                });
            }
            c if c.is_alphanumeric() || c == '_' || c == '$' => {
                let mut text = String::new();
                text.push(c);
                while let Some(next) = chars.peek().copied() {
                    if next.is_alphanumeric() || next == '_' || next == '$' {
                        text.push(next);
                        chars.next();
                    } else {
                        break;
                    }
                }
                tokens.push(SqlTok {
                    kind: SqlTokKind::Word,
                    text,
                });
            }
            other => tokens.push(SqlTok {
                kind: SqlTokKind::Symbol,
                text: other.to_string(),
            }),
        }
    }
    tokens
}

fn parse_id_list_tokens(tokens: &[SqlTok], lparen: usize) -> Option<(Vec<String>, usize)> {
    if tokens.get(lparen)?.kind != SqlTokKind::LParen {
        return None;
    }
    let mut names = Vec::new();
    let mut i = lparen + 1;
    while i < tokens.len() {
        match tokens[i].kind {
            SqlTokKind::RParen => return Some((names, i)),
            SqlTokKind::Comma => {
                i += 1;
            }
            _ => {
                if let Some(name) = tokens[i].name_text() {
                    names.push(name);
                }
                i += 1;
            }
        }
    }
    None
}

fn parse_ref_action_tokens(tokens: &[SqlTok]) -> Option<(ReferentialAction, usize)> {
    let first = tokens.first()?;
    if first.is_kw("SET") {
        let second = tokens.get(1)?;
        if second.is_kw("NULL") {
            return Some((ReferentialAction::SetNull, 2));
        }
        if second.is_kw("DEFAULT") {
            return Some((ReferentialAction::SetDefault, 2));
        }
        return None;
    }
    if first.is_kw("CASCADE") {
        return Some((ReferentialAction::Cascade, 1));
    }
    if first.is_kw("RESTRICT") {
        return Some((ReferentialAction::Restrict, 1));
    }
    if first.is_kw("NO") && tokens.get(1).is_some_and(|tok| tok.is_kw("ACTION")) {
        return Some((ReferentialAction::NoAction, 2));
    }
    None
}

fn parse_raw_foreign_key_element(elem: &[SqlTok]) -> Option<DdlForeignKey> {
    if elem.is_empty() {
        return None;
    }
    let references_pos = elem.iter().position(|tok| tok.is_kw("REFERENCES"))?;
    let mut name = None;
    let mut index = 0usize;
    if elem[0].is_kw("CONSTRAINT") {
        if let Some(token) = elem.get(1) {
            name = token.name_text();
            index = 2;
        }
    }
    let is_table_level = elem
        .get(index)
        .is_some_and(|tok| tok.is_kw("FOREIGN"));
    let columns = if is_table_level {
        let lparen = elem[index..]
            .iter()
            .position(|tok| tok.kind == SqlTokKind::LParen)
            .map(|offset| index + offset)?;
        let (columns, _) = parse_id_list_tokens(elem, lparen)?;
        columns
    } else {
        if name.is_none() {
            if let Some(pos) = elem[..references_pos]
                .iter()
                .position(|tok| tok.is_kw("CONSTRAINT"))
            {
                name = elem.get(pos + 1).and_then(|tok| tok.name_text());
            }
        }
        vec![elem.first()?.name_text()?]
    };
    if columns.is_empty() {
        return None;
    }
    let target = elem.get(references_pos + 1)?.name_text()?;
    let mut tail = references_pos + 2;
    let mut target_columns = None;
    if elem
        .get(tail)
        .is_some_and(|tok| tok.kind == SqlTokKind::LParen)
    {
        let (columns, end) = parse_id_list_tokens(elem, tail)?;
        target_columns = Some(columns);
        tail = end + 1;
    }

    let mut on_update = None;
    let mut on_delete = None;
    let mut match_type = None;
    let mut deferrable = false;
    let mut initially_deferred = false;
    let mut depth = 0usize;
    let mut i = tail;
    while i < elem.len() {
        let tok = &elem[i];
        if tok.kind == SqlTokKind::LParen {
            depth += 1;
            i += 1;
            continue;
        }
        if tok.kind == SqlTokKind::RParen {
            depth = depth.saturating_sub(1);
            i += 1;
            continue;
        }
        if depth > 0 {
            i += 1;
            continue;
        }
        if tok.is_kw("ON") {
            if let Some(which) = elem.get(i + 1) {
                if which.is_kw("UPDATE") || which.is_kw("DELETE") {
                    if let Some((action, consumed)) = parse_ref_action_tokens(&elem[i + 2..]) {
                        if which.is_kw("UPDATE") {
                            on_update = Some(action);
                        } else {
                            on_delete = Some(action);
                        }
                        i += 2 + consumed;
                        continue;
                    }
                }
            }
        } else if tok.is_kw("MATCH") {
            if let Some(value) = elem.get(i + 1).and_then(|tok| tok.name_text()) {
                match_type = Some(value.to_ascii_uppercase());
                i += 2;
                continue;
            }
        } else if tok.is_kw("NOT")
            && elem
                .get(i + 1)
                .is_some_and(|next| next.is_kw("DEFERRABLE"))
        {
            deferrable = false;
            initially_deferred = false;
            i += 2;
            if elem.get(i).is_some_and(|next| next.is_kw("INITIALLY"))
                && elem.get(i + 1).is_some()
            {
                initially_deferred = elem[i + 1].is_kw("DEFERRED");
                i += 2;
            }
            continue;
        } else if tok.is_kw("DEFERRABLE") {
            deferrable = true;
            initially_deferred = false;
            i += 1;
            if elem.get(i).is_some_and(|next| next.is_kw("INITIALLY"))
                && elem.get(i + 1).is_some()
            {
                initially_deferred = elem[i + 1].is_kw("DEFERRED");
                i += 2;
            }
            continue;
        }
        i += 1;
    }

    Some(DdlForeignKey {
        name,
        columns,
        target,
        target_columns,
        on_update,
        on_delete,
        match_type,
        deferrable,
        initially_deferred,
    })
}

fn parse_raw_foreign_keys(sql: &str) -> Vec<DdlForeignKey> {
    let tokens = tokenize_sql(sql);
    let table_pos = match tokens.iter().position(|tok| tok.is_kw("TABLE")) {
        Some(pos) => pos,
        None => return Vec::new(),
    };
    let mut i = table_pos + 1;
    if tokens.get(i).is_some_and(|tok| tok.is_kw("IF")) {
        i += 1;
        if tokens.get(i).is_some_and(|tok| tok.is_kw("NOT")) {
            i += 1;
        }
        if tokens.get(i).is_some_and(|tok| tok.is_kw("EXISTS")) {
            i += 1;
        }
    }
    // Skip schema.table name tokens.
    while tokens.get(i).is_some_and(|tok| {
        tok.is_name() || tok.kind == SqlTokKind::Symbol && tok.text == "."
    }) {
        i += 1;
    }
    if tokens.get(i).map(|tok| tok.kind) != Some(SqlTokKind::LParen) {
        return Vec::new();
    }
    let mut depth = 0usize;
    let mut elem_start = i + 1;
    let mut fks = Vec::new();
    for pos in i..tokens.len() {
        match tokens[pos].kind {
            SqlTokKind::LParen => depth += 1,
            SqlTokKind::RParen => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    if let Some(fk) = parse_raw_foreign_key_element(&tokens[elem_start..pos]) {
                        fks.push(fk);
                    }
                    break;
                }
            }
            SqlTokKind::Comma if depth == 1 => {
                if let Some(fk) = parse_raw_foreign_key_element(&tokens[elem_start..pos]) {
                    fks.push(fk);
                }
                elem_start = pos + 1;
            }
            _ => {}
        }
    }
    fks
}

fn ast_foreign_key(
    name: Option<String>,
    columns: Vec<String>,
    fk: &FkClause,
) -> DdlForeignKey {
    let mut on_update = None;
    let mut on_delete = None;
    let mut match_type = None;
    for action in &fk.actions {
        match action {
            FkAction::OnUpdate(action) => on_update = Some(referential_action(*action)),
            FkAction::OnDelete(action) => on_delete = Some(referential_action(*action)),
            FkAction::OnInsert(_) => {}
            FkAction::Match(name) => match_type = Some(trim_ident(&name.text)),
        }
    }
    let (deferrable, initially_deferred) = match fk.defer {
        Some(FkDefer::InitiallyDeferred) => (true, true),
        Some(FkDefer::InitiallyImmediate) => (true, false),
        Some(FkDefer::NotDeferred) | None => (false, false),
    };
    DdlForeignKey {
        name,
        columns,
        target: trim_ident(&fk.target.text),
        target_columns: fk.columns.as_ref().map(id_list_names),
        on_update,
        on_delete,
        match_type,
        deferrable,
        initially_deferred,
    }
}

fn enrich_sqlite_ddl_snapshot(snapshot: &mut MetadataSnapshot) {
    for idx in 0..snapshot.relations.len() {
        let sql = match &snapshot.relations[idx].relation.dialect {
            Some(RelationDialectAttrs::Sqlite(attrs)) => attrs.sql.clone(),
            _ => None,
        };
        if let Some(sql) = sql {
            if let Ok(batch) = crate::dialect::slt::parse(&sql) {
                for cmd in &batch.stmts {
                    match cmd {
                        SltCmd::CreateTable(create) => {
                            enrich_table_ddl(&mut snapshot.relations[idx], create, &sql)
                        }
                        SltCmd::CreateView(view) => {
                            enrich_view_ddl(&mut snapshot.relations[idx], view)
                        }
                        _ => {}
                    }
                }
            }
        }
        let index_count = snapshot.relations[idx].indexes.len();
        // 循环体内会可变借用 `snapshot.relations[idx]`，故按索引遍历。
        #[allow(clippy::needless_range_loop)]
        for index_pos in 0..index_count {
            let definition = snapshot.relations[idx].indexes[index_pos]
                .definition
                .clone();
            let Some(definition) = definition else {
                continue;
            };
            if let Ok(batch) = crate::dialect::slt::parse(&definition) {
                for cmd in &batch.stmts {
                    if let SltCmd::CreateIndex(create) = cmd {
                        enrich_index_ddl(&mut snapshot.relations[idx].indexes[index_pos], create);
                    }
                }
            }
        }
        let trigger_count = snapshot.relations[idx].triggers.len();
        // 同上：循环体内会可变借用 `snapshot.relations[idx]`。
        #[allow(clippy::needless_range_loop)]
        for trigger_pos in 0..trigger_count {
            let definition = snapshot.relations[idx].triggers[trigger_pos]
                .definition
                .clone();
            if !definition.trim().is_empty() {
                enrich_trigger_ddl(
                    &mut snapshot.relations[idx].triggers[trigger_pos],
                    &definition,
                );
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
                .map(|token| trim_ident(&token.text))
                .filter(|name| !name.is_empty())
        })
        .collect()
}

fn id_list_names(list: &crate::dialect::slt::ast::IdList) -> Vec<String> {
    list.items
        .iter()
        .map(|item| trim_ident(&item.text))
        .filter(|name| !name.is_empty())
        .collect()
}

fn on_conflict_name(action: &OnConflictAction) -> String {
    match action {
        OnConflictAction::Rollback => "ROLLBACK",
        OnConflictAction::Abort => "ABORT",
        OnConflictAction::Fail => "FAIL",
        OnConflictAction::Ignore => "IGNORE",
        OnConflictAction::Replace => "REPLACE",
    }
    .to_string()
}

fn set_constraint_on_conflict(
    constraint: &mut ConstraintMetadata,
    action: Option<OnConflictAction>,
) {
    if let Some(action) = action {
        sqlite_option(&mut constraint.options, "on_conflict", on_conflict_name(&action));
    }
}

fn referential_action(action: FkAct) -> ReferentialAction {
    match action {
        FkAct::SetNull => ReferentialAction::SetNull,
        FkAct::SetDefault => ReferentialAction::SetDefault,
        FkAct::Cascade => ReferentialAction::Cascade,
        FkAct::Restrict => ReferentialAction::Restrict,
        FkAct::NoAction => ReferentialAction::NoAction,
    }
}

fn enrich_table_ddl(rel: &mut RelationMetadata, create: &CreateTable, sql: &str) {
    if !trim_ident(&create.name.text).eq_ignore_ascii_case(&rel.relation.name.name) {
        return;
    }
    {
        let attrs = sqlite_relation_attrs(&mut rel.relation);
        attrs.without_rowid = Some(create.without_rowid);
        attrs.strict = Some(create.strict);
    }
    if create.temp {
        sqlite_option(&mut rel.options, "temp", "true");
    }

    let mut ddl_fks: Vec<DdlForeignKey> = Vec::new();

    for elem in &create.body {
        match elem {
            TableElem::Column(column_def) => {
                let column_name = trim_ident(&column_def.name.text);
                for constraint in &column_def.constraints {
                    match &constraint.kind {
                        ColumnConstraintKind::NotNull => {
                            if let Some(column) = rel
                                .columns
                                .iter_mut()
                                .find(|column| column.name.eq_ignore_ascii_case(&column_name))
                            {
                                column.nullable = Nullable::No;
                            }
                        }
                        ColumnConstraintKind::Primary { autoincrement, .. } => {
                            if let Some(column) = rel
                                .columns
                                .iter_mut()
                                .find(|column| column.name.eq_ignore_ascii_case(&column_name))
                            {
                                column.primary_key = true;
                                if *autoincrement {
                                    column.auto_increment = true;
                                }
                            }
                            let columns = vec![column_name.clone()];
                            enrich_pk_constraint(
                                rel,
                                &columns,
                                constraint.name.as_ref().map(|name| trim_ident(&name.text)),
                                constraint.on_conflict,
                            );
                        }
                        ColumnConstraintKind::Unique { .. } => {
                            let columns = vec![column_name.clone()];
                            enrich_unique_constraint(
                                rel,
                                &columns,
                                constraint.name.as_ref().map(|name| trim_ident(&name.text)),
                                constraint.on_conflict,
                                true,
                            );
                        }
                        ColumnConstraintKind::Check(expr) => {
                            let expression = unparse_expr(expr);
                            enrich_check_constraint(
                                rel,
                                &expression,
                                vec![column_name.clone()],
                                constraint.name.as_ref().map(|name| trim_ident(&name.text)),
                                constraint.on_conflict,
                                true,
                            );
                        }
                        ColumnConstraintKind::Default(expr) => {
                            if let Some(column) = rel
                                .columns
                                .iter_mut()
                                .find(|column| column.name.eq_ignore_ascii_case(&column_name))
                            {
                                if column.default.is_none() {
                                    column.default = Some(unparse_expr(expr));
                                }
                            }
                        }
                        ColumnConstraintKind::Collate(collation) => {
                            if let Some(column) = rel
                                .columns
                                .iter_mut()
                                .find(|column| column.name.eq_ignore_ascii_case(&column_name))
                            {
                                if column.collation.is_none() {
                                    column.collation = Some(collation.text.clone());
                                }
                            }
                        }
                        ColumnConstraintKind::References(fk) => {
                            ddl_fks.push(ast_foreign_key(
                                constraint.name.as_ref().map(|name| trim_ident(&name.text)),
                                vec![column_name.clone()],
                                fk,
                            ));
                        }
                        ColumnConstraintKind::Generated { expr, stored } => {
                            if let Some(column) = rel
                                .columns
                                .iter_mut()
                                .find(|column| column.name.eq_ignore_ascii_case(&column_name))
                            {
                                column.generated = true;
                                if column.generation_expression.is_none() {
                                    column.generation_expression = Some(unparse_expr(expr));
                                }
                                sqlite_option(
                                    &mut column.extra,
                                    "generated_stored",
                                    stored.to_string(),
                                );
                            }
                        }
                    }
                }
            }
            TableElem::Constraint(constraint) => match constraint {
                TableConstraint::Primary {
                    name,
                    columns,
                    on_conflict,
                    ..
                } => {
                    let columns = sqlite_expr_list_names(columns);
                    enrich_pk_constraint(
                        rel,
                        &columns,
                        name.as_ref().map(|name| trim_ident(&name.text)),
                        *on_conflict,
                    );
                }
                TableConstraint::Unique {
                    name,
                    columns,
                    on_conflict,
                    ..
                } => {
                    let columns = sqlite_expr_list_names(columns);
                    enrich_unique_constraint(
                        rel,
                        &columns,
                        name.as_ref().map(|name| trim_ident(&name.text)),
                        *on_conflict,
                        true,
                    );
                }
                TableConstraint::Check {
                    name,
                    expr,
                    on_conflict,
                    ..
                } => {
                    let expression = unparse_expr(expr);
                    enrich_check_constraint(
                        rel,
                        &expression,
                        Vec::new(),
                        name.as_ref().map(|name| trim_ident(&name.text)),
                        *on_conflict,
                        false,
                    );
                }
                TableConstraint::ForeignKey {
                    name,
                    columns,
                    fk,
                    ..
                } => {
                    ddl_fks.push(ast_foreign_key(
                        name.as_ref().map(|name| trim_ident(&name.text)),
                        id_list_names(columns),
                        fk,
                    ));
                }
            },
        }
    }

    // The lightweight SLT AST loses MATCH clauses and can misattach a
    // column-level DEFERRABLE clause when another FK follows, so prefer the
    // raw CREATE TABLE scan and keep the AST as a fallback.
    let raw_fks = parse_raw_foreign_keys(sql);
    let fks = if raw_fks.is_empty() { ddl_fks } else { raw_fks };
    for fk in &fks {
        apply_fk_ddl(rel, fk);
    }
}

fn enrich_pk_constraint(
    rel: &mut RelationMetadata,
    columns: &[String],
    name: Option<String>,
    on_conflict: Option<OnConflictAction>,
) {
    if let Some(constraint) = rel.constraints.iter_mut().find(|constraint| {
        matches!(constraint.kind, ConstraintKind::PrimaryKey)
            && (columns.is_empty() || names_eq(&constraint.columns, columns))
    }) {
        if let Some(name) = name {
            if constraint
                .name
                .as_deref()
                .is_none_or(|existing| existing.eq_ignore_ascii_case("PRIMARY"))
            {
                constraint.name = Some(name);
            }
        }
        set_constraint_on_conflict(constraint, on_conflict);
        return;
    }
    if !columns.is_empty() {
        let mut constraint = ConstraintMetadata {
            name: name.clone().or_else(|| Some("PRIMARY".into())),
            kind: ConstraintKind::PrimaryKey,
            columns: columns.to_vec(),
            referenced: None,
            expression: None,
            deferrable: false,
            initially_deferred: false,
            enforced: Some(true),
            validated: Some(true),
            comment: None,
            dialect: Some(ConstraintDialectAttrs::Sqlite(SqliteConstraintAttrs { pragma_id: None })),
            options: BTreeMap::new(),
        };
        set_constraint_on_conflict(&mut constraint, on_conflict);
        rel.constraints.push(constraint);
    }
}

fn enrich_unique_constraint(
    rel: &mut RelationMetadata,
    columns: &[String],
    name: Option<String>,
    on_conflict: Option<OnConflictAction>,
    create_if_missing: bool,
) {
    if columns.is_empty() {
        return;
    }
    if let Some(constraint) = rel.constraints.iter_mut().find(|constraint| {
        matches!(constraint.kind, ConstraintKind::Unique)
            && names_eq(&constraint.columns, columns)
    }) {
        if let Some(name) = name {
            if constraint.name.is_none() {
                constraint.name = Some(name);
            }
        }
        set_constraint_on_conflict(constraint, on_conflict);
        return;
    }
    if create_if_missing {
        let mut constraint = ConstraintMetadata {
            name,
            kind: ConstraintKind::Unique,
            columns: columns.to_vec(),
            referenced: None,
            expression: None,
            deferrable: false,
            initially_deferred: false,
            enforced: Some(true),
            validated: Some(true),
            comment: None,
            dialect: Some(ConstraintDialectAttrs::Sqlite(SqliteConstraintAttrs { pragma_id: None })),
            options: BTreeMap::new(),
        };
        set_constraint_on_conflict(&mut constraint, on_conflict);
        rel.constraints.push(constraint);
    }
}

fn enrich_check_constraint(
    rel: &mut RelationMetadata,
    expression: &str,
    columns: Vec<String>,
    name: Option<String>,
    on_conflict: Option<OnConflictAction>,
    create_if_missing: bool,
) {
    if let Some(constraint) = rel.constraints.iter_mut().find(|constraint| {
        matches!(constraint.kind, ConstraintKind::Check)
            && constraint
                .expression
                .as_deref()
                .is_some_and(|existing| existing.trim() == expression.trim())
    }) {
        if let Some(name) = name {
            if constraint.name.is_none() {
                constraint.name = Some(name);
            }
        }
        set_constraint_on_conflict(constraint, on_conflict);
        return;
    }
    if create_if_missing {
        let mut constraint = ConstraintMetadata {
            name,
            kind: ConstraintKind::Check,
            columns,
            referenced: None,
            expression: Some(expression.to_string()),
            deferrable: false,
            initially_deferred: false,
            enforced: Some(true),
            validated: Some(true),
            comment: None,
            dialect: Some(ConstraintDialectAttrs::Sqlite(SqliteConstraintAttrs { pragma_id: None })),
            options: BTreeMap::new(),
        };
        set_constraint_on_conflict(&mut constraint, on_conflict);
        rel.constraints.push(constraint);
    }
}

fn apply_fk_ddl(rel: &mut RelationMetadata, ddl: &DdlForeignKey) {
    let deferrable = ddl.deferrable;
    let initially_deferred = ddl.initially_deferred;
    let on_update = ddl.on_update;
    let on_delete = ddl.on_delete;
    let match_type = ddl.match_type.clone();

    let existing_pos = rel.constraints.iter().position(|constraint| {
        if !matches!(constraint.kind, ConstraintKind::ForeignKey) {
            return false;
        }
        let Some(referenced) = &constraint.referenced else {
            return false;
        };
        names_eq(&constraint.columns, &ddl.columns)
            && referenced
                .referenced_relation
                .name
                .eq_ignore_ascii_case(&ddl.target)
    });
    let position = existing_pos.or_else(|| {
        // Fallback: match a unique FK pointing at the same target with the
        // same referenced columns when pragma rows were incomplete.
        if let Some(target_columns) = &ddl.target_columns {
            rel.constraints.iter().position(|constraint| {
                if !matches!(constraint.kind, ConstraintKind::ForeignKey) {
                    return false;
                }
                let Some(referenced) = &constraint.referenced else {
                    return false;
                };
                referenced
                    .referenced_relation
                    .name
                    .eq_ignore_ascii_case(&ddl.target)
                    && names_eq(&referenced.referenced_columns, target_columns)
            })
        } else {
            None
        }
    });

    let defer_raw = if !deferrable {
        "not_deferred"
    } else if initially_deferred {
        "initially_deferred"
    } else {
        "initially_immediate"
    };

    if let Some(pos) = position {
        let constraint = &mut rel.constraints[pos];
        if constraint.name.is_none() {
            constraint.name = ddl.name.clone();
        }
        constraint.deferrable = deferrable;
        constraint.initially_deferred = initially_deferred;
        if ddl.deferrable || constraint.options.contains_key("sqlite.defer") {
            sqlite_option(&mut constraint.options, "defer", defer_raw);
        }
        if let Some(referenced) = &mut constraint.referenced {
            if referenced.name.is_none() {
                referenced.name = ddl.name.clone();
            }
            referenced.deferrable = deferrable;
            referenced.initially_deferred = initially_deferred;
            if let Some(action) = on_update {
                referenced.on_update = action;
            }
            if let Some(action) = on_delete {
                referenced.on_delete = action;
            }
            if let Some(match_type) = &match_type {
                referenced.match_type = Some(match_type.clone());
            }
            if let Some(target_columns) = &ddl.target_columns {
                if referenced.referenced_columns.is_empty() {
                    referenced.referenced_columns = target_columns.clone();
                }
            }
            if referenced.referenced_relation.schema.is_none() {
                referenced.referenced_relation.schema = rel.relation.name.schema.clone();
            }
        }
        return;
    }

    let mut options = BTreeMap::new();
    if ddl.deferrable {
        sqlite_option(&mut options, "defer", defer_raw);
    }
    let referenced = ForeignKeyMetadata {
        name: ddl.name.clone(),
        columns: ddl.columns.clone(),
        referenced_relation: ObjectName {
            catalog: None,
            schema: rel.relation.name.schema.clone(),
            name: ddl.target.clone(),
        },
        referenced_columns: ddl.target_columns.clone().unwrap_or_default(),
        on_update: on_update.unwrap_or_default(),
        on_delete: on_delete.unwrap_or_default(),
        match_type,
        deferrable,
        initially_deferred,
    };
    rel.constraints.push(ConstraintMetadata {
        name: ddl.name.clone(),
        kind: ConstraintKind::ForeignKey,
        columns: ddl.columns.clone(),
        referenced: Some(referenced),
        expression: None,
        deferrable,
        initially_deferred,
        enforced: Some(true),
        validated: Some(true),
        comment: None,
        dialect: Some(ConstraintDialectAttrs::Sqlite(SqliteConstraintAttrs { pragma_id: None })),
        options,
    });
}

fn enrich_view_ddl(rel: &mut RelationMetadata, view: &CreateView) {
    if !trim_ident(&view.name.text).eq_ignore_ascii_case(&rel.relation.name.name) {
        return;
    }
    if let Some(columns) = &view.columns {
        let names: Vec<String> = columns
            .items
            .iter()
            .map(|item| trim_ident(&item.text))
            .filter(|name| !name.is_empty())
            .collect();
        if !names.is_empty() {
            sqlite_option(&mut rel.options, "view_columns", names.join(","));
        }
    }
    if view.temp {
        sqlite_option(&mut rel.options, "temp", "true");
    }
    if rel.relation.view_definition.is_none() {
        if let Some(RelationDialectAttrs::Sqlite(attrs)) = &rel.relation.dialect {
            rel.relation.view_definition = attrs.sql.clone();
        }
    }
}

fn simple_column_name(expr: &crate::dialect::slt::ast::Expr) -> Option<String> {
    if matches!(expr.op, EOp::Column | EOp::Id)
        && expr.left.is_none()
        && expr.right.is_none()
        && expr.args.is_none()
        && expr.select.is_none()
        && expr.table.is_none()
    {
        expr.tok
            .as_ref()
            .map(|token| trim_ident(&token.text))
            .filter(|name| !name.is_empty())
    } else {
        None
    }
}

fn index_column_from_elem(
    elem: &crate::dialect::slt::ast::Elem,
    ordinal: u32,
) -> IndexColumnMetadata {
    let mut base_expr = Some(&elem.expr);
    let mut collation = None;
    if elem.expr.op == EOp::Collate {
        if let Some(token) = &elem.expr.tok {
            collation = Some(trim_ident(&token.text));
        }
        base_expr = elem.expr.left.as_deref();
    }
    let column = base_expr.and_then(simple_column_name);
    let expression = if column.is_some() {
        None
    } else {
        let text = unparse_expr(&elem.expr).trim().to_string();
        (!text.is_empty()).then_some(text)
    };
    let order = match elem.sort_order {
        Some(crate::dialect::slt::ast::SortDir::Desc) => SortOrder::Desc,
        Some(crate::dialect::slt::ast::SortDir::Asc) => SortOrder::Asc,
        None => SortOrder::Asc,
    };
    let nulls = match elem.sort_nulls {
        Some(crate::dialect::slt::ast::NullsSort::First) => NullsOrder::First,
        Some(crate::dialect::slt::ast::NullsSort::Last) => NullsOrder::Last,
        None => NullsOrder::Default,
    };
    IndexColumnMetadata {
        ordinal,
        column,
        expression,
        order,
        nulls,
        collation,
        opclass: None,
        prefix_length: None,
        included: false,
        extra: BTreeMap::new(),
    }
}

fn enrich_index_ddl(index: &mut IndexMetadata, create: &CreateIndex) {
    index.unique = create.unique;
    let predicate = create.where_.as_ref().map(|expr| unparse_expr(expr));
    if index.predicate.is_none() {
        if let Some(predicate) = &predicate {
            if !predicate.trim().is_empty() {
                index.predicate = Some(predicate.clone());
            }
        }
    }
    if create.columns.items.len() > index.columns.len() {
        let start = index.columns.len();
        for (offset, elem) in create.columns.items[start..].iter().enumerate() {
            index
                .columns
                .push(index_column_from_elem(elem, (start + offset) as u32));
        }
    }
    for (pos, elem) in create.columns.items.iter().enumerate() {
        let Some(column) = index.columns.get_mut(pos) else {
            continue;
        };
        if column.column.is_none() && column.expression.is_none() {
            let replacement = index_column_from_elem(elem, pos as u32);
            column.column = replacement.column;
            column.expression = replacement.expression;
            if column.collation.is_none() {
                column.collation = replacement.collation;
            }
        }
        match elem.sort_order {
            Some(crate::dialect::slt::ast::SortDir::Desc) => column.order = SortOrder::Desc,
            Some(crate::dialect::slt::ast::SortDir::Asc) => column.order = SortOrder::Asc,
            None => {}
        }
        match elem.sort_nulls {
            Some(crate::dialect::slt::ast::NullsSort::First) => column.nulls = NullsOrder::First,
            Some(crate::dialect::slt::ast::NullsSort::Last) => column.nulls = NullsOrder::Last,
            None => {}
        }
    }
    let seq = match &index.dialect {
        Some(IndexDialectAttrs::Sqlite(attrs)) => attrs.seq,
        _ => None,
    };
    index.dialect = Some(IndexDialectAttrs::Sqlite(SqliteIndexAttrs {
        seq,
        partial: Some(predicate.is_some()),
    }));
}

fn enrich_trigger_ddl(trigger: &mut TriggerMetadata, sql: &str) {
    let Ok(batch) = crate::dialect::slt::parse(sql) else {
        return;
    };
    let mut parsed: Option<&CreateTrigger> = None;
    for cmd in &batch.stmts {
        if let SltCmd::CreateTrigger(create) = cmd {
            if create.name.text.eq_ignore_ascii_case(&trigger.name)
                || trim_ident(&create.name.text).eq_ignore_ascii_case(&trigger.name)
            {
                parsed = Some(create);
                break;
            }
            if parsed.is_none() {
                parsed = Some(create);
            }
        }
    }
    let Some(create) = parsed else {
        return;
    };
    let timing = if create.instead {
        "INSTEAD OF"
    } else if create.before {
        "BEFORE"
    } else {
        "AFTER"
    };
    trigger.timing = Some(timing.to_string());
    let mut events = Vec::new();
    if create.insert {
        events.push("INSERT".to_string());
    } else if create.delete {
        events.push("DELETE".to_string());
    } else {
        events.push("UPDATE".to_string());
    }
    trigger.events = events;
    trigger.enabled = Some(true);
    trigger.dialect = Some(TriggerDialectAttrs::Sqlite(SqliteTriggerAttrs {}));

    if let Some(columns) = &create.update_of {
        let names = id_list_names(columns);
        if !names.is_empty() {
            sqlite_option(&mut trigger.options, "update_of", names.join(","));
        }
    }
    sqlite_option(
        &mut trigger.options,
        "for_each_row",
        if create.for_each_row { "true" } else { "false" },
    );
    sqlite_option(
        &mut trigger.options,
        "temp",
        if create.temp { "true" } else { "false" },
    );
    if let Some(when) = &create.when {
        sqlite_option(&mut trigger.options, "when", unparse_expr(when));
    }
    if create.update_of.is_some() {
        sqlite_option(&mut trigger.options, "event", "UPDATE");
    }
}

// ---------------------------------------------------------------------------
// Runtime observability
// ---------------------------------------------------------------------------

/// Scalar connection settings exposed by SQLite table-valued pragma functions.
/// `(setting name, pragma value column)`; the pragma function name is always
/// `pragma_<setting>`.  Verified against SQLite 3.46/3.50; settings whose
/// pragma is not table-valued (e.g. `case_sensitive_like`) are omitted.
const SQLITE_SETTINGS: &[(&str, &str)] = &[
    ("query_only", "query_only"),
    ("foreign_keys", "foreign_keys"),
    ("journal_mode", "journal_mode"),
    ("synchronous", "synchronous"),
    ("cache_size", "cache_size"),
    ("automatic_index", "automatic_index"),
    ("legacy_alter_table", "legacy_alter_table"),
    ("recursive_triggers", "recursive_triggers"),
    ("temp_store", "temp_store"),
    ("secure_delete", "secure_delete"),
    ("busy_timeout", "timeout"),
    ("page_size", "page_size"),
    ("encoding", "encoding"),
    ("user_version", "user_version"),
    ("application_id", "application_id"),
    ("auto_vacuum", "auto_vacuum"),
    ("defer_foreign_keys", "defer_foreign_keys"),
    ("ignore_check_constraints", "ignore_check_constraints"),
    ("reverse_unordered_selects", "reverse_unordered_selects"),
    ("read_uncommitted", "read_uncommitted"),
    ("writable_schema", "writable_schema"),
    ("trusted_schema", "trusted_schema"),
    ("analysis_limit", "analysis_limit"),
    ("cell_size_check", "cell_size_check"),
    ("checkpoint_fullfsync", "checkpoint_fullfsync"),
    ("fullfsync", "fullfsync"),
];

pub fn observability_queries(_request: &IntrospectRequest<'_>) -> Vec<MetadataQuery> {
    let mut out = Vec::new();
    out.push(MetadataQuery::new(
        MetadataQueryKind::ServerInfo,
        "SELECT sqlite_version() AS version, sqlite_source_id() AS source_id",
    ));
    for (name, value_column) in SQLITE_SETTINGS {
        out.push(
            MetadataQuery::new(
                MetadataQueryKind::Settings,
                format!(
                    "SELECT {} AS name, {} AS value FROM pragma_{}",
                    sql_lit(name),
                    value_column,
                    name
                ),
            )
            .optional(),
        );
    }
    // SQLite has no runtime relations/indexes/query-digest/sessions/locks
    // catalog tables; no queries are emitted and those capability flags stay
    // false (see decode_observability).
    out
}

pub fn decode_observability(
    observability: &mut InMemoryObservability,
    results: &[(MetadataQueryKind, MetadataResultSet)],
) -> MetaResult<()> {
    let mut capabilities = dendro_ir::observe::ObservabilityCapabilities {
        server_settings: true,
        ..Default::default()
    };

    for (kind, rs) in results {
        match kind {
            MetadataQueryKind::ServerInfo => {
                for row in 0..rs.rows.len() {
                    if let Some(version) = nonempty_any(rs, row, &["version", "sqlite_version"])
                    {
                        capabilities.server_version = Some(version.clone());
                    }
                    if let Some(source_id) =
                        nonempty_any(rs, row, &["source_id", "sqlite_source_id"])
                    {
                        observability.set_server_status("sqlite.source_id", source_id);
                    }
                }
            }
            MetadataQueryKind::Settings => {
                for row in 0..rs.rows.len() {
                    let name = nonempty_any(rs, row, &["name", "setting"]);
                    let fallback_column = rs
                        .columns
                        .iter()
                        .find(|column| {
                            !column.eq_ignore_ascii_case("name")
                                && !column.eq_ignore_ascii_case("setting")
                                && !column.eq_ignore_ascii_case("value")
                        })
                        .cloned();
                    let (name, value) = match name {
                        Some(name) => {
                            let value = cell_any(rs, row, &["value"])
                                .or_else(|| {
                                    fallback_column
                                        .as_deref()
                                        .and_then(|column| rs.cell(row, column))
                                })
                                .map(str::trim)
                                .map(str::to_string);
                            (Some(name), value)
                        }
                        None => {
                            // Fallback for single-column pragma row shapes:
                            // `SELECT * FROM pragma_query_only` => column
                            // `query_only`; `pragma_busy_timeout` names its
                            // column `timeout`.
                            let value = fallback_column
                                .as_deref()
                                .and_then(|column| rs.cell(row, column))
                                .map(str::trim)
                                .map(str::to_string);
                            let name = fallback_column.map(|column| {
                                if column.eq_ignore_ascii_case("timeout") {
                                    "busy_timeout".to_string()
                                } else {
                                    column
                                }
                            });
                            (name, value)
                        }
                    };
                    let Some(name) = name else {
                        continue;
                    };
                    let key = sqlite_key(name.trim());
                    if let Some(value) = value {
                        observability.set_setting(key, value);
                    }
                }
            }
            _ => {}
        }
    }

    observability.set_capabilities(capabilities);
    Ok(())
}
