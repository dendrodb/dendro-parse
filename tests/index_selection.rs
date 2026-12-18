//! Cost-based index selection and SQL pushdown driven by IndexHintProvenance.

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use dendro_ir::channel::Dialect;
use dendro_ir::meta::{
    ColumnMetadata, ColumnStatistics, ConstraintProvenance, IndexColumnMetadata, IndexMetadata,
    IndexMethod, InMemoryCatalog, InMemoryMetadataCatalog, MetadataSnapshot, Nullable,
    NullsOrder, ObjectName, RelationMeta, RelationMetadata, RelationStatistics,
    Scope, SortOrder, SqlType,
};
use dendro_ir::observe::RewriteContext;
use dendro_ir::semantic::IndexHintProvenance;
use dendro_ir::{Attr, Module, Operation};
use dendro_parse::parse_to_ssa;
use dendro_semantic::{compile_directory, InMemorySemanticProvider};

fn temp_dir(name: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "dendro_parse_index_selection_{name}_{}_{nanos}",
        std::process::id()
    ));
    fs::create_dir_all(&dir).expect("temp dir");
    dir
}

fn semantic_fixture() -> (PathBuf, InMemorySemanticProvider) {
    let dir = temp_dir("semantic");
    fs::write(
        dir.join("model.yaml"),
        r#"
apiVersion: dendro.semantic/v1
kind: Entity
id: t
versioning: latest
keys: [{ fields: [id], primary: true }]
fields:
  - { id: id, type: integer, nullable: false, writable: false }
  - id: code
    type: string(16)
    nullable: false
    writable: false
    indexHints:
      - { id: ix_code, fields: ["entity:t#code"], unique: false }
      - { id: ix_code_id, fields: [code, id], unique: false }
---
apiVersion: dendro.semantic/v1
kind: Binding
id: b
target: entity:t
relation: public.t_phys
fields: { id: id, code: code_col }
"#,
    )
    .expect("write model");
    let snapshot = compile_directory(&dir, "default").expect("compile fixture");
    (dir, InMemorySemanticProvider::new(snapshot))
}

fn column(name: &str, ordinal: u32) -> ColumnMetadata {
    let integer = name == "id";
    ColumnMetadata {
        name: name.into(),
        ordinal,
        data_type: if integer {
            SqlType::Int {
                bits: 64,
                signed: true,
            }
        } else {
            SqlType::Text {
                max: None,
                padded: false,
            }
        },
        raw_type: if integer { "bigint" } else { "text" }.into(),
        nullable: Nullable::No,
        default: None,
        generated: false,
        generation_expression: None,
        identity: None,
        auto_increment: false,
        collation: None,
        charset: None,
        comment: None,
        hidden: false,
        primary_key: false,
        dialect: None,
        extra: BTreeMap::new(),
    }
}

fn index(name: &str, columns: &[&str], unique: bool, valid: bool) -> IndexMetadata {
    let relation = ObjectName::qualified("public", "t_phys");
    IndexMetadata {
        name: name.into(),
        relation,
        method: IndexMethod::BTree,
        unique,
        primary: false,
        columns: columns
            .iter()
            .enumerate()
            .map(|(ordinal, column)| IndexColumnMetadata {
                ordinal: ordinal as u32,
                column: Some((*column).into()),
                expression: None,
                order: SortOrder::Asc,
                nulls: NullsOrder::Last,
                collation: None,
                opclass: None,
                prefix_length: None,
                included: false,
                extra: BTreeMap::new(),
            })
            .collect(),
        include_columns: Vec::new(),
        predicate: None,
        tablespace: None,
        comment: None,
        valid,
        ready: true,
        origin: Some("pg_index".into()),
        definition: Some(format!("CREATE INDEX {name} ON public.t_phys")),
        dialect: None,
        options: BTreeMap::new(),
    }
}

fn metadata_fixture() -> MetadataSnapshot {
    let mut snapshot = MetadataSnapshot::new(Dialect::Pg);
    let mut code_stats = ColumnStatistics::default();
    code_stats.distinct_count = Some(10);
    let mut id_stats = ColumnStatistics::default();
    id_stats.distinct_count = Some(1000);
    id_stats.min_value = Some("1".into());
    id_stats.max_value = Some("1000".into());
    snapshot.relations.push(RelationMetadata {
        relation: RelationMeta {
            name: ObjectName::qualified("public", "t_phys"),
            ..Default::default()
        },
        columns: vec![column("id", 0), column("code_col", 1)],
        constraints: Vec::new(),
        indexes: vec![
            index("ix_code", &["code_col"], false, true),
            index("ix_code_id", &["code_col", "id"], false, true),
        ],
        triggers: Vec::new(),
        statistics: Some(RelationStatistics {
            row_count: Some(1000),
            columns: BTreeMap::from([
                ("code_col".to_string(), code_stats),
                ("id".to_string(), id_stats),
            ]),
            ..Default::default()
        }),
        sources: vec!["introspect:pg".into()],
        options: BTreeMap::new(),
    });
    snapshot
}

fn attr_str<'a>(op: &'a Operation, key: &str) -> Option<&'a str> {
    match op.attrs.get(key) {
        Some(Attr::Str(value)) => Some(value.as_str()),
        _ => None,
    }
}

fn attr_bool(op: &Operation, key: &str) -> Option<bool> {
    match op.attrs.get(key) {
        Some(Attr::Bool(value)) => Some(*value),
        _ => None,
    }
}

fn attr_int(op: &Operation, key: &str) -> Option<i64> {
    match op.attrs.get(key) {
        Some(Attr::Int(value)) => Some(*value),
        _ => None,
    }
}

fn scans(module: &Module) -> Vec<&Operation> {
    module
        .ops
        .iter()
        .filter(|op| op.name == "std.scan")
        .collect()
}

fn parse(
    sql: &str,
    input: Dialect,
    output: Dialect,
    meta: &dyn dendro_ir::meta::MetaProvider,
    provider: &InMemorySemanticProvider,
) -> dendro_parse::ParsedSsa {
    let context = RewriteContext::with_semantic(meta, provider);
    let parsed = parse_to_ssa(sql, input, output, Some(&context)).expect("parse");
    dendro_ir::verify(&parsed.module).expect("verify");
    parsed
}

#[test]
fn postgres_selects_lowest_cost_index_and_annotates_scan_with_provenance() {
    let (dir, provider) = semantic_fixture();
    let metadata = metadata_fixture();
    let catalog = InMemoryMetadataCatalog::from_snapshot(metadata);
    let parsed = parse(
        "SELECT id, code FROM t WHERE code = 'A' AND id = 1",
        Dialect::Pg,
        Dialect::Pg,
        &catalog,
        &provider,
    );
    let sql = parsed.emit_sql().expect("emit");
    assert!(sql.contains("FROM public.t_phys"), "{sql}");
    assert!(!sql.contains("INDEXED BY"), "{sql}");
    assert!(!sql.contains("USE INDEX"), "{sql}");

    let scan_ops = scans(&parsed.module);
    assert_eq!(scan_ops.len(), 1);
    let scan = scan_ops[0];
    assert_eq!(attr_bool(scan, "cost.index.selected"), Some(true));
    assert_eq!(attr_str(scan, "cost.index.name"), Some("ix_code_id"));
    assert_eq!(attr_str(scan, "cost.index.relation"), Some("public.t_phys"));
    assert_eq!(attr_str(scan, "cost.index.provenance"), Some("physical_enforced"));
    assert_eq!(attr_bool(scan, "cost.index.pushdown"), Some(false));
    assert_eq!(attr_int(scan, "cost.index.prefix_len"), Some(2));
    assert_eq!(attr_str(scan, "cost.index.prefix.0"), Some("code_col"));
    assert_eq!(attr_str(scan, "cost.index.prefix.1"), Some("id"));
    assert_eq!(attr_int(scan, "cost.index.candidates"), Some(2));
    let selectivity: f64 = attr_str(scan, "cost.index.selectivity")
        .unwrap()
        .parse()
        .unwrap();
    assert!(selectivity < 0.001, "selectivity {selectivity}");
    let index_cost: f64 = attr_str(scan, "cost.index.estimated_cost")
        .unwrap()
        .parse()
        .unwrap();
    let scan_cost: f64 = attr_str(scan, "cost.index.scan_cost")
        .unwrap()
        .parse()
        .unwrap();
    assert!(index_cost < scan_cost, "{index_cost} !< {scan_cost}");
    assert!(attr_int(scan, "cost.index.estimated_rows").unwrap() >= 0);

    let hints_json = attr_str(scan, "semantic.index_hints").expect("provenance attr");
    let hints: Vec<IndexHintProvenance> =
        serde_json::from_str(hints_json).expect("provenance json");
    assert_eq!(hints.len(), 2);
    assert_eq!(hints[0].hint_id, "ix_code");
    assert_eq!(hints[0].mapped_columns, vec!["code_col".to_string()]);
    assert_eq!(hints[0].matched_indexes.len(), 2);
    assert!(hints[0]
        .matched_indexes
        .iter()
        .all(|index| index.allows_rewrite
            && index.provenance == ConstraintProvenance::PhysicalEnforced));
    assert!(!hints[0].physical_unique_enforced);

    let _ = fs::remove_dir_all(dir);
}

#[test]
fn sqlite_and_mysql_push_selected_index_into_sql_and_choose_prefix() {
    let (dir, provider) = semantic_fixture();
    let metadata = metadata_fixture();
    let catalog = InMemoryMetadataCatalog::from_snapshot(metadata);
    let sqlite = parse(
        "SELECT id, code FROM t WHERE code = 'A' AND id = 1",
        Dialect::Sqlite,
        Dialect::Sqlite,
        &catalog,
        &provider,
    );
    let sqlite_sql = sqlite.emit_sql().expect("emit sqlite");
    assert!(sqlite_sql.contains("INDEXED BY ix_code_id"), "{sqlite_sql}");
    let scan = scans(&sqlite.module)[0];
    assert_eq!(attr_bool(scan, "cost.index.pushdown"), Some(true));
    assert_eq!(attr_str(scan, "cost.index.pushdown_style"), Some("indexed_by"));
    assert_eq!(attr_str(scan, "cost.index.name"), Some("ix_code_id"));

    let mysql = parse(
        "SELECT id, code FROM t WHERE code = 'A' AND id = 1",
        Dialect::Mysql,
        Dialect::Mysql,
        &catalog,
        &provider,
    );
    let mysql_sql = mysql.emit_sql().expect("emit mysql");
    assert!(mysql_sql.contains("USE INDEX (ix_code_id)"), "{mysql_sql}");
    let scan = scans(&mysql.module)[0];
    assert_eq!(attr_bool(scan, "cost.index.pushdown"), Some(true));
    assert_eq!(attr_str(scan, "cost.index.pushdown_style"), Some("use_index"));

    // Single equality predicate: both indexes share the leading prefix; the
    // deterministic lexicographic tie-break selects ix_code.
    let sqlite_single = parse(
        "SELECT id, code FROM t WHERE code = 'A'",
        Dialect::Sqlite,
        Dialect::Sqlite,
        &catalog,
        &provider,
    );
    let scan = scans(&sqlite_single.module)[0];
    assert_eq!(attr_str(scan, "cost.index.name"), Some("ix_code"));
    assert_eq!(attr_int(scan, "cost.index.prefix_len"), Some(1));
    assert!(sqlite_single
        .emit_sql()
        .unwrap()
        .contains("INDEXED BY ix_code"));

    let _ = fs::remove_dir_all(dir);
}

#[test]
fn logical_or_unverified_metadata_never_drives_selection_or_pushdown() {
    let (dir, provider) = semantic_fixture();
    let mut metadata = metadata_fixture();
    metadata.relations[0].sources = vec!["file:model.yaml".into()];
    let catalog = InMemoryMetadataCatalog::from_snapshot(metadata);
    let parsed = parse(
        "SELECT id, code FROM t WHERE code = 'A' AND id = 1",
        Dialect::Sqlite,
        Dialect::Sqlite,
        &catalog,
        &provider,
    );
    let sql = parsed.emit_sql().expect("emit");
    assert!(!sql.contains("INDEXED BY"), "{sql}");
    let scan = scans(&parsed.module)[0];
    assert_eq!(attr_bool(scan, "cost.index.selected"), None);
    let hints_json = attr_str(scan, "semantic.index_hints").expect("provenance attr");
    let hints: Vec<IndexHintProvenance> = serde_json::from_str(hints_json).unwrap();
    assert!(hints
        .iter()
        .flat_map(|hint| hint.matched_indexes.iter())
        .all(|index| !index.allows_rewrite
            && index.provenance == ConstraintProvenance::Logical));

    // A partial/invalid index is also excluded from rewrite-safe candidates.
    let mut mixed = metadata_fixture();
    mixed.relations[0].sources = vec!["introspect:pg".into()];
    mixed.relations[0].indexes[0].valid = false;
    let catalog = InMemoryMetadataCatalog::from_snapshot(mixed);
    let parsed = parse(
        "SELECT id, code FROM t WHERE code = 'A'",
        Dialect::Pg,
        Dialect::Pg,
        &catalog,
        &provider,
    );
    let scan = scans(&parsed.module)[0];
    assert_eq!(attr_bool(scan, "cost.index.selected"), Some(true));
    assert_eq!(attr_str(scan, "cost.index.name"), Some("ix_code_id"));
    assert_eq!(attr_int(scan, "cost.index.candidates"), Some(1));

    try_remove(dir);
}

#[test]
fn or_predicate_and_empty_predicates_do_not_select_index() {
    let (dir, provider) = semantic_fixture();
    let catalog = InMemoryMetadataCatalog::from_snapshot(metadata_fixture());
    let parsed = parse(
        "SELECT id, code FROM t WHERE code = 'A' OR id = 1",
        Dialect::Pg,
        Dialect::Pg,
        &catalog,
        &provider,
    );
    let scan = scans(&parsed.module)[0];
    assert_eq!(attr_bool(scan, "cost.index.selected"), None);
    assert_eq!(attr_str(scan, "cost.index.name"), None);
    assert_eq!(attr_int(scan, "cost.index.prefix_len"), None);
    assert_eq!(attr_str(scan, "semantic.index_hints").is_some(), true);

    let parsed = parse(
        "SELECT id FROM t",
        Dialect::Pg,
        Dialect::Pg,
        &catalog,
        &provider,
    );
    let scan = scans(&parsed.module)[0];
    assert_eq!(attr_bool(scan, "cost.index.selected"), None);
    try_remove(dir);
}

#[test]
fn compact_table_def_fallback_uses_index_provenance() {
    let (dir, provider) = semantic_fixture();
    let metadata = metadata_fixture();
    let table_def = metadata.relations[0].to_table_def(Scope::Shared);
    let mut catalog = InMemoryCatalog::new(true);
    catalog.put_table(table_def);
    let parsed = parse(
        "SELECT id, code FROM t WHERE code = 'A' AND id = 1",
        Dialect::Pg,
        Dialect::Pg,
        &catalog,
        &provider,
    );
    let scan = scans(&parsed.module)[0];
    assert_eq!(attr_bool(scan, "cost.index.selected"), Some(true));
    assert_eq!(attr_str(scan, "cost.index.name"), Some("ix_code_id"));
    let hints_json = attr_str(scan, "semantic.index_hints").unwrap();
    let hints: Vec<IndexHintProvenance> = serde_json::from_str(hints_json).unwrap();
    assert!(hints
        .iter()
        .flat_map(|hint| hint.matched_indexes.iter())
        .any(|index| index.name == "ix_code_id" && index.allows_rewrite));
    try_remove(dir);
}

fn try_remove(dir: PathBuf) {
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn range_and_between_predicates_extend_index_prefix_selection() {
    let (dir, provider) = semantic_fixture();
    let catalog = InMemoryMetadataCatalog::from_snapshot(metadata_fixture());
    let parsed = parse(
        "SELECT id FROM t WHERE code = 'A' AND id BETWEEN 10 AND 20",
        Dialect::Pg,
        Dialect::Pg,
        &catalog,
        &provider,
    );
    let scan = scans(&parsed.module)[0];
    assert_eq!(attr_bool(scan, "cost.index.selected"), Some(true));
    assert_eq!(attr_str(scan, "cost.index.name"), Some("ix_code_id"));
    assert_eq!(attr_int(scan, "cost.index.prefix_len"), Some(2));
    assert_eq!(attr_str(scan, "cost.index.prefix.1"), Some("id"));

    let parsed = parse(
        "SELECT id FROM t WHERE code = 'A' AND id >= 100",
        Dialect::Pg,
        Dialect::Pg,
        &catalog,
        &provider,
    );
    let scan = scans(&parsed.module)[0];
    assert_eq!(attr_bool(scan, "cost.index.selected"), Some(true));
    assert_eq!(attr_str(scan, "cost.index.name"), Some("ix_code_id"));
    assert_eq!(attr_int(scan, "cost.index.prefix_len"), Some(2));
    try_remove(dir);
}
