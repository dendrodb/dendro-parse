//! DuckDB comprehensive metadata + observability coverage tests.
//!
//! Synthetic result-set tests cover every query/decoder path and verify that
//! all dialect-owned attributes use the `duckdb.*` namespace.  The live test
//! uses the cached DuckDB CLI (or `DUCKDB_BIN` / `duckdb` on PATH) against a
//! rich temporary database and skips gracefully when no oracle is available.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

use dendro_ir::channel::Dialect;
use dendro_ir::meta::{
    CatalogObjectMetadata, ConstraintKind, MetaError, MetaResult, MetaValue, MetadataSnapshot,
    Nullable, ObjectName, RelationKind, RelationMetadata, RoutineKind, SqlType, TypeObjectKind,
};
use dendro_ir::observe::ObservabilityProvider;

use dendro_parse::meta::coverage;
use dendro_parse::meta::coverage::duckdb;
use dendro_parse::meta::unified::{
    decode_snapshot, introspect, introspection_queries, IntrospectRequest, MetadataExecutor,
    MetadataQuery, MetadataQueryKind, MetadataResultSet,
};

// ---------------------------------------------------------------------------
// Synthetic helpers
// ---------------------------------------------------------------------------

fn row(cells: &[Option<&str>]) -> Vec<Option<String>> {
    cells.iter().map(|c| c.map(str::to_string)).collect()
}

fn rs(columns: &[&str], rows: Vec<Vec<Option<String>>>) -> MetadataResultSet {
    MetadataResultSet::from_rows(columns.to_vec(), rows)
}

fn empty_rs(columns: &[&str]) -> MetadataResultSet {
    MetadataResultSet::from_rows(columns.to_vec(), Vec::new())
}

fn assert_prefixed_strings(map: &BTreeMap<String, String>, label: &str) {
    for key in map.keys() {
        assert!(
            key.starts_with("duckdb."),
            "{label}: attribute key {key:?} lacks duckdb.* prefix"
        );
    }
}

fn assert_prefixed_meta(map: &BTreeMap<String, MetaValue>, label: &str) {
    for key in map.keys() {
        assert!(
            key.starts_with("duckdb."),
            "{label}: attribute key {key:?} lacks duckdb.* prefix"
        );
    }
}

fn find_relation<'a>(
    snapshot: &'a MetadataSnapshot,
    schema: &str,
    name: &str,
) -> &'a RelationMetadata {
    snapshot
        .relations
        .iter()
        .find(|rel| {
            rel.relation.name.name == name
                && rel.relation.name.schema.as_deref() == Some(schema)
        })
        .unwrap_or_else(|| panic!("relation {schema}.{name} missing"))
}

fn find_object<'a>(
    objects: &'a [CatalogObjectMetadata],
    kind: &str,
    name: &str,
) -> &'a CatalogObjectMetadata {
    objects
        .iter()
        .find(|obj| obj.kind == kind && obj.name.name == name)
        .unwrap_or_else(|| panic!("catalog object {kind}/{name} missing"))
}

// ---------------------------------------------------------------------------
// Query plan tests
// ---------------------------------------------------------------------------

#[test]
fn duckdb_supplemental_queries_cover_catalog_and_filters() {
    let req = IntrospectRequest::new(Dialect::Duckdb)
        .with_catalog("memory")
        .with_schema("app")
        .with_relation("orders");
    let planned = duckdb::supplemental_queries(&req);
    let all_sql = planned
        .iter()
        .map(|q| q.sql.as_str())
        .collect::<Vec<_>>()
        .join("\n");

    for needle in [
        "duckdb_databases()",
        "duckdb_schemas()",
        "duckdb_tables()",
        "duckdb_views()",
        "duckdb_columns()",
        "duckdb_constraints()",
        "duckdb_indexes()",
        "duckdb_sequences()",
        "duckdb_types()",
        "duckdb_functions()",
        "duckdb_extensions()",
        "duckdb_settings()",
        "duckdb_keywords()",
        "duckdb_optimizers()",
        "duckdb_memory()",
        "duckdb_temporary_files()",
        "duckdb_triggers()",
        "PRAGMA database_list",
        "pragma_table_info('app.orders')",
        "SHOW ALL TABLES",
        "AND NOT internal",
    ] {
        assert!(all_sql.contains(needle), "missing supplemental SQL: {needle}");
    }
    assert!(
        !all_sql.contains("duckdb_macros()"),
        "duckdb_macros() does not exist in the DuckDB oracle"
    );
    for filter in [
        "database_name = 'memory'",
        "schema_name = 'app'",
        "table_name = 'orders'",
        "view_name = 'orders'",
    ] {
        assert!(all_sql.contains(filter), "missing request filter: {filter}");
    }

    let kinds: Vec<MetadataQueryKind> = planned.iter().map(|q| q.kind).collect();
    for kind in [
        MetadataQueryKind::CatalogObjects,
        MetadataQueryKind::Relations,
        MetadataQueryKind::Sequences,
        MetadataQueryKind::Types,
        MetadataQueryKind::Routines,
        MetadataQueryKind::Extensions,
        MetadataQueryKind::Triggers,
    ] {
        assert!(kinds.contains(&kind), "missing query kind: {kind:?}");
    }

    let is_optional = |needle: &str| {
        planned
            .iter()
            .find(|q| q.sql.contains(needle))
            .unwrap_or_else(|| panic!("query missing: {needle}"))
            .optional
    };
    for optional_needle in [
        "duckdb_sequences()",
        "duckdb_types()",
        "duckdb_functions()",
        "duckdb_extensions()",
        "duckdb_triggers()",
        "duckdb_settings()",
        "duckdb_keywords()",
        "duckdb_optimizers()",
        "duckdb_memory()",
        "duckdb_temporary_files()",
        "PRAGMA database_list",
        "pragma_table_info",
        "SHOW ALL TABLES",
    ] {
        assert!(is_optional(optional_needle), "{optional_needle} should be optional");
    }
    for required_needle in [
        "duckdb_databases()",
        "duckdb_schemas()",
        "duckdb_tables()",
        "duckdb_views()",
        "duckdb_columns()",
        "duckdb_constraints()",
        "duckdb_indexes()",
    ] {
        assert!(!is_optional(required_needle), "{required_needle} should be mandatory");
    }

    let combined = introspection_queries(Dialect::Duckdb, &req);
    assert!(combined.len() > planned.len());
    let combined_sql = combined
        .iter()
        .map(|q| q.sql.as_str())
        .collect::<Vec<_>>()
        .join("\n");
    for needle in [
        "duckdb_sequences()",
        "duckdb_functions()",
        "duckdb_triggers()",
        "duckdb_settings()",
    ] {
        assert!(combined_sql.contains(needle), "introspection_queries missing {needle}");
    }
    for core_kind in [
        MetadataQueryKind::Schemas,
        MetadataQueryKind::Relations,
        MetadataQueryKind::Columns,
        MetadataQueryKind::Constraints,
        MetadataQueryKind::Indexes,
        MetadataQueryKind::Statistics,
    ] {
        assert!(
            combined.iter().any(|q| q.kind == core_kind),
            "core query kind missing: {core_kind:?}"
        );
    }

    let unfiltered = duckdb::supplemental_queries(&IntrospectRequest::new(Dialect::Duckdb));
    assert!(unfiltered.iter().all(|q| !q.sql.contains("pragma_table_info")));
    assert!(unfiltered
        .iter()
        .all(|q| !q.sql.contains("database_name = 'memory'")));
}

#[test]
fn duckdb_introspect_with_synthetic_executor_runs_all_planned_queries() {
    let req = IntrospectRequest::new(Dialect::Duckdb)
        .with_catalog("memory")
        .with_schema("app")
        .with_relation("orders");
    let planned = introspection_queries(Dialect::Duckdb, &req);
    let mut seen: Vec<(MetadataQueryKind, String)> = Vec::new();
    let mut executor = |query: &MetadataQuery| -> MetaResult<MetadataResultSet> {
        seen.push((query.kind, query.sql.clone()));
        Ok(MetadataResultSet::empty())
    };
    let snapshot = introspect(&mut executor, &req).expect("synthetic introspection");
    assert_eq!(snapshot.dialect, Dialect::Duckdb);
    assert_eq!(seen.len(), planned.len());
    for expected in [
        "duckdb_sequences()",
        "duckdb_types()",
        "duckdb_functions()",
        "duckdb_extensions()",
        "duckdb_triggers()",
        "duckdb_settings()",
        "duckdb_keywords()",
        "duckdb_optimizers()",
        "duckdb_memory()",
        "duckdb_temporary_files()",
        "pragma_table_info('app.orders')",
        "SHOW ALL TABLES",
    ] {
        assert!(
            seen.iter().any(|(_, sql)| sql.contains(expected)),
            "synthetic executor never saw {expected}"
        );
    }
    assert!(!seen.iter().any(|(_, sql)| sql.contains("duckdb_macros()")));
}

#[test]
fn duckdb_observability_queries_cover_supported_surface_only() {
    let req = IntrospectRequest::new(Dialect::Duckdb)
        .with_catalog("memory")
        .with_schema("app")
        .with_relation("orders");
    let queries = duckdb::observability_queries(&req);
    let sql = queries
        .iter()
        .map(|q| q.sql.as_str())
        .collect::<Vec<_>>()
        .join("\n");
    for needle in [
        "version() AS version",
        "current_database() AS database",
        "current_user AS user",
        "duckdb_settings()",
        "duckdb_profiling_settings()",
        "duckdb_tables()",
        "duckdb_databases()",
        "duckdb_memory()",
        "duckdb_temporary_files()",
        "duckdb_connection_count()",
        "duckdb_variables()",
        "duckdb_live_query_metrics()",
        "pragma_version()",
    ] {
        assert!(sql.contains(needle), "missing observability SQL: {needle}");
    }
    assert!(sql.contains("database_name = 'memory'"));
    assert!(sql.contains("schema_name = 'app'"));
    assert!(sql.contains("table_name = 'orders'"));

    let kinds: Vec<MetadataQueryKind> = queries.iter().map(|q| q.kind).collect();
    for kind in [
        MetadataQueryKind::ServerInfo,
        MetadataQueryKind::Settings,
        MetadataQueryKind::RelationObservations,
        MetadataQueryKind::ServerStatus,
    ] {
        assert!(kinds.contains(&kind), "missing observability kind {kind:?}");
    }
    for unsupported in [
        MetadataQueryKind::IndexObservations,
        MetadataQueryKind::Sessions,
        MetadataQueryKind::Locks,
        MetadataQueryKind::QueryObservations,
    ] {
        assert!(
            !kinds.contains(&unsupported),
            "unsupported DuckDB observability kind must not be planned: {unsupported:?}"
        );
    }
    let server_info = queries
        .iter()
        .find(|q| q.kind == MetadataQueryKind::ServerInfo)
        .unwrap();
    assert!(!server_info.optional, "ServerInfo must be mandatory");
    assert!(queries
        .iter()
        .filter(|q| q.kind != MetadataQueryKind::ServerInfo)
        .all(|q| q.optional));
}

// ---------------------------------------------------------------------------
// Supplemental decode test
// ---------------------------------------------------------------------------

#[test]
fn duckdb_supplemental_decodes_all_catalog_paths_and_namespaces() {
    let mut results: Vec<(MetadataQueryKind, MetadataResultSet)> = Vec::with_capacity(26);

    // --- Core results (already decoded by unified::decode_duckdb) ---
    results.push((
        MetadataQueryKind::Schemas,
        rs(
            &["catalog_name", "schema_name", "is_system", "schema_sql"],
            vec![row(&[Some("memory"), Some("main"), Some("f"), None])],
        ),
    ));
    results.push((
        MetadataQueryKind::Relations,
        rs(
            &[
                "relation_kind",
                "catalog_name",
                "schema_name",
                "relation_name",
                "internal",
                "create_sql",
            ],
            vec![row(&[
                Some("table"),
                Some("memory"),
                Some("main"),
                Some("orders"),
                Some("f"),
                Some("CREATE TABLE orders(id INTEGER)"),
            ])],
        ),
    ));
    results.push((
        MetadataQueryKind::Columns,
        rs(
            &[
                "catalog_name",
                "schema_name",
                "table_name",
                "ordinal",
                "column_name",
                "raw_type",
                "is_nullable",
                "column_default",
                "comment",
                "internal",
            ],
            vec![
                row(&[
                    Some("memory"),
                    Some("main"),
                    Some("orders"),
                    Some("0"),
                    Some("id"),
                    Some("INTEGER"),
                    Some("f"),
                    None,
                    None,
                    Some("f"),
                ]),
                row(&[
                    Some("memory"),
                    Some("main"),
                    Some("orders"),
                    Some("1"),
                    Some("user_id"),
                    Some("INTEGER"),
                    Some("t"),
                    None,
                    None,
                    Some("f"),
                ]),
                row(&[
                    Some("memory"),
                    Some("main"),
                    Some("orders"),
                    Some("2"),
                    Some("amount"),
                    Some("DECIMAL(10,2)"),
                    Some("t"),
                    Some("0.0"),
                    None,
                    Some("f"),
                ]),
            ],
        ),
    ));
    results.push((
        MetadataQueryKind::Constraints,
        rs(
            &[
                "database_name",
                "schema_name",
                "table_name",
                "constraint_index",
                "constraint_type",
                "constraint_text",
                "constraint_column_names",
                "constraint_column_indexes",
                "constraint_name",
            ],
            vec![
                row(&[
                    Some("memory"),
                    Some("main"),
                    Some("orders"),
                    Some("0"),
                    Some("PRIMARY KEY"),
                    Some("PRIMARY KEY(id)"),
                    Some("[id]"),
                    Some("[0]"),
                    Some("orders_id_pkey"),
                ]),
                row(&[
                    Some("memory"),
                    Some("main"),
                    Some("orders"),
                    Some("1"),
                    Some("FOREIGN KEY"),
                    Some("FOREIGN KEY (user_id) REFERENCES users(id)"),
                    Some("[user_id]"),
                    Some("[1]"),
                    Some("orders_user_id_fkey"),
                ]),
                row(&[
                    Some("memory"),
                    Some("main"),
                    Some("orders"),
                    Some("2"),
                    Some("CHECK"),
                    Some("CHECK((amount > 0))"),
                    Some("[amount]"),
                    Some("[2]"),
                    Some("orders_amount_check"),
                ]),
            ],
        ),
    ));
    results.push((
        MetadataQueryKind::Indexes,
        rs(
            &[
                "database_name",
                "schema_name",
                "index_name",
                "table_name",
                "sql",
                "is_unique",
                "is_primary",
                "expressions",
                "database_oid",
                "schema_oid",
                "table_oid",
                "index_oid",
            ],
            vec![row(&[
                Some("memory"),
                Some("main"),
                Some("idx_orders_amount"),
                Some("orders"),
                Some("CREATE INDEX idx_orders_amount ON orders(amount)"),
                Some("f"),
                Some("f"),
                Some("[amount]"),
                Some("1"),
                Some("2"),
                Some("100"),
                Some("99"),
            ])],
        ),
    ));

    // --- Supplemental Relations (extended table/view facts) ---
    results.push((
        MetadataQueryKind::Relations,
        rs(
            &[
                "object_kind",
                "database_name",
                "schema_name",
                "table_name",
                "comment",
                "tags",
                "internal",
                "temporary",
                "has_primary_key",
                "estimated_size",
                "column_count",
                "index_count",
                "check_constraint_count",
                "table_oid",
                "sql",
                "custom_table_field",
            ],
            vec![
                row(&[
                    Some("table"),
                    Some("memory"),
                    Some("main"),
                    Some("orders"),
                    Some("orders table"),
                    Some("{}"),
                    Some("f"),
                    Some("f"),
                    Some("t"),
                    Some("42"),
                    Some("3"),
                    Some("1"),
                    Some("1"),
                    Some("100"),
                    Some("CREATE TABLE orders(id INTEGER)"),
                    Some("ctf"),
                ]),
                row(&[
                    Some("table"),
                    Some("memory"),
                    Some("main"),
                    Some("types_demo"),
                    None,
                    Some("{}"),
                    Some("f"),
                    Some("f"),
                    Some("f"),
                    Some("0"),
                    Some("8"),
                    Some("0"),
                    Some("0"),
                    Some("200"),
                    Some("CREATE TABLE types_demo(...)"),
                    Some("ctf2"),
                ]),
                row(&[
                    Some("table"),
                    Some("memory"),
                    Some("main"),
                    Some("tmp_t"),
                    None,
                    Some("{}"),
                    Some("f"),
                    Some("t"),
                    Some("f"),
                    Some("0"),
                    Some("1"),
                    Some("0"),
                    Some("0"),
                    Some("201"),
                    Some("CREATE TEMP TABLE tmp_t(x INTEGER)"),
                    Some("ctf3"),
                ]),
            ],
        ),
    ));
    results.push((
        MetadataQueryKind::Relations,
        rs(
            &[
                "object_kind",
                "database_name",
                "schema_name",
                "view_name",
                "comment",
                "tags",
                "internal",
                "temporary",
                "column_count",
                "sql",
                "is_bound",
                "view_oid",
                "custom_view_field",
            ],
            vec![row(&[
                Some("view"),
                Some("memory"),
                Some("main"),
                Some("v_orders"),
                Some("view comment"),
                Some("{}"),
                Some("f"),
                Some("t"),
                Some("3"),
                Some("CREATE VIEW v_orders AS SELECT id FROM orders"),
                Some("t"),
                Some("300"),
                Some("cvf"),
            ])],
        ),
    ));

    // --- CatalogObjects: database ---
    results.push((
        MetadataQueryKind::CatalogObjects,
        rs(
            &[
                "object_kind",
                "database_name",
                "path",
                "internal",
                "type",
                "readonly",
                "custom_db",
            ],
            vec![row(&[
                Some("database"),
                Some("memory"),
                Some("/tmp/memory.db"),
                Some("f"),
                Some("duckdb"),
                Some("f"),
                Some("cd"),
            ])],
        ),
    ));

    // --- CatalogObjects: schema extra ---
    results.push((
        MetadataQueryKind::CatalogObjects,
        rs(
            &[
                "object_kind",
                "oid",
                "database_name",
                "schema_name",
                "comment",
                "tags",
                "internal",
                "sql",
                "parent_schema",
                "custom_schema",
            ],
            vec![row(&[
                Some("schema"),
                Some("11"),
                Some("memory"),
                Some("main"),
                Some("schema comment"),
                Some("{}"),
                Some("f"),
                None,
                None,
                Some("cs"),
            ])],
        ),
    ));

    // --- CatalogObjects: columns extra (orders + rich types_demo) ---
    let column_columns = [
        "object_kind",
        "database_name",
        "schema_name",
        "table_name",
        "column_name",
        "column_index",
        "data_type",
        "is_nullable",
        "column_default",
        "comment",
        "internal",
        "data_type_id",
        "numeric_precision",
        "numeric_scale",
        "character_maximum_length",
        "is_generated",
        "generation_expression",
        "custom_col",
    ];
    let col_row = |table: &str,
                   name: &str,
                   index: &str,
                   data_type: &str,
                   nullable: &str,
                   default: Option<&str>,
                   comment: Option<&str>,
                   data_type_id: &str,
                   extra: &str| {
        row(&[
            Some("column"),
            Some("memory"),
            Some("main"),
            Some(table),
            Some(name),
            Some(index),
            Some(data_type),
            Some(nullable),
            default,
            comment,
            Some("f"),
            Some(data_type_id),
            Some("32"),
            Some("0"),
            None,
            Some("f"),
            None,
            Some(extra),
        ])
    };
    results.push((
        MetadataQueryKind::CatalogObjects,
        rs(
            &column_columns,
            vec![
                col_row("orders", "id", "1", "INTEGER", "false", None, Some("pk col"), "13", "c1"),
                col_row("orders", "user_id", "2", "INTEGER", "true", None, None, "13", "c2"),
                col_row("orders", "amount", "3", "DECIMAL(10,2)", "true", Some("0.0"), None, "21", "c3"),
                col_row("types_demo", "enum_col", "1", "ENUM('sad', 'ok', 'happy')", "true", None, None, "104", "c4"),
                col_row("types_demo", "arr_col", "2", "VARCHAR[]", "true", None, None, "101", "c5"),
                col_row("types_demo", "fixed_col", "3", "INTEGER[3]", "true", None, None, "108", "c6"),
                col_row("types_demo", "struct_col", "4", "STRUCT(street VARCHAR, zip INTEGER)", "true", None, None, "100", "c7"),
                col_row("types_demo", "map_col", "5", "MAP(VARCHAR, INTEGER)", "true", None, None, "102", "c8"),
                col_row("types_demo", "union_col", "6", "UNION(num INTEGER, str VARCHAR)", "true", None, None, "103", "c9"),
                col_row("types_demo", "decimal_col", "7", "DECIMAL(12,3)", "true", None, None, "21", "c10"),
                col_row("types_demo", "list_col", "8", "LIST(INTEGER)", "true", None, None, "101", "c11"),
            ],
        ),
    ));

    // --- CatalogObjects: constraints extra ---
    results.push((
        MetadataQueryKind::CatalogObjects,
        rs(
            &[
                "object_kind",
                "database_name",
                "schema_name",
                "table_name",
                "constraint_index",
                "constraint_type",
                "constraint_text",
                "expression",
                "constraint_column_indexes",
                "constraint_column_names",
                "constraint_name",
                "referenced_table",
                "referenced_column_names",
                "custom_con",
            ],
            vec![
                row(&[
                    Some("constraint"),
                    Some("memory"),
                    Some("main"),
                    Some("orders"),
                    Some("0"),
                    Some("PRIMARY KEY"),
                    Some("PRIMARY KEY(id)"),
                    None,
                    Some("[0]"),
                    Some("[id]"),
                    Some("orders_id_pkey"),
                    None,
                    Some("[]"),
                    Some("pk_custom"),
                ]),
                row(&[
                    Some("constraint"),
                    Some("memory"),
                    Some("main"),
                    Some("orders"),
                    Some("1"),
                    Some("FOREIGN KEY"),
                    Some("FOREIGN KEY (user_id) REFERENCES app.users(id)"),
                    None,
                    Some("[1]"),
                    Some("[user_id]"),
                    Some("orders_user_id_fkey"),
                    Some("users"),
                    Some("[id]"),
                    Some("fk_custom"),
                ]),
                row(&[
                    Some("constraint"),
                    Some("memory"),
                    Some("main"),
                    Some("orders"),
                    Some("2"),
                    Some("CHECK"),
                    Some("CHECK((amount > 0))"),
                    Some("(amount > 0)"),
                    Some("[2]"),
                    Some("[amount]"),
                    Some("orders_amount_check"),
                    None,
                    Some("[]"),
                    Some("check_custom"),
                ]),
            ],
        ),
    ));

    // --- CatalogObjects: indexes extra (existing + new) ---
    results.push((
        MetadataQueryKind::CatalogObjects,
        rs(
            &[
                "object_kind",
                "database_name",
                "schema_name",
                "table_name",
                "index_name",
                "database_oid",
                "schema_oid",
                "table_oid",
                "index_oid",
                "is_unique",
                "is_primary",
                "expressions",
                "sql",
                "comment",
                "tags",
                "custom_idx",
            ],
            vec![
                row(&[
                    Some("index"),
                    Some("memory"),
                    Some("main"),
                    Some("orders"),
                    Some("idx_orders_amount"),
                    Some("1"),
                    Some("2"),
                    Some("100"),
                    Some("99"),
                    Some("f"),
                    Some("f"),
                    Some("[amount]"),
                    Some("CREATE INDEX idx_orders_amount ON orders(amount)"),
                    Some("idx comment"),
                    Some("{}"),
                    Some("ci"),
                ]),
                row(&[
                    Some("index"),
                    Some("memory"),
                    Some("main"),
                    Some("types_demo"),
                    Some("idx_only"),
                    Some("1"),
                    Some("2"),
                    Some("200"),
                    Some("199"),
                    Some("f"),
                    Some("f"),
                    Some("[lower(enum_col)]"),
                    Some("CREATE INDEX idx_only ON types_demo(lower(enum_col))"),
                    None,
                    Some("{}"),
                    Some("ci2"),
                ]),
            ],
        ),
    ));

    // --- CatalogObjects: global facts, compatibility and unknown objects ---
    results.push((
        MetadataQueryKind::CatalogObjects,
        rs(
            &[
                "object_kind",
                "name",
                "value",
                "description",
                "input_type",
                "scope",
                "aliases",
                "custom_setting",
            ],
            vec![row(&[
                Some("setting"),
                Some("threads"),
                Some("4"),
                Some("Number of threads"),
                Some("UBIGINT"),
                Some("GLOBAL"),
                Some("[]"),
                Some("setting_extra"),
            ])],
        ),
    ));
    results.push((
        MetadataQueryKind::CatalogObjects,
        rs(
            &["object_kind", "keyword_name", "keyword_category"],
            vec![row(&[
                Some("keyword"),
                Some("SELECT"),
                Some("reserved"),
            ])],
        ),
    ));
    results.push((
        MetadataQueryKind::CatalogObjects,
        rs(
            &["object_kind", "name"],
            vec![row(&[Some("optimizer"), Some("filter_pushdown")])],
        ),
    ));
    results.push((
        MetadataQueryKind::CatalogObjects,
        rs(
            &[
                "object_kind",
                "tag",
                "memory_usage_bytes",
                "temporary_storage_bytes",
            ],
            vec![row(&[
                Some("memory"),
                Some("BASE_TABLE"),
                Some("1024"),
                Some("0"),
            ])],
        ),
    ));
    results.push((
        MetadataQueryKind::CatalogObjects,
        rs(
            &["object_kind", "path", "size"],
            vec![row(&[
                Some("temporary_file"),
                Some("/tmp/tmpfile"),
                Some("128"),
            ])],
        ),
    ));
    results.push((
        MetadataQueryKind::CatalogObjects,
        rs(
            &["seq", "name", "file"],
            vec![row(&[Some("0"), Some("memory"), Some("/tmp/mem.db")])],
        ),
    ));
    results.push((
        MetadataQueryKind::CatalogObjects,
        rs(
            &[
                "object_kind",
                "relation_name",
                "cid",
                "name",
                "type",
                "notnull",
                "dflt_value",
                "pk",
            ],
            vec![row(&[
                Some("table_info"),
                Some("app.orders"),
                Some("0"),
                Some("id"),
                Some("INTEGER"),
                Some("true"),
                None,
                Some("true"),
            ])],
        ),
    ));
    results.push((
        MetadataQueryKind::CatalogObjects,
        rs(
            &[
                "database",
                "schema",
                "name",
                "column_names",
                "column_types",
                "temporary",
            ],
            vec![row(&[
                Some("memory"),
                Some("main"),
                Some("orders"),
                Some("[id, user_id, amount]"),
                Some("[INTEGER, INTEGER, DECIMAL(10,2)]"),
                Some("false"),
            ])],
        ),
    ));
    results.push((
        MetadataQueryKind::CatalogObjects,
        rs(
            &["object_kind", "name", "weird_col"],
            vec![row(&[
                Some("custom_widget"),
                Some("widget"),
                Some("abc"),
            ])],
        ),
    ));

    // --- Sequences ---
    results.push((
        MetadataQueryKind::Sequences,
        rs(
            &[
                "database_name",
                "schema_name",
                "sequence_name",
                "start_value",
                "increment_by",
                "min_value",
                "max_value",
                "cycle",
                "comment",
                "sql",
                "tags",
                "last_value",
                "custom_seq",
            ],
            vec![row(&[
                Some("memory"),
                Some("main"),
                Some("order_seq"),
                Some("10"),
                Some("5"),
                Some("1"),
                Some("1000"),
                Some("true"),
                Some("seq comment"),
                Some("CREATE SEQUENCE order_seq START 10"),
                Some("{}"),
                None,
                Some("seq_extra"),
            ])],
        ),
    ));

    // --- Types ---
    results.push((
        MetadataQueryKind::Types,
        rs(
            &[
                "database_name",
                "schema_name",
                "type_name",
                "type_oid",
                "logical_type",
                "type_category",
                "labels",
                "parameters",
                "parameter_types",
                "varargs",
                "comment",
                "internal",
                "custom_type",
            ],
            vec![
                row(&[
                    Some("memory"),
                    Some("main"),
                    Some("mood"),
                    Some("100"),
                    Some("ENUM"),
                    None,
                    Some("[sad, ok, happy]"),
                    Some("[]"),
                    Some("[]"),
                    None,
                    Some("enum comment"),
                    Some("false"),
                    Some("ct1"),
                ]),
                row(&[
                    Some("memory"),
                    Some("main"),
                    Some("reward"),
                    Some("101"),
                    Some("STRUCT"),
                    Some("COMPOSITE"),
                    None,
                    Some("[]"),
                    Some("[]"),
                    None,
                    None,
                    Some("false"),
                    Some("ct2"),
                ]),
                row(&[
                    Some("memory"),
                    Some("main"),
                    Some("bigint"),
                    Some("14"),
                    Some("BIGINT"),
                    Some("NUMERIC"),
                    None,
                    Some("[]"),
                    Some("[]"),
                    None,
                    None,
                    Some("true"),
                    Some("ct3"),
                ]),
            ],
        ),
    ));

    // --- Routines / macros ---
    results.push((
        MetadataQueryKind::Routines,
        rs(
            &[
                "database_name",
                "schema_name",
                "function_name",
                "function_type",
                "return_type",
                "parameters",
                "parameter_types",
                "varargs",
                "macro_definition",
                "stability",
                "has_side_effects",
                "comment",
                "description",
                "custom_fn",
            ],
            vec![
                row(&[
                    Some("memory"),
                    Some("main"),
                    Some("add_one"),
                    Some("macro"),
                    None,
                    Some("[x]"),
                    Some("[INTEGER]"),
                    None,
                    Some("(x + 1)"),
                    None,
                    Some("false"),
                    None,
                    Some("adds one"),
                    Some("cf1"),
                ]),
                row(&[
                    Some("memory"),
                    Some("main"),
                    Some("gen_rows"),
                    Some("table_macro"),
                    None,
                    Some("[n]"),
                    Some("[INTEGER]"),
                    None,
                    Some("SELECT range AS i FROM range(n)"),
                    None,
                    Some("false"),
                    None,
                    Some("rows"),
                    Some("cf2"),
                ]),
                row(&[
                    Some("memory"),
                    Some("main"),
                    Some("my_agg"),
                    Some("aggregate"),
                    Some("BIGINT"),
                    Some("[x]"),
                    Some("[INTEGER]"),
                    None,
                    None,
                    Some("CONSISTENT"),
                    Some("false"),
                    None,
                    Some("agg"),
                    Some("cf3"),
                ]),
                row(&[
                    Some("memory"),
                    Some("main"),
                    Some("my_window"),
                    Some("window"),
                    Some("BIGINT"),
                    Some("[x]"),
                    Some("[INTEGER]"),
                    None,
                    None,
                    None,
                    Some("false"),
                    None,
                    Some("win"),
                    Some("cf4"),
                ]),
                row(&[
                    Some("memory"),
                    Some("main"),
                    Some("my_scalar"),
                    Some("scalar"),
                    Some("INTEGER"),
                    Some("[x]"),
                    Some("[INTEGER]"),
                    None,
                    None,
                    Some("CONSISTENT"),
                    Some("false"),
                    Some("scalar comment"),
                    Some("desc"),
                    Some("cf5"),
                ]),
                row(&[
                    Some("memory"),
                    Some("main"),
                    Some("my_pragma"),
                    Some("pragma"),
                    None,
                    Some("[]"),
                    Some("[]"),
                    None,
                    None,
                    None,
                    None,
                    None,
                    None,
                    Some("cf6"),
                ]),
                row(&[
                    Some("memory"),
                    Some("main"),
                    Some("my_weird"),
                    Some("custom"),
                    None,
                    Some("[]"),
                    Some("[]"),
                    None,
                    None,
                    None,
                    None,
                    None,
                    None,
                    Some("cf7"),
                ]),
            ],
        ),
    ));

    // --- Extensions ---
    results.push((
        MetadataQueryKind::Extensions,
        rs(
            &[
                "extension_name",
                "loaded",
                "installed",
                "install_path",
                "description",
                "aliases",
                "extension_version",
                "comment",
                "custom_ext",
            ],
            vec![row(&[
                Some("core_functions"),
                Some("true"),
                Some("true"),
                Some("(BUILT-IN)"),
                Some("Core function library"),
                Some("[]"),
                Some("v1.0"),
                Some("ext comment"),
                Some("ce"),
            ])],
        ),
    ));

    // --- Triggers ---
    results.push((
        MetadataQueryKind::Triggers,
        rs(
            &[
                "database_name",
                "schema_name",
                "table_name",
                "trigger_name",
                "action_timing",
                "event_manipulation",
                "columns",
                "for_each",
                "comment",
                "temporary",
                "sql",
                "tags",
                "custom_trigger",
            ],
            vec![row(&[
                Some("memory"),
                Some("main"),
                Some("orders"),
                Some("trg_orders"),
                Some("BEFORE"),
                Some("INSERT"),
                Some("[id]"),
                Some("ROW"),
                Some("trigger comment"),
                Some("false"),
                Some("CREATE TRIGGER trg_orders BEFORE INSERT ON orders"),
                Some("{}"),
                Some("ct"),
            ])],
        ),
    ));

    let snapshot = decode_snapshot(Dialect::Duckdb, &results).expect("decode snapshot");

    // --- Schemas ---
    let schema = snapshot
        .schemas
        .iter()
        .find(|s| s.name == "main")
        .expect("main schema");
    assert_eq!(schema.comment.as_deref(), Some("schema comment"));
    assert!(matches!(
        &schema.dialect,
        Some(dendro_ir::meta::SchemaDialectAttrs::Duckdb(_))
    ));
    assert_prefixed_strings(&schema.options, "schema.options");
    assert_eq!(
        schema.options.get("duckdb.custom_schema").map(String::as_str),
        Some("cs")
    );
    assert_eq!(
        schema.options.get("duckdb.database_name").map(String::as_str),
        Some("memory")
    );
    assert_eq!(
        schema.options.get("duckdb.object_kind"),
        None,
        "synthetic marker column must not be preserved"
    );

    // --- Relations: extended table facts ---
    let orders = find_relation(&snapshot, "main", "orders");
    assert_eq!(orders.relation.kind, RelationKind::Table);
    assert_eq!(orders.relation.comment.as_deref(), Some("orders table"));
    assert_eq!(orders.relation.row_count_estimate, Some(42));
    assert!(matches!(
        &orders.relation.dialect,
        Some(dendro_ir::meta::RelationDialectAttrs::Duckdb(attrs))
            if attrs.internal == Some(false)
                && attrs.sql.as_deref() == Some("CREATE TABLE orders(id INTEGER)")
    ));
    assert_prefixed_strings(&orders.relation.options, "orders.relation.options");
    assert_prefixed_strings(&orders.options, "orders.options");
    assert_eq!(
        orders
            .relation
            .options
            .get("duckdb.estimated_size")
            .map(String::as_str),
        Some("42")
    );
    assert_eq!(
        orders
            .relation
            .options
            .get("duckdb.custom_table_field")
            .map(String::as_str),
        Some("ctf")
    );
    assert_eq!(
        orders.options.get("duckdb.has_primary_key").map(String::as_str),
        Some("t")
    );
    assert_eq!(
        orders.options.get("duckdb.column_count").map(String::as_str),
        Some("3")
    );
    let stats = orders.statistics.as_ref().expect("orders statistics");
    assert_eq!(stats.row_count, Some(42));
    assert!(matches!(
        &stats.dialect,
        Some(dendro_ir::meta::RelationStatisticsDialectAttrs::Duckdb(attrs))
            if attrs.estimated_size == Some(42)
    ));

    // --- Columns: extended fields, ordinal fix and rich type parsing ---
    assert_eq!(orders.columns.len(), 3);
    let id_col = orders.columns.iter().find(|c| c.name == "id").unwrap();
    assert_eq!(id_col.ordinal, 0);
    assert_eq!(id_col.comment.as_deref(), Some("pk col"));
    assert!(id_col.primary_key);
    assert_prefixed_strings(&id_col.extra, "id.extra");
    assert_eq!(
        id_col.extra.get("duckdb.custom_col").map(String::as_str),
        Some("c1")
    );
    assert_eq!(
        id_col.extra.get("duckdb.data_type_id").map(String::as_str),
        Some("13")
    );
    let amount_col = orders.columns.iter().find(|c| c.name == "amount").unwrap();
    assert_eq!(amount_col.ordinal, 2);
    assert_eq!(
        amount_col.data_type,
        SqlType::Decimal {
            p: Some(10),
            s: Some(2)
        }
    );
    assert_eq!(amount_col.default.as_deref(), Some("0.0"));

    let types_demo = find_relation(&snapshot, "main", "types_demo");
    assert_eq!(types_demo.columns.len(), 8);
    let enum_col = types_demo
        .columns
        .iter()
        .find(|c| c.name == "enum_col")
        .unwrap();
    assert_eq!(
        enum_col.data_type,
        SqlType::Enum {
            name: None,
            values: vec!["sad".into(), "ok".into(), "happy".into()],
        }
    );
    let arr_col = types_demo
        .columns
        .iter()
        .find(|c| c.name == "arr_col")
        .unwrap();
    assert!(matches!(
        &arr_col.data_type,
        SqlType::Array { elem } if matches!(elem.as_ref(), SqlType::Text { .. })
    ));
    let fixed_col = types_demo
        .columns
        .iter()
        .find(|c| c.name == "fixed_col")
        .unwrap();
    assert!(matches!(
        &fixed_col.data_type,
        SqlType::Array { elem } if matches!(elem.as_ref(), SqlType::Int { bits: 32, signed: true })
    ));
    assert_eq!(
        fixed_col.extra.get("duckdb.array_size").map(String::as_str),
        Some("3")
    );
    let struct_col = types_demo
        .columns
        .iter()
        .find(|c| c.name == "struct_col")
        .unwrap();
    assert!(matches!(&struct_col.data_type, SqlType::Other { raw } if raw.contains("STRUCT")));
    assert_eq!(
        struct_col.extra.get("duckdb.type_kind").map(String::as_str),
        Some("struct")
    );
    assert!(struct_col
        .extra
        .get("duckdb.type_fields")
        .is_some_and(|fields| fields.contains("street")));
    let map_col = types_demo
        .columns
        .iter()
        .find(|c| c.name == "map_col")
        .unwrap();
    assert!(matches!(&map_col.data_type, SqlType::Other { raw } if raw.contains("MAP")));
    assert_eq!(
        map_col.extra.get("duckdb.type_kind").map(String::as_str),
        Some("map")
    );
    let union_col = types_demo
        .columns
        .iter()
        .find(|c| c.name == "union_col")
        .unwrap();
    assert!(matches!(&union_col.data_type, SqlType::Other { raw } if raw.contains("UNION")));
    assert_eq!(
        union_col.extra.get("duckdb.type_kind").map(String::as_str),
        Some("union")
    );
    let decimal_col = types_demo
        .columns
        .iter()
        .find(|c| c.name == "decimal_col")
        .unwrap();
    assert_eq!(
        decimal_col.data_type,
        SqlType::Decimal {
            p: Some(12),
            s: Some(3)
        }
    );
    let list_col = types_demo
        .columns
        .iter()
        .find(|c| c.name == "list_col")
        .unwrap();
    assert!(matches!(
        &list_col.data_type,
        SqlType::Array { elem } if matches!(elem.as_ref(), SqlType::Int { bits: 32, signed: true })
    ));

    let temp_rel = find_relation(&snapshot, "main", "tmp_t");
    assert_eq!(temp_rel.relation.kind, RelationKind::TemporaryTable);

    let view = find_relation(&snapshot, "main", "v_orders");
    assert_eq!(view.relation.kind, RelationKind::View);
    assert_eq!(view.relation.comment.as_deref(), Some("view comment"));
    assert!(view
        .relation
        .view_definition
        .as_deref()
        .unwrap_or("")
        .contains("SELECT"));
    assert!(matches!(
        &view.relation.dialect,
        Some(dendro_ir::meta::RelationDialectAttrs::Duckdb(attrs)) if attrs.internal == Some(false)
    ));
    assert_eq!(
        view.relation
            .options
            .get("duckdb.custom_view_field")
            .map(String::as_str),
        Some("cvf")
    );
    assert_eq!(
        view.relation.options.get("duckdb.is_bound").map(String::as_str),
        Some("t")
    );
    assert_prefixed_strings(&view.relation.options, "view relation options");
    assert_prefixed_strings(&view.options, "view options");

    // --- Constraints extras ---
    assert_eq!(orders.constraints.len(), 3);
    let pk = orders
        .constraints
        .iter()
        .find(|c| matches!(c.kind, ConstraintKind::PrimaryKey))
        .unwrap();
    assert_eq!(pk.name.as_deref(), Some("orders_id_pkey"));
    assert_eq!(pk.columns, vec!["id".to_string()]);
    assert_eq!(
        pk.options.get("duckdb.custom_con").map(String::as_str),
        Some("pk_custom")
    );
    assert!(matches!(
        &pk.dialect,
        Some(dendro_ir::meta::ConstraintDialectAttrs::Duckdb(attrs))
            if attrs.constraint_index == Some(0)
    ));
    let fk = orders
        .constraints
        .iter()
        .find(|c| matches!(c.kind, ConstraintKind::ForeignKey))
        .unwrap();
    assert_eq!(fk.name.as_deref(), Some("orders_user_id_fkey"));
    assert_eq!(fk.columns, vec!["user_id".to_string()]);
    let fk_ref = fk.referenced.as_ref().expect("FK referenced metadata");
    assert_eq!(fk_ref.referenced_relation.name, "users");
    assert_eq!(fk_ref.referenced_relation.schema.as_deref(), Some("main"));
    assert_eq!(fk_ref.referenced_relation.catalog.as_deref(), Some("memory"));
    assert_eq!(fk_ref.referenced_columns, vec!["id".to_string()]);
    assert_eq!(fk_ref.columns, vec!["user_id".to_string()]);
    assert_prefixed_strings(&fk.options, "fk options");
    assert_eq!(
        fk.options.get("duckdb.referenced_table").map(String::as_str),
        Some("users")
    );
    assert_eq!(
        fk.options.get("duckdb.custom_con").map(String::as_str),
        Some("fk_custom")
    );
    let chk = orders
        .constraints
        .iter()
        .find(|c| matches!(c.kind, ConstraintKind::Check))
        .unwrap();
    assert_eq!(chk.name.as_deref(), Some("orders_amount_check"));
    assert_eq!(chk.expression.as_deref(), Some("(amount > 0)"));
    assert_eq!(
        chk.options.get("duckdb.custom_con").map(String::as_str),
        Some("check_custom")
    );

    // --- Indexes extras ---
    assert_eq!(orders.indexes.len(), 1, "index extras enrich, never duplicate");
    let idx = &orders.indexes[0];
    assert_eq!(idx.name, "idx_orders_amount");
    assert_eq!(idx.comment.as_deref(), Some("idx comment"));
    assert!(matches!(
        &idx.method,
        dendro_ir::meta::IndexMethod::Other { raw } if raw == "ART"
    ));
    assert_eq!(idx.columns.len(), 1);
    assert_eq!(idx.columns[0].column.as_deref(), Some("amount"));
    assert!(matches!(
        &idx.dialect,
        Some(dendro_ir::meta::IndexDialectAttrs::Duckdb(attrs))
            if attrs.database_oid == Some(1)
                && attrs.schema_oid == Some(2)
                && attrs.table_oid == Some(100)
                && attrs.index_oid == Some(99)
    ));
    assert_prefixed_strings(&idx.options, "index options");
    assert_eq!(
        idx.options.get("duckdb.custom_idx").map(String::as_str),
        Some("ci")
    );
    assert_eq!(
        idx.options.get("duckdb.expressions").map(String::as_str),
        Some("[amount]")
    );
    assert_eq!(types_demo.indexes.len(), 1);
    let idx_only = &types_demo.indexes[0];
    assert_eq!(idx_only.name, "idx_only");
    assert_eq!(idx_only.columns.len(), 1);
    assert_eq!(idx_only.columns[0].column, None);
    assert_eq!(
        idx_only.columns[0].expression.as_deref(),
        Some("lower(enum_col)")
    );
    assert_eq!(
        idx_only.options.get("duckdb.custom_idx").map(String::as_str),
        Some("ci2")
    );

    // --- Sequences ---
    assert_eq!(snapshot.sequences.len(), 1);
    let seq = &snapshot.sequences[0];
    assert_eq!(
        seq.name,
        ObjectName {
            catalog: Some("memory".into()),
            schema: Some("main".into()),
            name: "order_seq".into()
        }
    );
    assert_eq!(
        seq.data_type,
        SqlType::Int {
            bits: 64,
            signed: true
        }
    );
    assert_eq!(seq.raw_type, "BIGINT");
    assert_eq!(seq.start, Some(10));
    assert_eq!(seq.increment, Some(5));
    assert_eq!(seq.min, Some(1));
    assert_eq!(seq.max, Some(1000));
    assert!(seq.cycle);
    assert_eq!(seq.comment.as_deref(), Some("seq comment"));
    assert_prefixed_meta(&seq.dialect_attrs, "sequence attrs");
    assert_eq!(
        seq.dialect_attrs.get("duckdb.custom_seq"),
        Some(&MetaValue::Text("seq_extra".into()))
    );
    assert_eq!(
        seq.dialect_attrs.get("duckdb.sql"),
        Some(&MetaValue::Text(
            "CREATE SEQUENCE order_seq START 10".into()
        ))
    );
    assert_eq!(
        seq.dialect_attrs.get("duckdb.last_value"),
        Some(&MetaValue::Null)
    );

    // --- Types ---
    assert_eq!(snapshot.types.len(), 3);
    let mood = snapshot
        .types
        .iter()
        .find(|t| t.name.name == "mood")
        .unwrap();
    assert_eq!(mood.kind, TypeObjectKind::Enum);
    assert_eq!(mood.enum_values, vec!["sad", "ok", "happy"]);
    assert_eq!(mood.raw_type.as_deref(), Some("ENUM"));
    assert_eq!(mood.base_type, None);
    assert_eq!(mood.comment.as_deref(), Some("enum comment"));
    assert_prefixed_meta(&mood.dialect_attrs, "mood type attrs");
    assert_eq!(
        mood.dialect_attrs.get("duckdb.custom_type"),
        Some(&MetaValue::Text("ct1".into()))
    );
    assert_eq!(
        mood.dialect_attrs.get("duckdb.labels"),
        Some(&MetaValue::Text("[sad, ok, happy]".into()))
    );
    let reward = snapshot
        .types
        .iter()
        .find(|t| t.name.name == "reward")
        .unwrap();
    assert_eq!(reward.kind, TypeObjectKind::Composite);
    assert_eq!(reward.base_type, None);
    let bigint = snapshot
        .types
        .iter()
        .find(|t| t.name.name == "bigint")
        .unwrap();
    assert_eq!(bigint.kind, TypeObjectKind::Base);
    assert_eq!(
        bigint.base_type,
        Some(SqlType::Int {
            bits: 64,
            signed: true
        })
    );

    // --- Routines / macros ---
    assert_eq!(snapshot.routines.len(), 7);
    let routine = |name: &str| {
        snapshot
            .routines
            .iter()
            .find(|r| r.name.name == name)
            .unwrap_or_else(|| panic!("routine {name} missing"))
    };
    let add_one = routine("add_one");
    assert_eq!(add_one.kind, RoutineKind::Macro);
    assert_eq!(add_one.language.as_deref(), Some("SQL"));
    assert_eq!(add_one.arguments.as_deref(), Some("x"));
    assert_eq!(add_one.arg_types, vec!["INTEGER".to_string()]);
    assert_eq!(add_one.definition.as_deref(), Some("(x + 1)"));
    assert!(!add_one.returns_set);
    assert_prefixed_meta(&add_one.dialect_attrs, "add_one attrs");
    assert_eq!(
        add_one.dialect_attrs.get("duckdb.custom_fn"),
        Some(&MetaValue::Text("cf1".into()))
    );
    let gen_rows = routine("gen_rows");
    assert_eq!(gen_rows.kind, RoutineKind::Macro);
    assert!(gen_rows.returns_set);
    assert_eq!(
        gen_rows.definition.as_deref(),
        Some("SELECT range AS i FROM range(n)")
    );
    let my_agg = routine("my_agg");
    assert_eq!(my_agg.kind, RoutineKind::Aggregate);
    assert_eq!(my_agg.deterministic, Some(true));
    assert_eq!(my_agg.volatility.as_deref(), Some("consistent"));
    assert_eq!(routine("my_window").kind, RoutineKind::Window);
    let my_scalar = routine("my_scalar");
    assert_eq!(my_scalar.kind, RoutineKind::Function);
    assert_eq!(my_scalar.comment.as_deref(), Some("scalar comment"));
    assert_eq!(my_scalar.deterministic, Some(true));
    assert_eq!(
        routine("my_pragma").kind,
        RoutineKind::Other {
            raw: "pragma".into()
        }
    );
    assert_eq!(
        routine("my_weird").kind,
        RoutineKind::Other {
            raw: "custom".into()
        }
    );

    // --- Extensions ---
    assert_eq!(snapshot.extensions.len(), 1);
    let ext = &snapshot.extensions[0];
    assert_eq!(ext.name, "core_functions");
    assert_eq!(ext.version.as_deref(), Some("v1.0"));
    assert_eq!(ext.description.as_deref(), Some("Core function library"));
    assert_eq!(ext.comment.as_deref(), Some("ext comment"));
    assert_prefixed_meta(&ext.dialect_attrs, "extension attrs");
    assert_eq!(
        ext.dialect_attrs.get("duckdb.loaded"),
        Some(&MetaValue::Text("true".into()))
    );
    assert_eq!(
        ext.dialect_attrs.get("duckdb.custom_ext"),
        Some(&MetaValue::Text("ce".into()))
    );

    // --- Triggers ---
    assert_eq!(orders.triggers.len(), 1);
    let trigger = &orders.triggers[0];
    assert_eq!(trigger.name, "trg_orders");
    assert_eq!(trigger.relation.name, "orders");
    assert_eq!(trigger.timing.as_deref(), Some("BEFORE"));
    assert_eq!(trigger.events, vec!["INSERT".to_string()]);
    assert!(trigger.definition.contains("CREATE TRIGGER"));
    assert_eq!(trigger.comment.as_deref(), Some("trigger comment"));
    assert!(matches!(
        &trigger.dialect,
        Some(dendro_ir::meta::TriggerDialectAttrs::Duckdb(_))
    ));
    assert_prefixed_strings(&trigger.options, "trigger options");
    assert_eq!(
        trigger.options.get("duckdb.custom_trigger").map(String::as_str),
        Some("ct")
    );

    // --- Global catalog objects + dialect attributes ---
    for object in &snapshot.catalog_objects {
        assert_eq!(object.namespace, "duckdb");
        assert_prefixed_meta(&object.attributes, "catalog object attrs");
    }
    assert!(!snapshot.dialect_attributes.is_empty());
    for object in &snapshot.dialect_attributes {
        assert_eq!(object.namespace, "duckdb");
        assert_prefixed_meta(&object.attributes, "dialect attribute attrs");
    }
    let db_obj = find_object(&snapshot.catalog_objects, "database", "memory");
    assert_eq!(
        db_obj.attributes.get("duckdb.custom_db"),
        Some(&MetaValue::Text("cd".into()))
    );
    let db_attr = find_object(&snapshot.dialect_attributes, "database", "memory");
    assert_eq!(
        db_attr.attributes.get("duckdb.path"),
        Some(&MetaValue::Text("/tmp/memory.db".into()))
    );
    let setting_obj = find_object(&snapshot.catalog_objects, "setting", "threads");
    assert_eq!(
        setting_obj.attributes.get("duckdb.value"),
        Some(&MetaValue::Text("4".into()))
    );
    assert_eq!(
        setting_obj.attributes.get("duckdb.custom_setting"),
        Some(&MetaValue::Text("setting_extra".into()))
    );
    assert!(find_object(&snapshot.dialect_attributes, "setting", "threads")
        .attributes
        .contains_key("duckdb.scope"));
    let keyword_obj = find_object(&snapshot.catalog_objects, "keyword", "SELECT");
    assert_eq!(
        keyword_obj.attributes.get("duckdb.keyword_category"),
        Some(&MetaValue::Text("reserved".into()))
    );
    let optimizer_obj = find_object(&snapshot.catalog_objects, "optimizer", "filter_pushdown");
    assert_eq!(
        optimizer_obj.attributes.get("duckdb.name"),
        Some(&MetaValue::Text("filter_pushdown".into()))
    );
    let memory_obj = find_object(&snapshot.catalog_objects, "memory", "BASE_TABLE");
    assert_eq!(
        memory_obj.attributes.get("duckdb.memory_usage_bytes"),
        Some(&MetaValue::Text("1024".into()))
    );
    let temp_obj = find_object(&snapshot.catalog_objects, "temporary_file", "/tmp/tmpfile");
    assert_eq!(
        temp_obj.attributes.get("duckdb.size"),
        Some(&MetaValue::Text("128".into()))
    );
    let database_list = find_object(&snapshot.catalog_objects, "database_list", "memory");
    assert_eq!(
        database_list.attributes.get("duckdb.file"),
        Some(&MetaValue::Text("/tmp/mem.db".into()))
    );
    assert_eq!(database_list.definition.as_deref(), Some("/tmp/mem.db"));
    let table_info = find_object(&snapshot.catalog_objects, "table_info", "app.orders.id");
    assert_eq!(
        table_info.parent,
        Some(ObjectName::simple("app.orders"))
    );
    assert_eq!(
        table_info.attributes.get("duckdb.type"),
        Some(&MetaValue::Text("INTEGER".into()))
    );
    let show_all = find_object(&snapshot.catalog_objects, "show_all_tables", "orders");
    assert_eq!(show_all.name.catalog.as_deref(), Some("memory"));
    assert_eq!(show_all.name.schema.as_deref(), Some("main"));
    assert_eq!(
        show_all.attributes.get("duckdb.column_types"),
        Some(&MetaValue::Text(
            "[INTEGER, INTEGER, DECIMAL(10,2)]".into()
        ))
    );
    let unknown_obj = find_object(&snapshot.catalog_objects, "custom_widget", "widget");
    assert_eq!(
        unknown_obj.attributes.get("duckdb.weird_col"),
        Some(&MetaValue::Text("abc".into()))
    );
}

// ---------------------------------------------------------------------------
// Observability decode + collect tests
// ---------------------------------------------------------------------------

#[test]
fn duckdb_observability_decodes_settings_relations_status_and_capabilities() {
    let results: Vec<(MetadataQueryKind, MetadataResultSet)> = vec![
        (
            MetadataQueryKind::ServerInfo,
            rs(
                &["version", "database", "user"],
                vec![row(&[Some("v9.9.9"), Some("memory"), Some("duckdb")])],
            ),
        ),
        (
            MetadataQueryKind::Settings,
            rs(
                &[
                    "name",
                    "value",
                    "description",
                    "input_type",
                    "scope",
                    "aliases",
                    "custom",
                ],
                vec![
                    row(&[
                        Some("TimeZone"),
                        Some("UTC"),
                        Some("zone desc"),
                        Some("VARCHAR"),
                        Some("GLOBAL"),
                        Some("[]"),
                        Some("tzx"),
                    ]),
                    row(&[
                        Some("threads"),
                        Some("4"),
                        Some("thread desc"),
                        Some("UBIGINT"),
                        Some("GLOBAL"),
                        Some("[]"),
                        Some("tx"),
                    ]),
                ],
            ),
        ),
        (
            MetadataQueryKind::RelationObservations,
            rs(
                &[
                    "database_name",
                    "schema_name",
                    "table_name",
                    "estimated_size",
                    "column_count",
                    "index_count",
                    "check_constraint_count",
                    "has_primary_key",
                    "temporary",
                    "sql",
                    "custom_obs",
                ],
                vec![
                    row(&[
                        Some("memory"),
                        Some("main"),
                        Some("orders"),
                        Some("42"),
                        Some("3"),
                        Some("1"),
                        Some("1"),
                        Some("true"),
                        Some("false"),
                        Some("CREATE TABLE orders(...)"),
                        Some("co"),
                    ]),
                    row(&[
                        Some("memory"),
                        Some("main"),
                        Some("users"),
                        Some("7"),
                        Some("2"),
                        Some("0"),
                        Some("0"),
                        Some("true"),
                        Some("false"),
                        Some("CREATE TABLE users(...)"),
                        Some("cu"),
                    ]),
                ],
            ),
        ),
        (
            MetadataQueryKind::ServerStatus,
            rs(
                &[
                    "status_kind",
                    "database_name",
                    "path",
                    "internal",
                    "type",
                    "readonly",
                ],
                vec![row(&[
                    Some("database"),
                    Some("memory"),
                    Some("/tmp/x"),
                    Some("false"),
                    Some("duckdb"),
                    Some("false"),
                ])],
            ),
        ),
        (
            MetadataQueryKind::ServerStatus,
            rs(
                &[
                    "status_kind",
                    "tag",
                    "memory_usage_bytes",
                    "temporary_storage_bytes",
                ],
                vec![row(&[
                    Some("memory"),
                    Some("BASE_TABLE"),
                    Some("11"),
                    Some("22"),
                ])],
            ),
        ),
        (
            MetadataQueryKind::ServerStatus,
            rs(
                &["status_kind", "path", "size"],
                vec![row(&[
                    Some("temporary_file"),
                    Some("/tmp/t1"),
                    Some("128"),
                ])],
            ),
        ),
        (
            MetadataQueryKind::ServerStatus,
            rs(
                &["status_kind", "count"],
                vec![row(&[Some("connection_count"), Some("3")])],
            ),
        ),
        (
            MetadataQueryKind::ServerStatus,
            rs(
                &["status_kind", "name", "value", "type"],
                vec![row(&[
                    Some("variable"),
                    Some("foo"),
                    Some("bar"),
                    Some("VARCHAR"),
                ])],
            ),
        ),
        (
            MetadataQueryKind::ServerStatus,
            rs(
                &["status_kind", "connection_id", "metric_name", "metric_value"],
                vec![row(&[
                    Some("live_query_metric"),
                    Some("7"),
                    Some("io.total_bytes_read"),
                    Some("99"),
                ])],
            ),
        ),
        (
            MetadataQueryKind::ServerStatus,
            rs(
                &["status_kind", "library_version", "source_id", "codename"],
                vec![row(&[
                    Some("version_info"),
                    Some("v9.9.9"),
                    Some("abc"),
                    Some("Codename"),
                ])],
            ),
        ),
        (
            MetadataQueryKind::ServerStatus,
            rs(
                &["status_kind", "foo", "bar"],
                vec![row(&[Some("weird"), Some("1"), Some("2")])],
            ),
        ),
    ];

    let obs = coverage::decode_observability(Dialect::Duckdb, &results).expect("decode obs");
    let caps = obs.capabilities();
    assert_eq!(caps.server_version.as_deref(), Some("v9.9.9"));
    assert!(caps.execution_profiles);
    assert!(caps.explain_estimates);
    assert!(caps.explain_analyze);
    assert!(caps.server_settings);
    assert!(caps.server_status);
    assert!(!caps.query_feedback);
    assert!(!caps.runtime_relation_stats);
    assert!(!caps.runtime_index_stats);
    assert!(!caps.sessions_activity);
    assert!(!caps.locks);
    assert!(!caps.statement_stats);

    let settings = ObservabilityProvider::settings(&obs);
    assert!(settings.keys().all(|k| k.starts_with("duckdb.")));
    assert_eq!(settings.get("duckdb.TimeZone").map(String::as_str), Some("UTC"));
    assert_eq!(settings.get("duckdb.timezone").map(String::as_str), Some("UTC"));
    assert_eq!(
        settings.get("duckdb.TimeZone.description").map(String::as_str),
        Some("zone desc")
    );
    assert_eq!(
        settings.get("duckdb.TimeZone.scope").map(String::as_str),
        Some("GLOBAL")
    );
    assert_eq!(
        settings.get("duckdb.TimeZone.custom").map(String::as_str),
        Some("tzx")
    );
    assert_eq!(settings.get("duckdb.threads").map(String::as_str), Some("4"));
    assert_eq!(
        settings.get("duckdb.threads.input_type").map(String::as_str),
        Some("UBIGINT")
    );
    assert_eq!(
        settings.get("duckdb.threads.aliases").map(String::as_str),
        Some("[]")
    );

    let status = ObservabilityProvider::server_status(&obs);
    assert!(status.keys().all(|k| k.starts_with("duckdb.")));
    for (key, expected) in [
        ("duckdb.server.version", "v9.9.9"),
        ("duckdb.server.database", "memory"),
        ("duckdb.server.user", "duckdb"),
        ("duckdb.databases.count", "1"),
        ("duckdb.database.memory.type", "duckdb"),
        ("duckdb.database.memory.path", "/tmp/x"),
        ("duckdb.memory.BASE_TABLE.memory_usage_bytes", "11"),
        ("duckdb.memory.BASE_TABLE.temporary_storage_bytes", "22"),
        ("duckdb.temporary_files.count", "1"),
        ("duckdb.temporary_file.0.path", "/tmp/t1"),
        ("duckdb.temporary_file.0.size", "128"),
        ("duckdb.connection_count", "3"),
        ("duckdb.variable.foo.value", "bar"),
        ("duckdb.variable.foo.type", "VARCHAR"),
        ("duckdb.live_metrics.7.io.total_bytes_read", "99"),
        ("duckdb.version.library_version", "v9.9.9"),
        ("duckdb.version.source_id", "abc"),
        ("duckdb.version.codename", "Codename"),
        ("duckdb.server_status.weird.0.foo", "1"),
        ("duckdb.server_status.weird.0.bar", "2"),
    ] {
        assert_eq!(
            status.get(key).map(String::as_str),
            Some(expected),
            "server status key {key}"
        );
    }

    assert_eq!(obs.relations().len(), 2);
    let orders = obs
        .relation(&ObjectName {
            catalog: Some("memory".into()),
            schema: Some("main".into()),
            name: "orders".into(),
        })
        .expect("orders observation");
    assert_eq!(orders.estimated_rows, Some(42));
    assert_eq!(orders.live_rows, None);
    assert!(orders.extra.keys().all(|k| k.starts_with("duckdb.")));
    assert_eq!(
        orders.extra.get("duckdb.estimated_size").map(String::as_str),
        Some("42")
    );
    assert_eq!(
        orders.extra.get("duckdb.custom_obs").map(String::as_str),
        Some("co")
    );
    assert!(!orders.extra.contains_key("duckdb.sql"));
    assert!(orders
        .extra
        .values()
        .all(|value| !value.contains("CREATE TABLE")));
    assert!(obs
        .relation(&ObjectName {
            catalog: Some("memory".into()),
            schema: Some("main".into()),
            name: "users".into(),
        })
        .is_some());
    assert!(obs.indexes().is_empty());
    assert!(obs.sessions().is_empty());
    assert!(obs.locks().is_empty());
    assert!(obs.query_observations().is_empty());
}

#[test]
fn duckdb_collect_observability_skips_optional_failures_and_respects_mandatory() {
    let req = IntrospectRequest::new(Dialect::Duckdb);
    let mut seen: Vec<String> = Vec::new();
    let mut executor = |query: &MetadataQuery| -> MetaResult<MetadataResultSet> {
        seen.push(query.sql.clone());
        match query.kind {
            MetadataQueryKind::ServerInfo => Ok(rs(
                &["version", "database", "user"],
                vec![row(&[Some("v1"), Some("memory"), Some("duckdb")])],
            )),
            MetadataQueryKind::Settings => {
                if query.sql.contains("duckdb_profiling_settings") {
                    Err(MetaError::new("optional profiling settings absent"))
                } else {
                    Ok(rs(
                        &["name", "value"],
                        vec![row(&[Some("threads"), Some("4")])],
                    ))
                }
            }
            MetadataQueryKind::RelationObservations => Ok(rs(
                &[
                    "database_name",
                    "schema_name",
                    "table_name",
                    "estimated_size",
                ],
                vec![row(&[
                    Some("memory"),
                    Some("main"),
                    Some("orders"),
                    Some("42"),
                ])],
            )),
            MetadataQueryKind::ServerStatus => {
                if query.sql.contains("duckdb_databases") {
                    Ok(rs(
                        &["status_kind", "database_name", "type"],
                        vec![row(&[
                            Some("database"),
                            Some("memory"),
                            Some("duckdb"),
                        ])],
                    ))
                } else if query.sql.contains("duckdb_memory") {
                    Ok(rs(
                        &["status_kind", "tag", "memory_usage_bytes"],
                        vec![row(&[
                            Some("memory"),
                            Some("BASE_TABLE"),
                            Some("5"),
                        ])],
                    ))
                } else if query.sql.contains("duckdb_temporary_files") {
                    Ok(empty_rs(&["status_kind", "path", "size"]))
                } else if query.sql.contains("duckdb_connection_count") {
                    Err(MetaError::new("optional connection_count absent"))
                } else if query.sql.contains("duckdb_variables") {
                    Ok(empty_rs(&["status_kind", "name", "value", "type"]))
                } else if query.sql.contains("duckdb_live_query_metrics") {
                    Err(MetaError::new("optional live metrics absent"))
                } else if query.sql.contains("pragma_version") {
                    Ok(rs(
                        &["status_kind", "library_version", "source_id", "codename"],
                        vec![row(&[
                            Some("version_info"),
                            Some("v1"),
                            Some("src"),
                            Some("codename"),
                        ])],
                    ))
                } else {
                    Err(MetaError::new("unexpected status query"))
                }
            }
            other => Err(MetaError::new(format!("unsupported kind {other:?}"))),
        }
    };
    let obs = coverage::collect_observability(&mut executor, &req)
        .expect("optional failures must be skipped");
    assert!(seen.iter().any(|sql| sql.contains("duckdb_profiling_settings")));
    assert!(seen.iter().any(|sql| sql.contains("duckdb_live_query_metrics")));
    assert_eq!(obs.capabilities().server_version.as_deref(), Some("v1"));
    assert_eq!(
        ObservabilityProvider::settings(&obs)
            .get("duckdb.threads")
            .map(String::as_str),
        Some("4")
    );
    assert_eq!(
        ObservabilityProvider::server_status(&obs)
            .get("duckdb.memory.BASE_TABLE.memory_usage_bytes")
            .map(String::as_str),
        Some("5")
    );
    assert_eq!(
        ObservabilityProvider::server_status(&obs)
            .get("duckdb.temporary_files.count")
            .map(String::as_str),
        Some("0")
    );
    let orders = obs
        .relation(&ObjectName {
            catalog: Some("memory".into()),
            schema: Some("main".into()),
            name: "orders".into(),
        })
        .expect("orders observation");
    assert_eq!(orders.estimated_rows, Some(42));

    let mut failing = |_query: &MetadataQuery| -> MetaResult<MetadataResultSet> {
        Err(MetaError::new("boom"))
    };
    let err = coverage::collect_observability(&mut failing, &req)
        .expect_err("mandatory ServerInfo failure must surface");
    assert!(err.message.contains("boom"));
}

// ---------------------------------------------------------------------------
// Live oracle helpers
// ---------------------------------------------------------------------------

struct TempDb {
    path: PathBuf,
}

impl Drop for TempDb {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
        let mut wal = self.path.as_os_str().to_os_string();
        wal.push(".wal");
        let _ = fs::remove_file(PathBuf::from(wal));
    }
}

fn resolve_duckdb_bin() -> Option<PathBuf> {
    if let Ok(value) = std::env::var("DUCKDB_BIN") {
        let trimmed = value.trim();
        if !trimmed.is_empty() {
            return Some(PathBuf::from(trimmed));
        }
    }
    let cached = PathBuf::from("/home/nzinfo/.cache/duckdb-2.0.1/duckdb");
    if cached.is_file() {
        return Some(cached);
    }
    let status = Command::new("duckdb")
        .arg("--version")
        .output()
        .ok()
        .map(|out| out.status.success())
        .unwrap_or(false);
    status.then(|| PathBuf::from("duckdb"))
}

fn parse_csv_records(input: &str) -> Vec<Vec<String>> {
    let mut records = Vec::new();
    let mut record = Vec::new();
    let mut field = String::new();
    let mut in_quotes = false;
    let mut field_started = false;
    let mut chars = input.chars().peekable();
    while let Some(c) = chars.next() {
        if in_quotes {
            if c == '"' {
                if chars.peek() == Some(&'"') {
                    field.push('"');
                    let _ = chars.next();
                } else {
                    in_quotes = false;
                }
            } else {
                field.push(c);
            }
            continue;
        }
        match c {
            '"' if field.is_empty() => {
                in_quotes = true;
                field_started = true;
            }
            ',' => {
                record.push(std::mem::take(&mut field));
                field_started = false;
            }
            '\r' => {
                if chars.peek() == Some(&'\n') {
                    let _ = chars.next();
                }
                record.push(std::mem::take(&mut field));
                records.push(std::mem::take(&mut record));
                field_started = false;
            }
            '\n' => {
                record.push(std::mem::take(&mut field));
                records.push(std::mem::take(&mut record));
                field_started = false;
            }
            _ => {
                field.push(c);
                field_started = true;
            }
        }
    }
    if !field.is_empty() || !record.is_empty() || field_started {
        record.push(field);
        records.push(record);
    }
    // Drop a trailing completely empty record produced by a final newline.
    if let Some(last) = records.last() {
        if last.len() == 1 && last[0].is_empty() {
            records.pop();
        }
    }
    records
}

fn parse_csv_result(stdout: &str) -> MetadataResultSet {
    let records = parse_csv_records(stdout);
    if records.is_empty() {
        return MetadataResultSet::empty();
    }
    let columns: Vec<String> = records[0].clone();
    let rows = records[1..]
        .iter()
        .map(|record| {
            record
                .iter()
                .map(|value| {
                    if value == "__DUCKDB_NULL__" {
                        None
                    } else {
                        Some(value.clone())
                    }
                })
                .collect::<Vec<_>>()
        })
        .collect();
    MetadataResultSet::from_rows(columns, rows)
}

struct CliExecutor {
    bin: PathBuf,
    db: PathBuf,
    errors: Vec<String>,
}

impl CliExecutor {
    fn new(bin: PathBuf, db: PathBuf) -> Self {
        Self {
            bin,
            db,
            errors: Vec::new(),
        }
    }

    fn run_sql(&self, sql: &str) -> MetaResult<MetadataResultSet> {
        let output = Command::new(&self.bin)
            .args([
                "-csv",
                "-header",
                "-nullvalue",
                "__DUCKDB_NULL__",
                "-no-agent",
                "-no-init",
                "-no-stdin",
            ])
            .arg(&self.db)
            .arg("-c")
            .arg(sql)
            .output()
            .map_err(|err| MetaError::new(format!("spawn duckdb: {err}")))?;
        if !output.status.success() {
            return Err(MetaError::new(format!(
                "duckdb CLI error: {}",
                String::from_utf8_lossy(&output.stderr).trim()
            )));
        }
        Ok(parse_csv_result(&String::from_utf8_lossy(&output.stdout)))
    }
}

impl MetadataExecutor for CliExecutor {
    fn query_metadata(&mut self, query: &MetadataQuery) -> MetaResult<MetadataResultSet> {
        match self.run_sql(&query.sql) {
            Ok(result) => Ok(result),
            Err(err) => {
                self.errors
                    .push(format!("{:?} optional={} sql={}: {}", query.kind, query.optional, query.sql, err));
                Err(err)
            }
        }
    }
}

fn run_setup(bin: &Path, db: &Path, sql: &str) -> Result<(), String> {
    let output = Command::new(bin)
        .args([
            "-csv",
            "-header",
            "-no-agent",
            "-no-init",
            "-no-stdin",
        ])
        .arg(db)
        .arg("-c")
        .arg(sql)
        .output()
        .map_err(|err| format!("spawn duckdb: {err}"))?;
    if !output.status.success() {
        return Err(format!(
            "duckdb setup failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Live oracle test
// ---------------------------------------------------------------------------

const LIVE_SCHEMA_SQL: &str = r#"
CREATE SCHEMA app;
CREATE TYPE app.mood AS ENUM ('sad', 'ok', 'happy');
CREATE TYPE app.reward AS STRUCT(points INTEGER, label VARCHAR);
CREATE SEQUENCE app.order_seq START 10 INCREMENT 5 MINVALUE 1 MAXVALUE 1000 CYCLE;
CREATE TABLE app.users (
  id INTEGER PRIMARY KEY,
  name VARCHAR NOT NULL,
  email VARCHAR UNIQUE,
  mood app.mood DEFAULT 'ok',
  tags VARCHAR[],
  attrs MAP(VARCHAR, INTEGER),
  reward app.reward,
  amount DECIMAL(10,2),
  created_at TIMESTAMP,
  CONSTRAINT chk_name CHECK (length(name) > 0)
);
COMMENT ON TABLE app.users IS 'user table';
COMMENT ON COLUMN app.users.name IS 'display name';
CREATE TABLE app.orders (
  id INTEGER PRIMARY KEY,
  user_id INTEGER REFERENCES app.users(id),
  total DOUBLE,
  payload STRUCT(a INTEGER, b VARCHAR),
  nums INTEGER[3]
);
COMMENT ON TABLE app.orders IS 'order table';
CREATE INDEX idx_orders_user ON app.orders(user_id);
CREATE UNIQUE INDEX idx_orders_user_total ON app.orders(user_id, total);
COMMENT ON INDEX app.idx_orders_user IS 'user index';
CREATE VIEW app.v_users AS SELECT id, name FROM app.users WHERE id > 0;
COMMENT ON VIEW app.v_users IS 'user view';
CREATE MACRO add_one(x) AS x + 1;
CREATE MACRO gen_rows(n) AS TABLE SELECT range AS i FROM range(n);
INSERT INTO app.users (id, name, email, mood, tags, attrs, reward, amount, created_at)
VALUES (1, 'alice', 'a@example.com', 'happy', ['a', 'b'], MAP {'k': 1},
        {'points': 5, 'label': 'gold'}, 12.34, TIMESTAMP '2026-01-02 03:04:05');
INSERT INTO app.orders (id, user_id, total, payload, nums)
VALUES (10, 1, 5.5, {'a': 1, 'b': 'x'}, [1, 2, 3]);
"#;

#[test]
fn duckdb_live_oracle_metadata_and_observability() {
    let Some(bin) = resolve_duckdb_bin() else {
        eprintln!("skipping live DuckDB test: no oracle binary found");
        return;
    };
    let version = Command::new(&bin)
        .arg("--version")
        .output()
        .ok()
        .filter(|out| out.status.success())
        .map(|out| String::from_utf8_lossy(&out.stdout).trim().to_string())
        .unwrap_or_default();
    if version.is_empty() {
        eprintln!("skipping live DuckDB test: oracle binary did not run");
        return;
    }
    eprintln!("live DuckDB oracle: {version} ({})", bin.display());

    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let db_name = format!("dendro_duckdb_coverage_{}_{}", std::process::id(), nanos);
    let db_path = std::env::temp_dir().join(format!("{db_name}.duckdb"));
    let _guard = TempDb {
        path: db_path.clone(),
    };
    run_setup(&bin, &db_path, LIVE_SCHEMA_SQL).expect("create live DuckDB schema");

    let req = IntrospectRequest::new(Dialect::Duckdb);
    let mut executor = CliExecutor::new(bin.clone(), db_path.clone());
    let snapshot = introspect(&mut executor, &req).expect("live introspection");
    assert!(
        executor.errors.is_empty(),
        "DuckDB generated metadata queries failed: {:#?}",
        executor.errors
    );

    // Relations, columns, types, constraints, indexes, views, options.
    let users = find_relation(&snapshot, "app", "users");
    assert_eq!(users.relation.kind, RelationKind::Table);
    assert_eq!(users.relation.comment.as_deref(), Some("user table"));
    assert_eq!(users.columns.len(), 9);
    let id_col = users.columns.iter().find(|c| c.name == "id").unwrap();
    assert_eq!(id_col.ordinal, 0, "DuckDB column_index is 1-based; ordinal is 0-based");
    let name_col = users.columns.iter().find(|c| c.name == "name").unwrap();
    assert_eq!(name_col.comment.as_deref(), Some("display name"));
    assert_eq!(name_col.nullable, Nullable::No);
    let mood_col = users.columns.iter().find(|c| c.name == "mood").unwrap();
    match &mood_col.data_type {
        SqlType::Enum { values, .. } => assert_eq!(
            values.iter().map(String::as_str).collect::<Vec<_>>(),
            vec!["sad", "ok", "happy"]
        ),
        other => panic!("unexpected mood type: {other:?}"),
    }
    let tags_col = users.columns.iter().find(|c| c.name == "tags").unwrap();
    assert!(matches!(tags_col.data_type, SqlType::Array { .. }));
    let attrs_col = users.columns.iter().find(|c| c.name == "attrs").unwrap();
    assert!(attrs_col.raw_type.contains("MAP"));
    assert!(matches!(attrs_col.data_type, SqlType::Other { .. }));
    let reward_col = users.columns.iter().find(|c| c.name == "reward").unwrap();
    assert!(reward_col.raw_type.contains("STRUCT"));
    assert_eq!(
        reward_col.extra.get("duckdb.type_kind").map(String::as_str),
        Some("struct")
    );
    let amount_col = users.columns.iter().find(|c| c.name == "amount").unwrap();
    assert_eq!(amount_col.data_type, SqlType::Decimal { p: Some(10), s: Some(2) });
    assert_eq!(amount_col.extra.get("duckdb.numeric_precision").map(String::as_str), Some("10"));
    assert_eq!(amount_col.extra.get("duckdb.numeric_scale").map(String::as_str), Some("2"));
    for col in &users.columns {
        assert_prefixed_strings(&col.extra, "column.extra");
    }
    assert!(matches!(
        &users.relation.dialect,
        Some(dendro_ir::meta::RelationDialectAttrs::Duckdb(attrs))
            if attrs.internal == Some(false) && attrs.sql.as_deref().is_some_and(|s| s.contains("CREATE TABLE"))
    ));
    assert_prefixed_strings(&users.relation.options, "users.relation.options");
    assert_prefixed_strings(&users.options, "users.options");
    assert!(users.relation.options.contains_key("duckdb.estimated_size"));
    assert!(users.relation.options.contains_key("duckdb.column_count"));
    assert!(users.relation.options.contains_key("duckdb.has_primary_key"));
    let stats = users.statistics.as_ref().expect("users statistics");
    assert!(stats.row_count.unwrap_or(0) >= 1);
    let users_check = users
        .constraints
        .iter()
        .find(|c| matches!(c.kind, ConstraintKind::Check))
        .expect("users check constraint");
    assert!(users_check
        .expression
        .as_deref()
        .unwrap_or("")
        .contains("length"));
    assert_prefixed_strings(&users_check.options, "check constraint options");

    let orders = find_relation(&snapshot, "app", "orders");
    assert_eq!(orders.relation.comment.as_deref(), Some("order table"));
    let nums_col = orders.columns.iter().find(|c| c.name == "nums").unwrap();
    assert!(matches!(nums_col.data_type, SqlType::Array { .. }));
    assert_eq!(nums_col.extra.get("duckdb.array_size").map(String::as_str), Some("3"));
    let fk = orders
        .constraints
        .iter()
        .find(|c| matches!(c.kind, ConstraintKind::ForeignKey))
        .expect("orders FK");
    let fk_ref = fk.referenced.as_ref().expect("FK referenced metadata");
    assert_eq!(fk_ref.referenced_relation.name, "users");
    assert_eq!(fk_ref.referenced_relation.schema.as_deref(), Some("app"));
    assert_eq!(fk_ref.referenced_columns, vec!["id".to_string()]);
    assert_prefixed_strings(&fk.options, "fk options");
    assert_eq!(
        fk.options.get("duckdb.referenced_table").map(String::as_str),
        Some("users")
    );
    let index_names: Vec<&str> = orders.indexes.iter().map(|i| i.name.as_str()).collect();
    assert!(index_names.contains(&"idx_orders_user"));
    assert!(index_names.contains(&"idx_orders_user_total"));
    assert_eq!(
        index_names
            .iter()
            .filter(|name| **name == "idx_orders_user")
            .count(),
        1,
        "supplemental index extras must enrich, not duplicate"
    );
    let idx_user = orders
        .indexes
        .iter()
        .find(|i| i.name == "idx_orders_user")
        .unwrap();
    assert_eq!(idx_user.comment.as_deref(), Some("user index"));
    assert!(matches!(&idx_user.method, dendro_ir::meta::IndexMethod::Other { raw } if raw == "ART"));
    assert_eq!(idx_user.columns[0].column.as_deref(), Some("user_id"));
    assert!(matches!(
        &idx_user.dialect,
        Some(dendro_ir::meta::IndexDialectAttrs::Duckdb(attrs)) if attrs.index_oid.is_some()
    ));
    assert_prefixed_strings(&idx_user.options, "index options");
    let idx_total = orders
        .indexes
        .iter()
        .find(|i| i.name == "idx_orders_user_total")
        .unwrap();
    assert!(idx_total.unique);

    let view = find_relation(&snapshot, "app", "v_users");
    assert_eq!(view.relation.kind, RelationKind::View);
    assert_eq!(view.relation.comment.as_deref(), Some("user view"));
    assert!(view
        .relation
        .view_definition
        .as_deref()
        .unwrap_or("")
        .contains("SELECT"));
    assert!(view.relation.options.contains_key("duckdb.is_bound"));

    let app_schema = snapshot
        .schemas
        .iter()
        .find(|s| s.catalog.as_deref() == Some(db_name.as_str()) && s.name == "app")
        .expect("app schema");
    assert_prefixed_strings(&app_schema.options, "app schema options");
    assert!(app_schema.options.contains_key("duckdb.oid"));
    assert!(app_schema.options.contains_key("duckdb.database_oid"));

    // Sequences.
    let seq = snapshot
        .sequences
        .iter()
        .find(|s| s.name.name == "order_seq")
        .expect("order_seq");
    assert_eq!(seq.name.schema.as_deref(), Some("app"));
    assert_eq!(seq.start, Some(10));
    assert_eq!(seq.increment, Some(5));
    assert_eq!(seq.min, Some(1));
    assert_eq!(seq.max, Some(1000));
    assert!(seq.cycle);
    assert_prefixed_meta(&seq.dialect_attrs, "sequence attrs");
    assert!(seq.dialect_attrs.contains_key("duckdb.sql"));
    assert_eq!(
        seq.dialect_attrs.get("duckdb.start_value"),
        Some(&MetaValue::Text("10".to_string()))
    );

    // User-defined types.
    let mood_type = snapshot
        .types
        .iter()
        .find(|t| t.name.name == "mood")
        .expect("mood type");
    assert_eq!(mood_type.kind, TypeObjectKind::Enum);
    assert_eq!(mood_type.enum_values, vec!["sad", "ok", "happy"]);
    assert_prefixed_meta(&mood_type.dialect_attrs, "mood type attrs");
    let reward_type = snapshot
        .types
        .iter()
        .find(|t| t.name.name == "reward")
        .expect("reward type");
    assert_eq!(reward_type.kind, TypeObjectKind::Composite);

    // Routines / macros (WHERE NOT internal keeps user routines).
    let add_one = snapshot
        .routines
        .iter()
        .find(|r| r.name.name == "add_one")
        .expect("add_one macro");
    assert_eq!(add_one.kind, RoutineKind::Macro);
    assert_eq!(add_one.language.as_deref(), Some("SQL"));
    assert_eq!(add_one.definition.as_deref(), Some("(x + 1)"));
    assert_prefixed_meta(&add_one.dialect_attrs, "macro attrs");
    let gen_rows = snapshot
        .routines
        .iter()
        .find(|r| r.name.name == "gen_rows")
        .expect("gen_rows table macro");
    assert_eq!(gen_rows.kind, RoutineKind::Macro);
    assert!(gen_rows.returns_set);
    assert!(snapshot
        .routines
        .iter()
        .all(|r| r.name.name == "add_one" || r.name.name == "gen_rows"));

    // Extensions.
    assert!(!snapshot.extensions.is_empty());
    let core_fn_ext = snapshot
        .extensions
        .iter()
        .find(|e| e.name == "core_functions")
        .expect("core_functions extension");
    assert!(core_fn_ext.version.as_deref().is_some_and(|v| !v.is_empty()));
    assert_prefixed_meta(&core_fn_ext.dialect_attrs, "extension attrs");
    assert_eq!(
        core_fn_ext.dialect_attrs.get("duckdb.loaded"),
        Some(&MetaValue::Text("true".to_string()))
    );

    // Catalog objects + dialect attributes.
    for object in &snapshot.catalog_objects {
        assert_eq!(object.namespace, "duckdb");
        assert_prefixed_meta(&object.attributes, "catalog object attrs");
    }
    for object in &snapshot.dialect_attributes {
        assert_eq!(object.namespace, "duckdb");
        assert_prefixed_meta(&object.attributes, "dialect attribute attrs");
    }
    let threads_setting = find_object(&snapshot.catalog_objects, "setting", "threads");
    assert!(matches!(
        threads_setting.attributes.get("duckdb.value"),
        Some(MetaValue::Text(value)) if !value.is_empty()
    ));
    assert!(matches!(
        threads_setting.attributes.get("duckdb.description"),
        Some(MetaValue::Text(value)) if !value.is_empty()
    ));
    let _ = find_object(&snapshot.catalog_objects, "keyword", "select");
    let _ = find_object(&snapshot.catalog_objects, "optimizer", "filter_pushdown");
    let _ = find_object(&snapshot.catalog_objects, "memory", "BASE_TABLE");
    let _ = find_object(&snapshot.catalog_objects, "database", &db_name);
    assert!(snapshot
        .catalog_objects
        .iter()
        .any(|o| o.kind == "database_list"));
    assert!(snapshot
        .catalog_objects
        .iter()
        .any(|o| o.kind == "show_all_tables"));
    assert!(!snapshot.dialect_attributes.is_empty());

    // Observability.
    let obs = coverage::collect_observability(&mut executor, &req)
        .expect("live observability collection");
    assert!(
        executor.errors.is_empty(),
        "DuckDB generated observability queries failed: {:#?}",
        executor.errors
    );
    let caps = obs.capabilities();
    assert!(caps
        .server_version
        .as_deref()
        .is_some_and(|v| v.contains("2.0.1")));
    assert!(caps.execution_profiles);
    assert!(caps.explain_estimates);
    assert!(caps.explain_analyze);
    assert!(caps.server_settings);
    assert!(caps.server_status);
    assert!(!caps.query_feedback);
    assert!(!caps.runtime_relation_stats);
    assert!(!caps.runtime_index_stats);
    assert!(!caps.sessions_activity);
    assert!(!caps.locks);
    assert!(!caps.statement_stats);
    assert!(obs.sessions().is_empty());
    assert!(obs.locks().is_empty());
    assert!(obs.query_observations().is_empty());
    assert!(obs.indexes().is_empty());

    let settings = ObservabilityProvider::settings(&obs);
    assert!(settings.keys().all(|k| k.starts_with("duckdb.")));
    let threads = settings.get("duckdb.threads").expect("duckdb.threads setting");
    assert!(!threads.is_empty());
    assert!(settings.contains_key("duckdb.TimeZone"));
    assert_eq!(settings.get("duckdb.TimeZone"), settings.get("duckdb.timezone"));
    assert!(settings
        .get("duckdb.threads.description")
        .is_some_and(|v| !v.is_empty()));
    assert_eq!(
        settings.get("duckdb.threads.scope").map(String::as_str),
        Some("GLOBAL")
    );
    assert!(settings.contains_key("duckdb.threads.input_type"));
    assert!(settings.get("duckdb.memory_limit").is_some_and(|v| !v.is_empty()));

    let status = ObservabilityProvider::server_status(&obs);
    assert!(status.keys().all(|k| k.starts_with("duckdb.")));
    assert!(status
        .get("duckdb.server.version")
        .is_some_and(|v| v.contains("2.0.1")));
    assert!(status
        .get("duckdb.server.database")
        .is_some_and(|v| v == &db_name));
    assert!(status
        .get("duckdb.server.user")
        .is_some_and(|v| !v.is_empty()));
    assert!(status.contains_key("duckdb.databases.count"));
    assert!(status.contains_key(&format!("duckdb.database.{db_name}.type")));
    assert!(status.contains_key("duckdb.memory.BASE_TABLE.memory_usage_bytes"));
    assert_eq!(
        status.get("duckdb.temporary_files.count").map(String::as_str),
        Some("0")
    );
    assert!(status.contains_key("duckdb.connection_count"));
    assert!(status
        .get("duckdb.version.library_version")
        .is_some_and(|v| v.contains("2.0.1")));
    assert!(status
        .get("duckdb.version.source_id")
        .is_some_and(|v| !v.is_empty()));
    assert!(status
        .keys()
        .any(|k| k.starts_with("duckdb.live_metrics.")));

    let users_obs = obs
        .relation(&ObjectName {
            catalog: Some(db_name.clone()),
            schema: Some("app".to_string()),
            name: "users".to_string(),
        })
        .expect("users relation observation");
    assert!(users_obs.estimated_rows.unwrap_or(0) >= 1);
    assert_eq!(users_obs.live_rows, None);
    assert!(users_obs.extra.keys().all(|k| k.starts_with("duckdb.")));
    assert!(users_obs.extra.contains_key("duckdb.estimated_size"));
    assert!(users_obs.extra.contains_key("duckdb.column_count"));
    assert!(!users_obs.extra.contains_key("duckdb.sql"));
    assert!(users_obs
        .extra
        .values()
        .all(|value| !value.contains("CREATE TABLE")));
}
