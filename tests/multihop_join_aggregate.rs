//! Multi-hop Binding join chains and nested aggregate member collection
//! relation expansion/lowering.

use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use dendro_ir::channel::Dialect as IrDialect;
use dendro_ir::meta::InMemoryCatalog;
use dendro_ir::observe::RewriteContext;
use dendro_ir::semantic::ResolvedColumnKind;
use dendro_ir::{Attr, Module, Operation};
use dendro_parse::parse_to_ssa;
use dendro_semantic::{compile_directory, InMemorySemanticProvider};

fn temp_dir(name: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "dendro_multihop_{name}_{}_{nanos}",
        std::process::id()
    ));
    fs::create_dir_all(&dir).expect("temp dir");
    dir
}

fn attr_str<'a>(op: &'a Operation, key: &str) -> Option<&'a str> {
    match op.attrs.get(key) {
        Some(Attr::Str(value)) => Some(value.as_str()),
        _ => None,
    }
}

fn attr_int(op: &Operation, key: &str) -> Option<i64> {
    match op.attrs.get(key) {
        Some(Attr::Int(value)) => Some(*value),
        _ => None,
    }
}

fn ops_named<'a>(module: &'a Module, name: &str) -> Vec<&'a Operation> {
    module.ops.iter().filter(|op| op.name == name).collect()
}

const MULTIHOP_BINDING_MODEL: &str = r#"
apiVersion: dendro.semantic/v1
kind: Entity
id: sales.order
versioning: latest
keys: [{ fields: [id], primary: true }]
fields:
  - { id: id, type: integer, nullable: false, writable: false }
  - { id: order_no, type: string(16), nullable: false, writable: false }
  - { id: tenant_id, type: integer, nullable: false, writable: false }
  - { id: esg_level, type: string(16), nullable: true, writable: false }
  - { id: metric_score, type: integer, nullable: true, writable: false }
---
apiVersion: dendro.semantic/v1
kind: Binding
id: any.sales_order
target: entity:sales.order
relation: orders
joins:
  - id: esg
    relation: order_esg
    kind: left
    on:
      - { left: id, right: order_id }
  - id: metrics
    parent: esg
    relation: order_metrics
    kind: inner
    on:
      - { left: metric_id, right: id }
      - { left: tenant_id, right: tenant_id }
fields:
  id: id
  order_no: order_number
  tenant_id: tenant_id
  esg_level: { join: esg, column: level }
  metric_score: { join: metrics, column: score }
"#;

const NESTED_COLLECTION_MODEL: &str = r#"
apiVersion: dendro.semantic/v1
kind: Entity
id: sales.order
versioning: latest
keys: [{ fields: [id], primary: true }]
fields:
  - { id: id, type: integer, nullable: false, writable: false }
  - { id: order_no, type: string(16), nullable: false, writable: false }
---
apiVersion: dendro.semantic/v1
kind: Entity
id: sales.order_line
versioning: inherit
keys: [{ fields: [id], primary: true }]
fields:
  - { id: id, type: integer, nullable: false, writable: false }
  - { id: order_id, type: integer, nullable: false, writable: false }
  - { id: sku, type: string(16), nullable: true, writable: false }
---
apiVersion: dendro.semantic/v1
kind: Entity
id: sales.order_note
versioning: inherit
keys: [{ fields: [id], primary: true }]
fields:
  - { id: id, type: integer, nullable: false, writable: false }
  - { id: line_id, type: integer, nullable: false, writable: false }
  - { id: body, type: string(64), nullable: true, writable: false }
---
apiVersion: dendro.semantic/v1
kind: Aggregate
id: sales.order
root: entity:sales.order
members:
  - entity: entity:sales.order_line
    role: child
    parent: entity:sales.order
    ownership: owned
    collection: lines
    cardinality: many
    versioning: inherit
    join:
      member_fields: [entity:sales.order_line#order_id]
      parent_fields: [entity:sales.order#id]
  - entity: entity:sales.order_note
    role: detail
    parent: entity:sales.order_line
    ownership: owned
    collection: notes
    cardinality: many
    versioning: inherit
    join:
      member_fields: [entity:sales.order_note#line_id]
      parent_fields: [entity:sales.order_line#id]
---
apiVersion: dendro.semantic/v1
kind: View
id: sales.order.form
target: aggregate:sales.order
select:
  - "*"
  - field: "notes.*"
    as: note
fields:
  - id: line_count
    type: integer
    nullable: false
    writable: false
    derived:
      op: count
      input: { op: collection, ref: lines }
  - id: note_count
    type: integer
    nullable: false
    writable: false
    derived:
      op: count
      input: { op: collection, ref: notes }
---
apiVersion: dendro.semantic/v1
kind: Binding
id: b.order
target: entity:sales.order
relation: orders
fields: { id: id, order_no: order_number }
---
apiVersion: dendro.semantic/v1
kind: Binding
id: b.line
target: entity:sales.order_line
relation: order_lines
fields: { id: line_id, order_id: order_id, sku: sku }
---
apiVersion: dendro.semantic/v1
kind: Binding
id: b.note
target: entity:sales.order_note
relation: order_notes
fields: { id: id, line_id: line_id, body: body }
"#;

fn compile_model(name: &str, model: &str) -> (PathBuf, InMemorySemanticProvider) {
    let dir = temp_dir(name);
    fs::write(dir.join("model.yaml"), model).expect("write model");
    let snapshot = compile_directory(&dir, "default").expect("compile model");
    (dir, InMemorySemanticProvider::new(snapshot))
}

#[test]
fn multihop_binding_join_chain_lowers_ancestors_and_parent_qualified_on() {
    let (dir, provider) = compile_model("binding", MULTIHOP_BINDING_MODEL);
    let meta = InMemoryCatalog::new(true);
    let ctx = RewriteContext::with_semantic(&meta, &provider);
    let parsed = parse_to_ssa(
        "SELECT order_no, metric_score FROM sales_order",
        IrDialect::Sqlite,
        IrDialect::Pg,
        Some(&ctx),
    )
    .expect("lower multi-hop binding join");
    dendro_ir::verify(&parsed.module).expect("verify");
    let joins = ops_named(&parsed.module, "std.join");
    assert_eq!(joins.len(), 2);
    assert_eq!(attr_str(joins[0], "kind"), Some("left"));
    assert_eq!(attr_str(joins[1], "kind"), Some("inner"));
    let sql = parsed.emit_sql().expect("emit multi-hop join SQL");
    assert!(
        sql.contains("LEFT JOIN order_esg AS __dendro_join_0"),
        "{sql}"
    );
    assert!(
        sql.contains("JOIN order_metrics AS __dendro_join_1"),
        "{sql}"
    );
    assert!(
        sql.contains("sales_order.id = __dendro_join_0.order_id"),
        "{sql}"
    );
    assert!(
        sql.contains("__dendro_join_0.metric_id = __dendro_join_1.id"),
        "{sql}"
    );
    assert!(
        sql.contains("__dendro_join_0.tenant_id = __dendro_join_1.tenant_id"),
        "{sql}"
    );
    assert!(sql.contains("__dendro_join_1.score AS metric_score"), "{sql}");

    let scan = ops_named(&parsed.module, "std.scan")[0];
    let field_len = attr_int(scan, "semantic.field_len").unwrap_or(0) as usize;
    let mut metric_join_parent = None;
    for index in 0..field_len {
        if attr_str(scan, &format!("semantic.field.{index}.field_id")) == Some("metric_score") {
            metric_join_parent = attr_str(scan, &format!("semantic.field.{index}.join_parent"));
        }
    }
    assert_eq!(metric_join_parent, Some("esg"));

    // Only the first join is emitted when no child field is referenced.
    let parsed = parse_to_ssa(
        "SELECT esg_level FROM sales_order",
        IrDialect::Sqlite,
        IrDialect::Pg,
        Some(&ctx),
    )
    .expect("lower first hop");
    let sql = parsed.emit_sql().expect("emit first hop");
    assert!(sql.contains("LEFT JOIN order_esg AS __dendro_join_0"), "{sql}");
    assert!(!sql.contains("order_metrics"), "{sql}");
    assert_eq!(ops_named(&parsed.module, "std.join").len(), 1);
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn nested_aggregate_collection_expands_and_counts_across_multiple_hops() {
    let (dir, provider) = compile_model("nested", NESTED_COLLECTION_MODEL);
    let snapshot = provider.snapshot();
    let resolved = snapshot
        .resolve_relation("sales_order_form", IrDialect::Pg)
        .expect("resolve view")
        .expect("view resolves");
    let notes = resolved
        .collections
        .iter()
        .find(|collection| collection.name == "notes")
        .expect("notes collection");
    assert_eq!(notes.hops.len(), 2);
    assert_eq!(notes.hops[0].collection, "lines");
    assert_eq!(notes.hops[1].collection, "notes");
    assert_eq!(notes.hops[1].member_columns, vec!["line_id".to_string()]);
    assert_eq!(notes.hops[1].parent_columns, vec!["line_id".to_string()]);
    let body = resolved.column("note_body").expect("expanded note body");
    assert_eq!(body.kind, ResolvedColumnKind::Collection);
    let chain = &body.join_chain;
    assert_eq!(chain.len(), 2);
    assert_eq!(chain[0].join_id, "collection:lines");
    assert_eq!(chain[0].parent, None);
    assert_eq!(chain[1].join_id, "collection:notes");
    assert_eq!(chain[1].parent.as_deref(), Some("collection:lines"));

    let meta = InMemoryCatalog::new(true);
    let ctx = RewriteContext::with_semantic(&meta, &provider);
    for output in [
        IrDialect::Pg,
        IrDialect::Sqlite,
        IrDialect::Mysql,
        IrDialect::Duckdb,
    ] {
        let parsed = parse_to_ssa(
            "SELECT order_no, note_body, line_count, note_count FROM sales_order_form WHERE note_count > 0",
            IrDialect::Sqlite,
            output,
            Some(&ctx),
        )
        .unwrap_or_else(|error| panic!("lower {:?}: {error}", output));
        dendro_ir::verify(&parsed.module)
            .unwrap_or_else(|errors| panic!("verify {:?}: {errors:?}", output));
        let sql = parsed.emit_sql().expect("emit nested collection SQL");
        assert!(
            sql.contains("LEFT JOIN order_lines AS __dendro_join_0 ON (sales_order_form.id = __dendro_join_0.order_id)"),
            "{:?} sql: {sql}",
            output
        );
        assert!(
            sql.contains("LEFT JOIN order_notes AS __dendro_join_1 ON (__dendro_join_0.line_id = __dendro_join_1.line_id)"),
            "{:?} sql: {sql}",
            output
        );
        assert!(
            sql.contains("__dendro_join_1.body AS note_body"),
            "{:?} sql: {sql}",
            output
        );
        assert!(
            sql.contains("SELECT COUNT(*) FROM order_lines AS __dendro_coll_0 WHERE __dendro_coll_0.order_id = sales_order_form.id"),
            "{:?} sql: {sql}",
            output
        );
        assert!(
            sql.contains("SELECT COUNT(*) FROM order_lines AS __dendro_coll_1_0 JOIN order_notes AS __dendro_coll_1_1 ON __dendro_coll_1_0.line_id = __dendro_coll_1_1.line_id WHERE __dendro_coll_1_0.order_id = sales_order_form.id"),
            "{:?} sql: {sql}",
            output
        );
        let nested_count = ops_named(&parsed.module, "std.collection_count")
            .into_iter()
            .find(|op| attr_int(op, "hop_len") == Some(2))
            .expect("multi-hop collection count op");
        assert_eq!(
            attr_str(nested_count, "hop.0.collection"),
            Some("lines")
        );
        assert_eq!(attr_str(nested_count, "hop.1.relation"), Some("order_notes"));
        assert_eq!(attr_str(nested_count, "hop.1.parent.0"), Some("line_id"));
    }
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn binding_join_parent_errors_fail_closed_at_compile() {
    let unknown_parent = MULTIHOP_BINDING_MODEL.replace(
        "    parent: esg\n    relation: order_metrics",
        "    parent: missing\n    relation: order_metrics",
    );
    let dir = temp_dir("bad_parent");
    fs::write(dir.join("model.yaml"), unknown_parent).expect("write model");
    let err = compile_directory(&dir, "default").expect_err("unknown parent fails");
    assert_eq!(err.code, "semantic_binding");
    assert!(err.message.contains("unknown parent join `missing`"), "{err}");
    let _ = fs::remove_dir_all(dir);

    let cycle = MULTIHOP_BINDING_MODEL.replace(
        "  - id: esg\n    relation: order_esg",
        "  - id: esg\n    parent: metrics\n    relation: order_esg",
    );
    let dir = temp_dir("cycle");
    fs::write(dir.join("model.yaml"), cycle).expect("write model");
    let err = compile_directory(&dir, "default").expect_err("parent cycle fails");
    assert_eq!(err.code, "semantic_binding");
    assert!(err.message.contains("parent cycle"), "{err}");
    let _ = fs::remove_dir_all(dir);

    let self_parent = MULTIHOP_BINDING_MODEL.replace(
        "  - id: esg\n    relation: order_esg",
        "  - id: esg\n    parent: esg\n    relation: order_esg",
    );
    let dir = temp_dir("self_parent");
    fs::write(dir.join("model.yaml"), self_parent).expect("write model");
    let err = compile_directory(&dir, "default").expect_err("self parent fails");
    assert_eq!(err.code, "semantic_binding");
    assert!(err.message.contains("cannot use itself as parent"), "{err}");
    let _ = fs::remove_dir_all(dir);
}
