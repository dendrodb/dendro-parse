//! Comprehensive SQLite catalog metadata + observability coverage tests.
//!
//! Two layers:
//! 1. Synthetic executor/result-set tests covering every query/decoder path,
//!    namespace prefix, optional-query tolerance and `collect_observability`.
//! 2. A live oracle test that builds a rich SQLite database with the cached
//!    `sqlite3` CLI (resolved via `SQLITE_BIN` -> cached path -> `PATH`),
//!    runs all generated queries through a CLI-backed `MetadataExecutor`, and
//!    decodes the resulting snapshot/observability.  The test skips cleanly
//!    when no SQLite CLI is available.

use std::collections::BTreeMap;
use std::io::Write;
use std::process::{Command, Stdio};

use dendro_ir::channel::Dialect;
use dendro_ir::meta::{
    ConstraintKind, MetaError, MetadataSnapshot, RelationKind, RelationMetadata, RoutineKind,
};
use dendro_ir::observe::ObservabilityProvider;
use dendro_parse::meta::{
    collect_observability, decode_observability, decode_snapshot, decode_supplemental,
    introspection_queries, introspect, observability_queries, supplemental_queries,
    IntrospectRequest, MetadataExecutor, MetadataQuery, MetadataQueryKind, MetadataResultSet,
};

// ---------------------------------------------------------------------------
// Synthetic result helpers
// ---------------------------------------------------------------------------

fn rs(cols: &[&str], rows: Vec<Vec<Option<&str>>>) -> MetadataResultSet {
    MetadataResultSet::from_rows(
        cols.iter().copied(),
        rows.into_iter()
            .map(|row| {
                row.into_iter()
                    .map(|cell| cell.map(str::to_string))
                    .collect()
            })
            .collect(),
    )
}

fn find_rel<'a>(
    snapshot: &'a MetadataSnapshot,
    schema: &str,
    name: &str,
) -> &'a RelationMetadata {
    snapshot
        .relations
        .iter()
        .find(|rel| {
            rel.relation.name.name.eq_ignore_ascii_case(name)
                && rel
                    .relation
                    .name
                    .schema
                    .as_deref()
                    .is_some_and(|s| s.eq_ignore_ascii_case(schema))
        })
        .unwrap_or_else(|| panic!("missing relation {schema}.{name}"))
}

fn assert_sqlite_keys(map: &BTreeMap<String, String>, context: &str) {
    for key in map.keys() {
        assert!(
            key.starts_with("sqlite."),
            "{context}: dialect attribute key {key:?} lacks sqlite. prefix"
        );
    }
}

fn assert_sqlite_meta_keys(map: &BTreeMap<String, dendro_ir::meta::MetaValue>, context: &str) {
    for key in map.keys() {
        assert!(
            key.starts_with("sqlite."),
            "{context}: dialect attribute key {key:?} lacks sqlite. prefix"
        );
    }
}

fn assert_snapshot_namespaces(snapshot: &MetadataSnapshot) {
    for object in &snapshot.catalog_objects {
        assert_eq!(object.namespace, "sqlite", "catalog object namespace");
        assert_sqlite_meta_keys(
            &object.attributes,
            &format!("catalog_objects/{}/{}", object.kind, object.name.name),
        );
    }
    for object in &snapshot.dialect_attributes {
        assert_eq!(object.namespace, "sqlite", "dialect attribute namespace");
        assert_sqlite_meta_keys(
            &object.attributes,
            &format!("dialect_attributes/{}/{}", object.kind, object.name.name),
        );
    }
    for relation in &snapshot.relations {
        assert_sqlite_keys(
            &relation.options,
            &format!("relation {}.{}", relation.relation.name.schema.as_deref().unwrap_or(""), relation.relation.name.name),
        );
        for column in &relation.columns {
            assert_sqlite_keys(
                &column.extra,
                &format!(
                    "relation {}.{} column {}",
                    relation.relation.name.schema.as_deref().unwrap_or(""),
                    relation.relation.name.name,
                    column.name
                ),
            );
        }
        for constraint in &relation.constraints {
            assert_sqlite_keys(
                &constraint.options,
                &format!(
                    "relation {}.{} constraint",
                    relation.relation.name.schema.as_deref().unwrap_or(""),
                    relation.relation.name.name
                ),
            );
        }
        for index in &relation.indexes {
            assert_sqlite_keys(
                &index.options,
                &format!(
                    "relation {}.{} index {}",
                    relation.relation.name.schema.as_deref().unwrap_or(""),
                    relation.relation.name.name,
                    index.name
                ),
            );
        }
        for trigger in &relation.triggers {
            assert_sqlite_keys(
                &trigger.options,
                &format!(
                    "relation {}.{} trigger {}",
                    relation.relation.name.schema.as_deref().unwrap_or(""),
                    relation.relation.name.name,
                    trigger.name
                ),
            );
        }
    }
    for routine in &snapshot.routines {
        assert_sqlite_meta_keys(
            &routine.dialect_attrs,
            &format!("routine {}", routine.name.name),
        );
    }
    for stat in &snapshot.extended_statistics {
        assert_sqlite_meta_keys(&stat.dialect_attrs, &format!("extended stats {}", stat.name));
    }
}

// ---------------------------------------------------------------------------
// Query plan tests
// ---------------------------------------------------------------------------

#[test]
fn sqlite_supplemental_query_plan_covers_catalog_surfaces() {
    let request = IntrospectRequest::new(Dialect::Sqlite)
        .with_schema("main")
        .with_relation("orders");
    let supplemental = supplemental_queries(&request);
    assert!(!supplemental.is_empty());
    assert!(
        supplemental.iter().all(|query| query.optional),
        "supplemental queries must be optional for older/newer SQLite builds"
    );
    let sql = supplemental
        .iter()
        .map(|query| query.sql.as_str())
        .collect::<Vec<_>>()
        .join("\n");
    for needle in [
        "pragma_table_list",
        "schema = 'main'",
        "name = 'orders'",
        "pragma_database_list",
        "sqlite_schema",
        "pragma_collation_list",
        "pragma_function_list",
        "pragma_module_list",
        "pragma_pragma_list",
        "pragma_compile_options",
        "sqlite_stat1",
        "sqlite_stat2",
        "sqlite_stat3",
        "sqlite_stat4",
        "tbl = 'orders'",
    ] {
        assert!(sql.contains(needle), "supplemental SQL missing {needle:?}:\n{sql}");
    }
    let kinds: Vec<MetadataQueryKind> = supplemental.iter().map(|q| q.kind).collect();
    for kind in [
        MetadataQueryKind::CatalogObjects,
        MetadataQueryKind::Collations,
        MetadataQueryKind::Routines,
        MetadataQueryKind::Statistics,
        MetadataQueryKind::ExtendedStatistics,
    ] {
        assert!(kinds.contains(&kind), "missing supplemental kind {kind:?}");
    }

    let plan = introspection_queries(Dialect::Sqlite, &request);
    let plan_sql = plan
        .iter()
        .map(|query| query.sql.as_str())
        .collect::<Vec<_>>()
        .join("\n");
    assert!(plan_sql.contains("pragma_table_list"));
    assert!(plan_sql.contains("pragma_function_list"));
    assert!(plan_sql.contains("pragma_compile_options"));
    assert!(plan_sql.contains("sqlite_schema"));

    let no_filter = IntrospectRequest::new(Dialect::Sqlite);
    let no_filter_sql = supplemental_queries(&no_filter)
        .iter()
        .map(|query| query.sql.clone())
        .collect::<Vec<_>>()
        .join("\n");
    assert!(no_filter_sql.contains("\"main\".sqlite_schema"));
    assert!(no_filter_sql.contains("\"temp\".sqlite_schema"));
    assert!(no_filter_sql.contains("FROM pragma_table_list ORDER BY schema, name"));
}

// ---------------------------------------------------------------------------
// Synthetic metadata decode tests
// ---------------------------------------------------------------------------

const ORDERS_DDL: &str = "CREATE TABLE orders(\
    id INTEGER PRIMARY KEY AUTOINCREMENT, \
    parent_id INTEGER REFERENCES parent(id) ON DELETE CASCADE DEFERRABLE INITIALLY DEFERRED, \
    alt_parent INTEGER, \
    total INTEGER CHECK(total >= 0), \
    note TEXT COLLATE NOCASE, \
    doubled INTEGER GENERATED ALWAYS AS (total * 2) STORED, \
    CONSTRAINT uq_note UNIQUE(note), \
    CONSTRAINT ck_total CHECK(total >= 0) ON CONFLICT FAIL, \
    CONSTRAINT fk_alt FOREIGN KEY(alt_parent) REFERENCES parent(id) ON UPDATE SET NULL MATCH FULL\
)";

#[test]
fn sqlite_synthetic_supplemental_decode_populates_rich_snapshot() {
    let results = vec![
        (
            MetadataQueryKind::Schemas,
            rs(
                &["seq", "name", "file"],
                vec![vec![Some("0"), Some("main"), Some("")]],
            ),
        ),
        (
            MetadataQueryKind::Relations,
            rs(
                &["schema_name", "type", "name", "tbl_name", "sql"],
                vec![
                    vec![
                        Some("main"),
                        Some("table"),
                        Some("orders"),
                        Some("orders"),
                        Some(ORDERS_DDL),
                    ],
                    vec![
                        Some("main"),
                        Some("view"),
                        Some("v_orders"),
                        Some("v_orders"),
                        Some("CREATE VIEW v_orders(id, note) AS SELECT id, note FROM orders"),
                    ],
                ],
            ),
        ),
        (
            MetadataQueryKind::Columns,
            rs(
                &[
                    "schema_name",
                    "table_name",
                    "cid",
                    "name",
                    "type",
                    "notnull",
                    "dflt_value",
                    "pk",
                    "hidden",
                ],
                vec![
                    vec![
                        Some("main"),
                        Some("orders"),
                        Some("0"),
                        Some("id"),
                        Some("INTEGER"),
                        Some("0"),
                        None,
                        Some("1"),
                        Some("0"),
                    ],
                    vec![
                        Some("main"),
                        Some("orders"),
                        Some("1"),
                        Some("parent_id"),
                        Some("INTEGER"),
                        Some("0"),
                        None,
                        Some("0"),
                        Some("0"),
                    ],
                    vec![
                        Some("main"),
                        Some("orders"),
                        Some("2"),
                        Some("alt_parent"),
                        Some("INTEGER"),
                        Some("0"),
                        None,
                        Some("0"),
                        Some("0"),
                    ],
                    vec![
                        Some("main"),
                        Some("orders"),
                        Some("3"),
                        Some("total"),
                        Some("INTEGER"),
                        Some("0"),
                        None,
                        Some("0"),
                        Some("0"),
                    ],
                    vec![
                        Some("main"),
                        Some("orders"),
                        Some("4"),
                        Some("note"),
                        Some("TEXT"),
                        Some("0"),
                        None,
                        Some("0"),
                        Some("0"),
                    ],
                    vec![
                        Some("main"),
                        Some("orders"),
                        Some("5"),
                        Some("doubled"),
                        Some("INTEGER"),
                        Some("0"),
                        None,
                        Some("0"),
                        Some("2"),
                    ],
                ],
            ),
        ),
        (
            MetadataQueryKind::Constraints,
            rs(
                &[
                    "schema_name",
                    "table_name",
                    "id",
                    "seq",
                    "table",
                    "from",
                    "to",
                    "on_update",
                    "on_delete",
                    "match",
                ],
                vec![
                    vec![
                        Some("main"),
                        Some("orders"),
                        Some("0"),
                        Some("0"),
                        Some("parent"),
                        Some("parent_id"),
                        Some("id"),
                        Some("NO ACTION"),
                        Some("CASCADE"),
                        Some("NONE"),
                    ],
                    vec![
                        Some("main"),
                        Some("orders"),
                        Some("1"),
                        Some("0"),
                        Some("parent"),
                        Some("alt_parent"),
                        Some("id"),
                        Some("SET NULL"),
                        Some("NO ACTION"),
                        Some("NONE"),
                    ],
                ],
            ),
        ),
        (
            MetadataQueryKind::IndexList,
            rs(
                &["schema_name", "table_name", "seq", "name", "unique", "origin", "partial"],
                vec![vec![
                    Some("main"),
                    Some("orders"),
                    Some("0"),
                    Some("idx_orders_total"),
                    Some("0"),
                    Some("c"),
                    Some("1"),
                ]],
            ),
        ),
        (
            MetadataQueryKind::IndexColumns,
            rs(
                &["schema_name", "index_name", "seqno", "cid", "name", "desc", "coll", "key"],
                vec![
                    vec![
                        Some("main"),
                        Some("idx_orders_total"),
                        Some("0"),
                        Some("3"),
                        Some("total"),
                        Some("1"),
                        Some("BINARY"),
                        Some("1"),
                    ],
                    vec![
                        Some("main"),
                        Some("idx_orders_total"),
                        Some("1"),
                        Some("-2"),
                        None,
                        Some("0"),
                        Some("BINARY"),
                        Some("1"),
                    ],
                ],
            ),
        ),
        (
            MetadataQueryKind::Indexes,
            rs(
                &["schema_name", "table_name", "name", "sql"],
                vec![vec![
                    Some("main"),
                    Some("orders"),
                    Some("idx_orders_total"),
                    Some("CREATE INDEX idx_orders_total ON orders(total DESC, lower(note)) WHERE total > 0"),
                ]],
            ),
        ),
        (
            MetadataQueryKind::Triggers,
            rs(
                &["schema_name", "table_name", "name", "sql"],
                vec![
                    vec![
                        Some("main"),
                        Some("orders"),
                        Some("trg_orders_ai"),
                        Some("CREATE TRIGGER trg_orders_ai AFTER INSERT ON orders BEGIN INSERT INTO logs VALUES(new.note); END"),
                    ],
                    vec![
                        Some("main"),
                        Some("orders"),
                        Some("trg_orders_bu"),
                        Some("CREATE TRIGGER trg_orders_bu BEFORE UPDATE OF note, total ON orders WHEN new.total > 0 BEGIN SELECT 1; END"),
                    ],
                    vec![
                        Some("main"),
                        Some("orders"),
                        Some("trg_orders_ad"),
                        Some("CREATE TRIGGER trg_orders_ad AFTER DELETE ON orders BEGIN SELECT 1; END"),
                    ],
                    vec![
                        Some("main"),
                        Some("v_orders"),
                        Some("trg_v_orders_ii"),
                        Some("CREATE TRIGGER trg_v_orders_ii INSTEAD OF INSERT ON v_orders BEGIN INSERT INTO orders(note) VALUES(new.note); END"),
                    ],
                ],
            ),
        ),
        (
            MetadataQueryKind::Statistics,
            rs(
                &["schema_name", "table_name", "tbl", "idx", "stat"],
                vec![vec![
                    Some("main"),
                    Some("orders"),
                    Some("orders"),
                    Some("idx_orders_total"),
                    Some("100 10 5"),
                ]],
            ),
        ),
        // --- Supplemental queries ---
        (
            MetadataQueryKind::CatalogObjects,
            rs(
                &[
                    "object_kind",
                    "schema_name",
                    "name",
                    "table_type",
                    "ncol",
                    "without_rowid",
                    "is_strict",
                ],
                vec![
                    vec![
                        Some("table_list"),
                        Some("main"),
                        Some("orders"),
                        Some("table"),
                        Some("6"),
                        Some("0"),
                        Some("0"),
                    ],
                    vec![
                        Some("table_list"),
                        Some("main"),
                        Some("strict_tbl"),
                        Some("table"),
                        Some("2"),
                        Some("1"),
                        Some("1"),
                    ],
                    vec![
                        Some("table_list"),
                        Some("main"),
                        Some("docs"),
                        Some("virtual"),
                        Some("1"),
                        Some("0"),
                        Some("0"),
                    ],
                    vec![
                        Some("table_list"),
                        Some("main"),
                        Some("docs_data"),
                        Some("shadow"),
                        Some("1"),
                        Some("0"),
                        Some("0"),
                    ],
                    vec![
                        Some("table_list"),
                        Some("temp"),
                        Some("tmp_notes"),
                        Some("table"),
                        Some("1"),
                        Some("0"),
                        Some("0"),
                    ],
                ],
            ),
        ),
        (
            MetadataQueryKind::CatalogObjects,
            rs(
                &["object_kind", "seq", "name", "file"],
                vec![
                    vec![Some("database_list"), Some("0"), Some("main"), Some("/tmp/app.db")],
                    vec![Some("database_list"), Some("1"), Some("temp"), Some("")],
                ],
            ),
        ),
        (
            MetadataQueryKind::CatalogObjects,
            rs(
                &["object_kind", "schema_name", "type", "name", "tbl_name", "sql"],
                vec![
                    vec![
                        Some("schema_object"),
                        Some("main"),
                        Some("table"),
                        Some("docs"),
                        Some("docs"),
                        Some("CREATE VIRTUAL TABLE docs USING fts5(body)"),
                    ],
                    vec![
                        Some("schema_object"),
                        Some("main"),
                        Some("index"),
                        Some("idx_orders_note"),
                        Some("orders"),
                        Some("CREATE UNIQUE INDEX idx_orders_note ON orders(note COLLATE NOCASE DESC) WHERE note IS NOT NULL"),
                    ],
                    vec![
                        Some("schema_object"),
                        Some("main"),
                        Some("trigger"),
                        Some("trg_extra"),
                        Some("orders"),
                        Some("CREATE TRIGGER trg_extra AFTER DELETE ON orders BEGIN SELECT 1; END"),
                    ],
                    vec![
                        Some("schema_object"),
                        Some("main"),
                        Some("table"),
                        Some("orders"),
                        Some("orders"),
                        Some(ORDERS_DDL),
                    ],
                    vec![
                        Some("schema_object"),
                        Some("main"),
                        Some("view"),
                        Some("v_orders"),
                        Some("v_orders"),
                        Some("CREATE VIEW v_orders(id, note) AS SELECT id, note FROM orders"),
                    ],
                ],
            ),
        ),
        (
            MetadataQueryKind::Collations,
            rs(
                &["object_kind", "seq", "name"],
                vec![
                    vec![Some("collation"), Some("0"), Some("BINARY")],
                    vec![Some("collation"), Some("1"), Some("NOCASE")],
                ],
            ),
        ),
        (
            MetadataQueryKind::Routines,
            rs(
                &["object_kind", "name", "builtin", "function_type", "encoding", "narg", "flags"],
                vec![
                    vec![
                        Some("function"),
                        Some("abs"),
                        Some("1"),
                        Some("s"),
                        Some("utf8"),
                        Some("1"),
                        Some("0"),
                    ],
                    vec![
                        Some("function"),
                        Some("total"),
                        Some("1"),
                        Some("w"),
                        Some("utf8"),
                        Some("1"),
                        Some("0"),
                    ],
                    vec![
                        Some("function"),
                        Some("custom_fn"),
                        Some("0"),
                        Some("s"),
                        Some("utf8"),
                        Some("-1"),
                        Some("2048"),
                    ],
                ],
            ),
        ),
        (
            MetadataQueryKind::CatalogObjects,
            rs(
                &["object_kind", "name"],
                vec![
                    vec![Some("module"), Some("fts5")],
                    vec![Some("module"), Some("pragma_table_list")],
                ],
            ),
        ),
        (
            MetadataQueryKind::CatalogObjects,
            rs(
                &["object_kind", "name"],
                vec![
                    vec![Some("pragma"), Some("query_only")],
                    vec![Some("pragma"), Some("foreign_keys")],
                ],
            ),
        ),
        (
            MetadataQueryKind::CatalogObjects,
            rs(
                &["object_kind", "compile_options"],
                vec![
                    vec![Some("compile_option"), Some("COMPILER=gcc-15.2.0")],
                    vec![Some("compile_option"), Some("ENABLE_FTS5")],
                ],
            ),
        ),
        (
            MetadataQueryKind::Statistics,
            rs(
                &["object_kind", "schema_name", "table_name", "tbl", "idx", "stat"],
                vec![vec![
                    Some("stat1"),
                    Some("main"),
                    Some("orders"),
                    Some("orders"),
                    Some("idx_orders_total"),
                    Some("100 10 5"),
                ]],
            ),
        ),
        (
            MetadataQueryKind::ExtendedStatistics,
            rs(
                &[
                    "object_kind",
                    "schema_name",
                    "tbl",
                    "idx",
                    "n_eq",
                    "n_lt",
                    "n_dlt",
                    "sample",
                ],
                vec![vec![
                    Some("stat4"),
                    Some("main"),
                    Some("orders"),
                    Some("idx_orders_total"),
                    Some("5"),
                    Some("10"),
                    Some("2"),
                    Some("DEADBEEF"),
                ]],
            ),
        ),
    ];

    let snapshot = decode_snapshot(Dialect::Sqlite, &results).expect("decode SQLite snapshot");
    assert_snapshot_namespaces(&snapshot);
    assert_eq!(snapshot.schemas.len(), 2);
    let main_schema = snapshot
        .schemas
        .iter()
        .find(|schema| schema.name == "main")
        .unwrap();
    assert!(matches!(
        &main_schema.dialect,
        Some(dendro_ir::meta::SchemaDialectAttrs::Sqlite(attrs))
            if attrs.file.as_deref() == Some("/tmp/app.db")
    ));
    assert_eq!(main_schema.options.get("sqlite.seq").map(String::as_str), Some("0"));
    let temp_schema = snapshot
        .schemas
        .iter()
        .find(|schema| schema.name == "temp")
        .unwrap();
    assert!(temp_schema.is_system);

    // Orders relation extended facets + DDL enrichment.
    let orders = find_rel(&snapshot, "main", "orders");
    assert_eq!(orders.relation.kind, RelationKind::Table);
    match &orders.relation.dialect {
        Some(dendro_ir::meta::RelationDialectAttrs::Sqlite(attrs)) => {
            assert!(attrs.sql.is_some());
            assert_eq!(attrs.without_rowid, Some(false));
            assert_eq!(attrs.strict, Some(false));
        }
        other => panic!("expected sqlite relation attrs, got {other:?}"),
    }
    assert_eq!(
        orders.options.get("sqlite.table_type").map(String::as_str),
        Some("table")
    );
    assert_eq!(orders.options.get("sqlite.ncol").map(String::as_str), Some("6"));
    assert!(orders.sources.iter().any(|s| s == "introspect:sqlite"));

    let note_col = orders
        .columns
        .iter()
        .find(|column| column.name == "note")
        .unwrap();
    assert_eq!(note_col.collation.as_deref(), Some("NOCASE"));
    let generated_col = orders
        .columns
        .iter()
        .find(|column| column.name == "doubled")
        .unwrap();
    assert!(generated_col.generated);
    assert!(generated_col
        .generation_expression
        .as_deref()
        .is_some_and(|expr| expr.contains("* 2")));
    assert_eq!(
        generated_col.extra.get("sqlite.generated_stored").map(String::as_str),
        Some("true")
    );

    let fk_parent = orders
        .constraints
        .iter()
        .find(|constraint| {
            matches!(constraint.kind, ConstraintKind::ForeignKey)
                && constraint
                    .referenced
                    .as_ref()
                    .is_some_and(|fk| fk.columns == vec!["parent_id".to_string()])
        })
        .expect("parent_id FK");
    assert!(fk_parent.deferrable);
    assert!(fk_parent.initially_deferred);
    let fk_parent_ref = fk_parent.referenced.as_ref().unwrap();
    assert!(fk_parent_ref.deferrable);
    assert!(fk_parent_ref.initially_deferred);
    assert_eq!(
        fk_parent_ref.on_delete,
        dendro_ir::meta::ReferentialAction::Cascade
    );
    assert_eq!(fk_parent_ref.match_type.as_deref(), Some("NONE"));

    let fk_alt = orders
        .constraints
        .iter()
        .find(|constraint| {
            matches!(constraint.kind, ConstraintKind::ForeignKey)
                && constraint
                    .referenced
                    .as_ref()
                    .is_some_and(|fk| fk.columns == vec!["alt_parent".to_string()])
        })
        .expect("alt_parent FK");
    assert_eq!(fk_alt.name.as_deref(), Some("fk_alt"));
    assert!(!fk_alt.deferrable);
    let fk_alt_ref = fk_alt.referenced.as_ref().unwrap();
    assert_eq!(
        fk_alt_ref.on_update,
        dendro_ir::meta::ReferentialAction::SetNull
    );
    assert_eq!(fk_alt_ref.match_type.as_deref(), Some("FULL"));
    assert_eq!(fk_alt_ref.name.as_deref(), Some("fk_alt"));

    let check = orders
        .constraints
        .iter()
        .find(|constraint| {
            matches!(constraint.kind, ConstraintKind::Check)
                && constraint
                    .expression
                    .as_deref()
                    .is_some_and(|expr| expr.contains("total >= 0"))
        })
        .expect("check constraint");
    assert_eq!(
        check.options.get("sqlite.on_conflict").map(String::as_str),
        Some("FAIL")
    );
    assert_eq!(check.name.as_deref(), Some("ck_total"));

    // Indexes: core index + index created from schema_object DDL.
    let idx_total = orders
        .indexes
        .iter()
        .find(|index| index.name == "idx_orders_total")
        .unwrap();
    assert_eq!(idx_total.columns.len(), 2);
    assert_eq!(idx_total.columns[0].column.as_deref(), Some("total"));
    assert_eq!(idx_total.columns[0].order, dendro_ir::meta::SortOrder::Desc);
    assert_eq!(
        idx_total.columns[1].expression.as_deref(),
        Some("lower(note)")
    );
    assert_eq!(idx_total.predicate.as_deref(), Some("total > 0"));
    match &idx_total.dialect {
        Some(dendro_ir::meta::IndexDialectAttrs::Sqlite(attrs)) => {
            assert_eq!(attrs.partial, Some(true));
        }
        other => panic!("expected sqlite index attrs, got {other:?}"),
    }

    let idx_note = orders
        .indexes
        .iter()
        .find(|index| index.name == "idx_orders_note")
        .expect("index decoded from schema_object DDL");
    assert!(idx_note.unique);
    assert!(idx_note
        .predicate
        .as_deref()
        .is_some_and(|predicate| predicate.contains("note")
            && (predicate.to_ascii_uppercase().contains("NOT NULL")
                || predicate.to_ascii_uppercase().contains("NOTNULL"))));
    assert_eq!(idx_note.columns.len(), 1);
    assert_eq!(idx_note.columns[0].column.as_deref(), Some("note"));
    assert_eq!(idx_note.columns[0].order, dendro_ir::meta::SortOrder::Desc);

    // Triggers: timing/events/update-of populated from DDL.
    let ai = orders
        .triggers
        .iter()
        .find(|trigger| trigger.name == "trg_orders_ai")
        .unwrap();
    assert_eq!(ai.timing.as_deref(), Some("AFTER"));
    assert_eq!(ai.events, vec!["INSERT".to_string()]);
    assert_eq!(ai.enabled, Some(true));
    assert!(matches!(
        ai.dialect,
        Some(dendro_ir::meta::TriggerDialectAttrs::Sqlite(_))
    ));
    let bu = orders
        .triggers
        .iter()
        .find(|trigger| trigger.name == "trg_orders_bu")
        .unwrap();
    assert_eq!(bu.timing.as_deref(), Some("BEFORE"));
    assert_eq!(bu.events, vec!["UPDATE".to_string()]);
    assert_eq!(
        bu.options.get("sqlite.update_of").map(String::as_str),
        Some("note,total")
    );
    assert!(bu
        .options
        .get("sqlite.when")
        .is_some_and(|when| when.contains("new.total")));
    let ad = orders
        .triggers
        .iter()
        .find(|trigger| trigger.name == "trg_orders_ad")
        .unwrap();
    assert_eq!(ad.timing.as_deref(), Some("AFTER"));
    assert_eq!(ad.events, vec!["DELETE".to_string()]);
    let extra = orders
        .triggers
        .iter()
        .find(|trigger| trigger.name == "trg_extra")
        .unwrap();
    assert_eq!(extra.events, vec!["DELETE".to_string()]);

    // View enrichment.
    let view = find_rel(&snapshot, "main", "v_orders");
    assert_eq!(view.relation.kind, RelationKind::View);
    assert!(view
        .relation
        .view_definition
        .as_deref()
        .is_some_and(|sql| sql.contains("SELECT id, note")));
    assert_eq!(
        view.options.get("sqlite.view_columns").map(String::as_str),
        Some("id,note")
    );
    let view_trigger = view
        .triggers
        .iter()
        .find(|trigger| trigger.name == "trg_v_orders_ii")
        .unwrap();
    assert_eq!(view_trigger.timing.as_deref(), Some("INSTEAD OF"));
    assert_eq!(view_trigger.events, vec!["INSERT".to_string()]);

    // table_list relation facets.
    let strict_tbl = find_rel(&snapshot, "main", "strict_tbl");
    match &strict_tbl.relation.dialect {
        Some(dendro_ir::meta::RelationDialectAttrs::Sqlite(attrs)) => {
            assert_eq!(attrs.without_rowid, Some(true));
            assert_eq!(attrs.strict, Some(true));
        }
        other => panic!("expected sqlite relation attrs, got {other:?}"),
    }
    let docs = find_rel(&snapshot, "main", "docs");
    assert_eq!(docs.relation.kind, RelationKind::VirtualTable);
    let docs_data = find_rel(&snapshot, "main", "docs_data");
    assert_eq!(
        docs_data.relation.kind,
        RelationKind::Other {
            raw: "shadow".into()
        }
    );
    let tmp_notes = find_rel(&snapshot, "temp", "tmp_notes");
    assert_eq!(tmp_notes.relation.kind, RelationKind::TemporaryTable);

    // Catalog objects.
    let kinds: Vec<&str> = snapshot
        .catalog_objects
        .iter()
        .map(|object| object.kind.as_str())
        .collect();
    for expected in [
        "collation",
        "function",
        "module",
        "pragma",
        "pragma_list",
        "compile_option",
        "compile_options",
        "virtual_table",
        "shadow_table",
        "sqlite_stat1",
        "sqlite_stat4",
        "database",
    ] {
        assert!(
            kinds.contains(&expected),
            "missing catalog object kind {expected}; got {kinds:?}"
        );
    }
    let collation = snapshot
        .catalog_objects
        .iter()
        .find(|object| object.kind == "collation" && object.name.name == "NOCASE")
        .unwrap();
    assert_eq!(
        collation.attributes.get("sqlite.seq").and_then(|v| v.as_i64()),
        Some(1)
    );
    let function = snapshot
        .catalog_objects
        .iter()
        .find(|object| object.kind == "function" && object.name.name == "abs")
        .unwrap();
    assert_eq!(
        function.attributes.get("sqlite.builtin").and_then(|v| v.as_bool()),
        Some(true)
    );
    let virtual_table = snapshot
        .catalog_objects
        .iter()
        .find(|object| object.kind == "virtual_table" && object.name.name == "docs")
        .unwrap();
    assert_eq!(
        virtual_table
            .attributes
            .get("sqlite.module")
            .and_then(|v| v.as_text()),
        Some("fts5")
    );
    let stat1_obj = snapshot
        .catalog_objects
        .iter()
        .find(|object| object.kind == "sqlite_stat1" && object.name.name == "orders")
        .unwrap();
    assert_eq!(
        stat1_obj.attributes.get("sqlite.stat").and_then(|v| v.as_text()),
        Some("100 10 5")
    );
    let pragma_list = snapshot
        .catalog_objects
        .iter()
        .find(|object| object.kind == "pragma_list")
        .unwrap();
    assert_eq!(
        pragma_list
            .attributes
            .get("sqlite.count")
            .and_then(|v| v.as_i64()),
        Some(2)
    );
    let compile_options = snapshot
        .catalog_objects
        .iter()
        .find(|object| object.kind == "compile_options")
        .unwrap();
    assert_eq!(
        compile_options
            .attributes
            .get("sqlite.count")
            .and_then(|v| v.as_i64()),
        Some(2)
    );
    let compile_opt = snapshot
        .catalog_objects
        .iter()
        .find(|object| object.kind == "compile_option" && object.name.name == "COMPILER")
        .unwrap();
    assert_eq!(
        compile_opt.attributes.get("sqlite.value").and_then(|v| v.as_text()),
        Some("gcc-15.2.0")
    );

    // Dialect attributes.
    let table_list_obj = snapshot
        .dialect_attributes
        .iter()
        .find(|object| object.kind == "table_list" && object.name.name == "orders")
        .unwrap();
    assert_eq!(
        table_list_obj
            .attributes
            .get("sqlite.wr")
            .and_then(|v| v.as_bool()),
        Some(false)
    );
    assert_eq!(
        table_list_obj
            .attributes
            .get("sqlite.strict")
            .and_then(|v| v.as_bool()),
        Some(false)
    );
    assert_eq!(
        table_list_obj
            .attributes
            .get("sqlite.ncol")
            .and_then(|v| v.as_i64()),
        Some(6)
    );
    let database_obj = snapshot
        .dialect_attributes
        .iter()
        .find(|object| object.kind == "database_list" && object.name.name == "main")
        .unwrap();
    assert_eq!(
        database_obj
            .attributes
            .get("sqlite.seq")
            .and_then(|v| v.as_i64()),
        Some(0)
    );
    assert_eq!(
        database_obj
            .attributes
            .get("sqlite.file")
            .and_then(|v| v.as_text()),
        Some("/tmp/app.db")
    );

    // Routines + extended statistics.
    let abs = snapshot
        .routines
        .iter()
        .find(|routine| routine.name.name == "abs")
        .unwrap();
    assert_eq!(abs.kind, RoutineKind::Function);
    assert_eq!(abs.language.as_deref(), Some("sqlite"));
    assert_eq!(
        abs.dialect_attrs.get("sqlite.narg").and_then(|v| v.as_i64()),
        Some(1)
    );
    let total = snapshot
        .routines
        .iter()
        .find(|routine| routine.name.name == "total")
        .unwrap();
    assert_eq!(total.kind, RoutineKind::Window);
    assert_eq!(snapshot.extended_statistics.len(), 1);
    assert_eq!(snapshot.extended_statistics[0].relation.name, "orders");
    assert_eq!(
        snapshot.extended_statistics[0]
            .dialect_attrs
            .get("sqlite.sample")
            .and_then(|v| v.as_text()),
        Some("DEADBEEF")
    );

    // Statistics deduplicated (core + supplemental stat1 row).
    let stats = orders.statistics.as_ref().expect("orders statistics");
    assert_eq!(stats.row_count, Some(100));
    match &stats.dialect {
        Some(dendro_ir::meta::RelationStatisticsDialectAttrs::Sqlite(attrs)) => {
            assert_eq!(attrs.sqlite_stat1.len(), 1);
            assert_eq!(attrs.sqlite_stat1[0].index.as_deref(), Some("idx_orders_total"));
        }
        other => panic!("expected sqlite stats attrs, got {other:?}"),
    }
    assert!(snapshot.sources.iter().any(|s| s == "supplemental:sqlite"));
}

#[test]
fn sqlite_supplemental_decode_works_standalone_and_tolerates_missing_surfaces() {
    let mut snapshot = MetadataSnapshot::new(Dialect::Sqlite);
    let results = vec![
        (
            MetadataQueryKind::CatalogObjects,
            rs(
                &[
                    "object_kind",
                    "schema_name",
                    "name",
                    "table_type",
                    "ncol",
                    "without_rowid",
                    "is_strict",
                ],
                vec![
                    vec![
                        Some("table_list"),
                        Some("main"),
                        Some("child"),
                        Some("table"),
                        Some("2"),
                        Some("0"),
                        Some("0"),
                    ],
                    vec![
                        Some("table_list"),
                        Some("main"),
                        Some("parent"),
                        Some("table"),
                        Some("1"),
                        Some("0"),
                        Some("0"),
                    ],
                ],
            ),
        ),
        (
            MetadataQueryKind::CatalogObjects,
            rs(
                &["object_kind", "seq", "name", "file"],
                vec![vec![Some("database_list"), Some("0"), Some("main"), None]],
            ),
        ),
        (
            MetadataQueryKind::CatalogObjects,
            rs(
                &["object_kind", "schema_name", "type", "name", "tbl_name", "sql"],
                vec![
                    vec![
                        Some("schema_object"),
                        Some("main"),
                        Some("table"),
                        Some("child"),
                        Some("child"),
                        Some("CREATE TABLE child(id INTEGER PRIMARY KEY, pid INTEGER REFERENCES parent(id) DEFERRABLE INITIALLY DEFERRED, name TEXT UNIQUE)"),
                    ],
                    vec![
                        Some("schema_object"),
                        Some("main"),
                        Some("index"),
                        Some("idx_child_name"),
                        Some("child"),
                        Some("CREATE INDEX idx_child_name ON child(name DESC) WHERE name IS NOT NULL"),
                    ],
                    vec![
                        Some("schema_object"),
                        Some("main"),
                        Some("trigger"),
                        Some("trg_child_ai"),
                        Some("child"),
                        Some("CREATE TRIGGER trg_child_ai AFTER INSERT ON child BEGIN SELECT 1; END"),
                    ],
                ],
            ),
        ),
        (
            MetadataQueryKind::CatalogObjects,
            // Malformed/missing object_kind rows must be ignored.
            rs(
                &["seq", "name", "file"],
                vec![vec![Some("0"), Some("main"), Some("")]],
            ),
        ),
        (
            MetadataQueryKind::Statistics,
            // Malformed statistics row without stat must be ignored.
            rs(
                &["schema_name", "table_name", "tbl", "idx"],
                vec![vec![Some("main"), Some("child"), Some("child"), None]],
            ),
        ),
    ];
    decode_supplemental(Dialect::Sqlite, &mut snapshot, &results).expect("standalone decode");

    let child = find_rel(&snapshot, "main", "child");
    let attrs = match &child.relation.dialect {
        Some(dendro_ir::meta::RelationDialectAttrs::Sqlite(attrs)) => attrs,
        other => panic!("expected sqlite relation attrs, got {other:?}"),
    };
    assert!(attrs.sql.is_some());
    assert_eq!(attrs.without_rowid, Some(false));
    let fk = child
        .constraints
        .iter()
        .find(|constraint| matches!(constraint.kind, ConstraintKind::ForeignKey))
        .expect("FK added from DDL");
    assert!(fk.deferrable);
    assert!(fk.initially_deferred);
    assert!(child
        .constraints
        .iter()
        .any(|constraint| matches!(constraint.kind, ConstraintKind::Unique)));
    assert!(child
        .constraints
        .iter()
        .any(|constraint| matches!(constraint.kind, ConstraintKind::PrimaryKey)));

    let index = child
        .indexes
        .iter()
        .find(|index| index.name == "idx_child_name")
        .expect("index decoded from DDL");
    assert!(index
        .predicate
        .as_deref()
        .is_some_and(|predicate| predicate.contains("name")
            && (predicate.to_ascii_uppercase().contains("NOT NULL")
                || predicate.to_ascii_uppercase().contains("NOTNULL"))));
    assert_eq!(index.columns[0].column.as_deref(), Some("name"));
    assert_eq!(index.columns[0].order, dendro_ir::meta::SortOrder::Desc);

    let trigger = child
        .triggers
        .iter()
        .find(|trigger| trigger.name == "trg_child_ai")
        .expect("trigger decoded");
    assert_eq!(trigger.timing.as_deref(), Some("AFTER"));
    assert_eq!(trigger.events, vec!["INSERT".to_string()]);
    assert_eq!(trigger.enabled, Some(true));
    assert!(matches!(
        trigger.dialect,
        Some(dendro_ir::meta::TriggerDialectAttrs::Sqlite(_))
    ));

    let schema = snapshot
        .schemas
        .iter()
        .find(|schema| schema.name == "main")
        .unwrap();
    assert!(matches!(
        &schema.dialect,
        Some(dendro_ir::meta::SchemaDialectAttrs::Sqlite(_))
    ));
    assert_eq!(snapshot.sources, vec!["supplemental:sqlite".to_string()]);
    assert_snapshot_namespaces(&snapshot);
}

// ---------------------------------------------------------------------------
// Observability synthetic tests
// ---------------------------------------------------------------------------

#[test]
fn sqlite_observability_query_plan_and_decode() {
    let request = IntrospectRequest::new(Dialect::Sqlite);
    let queries = observability_queries(&request);
    assert!(!queries.is_empty());
    let server_info = queries
        .iter()
        .find(|query| query.kind == MetadataQueryKind::ServerInfo)
        .expect("ServerInfo query");
    assert!(!server_info.optional);
    assert!(server_info.sql.contains("sqlite_version()"));
    assert!(server_info.sql.contains("sqlite_source_id()"));
    assert!(server_info.sql.contains("AS version"));
    assert!(server_info.sql.contains("AS source_id"));

    let settings: Vec<&MetadataQuery> = queries
        .iter()
        .filter(|query| query.kind == MetadataQueryKind::Settings)
        .collect();
    assert!(settings.len() >= 10, "expected scalar settings queries");
    assert!(settings.iter().all(|query| query.optional));
    let settings_sql = settings
        .iter()
        .map(|query| query.sql.as_str())
        .collect::<Vec<_>>()
        .join("\n");
    for needle in [
        "pragma_query_only",
        "pragma_foreign_keys",
        "pragma_journal_mode",
        "pragma_synchronous",
        "pragma_cache_size",
        "pragma_automatic_index",
        "pragma_legacy_alter_table",
        "pragma_recursive_triggers",
        "pragma_temp_store",
        "pragma_secure_delete",
        "pragma_busy_timeout",
        "pragma_encoding",
    ] {
        assert!(settings_sql.contains(needle), "missing setting {needle}:\n{settings_sql}");
    }
    assert!(!settings_sql.contains("case_sensitive_like"));
    for disallowed in [
        MetadataQueryKind::RelationObservations,
        MetadataQueryKind::IndexObservations,
        MetadataQueryKind::QueryObservations,
        MetadataQueryKind::Sessions,
        MetadataQueryKind::Locks,
        MetadataQueryKind::ServerStatus,
    ] {
        assert!(
            !queries.iter().any(|query| query.kind == disallowed),
            "SQLite must not emit fabricated runtime query {disallowed:?}"
        );
    }

    let results = vec![
        (
            MetadataQueryKind::ServerInfo,
            rs(
                &["version", "source_id"],
                vec![vec![Some("3.46.1"), Some("2024-08-13 source")]],
            ),
        ),
        (
            MetadataQueryKind::Settings,
            rs(
                &["name", "value"],
                vec![
                    vec![Some("query_only"), Some("0")],
                    vec![Some("foreign_keys"), Some("1")],
                    vec![Some("journal_mode"), Some("wal")],
                    vec![Some("busy_timeout"), Some("5000")],
                    vec![Some("sqlite.cache_size"), Some("-2000")],
                ],
            ),
        ),
        (
            MetadataQueryKind::Settings,
            // Single-column fallback shape (`SELECT * FROM pragma_temp_store`).
            rs(&["temp_store"], vec![vec![Some("2")]]),
        ),
    ];
    let obs = decode_observability(Dialect::Sqlite, &results).expect("decode observability");
    let capabilities = obs.capabilities();
    assert_eq!(capabilities.server_version.as_deref(), Some("3.46.1"));
    assert!(capabilities.server_settings);
    assert!(!capabilities.execution_profiles);
    assert!(!capabilities.query_feedback);
    assert!(!capabilities.runtime_relation_stats);
    assert!(!capabilities.runtime_index_stats);
    assert!(!capabilities.explain_estimates);
    assert!(!capabilities.explain_analyze);
    assert!(!capabilities.sessions_activity);
    assert!(!capabilities.locks);
    assert!(!capabilities.server_status);
    assert!(!capabilities.statement_stats);

    let settings_map = obs.settings();
    assert_eq!(settings_map.get("sqlite.query_only").map(String::as_str), Some("0"));
    assert_eq!(settings_map.get("sqlite.foreign_keys").map(String::as_str), Some("1"));
    assert_eq!(settings_map.get("sqlite.journal_mode").map(String::as_str), Some("wal"));
    assert_eq!(settings_map.get("sqlite.busy_timeout").map(String::as_str), Some("5000"));
    assert_eq!(settings_map.get("sqlite.cache_size").map(String::as_str), Some("-2000"));
    assert_eq!(settings_map.get("sqlite.temp_store").map(String::as_str), Some("2"));
    assert!(settings_map.keys().all(|key| key.starts_with("sqlite.")));
    assert_eq!(
        obs.server_status().get("sqlite.source_id").map(String::as_str),
        Some("2024-08-13 source")
    );
    assert!(obs.relations().is_empty());
    assert!(obs.indexes().is_empty());
    assert!(obs.query_observations().is_empty());
    assert!(obs.sessions().is_empty());
    assert!(obs.locks().is_empty());

    let empty = decode_observability(Dialect::Sqlite, &[]).expect("empty observability");
    assert!(empty.capabilities().server_settings);
    assert!(empty.capabilities().server_version.is_none());
}

#[test]
fn sqlite_collect_observability_skips_failed_optional_settings() {
    let request = IntrospectRequest::new(Dialect::Sqlite);
    let mut executed = Vec::new();
    let mut executor = |query: &MetadataQuery| -> Result<MetadataResultSet, MetaError> {
        executed.push(query.kind);
        match query.kind {
            MetadataQueryKind::ServerInfo => Ok(rs(
                &["version", "source_id"],
                vec![vec![Some("3.50.4"), Some("source-350")]],
            )),
            MetadataQueryKind::Settings => {
                if query.sql.contains("pragma_synchronous") {
                    Err(MetaError::new("simulated missing pragma"))
                } else if query.sql.contains("pragma_query_only") {
                    Ok(rs(
                        &["name", "value"],
                        vec![vec![Some("query_only"), Some("0")]],
                    ))
                } else if query.sql.contains("pragma_foreign_keys") {
                    Ok(rs(
                        &["name", "value"],
                        vec![vec![Some("foreign_keys"), Some("1")]],
                    ))
                } else if query.sql.contains("pragma_busy_timeout") {
                    Ok(rs(
                        &["name", "value"],
                        vec![vec![Some("busy_timeout"), Some("5000")]],
                    ))
                } else {
                    Err(MetaError::new("other optional setting unavailable"))
                }
            }
            other => Err(MetaError::new(format!("unexpected kind {other:?}"))),
        }
    };
    let obs = collect_observability(&mut executor, &request).expect("collect observability");
    assert!(executed.contains(&MetadataQueryKind::ServerInfo));
    assert!(executed.iter().filter(|kind| **kind == MetadataQueryKind::Settings).count() >= 10);
    assert_eq!(obs.capabilities().server_version.as_deref(), Some("3.50.4"));
    assert_eq!(obs.settings().get("sqlite.query_only").map(String::as_str), Some("0"));
    assert_eq!(obs.settings().get("sqlite.foreign_keys").map(String::as_str), Some("1"));
    assert_eq!(obs.settings().get("sqlite.busy_timeout").map(String::as_str), Some("5000"));
    assert!(!obs.settings().contains_key("sqlite.synchronous"));

    // Non-optional ServerInfo failure must surface as an error.
    let mut failing = |query: &MetadataQuery| -> Result<MetadataResultSet, MetaError> {
        match query.kind {
            MetadataQueryKind::ServerInfo => Err(MetaError::new("no sqlite")),
            _ => Err(MetaError::new("optional")),
        }
    };
    assert!(collect_observability(&mut failing, &request).is_err());
}

// ---------------------------------------------------------------------------
// Live oracle test (sqlite3 CLI subprocess)
// ---------------------------------------------------------------------------

const CACHED_SQLITE: &str = "/home/nzinfo/.cache/sqlite-tools-3500400/sqlite3";

fn can_run_sqlite(bin: &str) -> bool {
    Command::new(bin)
        .arg("-version")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .map(|out| out.status.success())
        .unwrap_or(false)
}

fn sqlite_oracle_bin() -> Option<String> {
    if let Ok(env_bin) = std::env::var("SQLITE_BIN") {
        let bin = env_bin.trim();
        if !bin.is_empty() && can_run_sqlite(bin) {
            return Some(bin.to_string());
        }
    }
    if std::path::Path::new(CACHED_SQLITE).is_file() && can_run_sqlite(CACHED_SQLITE) {
        return Some(CACHED_SQLITE.to_string());
    }
    if can_run_sqlite("sqlite3") {
        return Some("sqlite3".to_string());
    }
    None
}

fn run_sqlite_input(bin: &str, db_path: &str, script: &str) -> Result<String, String> {
    let mut child = Command::new(bin)
        .args(["-batch", "-bail", "-csv", db_path])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|err| format!("spawn {bin}: {err}"))?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(script.as_bytes())
            .map_err(|err| format!("write stdin: {err}"))?;
    }
    let output = child
        .wait_with_output()
        .map_err(|err| format!("wait {bin}: {err}"))?;
    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    } else {
        Err(format!(
            "sqlite3 exited with {:?}\nstdout: {}\nstderr: {}",
            output.status.code(),
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        ))
    }
}

fn finish_csv_field(field: &mut String, quoted: &mut bool) -> Option<String> {
    let value = std::mem::take(field);
    let was_quoted = std::mem::replace(quoted, false);
    if was_quoted {
        Some(value)
    } else if value.is_empty() {
        None
    } else {
        Some(value)
    }
}

fn parse_csv(input: &str) -> Vec<Vec<Option<String>>> {
    let mut rows: Vec<Vec<Option<String>>> = Vec::new();
    let mut row: Vec<Option<String>> = Vec::new();
    let mut field = String::new();
    let mut in_quotes = false;
    let mut quoted = false;
    let mut chars = input.chars().peekable();
    while let Some(c) = chars.next() {
        if in_quotes {
            if c == '"' {
                if chars.peek() == Some(&'"') {
                    field.push('"');
                    chars.next();
                } else {
                    in_quotes = false;
                }
            } else {
                field.push(c);
            }
            continue;
        }
        match c {
            '"' if field.is_empty() && !quoted => {
                in_quotes = true;
                quoted = true;
            }
            ',' => {
                row.push(finish_csv_field(&mut field, &mut quoted));
            }
            '\r' => {
                if chars.peek() == Some(&'\n') {
                    chars.next();
                }
                row.push(finish_csv_field(&mut field, &mut quoted));
                rows.push(std::mem::take(&mut row));
            }
            '\n' => {
                row.push(finish_csv_field(&mut field, &mut quoted));
                rows.push(std::mem::take(&mut row));
            }
            _ => field.push(c),
        }
    }
    if !field.is_empty() || quoted || !row.is_empty() {
        row.push(finish_csv_field(&mut field, &mut quoted));
        rows.push(row);
    }
    rows
}

fn parse_csv_result(output: &str) -> MetadataResultSet {
    let rows = parse_csv(output);
    if rows.is_empty() {
        return MetadataResultSet::empty();
    }
    let mut rows = rows.into_iter();
    let header = rows.next().unwrap_or_default();
    let columns: Vec<String> = header
        .into_iter()
        .map(|column| column.unwrap_or_default())
        .collect();
    let width = columns.len();
    let data_rows: Vec<Vec<Option<String>>> = rows
        .map(|mut row| {
            row.resize(width, None);
            row
        })
        .collect();
    MetadataResultSet::from_rows(columns, data_rows)
}

struct CliExecutor {
    bin: String,
    db_path: String,
    executed: Vec<(MetadataQueryKind, String)>,
}

impl CliExecutor {
    fn new(bin: String, db_path: String) -> Self {
        Self {
            bin,
            db_path,
            executed: Vec::new(),
        }
    }

    fn run(&mut self, query: &MetadataQuery) -> Result<MetadataResultSet, MetaError> {
        self.executed.push((query.kind, query.sql.clone()));
        let mut script = String::from(".headers on\n.mode csv\n");
        let trimmed = query.sql.trim();
        script.push_str(trimmed.trim_end_matches(';'));
        script.push_str(";\n");
        let output = run_sqlite_input(&self.bin, &self.db_path, &script)
            .map_err(MetaError::new)?;
        Ok(parse_csv_result(&output))
    }
}

impl MetadataExecutor for CliExecutor {
    fn query_metadata(&mut self, query: &MetadataQuery) -> Result<MetadataResultSet, MetaError> {
        self.run(query)
    }
}

struct TempDb {
    path: String,
}

impl TempDb {
    fn new() -> Self {
        let mut path = std::env::temp_dir();
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|duration| duration.as_nanos())
            .unwrap_or(0);
        path.push(format!(
            "dendro-sqlite-coverage-{}-{nanos}.db",
            std::process::id()
        ));
        Self {
            path: path.to_string_lossy().into_owned(),
        }
    }
}

impl Drop for TempDb {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
        for suffix in ["-journal", "-wal", "-shm"] {
            let _ = std::fs::remove_file(format!("{}{suffix}", self.path));
        }
    }
}

const LIVE_SCHEMA: &str = r#"
PRAGMA foreign_keys = ON;
CREATE TABLE parent(id INTEGER PRIMARY KEY, code TEXT UNIQUE);
CREATE TABLE orders(
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    parent_id INTEGER REFERENCES parent(id) ON DELETE CASCADE DEFERRABLE INITIALLY DEFERRED,
    alt_parent INTEGER,
    code TEXT NOT NULL COLLATE NOCASE,
    qty INTEGER DEFAULT 1 CHECK(qty > 0),
    price REAL,
    total REAL GENERATED ALWAYS AS (qty * price) STORED,
    double_qty INTEGER AS (qty * 2) VIRTUAL,
    CONSTRAINT uq_orders_code UNIQUE(code),
    CONSTRAINT fk_alt FOREIGN KEY(alt_parent) REFERENCES parent(id) ON UPDATE SET NULL MATCH FULL
);
CREATE TABLE logs(msg TEXT);
CREATE TABLE kv(k TEXT PRIMARY KEY, v BLOB) WITHOUT ROWID;
CREATE TABLE strict_t(id INT PRIMARY KEY, name TEXT NOT NULL, score INT CHECK(score >= 0)) STRICT;
CREATE INDEX idx_orders_code ON orders(code COLLATE NOCASE DESC) WHERE code IS NOT NULL;
CREATE INDEX idx_orders_expr ON orders(lower(code));
CREATE VIEW v_orders AS SELECT id, code, total FROM orders;
CREATE TRIGGER trg_orders_ai AFTER INSERT ON orders BEGIN INSERT INTO logs VALUES(new.code); END;
CREATE TRIGGER trg_orders_bu BEFORE UPDATE OF code, qty ON orders WHEN new.qty > 0 BEGIN SELECT 1; END;
CREATE TRIGGER trg_orders_ad AFTER DELETE ON orders BEGIN DELETE FROM logs WHERE msg = old.code; END;
CREATE TRIGGER trg_v_orders_ii INSTEAD OF INSERT ON v_orders BEGIN INSERT INTO orders(code) VALUES(new.code); END;
INSERT INTO parent(id, code) VALUES (1, 'p1'), (2, 'p2');
INSERT INTO orders(parent_id, alt_parent, code, qty, price) VALUES (1, 2, 'a', 2, 3.5), (2, 1, 'b', 1, 10.0);
INSERT INTO logs VALUES ('seed');
ANALYZE;
"#;

#[test]
fn sqlite_live_oracle_introspection_and_observability() {
    let Some(bin) = sqlite_oracle_bin() else {
        eprintln!("sqlite3 CLI not available (SQLITE_BIN/cached/PATH); skipping live SQLite oracle test");
        return;
    };
    let db = TempDb::new();
    if let Err(err) = run_sqlite_input(&bin, &db.path, LIVE_SCHEMA) {
        panic!("failed to prepare live SQLite schema: {err}");
    }

    // Feature-detect FTS5 through compile_options (cached CLI has it, other
    // builds may not).
    let compile_output = run_sqlite_input(
        &bin,
        &db.path,
        "PRAGMA compile_options;\n",
    )
    .unwrap_or_default();
    let has_fts5 = compile_output.contains("ENABLE_FTS5");
    if has_fts5 {
        if let Err(err) = run_sqlite_input(
            &bin,
            &db.path,
            "CREATE VIRTUAL TABLE docs USING fts5(body);\nANALYZE;\n",
        ) {
            panic!("FTS5 reported but CREATE VIRTUAL TABLE failed: {err}");
        }
    }

    let request = IntrospectRequest::new(Dialect::Sqlite);
    let mut executor = CliExecutor::new(bin.clone(), db.path.clone());
    let snapshot = introspect(&mut executor, &request).expect("live introspect");

    assert_snapshot_namespaces(&snapshot);
    assert!(
        executor
            .executed
            .iter()
            .any(|(kind, sql)| *kind == MetadataQueryKind::CatalogObjects
                && sql.contains("pragma_table_list")),
        "supplemental table_list query should be executed by introspect"
    );

    assert!(snapshot.schemas.iter().any(|schema| schema.name == "main"));
    let main_schema = snapshot
        .schemas
        .iter()
        .find(|schema| schema.name == "main")
        .unwrap();
    assert!(matches!(
        &main_schema.dialect,
        Some(dendro_ir::meta::SchemaDialectAttrs::Sqlite(attrs))
            if attrs.file.as_deref().is_some_and(|file| file.ends_with(".db"))
    ));
    assert!(main_schema.options.contains_key("sqlite.seq"));

    let orders = find_rel(&snapshot, "main", "orders");
    match &orders.relation.dialect {
        Some(dendro_ir::meta::RelationDialectAttrs::Sqlite(attrs)) => {
            assert!(attrs.sql.as_deref().is_some_and(|sql| sql.contains("CREATE TABLE orders")));
            assert_eq!(attrs.without_rowid, Some(false));
            assert_eq!(attrs.strict, Some(false));
        }
        other => panic!("expected sqlite relation attrs, got {other:?}"),
    }
    assert_eq!(
        orders.options.get("sqlite.table_type").map(String::as_str),
        Some("table")
    );
    assert_eq!(orders.options.get("sqlite.ncol").map(String::as_str), Some("8"));

    let code_col = orders
        .columns
        .iter()
        .find(|column| column.name == "code")
        .unwrap();
    assert_eq!(code_col.collation.as_deref(), Some("NOCASE"));
    let total_col = orders
        .columns
        .iter()
        .find(|column| column.name == "total")
        .unwrap();
    assert!(total_col.generated);
    assert!(total_col
        .generation_expression
        .as_deref()
        .is_some_and(|expr| expr.contains("qty") && expr.contains("price")));
    assert_eq!(
        total_col.extra.get("sqlite.generated_stored").map(String::as_str),
        Some("true")
    );
    let double_col = orders
        .columns
        .iter()
        .find(|column| column.name == "double_qty")
        .unwrap();
    assert!(double_col.generated);
    assert_eq!(
        double_col.extra.get("sqlite.generated_stored").map(String::as_str),
        Some("false")
    );

    // PK, unique, check and FKs.
    assert_eq!(orders.primary_key(), vec!["id".to_string()]);
    assert!(orders.constraints.iter().any(|constraint| {
        matches!(constraint.kind, ConstraintKind::Unique)
            && constraint.columns == vec!["code".to_string()]
    }));
    assert!(orders.constraints.iter().any(|constraint| {
        matches!(constraint.kind, ConstraintKind::Check)
            && constraint
                .expression
                .as_deref()
                .is_some_and(|expr| expr.contains("qty > 0"))
    }));
    let fk_parent = orders
        .constraints
        .iter()
        .find(|constraint| {
            matches!(constraint.kind, ConstraintKind::ForeignKey)
                && constraint
                    .referenced
                    .as_ref()
                    .is_some_and(|fk| fk.columns == vec!["parent_id".to_string()])
        })
        .expect("parent_id FK");
    assert!(fk_parent.deferrable);
    assert!(fk_parent.initially_deferred);
    let fk_parent_ref = fk_parent.referenced.as_ref().unwrap();
    assert_eq!(
        fk_parent_ref.on_delete,
        dendro_ir::meta::ReferentialAction::Cascade
    );
    assert_eq!(fk_parent_ref.referenced_relation.name, "parent");

    let fk_alt = orders
        .constraints
        .iter()
        .find(|constraint| {
            matches!(constraint.kind, ConstraintKind::ForeignKey)
                && constraint
                    .referenced
                    .as_ref()
                    .is_some_and(|fk| fk.columns == vec!["alt_parent".to_string()])
        })
        .expect("alt_parent FK");
    assert_eq!(fk_alt.name.as_deref(), Some("fk_alt"));
    let fk_alt_ref = fk_alt.referenced.as_ref().unwrap();
    assert_eq!(
        fk_alt_ref.on_update,
        dendro_ir::meta::ReferentialAction::SetNull
    );
    assert_eq!(
        fk_alt_ref.match_type.as_deref(),
        Some("FULL"),
        "DDL MUST fill MATCH even though pragma_foreign_key_list reports NONE"
    );

    // Indexes (partial + expression + collation).
    let idx_code = orders
        .indexes
        .iter()
        .find(|index| index.name == "idx_orders_code")
        .expect("idx_orders_code");
    assert!(idx_code
        .predicate
        .as_deref()
        .is_some_and(|predicate| predicate.contains("code")
            && (predicate.to_ascii_uppercase().contains("NOT NULL")
                || predicate.to_ascii_uppercase().contains("NOTNULL"))));
    assert_eq!(idx_code.columns[0].column.as_deref(), Some("code"));
    assert_eq!(idx_code.columns[0].order, dendro_ir::meta::SortOrder::Desc);
    assert_eq!(idx_code.columns[0].collation.as_deref(), Some("NOCASE"));
    let idx_expr = orders
        .indexes
        .iter()
        .find(|index| index.name == "idx_orders_expr")
        .expect("idx_orders_expr");
    assert_eq!(
        idx_expr.columns[0].expression.as_deref(),
        Some("lower(code)")
    );

    // Triggers.
    let ai = orders
        .triggers
        .iter()
        .find(|trigger| trigger.name == "trg_orders_ai")
        .expect("trg_orders_ai");
    assert_eq!(ai.timing.as_deref(), Some("AFTER"));
    assert_eq!(ai.events, vec!["INSERT".to_string()]);
    assert_eq!(ai.enabled, Some(true));
    let bu = orders
        .triggers
        .iter()
        .find(|trigger| trigger.name == "trg_orders_bu")
        .expect("trg_orders_bu");
    assert_eq!(bu.timing.as_deref(), Some("BEFORE"));
    assert_eq!(bu.events, vec!["UPDATE".to_string()]);
    assert_eq!(
        bu.options.get("sqlite.update_of").map(String::as_str),
        Some("code,qty")
    );
    assert!(bu
        .options
        .get("sqlite.when")
        .is_some_and(|when| when.contains("new.qty")));
    let ad = orders
        .triggers
        .iter()
        .find(|trigger| trigger.name == "trg_orders_ad")
        .expect("trg_orders_ad");
    assert_eq!(ad.timing.as_deref(), Some("AFTER"));
    assert_eq!(ad.events, vec!["DELETE".to_string()]);

    // Views + INSTEAD OF trigger.
    let view = find_rel(&snapshot, "main", "v_orders");
    assert_eq!(view.relation.kind, RelationKind::View);
    assert!(view
        .relation
        .view_definition
        .as_deref()
        .is_some_and(|sql| sql.contains("SELECT")));
    assert!(!view.columns.is_empty());
    let view_trigger = view
        .triggers
        .iter()
        .find(|trigger| trigger.name == "trg_v_orders_ii")
        .expect("trg_v_orders_ii");
    assert_eq!(view_trigger.timing.as_deref(), Some("INSTEAD OF"));
    assert_eq!(view_trigger.events, vec!["INSERT".to_string()]);

    // WITHOUT ROWID / STRICT.
    let kv = find_rel(&snapshot, "main", "kv");
    match &kv.relation.dialect {
        Some(dendro_ir::meta::RelationDialectAttrs::Sqlite(attrs)) => {
            assert_eq!(attrs.without_rowid, Some(true));
        }
        other => panic!("expected sqlite relation attrs, got {other:?}"),
    }
    let strict_t = find_rel(&snapshot, "main", "strict_t");
    match &strict_t.relation.dialect {
        Some(dendro_ir::meta::RelationDialectAttrs::Sqlite(attrs)) => {
            assert_eq!(attrs.strict, Some(true));
        }
        other => panic!("expected sqlite relation attrs, got {other:?}"),
    }

    // Statistics from sqlite_stat1.
    let stats = orders.statistics.as_ref().expect("orders statistics");
    assert_eq!(stats.row_count, Some(2));
    match &stats.dialect {
        Some(dendro_ir::meta::RelationStatisticsDialectAttrs::Sqlite(attrs)) => {
            assert!(!attrs.sqlite_stat1.is_empty());
            let mut seen = std::collections::BTreeSet::new();
            for entry in &attrs.sqlite_stat1 {
                assert!(
                    seen.insert((entry.index.clone(), entry.stat.clone())),
                    "duplicate stat1 entry {:?}",
                    entry
                );
            }
        }
        other => panic!("expected sqlite stats attrs, got {other:?}"),
    }

    if has_fts5 {
        let docs = find_rel(&snapshot, "main", "docs");
        assert_eq!(docs.relation.kind, RelationKind::VirtualTable);
        assert!(snapshot.catalog_objects.iter().any(|object| {
            object.kind == "virtual_table"
                && object.name.name == "docs"
                && object
                    .attributes
                    .get("sqlite.module")
                    .and_then(|value| value.as_text())
                    == Some("fts5")
        }));
        let catalog_kinds: std::collections::BTreeSet<&str> = snapshot
            .catalog_objects
            .iter()
            .map(|object| object.kind.as_str())
            .collect();
        assert!(catalog_kinds.contains("module"));
        assert!(catalog_kinds.contains("shadow_table"));
    }

    // Catalog objects.
    let catalog_kinds: std::collections::BTreeSet<&str> = snapshot
        .catalog_objects
        .iter()
        .map(|object| object.kind.as_str())
        .collect();
    for expected in [
        "collation",
        "function",
        "module",
        "pragma",
        "pragma_list",
        "compile_option",
        "compile_options",
        "sqlite_stat1",
        "database",
    ] {
        assert!(
            catalog_kinds.contains(expected),
            "missing live catalog object kind {expected}; got {catalog_kinds:?}"
        );
    }
    assert!(snapshot.catalog_objects.iter().any(|object| {
        object.kind == "collation" && object.name.name.eq_ignore_ascii_case("NOCASE")
    }));
    assert!(snapshot.catalog_objects.iter().any(|object| {
        object.kind == "function" && object.name.name.eq_ignore_ascii_case("sqlite_version")
    }));
    assert!(snapshot.catalog_objects.iter().any(|object| {
        object.kind == "pragma" && object.name.name.eq_ignore_ascii_case("query_only")
    }));
    assert!(snapshot.catalog_objects.iter().any(|object| {
        object.kind == "pragma" && object.name.name.eq_ignore_ascii_case("table_list")
    }));
    assert!(snapshot.catalog_objects.iter().any(|object| {
        object.kind == "module"
            && object.name.name.eq_ignore_ascii_case(
                if has_fts5 { "fts5" } else { "json_each" },
            )
    }));
    assert!(snapshot.catalog_objects.iter().any(|object| {
        object.kind == "compile_option"
            && object.name.name.eq_ignore_ascii_case(if has_fts5 {
                "ENABLE_FTS5"
            } else {
                "COMPILER"
            })
    }));
    assert!(snapshot.catalog_objects.iter().any(|object| {
        object.kind == "sqlite_stat1"
            && object.name.name.eq_ignore_ascii_case("orders")
            && object
                .attributes
                .get("sqlite.stat")
                .and_then(|value| value.as_text())
                .is_some_and(|stat| !stat.is_empty())
    }));
    let pragma_list = snapshot
        .catalog_objects
        .iter()
        .find(|object| object.kind == "pragma_list")
        .expect("pragma_list summary");
    assert!(
        pragma_list
            .attributes
            .get("sqlite.count")
            .and_then(|value| value.as_i64())
            .is_some_and(|count| count > 10)
    );
    let compile_summary = snapshot
        .catalog_objects
        .iter()
        .find(|object| object.kind == "compile_options")
        .expect("compile_options summary");
    assert!(
        compile_summary
            .attributes
            .get("sqlite.count")
            .and_then(|value| value.as_i64())
            .is_some_and(|count| count > 0)
    );

    // Routines.
    assert!(snapshot
        .routines
        .iter()
        .any(|routine| routine.name.name.eq_ignore_ascii_case("abs")));
    assert!(snapshot
        .routines
        .iter()
        .any(|routine| routine.name.name.eq_ignore_ascii_case("sqlite_version")));
    assert!(snapshot
        .routines
        .iter()
        .any(|routine| matches!(routine.kind, RoutineKind::Window)));

    // Dialect attributes (table_list/database_list facts).
    let orders_tl = snapshot
        .dialect_attributes
        .iter()
        .find(|object| {
            object.kind == "table_list" && object.name.name.eq_ignore_ascii_case("orders")
        })
        .expect("table_list dialect attribute");
    assert_eq!(
        orders_tl
            .attributes
            .get("sqlite.wr")
            .and_then(|value| value.as_bool()),
        Some(false)
    );
    assert_eq!(
        orders_tl
            .attributes
            .get("sqlite.strict")
            .and_then(|value| value.as_bool()),
        Some(false)
    );
    let kv_tl = snapshot
        .dialect_attributes
        .iter()
        .find(|object| object.kind == "table_list" && object.name.name.eq_ignore_ascii_case("kv"))
        .expect("kv table_list dialect attribute");
    assert_eq!(
        kv_tl
            .attributes
            .get("sqlite.without_rowid")
            .and_then(|value| value.as_bool()),
        Some(true)
    );
    let main_db = snapshot
        .dialect_attributes
        .iter()
        .find(|object| {
            object.kind == "database_list" && object.name.name.eq_ignore_ascii_case("main")
        })
        .expect("database_list dialect attribute");
    assert_eq!(
        main_db
            .attributes
            .get("sqlite.seq")
            .and_then(|value| value.as_i64()),
        Some(0)
    );
    assert!(main_db
        .attributes
        .get("sqlite.file")
        .and_then(|value| value.as_text())
        .is_some_and(|file| file.ends_with(".db")));

    // Every supplemental query runs; stat2/3/4 may be absent, everything
    // else must succeed on the cached CLI.
    let mut supplemental_executor = CliExecutor::new(bin.clone(), db.path.clone());
    for query in supplemental_queries(&request) {
        let result = supplemental_executor.run(&query);
        let is_optional_stats = query.sql.contains("sqlite_stat2")
            || query.sql.contains("sqlite_stat3")
            || query.sql.contains("sqlite_stat4");
        if result.is_err() {
            assert!(
                is_optional_stats,
                "required supplemental query failed: {}\n{:?}",
                query.sql,
                result.err()
            );
        }
    }

    // Every query in the per-relation plan executes (optional ones may be
    // skipped if a stat table is missing).
    let relation_request = IntrospectRequest::new(Dialect::Sqlite).with_relation("orders");
    let mut plan_executor = CliExecutor::new(bin.clone(), db.path.clone());
    for query in introspection_queries(Dialect::Sqlite, &relation_request) {
        let result = plan_executor.run(&query);
        if result.is_err() {
            assert!(
                query.optional,
                "required introspection query failed: {}\n{:?}",
                query.sql,
                result.err()
            );
        }
    }

    // Observability: every generated query should execute on SQLite 3.46/3.50.
    let mut observability_executor = CliExecutor::new(bin.clone(), db.path.clone());
    let observation_queries = observability_queries(&request);
    let mut observation_results = Vec::new();
    for query in &observation_queries {
        match observability_executor.run(query) {
            Ok(result) => observation_results.push((query.kind, result)),
            Err(err) => panic!("observability query failed: {}\n{err}", query.sql),
        }
    }
    assert!(observation_results.len() >= 10);
    let direct = decode_observability(Dialect::Sqlite, &observation_results)
        .expect("decode live observability");
    assert!(direct.capabilities().server_version.is_some());
    assert!(direct.capabilities().server_settings);

    let mut obs_executor = CliExecutor::new(bin.clone(), db.path.clone());
    let obs = collect_observability(&mut obs_executor, &request)
        .expect("live collect_observability");
    let capabilities = obs.capabilities();
    assert!(capabilities
        .server_version
        .as_deref()
        .is_some_and(|version| !version.is_empty()));
    assert!(capabilities.server_settings);
    assert!(!capabilities.execution_profiles);
    assert!(!capabilities.query_feedback);
    assert!(!capabilities.runtime_relation_stats);
    assert!(!capabilities.runtime_index_stats);
    assert!(!capabilities.explain_estimates);
    assert!(!capabilities.explain_analyze);
    assert!(!capabilities.sessions_activity);
    assert!(!capabilities.locks);
    assert!(!capabilities.server_status);
    assert!(!capabilities.statement_stats);

    let settings = obs.settings();
    for key in [
        "sqlite.query_only",
        "sqlite.foreign_keys",
        "sqlite.journal_mode",
        "sqlite.synchronous",
        "sqlite.cache_size",
        "sqlite.automatic_index",
        "sqlite.legacy_alter_table",
        "sqlite.recursive_triggers",
        "sqlite.temp_store",
        "sqlite.secure_delete",
        "sqlite.busy_timeout",
        "sqlite.encoding",
    ] {
        assert!(
            settings.get(key).is_some_and(|value| !value.is_empty()),
            "missing live setting {key}: {settings:?}"
        );
    }
    assert!(settings.keys().all(|key| key.starts_with("sqlite.")));
    assert!(obs
        .server_status()
        .get("sqlite.source_id")
        .is_some_and(|value| !value.is_empty()));
    assert!(obs.relations().is_empty());
    assert!(obs.indexes().is_empty());
    assert!(obs.query_observations().is_empty());
    assert!(obs.sessions().is_empty());
    assert!(obs.locks().is_empty());
}
