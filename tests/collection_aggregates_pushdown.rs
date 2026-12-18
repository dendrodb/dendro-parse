//! Collection aggregate expressions, many-to-many dedup and large-result gap.

use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use dendro_ir::channel::Dialect as IrDialect;
use dendro_ir::meta::{InMemoryCatalog, ObjectName};
use dendro_ir::observe::{
    InMemoryObservability,
    RelationObservation,
};
use dendro_aef::RewriteContext;
use dendro_ir::{Attr, Module, Operation};
use dendro_parse::parse_to_ssa;
use dendro_semantic::{compile_directory, InMemorySemanticProvider};

fn temp_dir(name: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "dendro_collection_agg_{name}_{}_{nanos}",
        std::process::id()
    ));
    fs::create_dir_all(&dir).expect("temp dir");
    dir
}

const MODEL: &str = r#"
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
  - { id: qty, type: integer, nullable: false, writable: false }
---
apiVersion: dendro.semantic/v1
kind: Entity
id: sales.payment
versioning: inherit
keys: [{ fields: [id], primary: true }]
fields:
  - { id: id, type: integer, nullable: false, writable: false }
  - { id: order_id, type: integer, nullable: false, writable: false }
  - { id: amount, type: integer, nullable: false, writable: false }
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
  - entity: entity:sales.payment
    role: child
    parent: entity:sales.order
    ownership: owned
    collection: payments
    cardinality: many
    versioning: inherit
    join:
      member_fields: [entity:sales.payment#order_id]
      parent_fields: [entity:sales.order#id]
---
apiVersion: dendro.semantic/v1
kind: View
id: sales.order.report
target: aggregate:sales.order
select:
  - "*"
  - field: "lines.*"
    as: line
  - field: "payments.*"
    as: pay
fields:
  - id: line_count
    type: integer
    nullable: false
    writable: false
    derived:
      op: count
      input: { op: collection, ref: lines }
  - id: payment_count
    type: integer
    nullable: false
    writable: false
    derived:
      op: count
      input: { op: collection, ref: payments }
  - id: line_qty_total
    type: integer
    nullable: false
    writable: false
    derived:
      op: sum
      input: { op: collection, ref: lines }
      field: { op: field, ref: "entity:sales.order_line#qty" }
  - id: line_qty_distinct_total
    type: integer
    nullable: false
    writable: false
    derived:
      op: sum
      input: { op: collection, ref: lines }
      field: { op: field, ref: "entity:sales.order_line#qty" }
      distinct: true
  - id: line_qty_avg
    type: decimal(18,2)
    nullable: true
    writable: false
    derived:
      op: avg
      input: { op: collection, ref: lines }
      field: { op: field, ref: "entity:sales.order_line#qty" }
  - id: line_qty_min
    type: integer
    nullable: true
    writable: false
    derived:
      op: min
      input: { op: collection, ref: lines }
      field: { op: field, ref: "entity:sales.order_line#qty" }
  - id: line_qty_max
    type: integer
    nullable: true
    writable: false
    derived:
      op: max
      input: { op: collection, ref: lines }
      field: { op: field, ref: "entity:sales.order_line#qty" }
  - id: line_sku_min
    type: string(16)
    nullable: true
    writable: false
    derived:
      op: min
      input: { op: collection, ref: lines }
      field: { op: field, ref: "entity:sales.order_line#sku" }
  - id: distinct_skus
    type: integer
    nullable: false
    writable: false
    derived:
      op: count_distinct
      input: { op: collection, ref: lines }
      field: { op: field, ref: "entity:sales.order_line#sku" }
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
fields: { id: id, order_id: order_id, sku: sku, qty: qty }
---
apiVersion: dendro.semantic/v1
kind: Binding
id: b.payment
target: entity:sales.payment
relation: order_payments
fields: { id: id, order_id: order_id, amount: amount }
"#;

fn fixture() -> (PathBuf, InMemorySemanticProvider) {
    let dir = temp_dir("fixture");
    fs::write(dir.join("model.yaml"), MODEL).expect("write model");
    let snapshot = compile_directory(&dir, "default").expect("compile fixture");
    (dir, InMemorySemanticProvider::new(snapshot))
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

fn ops_named<'a>(module: &'a Module, name: &str) -> Vec<&'a Operation> {
    module.ops.iter().filter(|op| op.name == name).collect()
}

fn lower(
    sql: &str,
    provider: &InMemorySemanticProvider,
    output: IrDialect,
    obs: Option<&InMemoryObservability>,
) -> dendro_parse::ParsedSsa {
    let meta = InMemoryCatalog::new(true);
    let ctx = match obs {
        Some(obs) => RewriteContext::with_observability_and_semantic(&meta, obs, provider),
        None => RewriteContext::with_semantic(&meta, provider),
    };
    let parsed = parse_to_ssa(sql, IrDialect::Sqlite, output, Some(&ctx)).expect("lower");
    dendro_ir::verify(&parsed.module).expect("verify");
    parsed
}

#[test]
fn collection_aggregate_fields_lower_and_emit_correlated_aggregates() {
    let (dir, provider) = fixture();
    let parsed = lower(
        "SELECT order_no, line_count, payment_count, line_qty_total, line_qty_distinct_total, \
         line_qty_avg, line_qty_min, line_qty_max, line_sku_min, distinct_skus \
         FROM sales_order_report ORDER BY order_no",
        &provider,
        IrDialect::Pg,
        None,
    );
    let sql = parsed.emit_sql().expect("emit");
    assert!(sql.contains("COALESCE(SUM(__dendro_coll_0.qty), 0)"), "{sql}");
    assert!(sql.contains("COALESCE(SUM(DISTINCT __dendro_coll_0.qty), 0)"), "{sql}");
    assert!(sql.contains("AVG(__dendro_coll_0.qty)"), "{sql}");
    assert!(sql.contains("MIN(__dendro_coll_0.qty)"), "{sql}");
    assert!(sql.contains("MAX(__dendro_coll_0.qty)"), "{sql}");
    assert!(sql.contains("MIN(__dendro_coll_0.sku)"), "{sql}");
    assert!(sql.contains("COUNT(DISTINCT __dendro_coll_0.sku)"), "{sql}");
    assert!(sql.contains("COUNT(*) FROM order_lines AS __dendro_coll_0"), "{sql}");
    assert!(sql.contains("COUNT(*) FROM order_payments AS __dendro_coll_1"), "{sql}");
    assert!(
        sql.contains("FROM order_lines AS __dendro_coll_0 WHERE __dendro_coll_0.order_id = sales_order_report.id"),
        "{sql}"
    );
    let aggregates = ops_named(&parsed.module, "std.collection_aggregate");
    assert_eq!(aggregates.len(), 7, "{aggregates:?}");
    assert!(aggregates.iter().any(|op| {
        attr_str(op, "function") == Some("sum")
            && attr_str(op, "field") == Some("qty")
            && attr_bool(op, "distinct") == Some(false)
    }));
    assert!(aggregates.iter().any(|op| {
        attr_str(op, "function") == Some("sum")
            && attr_bool(op, "distinct") == Some(true)
    }));
    assert!(aggregates.iter().any(|op| {
        attr_str(op, "function") == Some("count_distinct")
            && attr_bool(op, "distinct") == Some(true)
            && attr_str(op, "field") == Some("sku")
    }));
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn invalid_collection_aggregate_expressions_fail_closed() {
    let base = MODEL;
    let cases = [
        (
            "      op: min\n      input: { op: collection, ref: lines }\n      field: { op: field, ref: \"entity:sales.order#order_no\" }",
            "outside its scope",
        ),
        (
            "      op: sum\n      input: { op: collection, ref: lines }\n      field: { op: field, ref: \"entity:sales.order_line#sku\" }",
            "numeric member field",
        ),
        (
            "      op: count_distinct\n      input: { op: collection, ref: lines }\n      field: { op: field, ref: \"entity:sales.order_line#qty\" }\n      distinct: true",
            "does not allow key `distinct`",
        ),
        (
            "      op: sum\n      input: { op: collection, ref: missing }\n      field: { op: field, ref: \"entity:sales.order_line#qty\" }",
            "not a member of aggregate",
        ),
        (
            "      op: avg\n      input: { op: collection, ref: lines }\n      field: { op: field, ref: \"entity:sales.order_line#qty\" }\n      distinct: \"yes\"",
            "distinct must be a boolean",
        ),
    ];
    for (index, (derived, needle)) in cases.into_iter().enumerate() {
        let dir = temp_dir(&format!("bad_{index}"));
        let marker = "  - id: distinct_skus\n    type: integer\n    nullable: false\n    writable: false\n    derived:\n      op: count_distinct\n      input: { op: collection, ref: lines }\n      field: { op: field, ref: \"entity:sales.order_line#sku\" }";
        assert!(MODEL.contains(marker), "fixture marker missing");
        let model = MODEL.replace(
            marker,
            &format!(
                "  - id: distinct_skus\n    type: integer\n    nullable: false\n    writable: false\n    derived:\n{derived}"
            ),
        );
        fs::write(dir.join("model.yaml"), model).expect("write bad model");
        let err = compile_directory(&dir, "default").expect_err("invalid aggregate must fail");
        assert_eq!(err.code, "semantic_expr", "case {index}: {err}");
        assert!(err.message.contains(needle), "case {index}: {err}");
        let _ = fs::remove_dir_all(dir);
    }
    let _ = base;
}

#[test]
fn many_to_many_root_projection_is_deduplicated_while_collection_projection_is_not() {
    let (dir, provider) = fixture();
    let parsed = lower(
        "SELECT order_no FROM sales_order_report WHERE line_qty > 0 AND pay_amount >= 10 ORDER BY order_no",
        &provider,
        IrDialect::Pg,
        None,
    );
    assert_eq!(ops_named(&parsed.module, "std.join").len(), 2);
    let projects = ops_named(&parsed.module, "std.project");
    assert_eq!(projects.len(), 1);
    assert_eq!(attr_bool(projects[0], "semantic.dedup"), Some(true));
    assert_eq!(
        attr_str(projects[0], "semantic.dedup_reason"),
        Some("many_to_many_root_projection")
    );
    assert_eq!(attr_int(projects[0], "semantic.dedup_collection_joins"), Some(2));
    let sql = parsed.emit_sql().expect("emit dedup SQL");
    assert!(sql.contains("SELECT DISTINCT order_number"), "{sql}");
    assert!(sql.contains("LEFT JOIN order_lines AS __dendro_join_0"), "{sql}");
    assert!(sql.contains("LEFT JOIN order_payments AS __dendro_join_1"), "{sql}");

    let with_collection = lower(
        "SELECT order_no, line_qty FROM sales_order_report WHERE line_qty > 0",
        &provider,
        IrDialect::Pg,
        None,
    );
    let project = ops_named(&with_collection.module, "std.project")[0];
    assert_eq!(attr_bool(project, "semantic.dedup"), None);
    let sql = with_collection.emit_sql().expect("emit collection projection SQL");
    assert!(!sql.contains("SELECT DISTINCT"), "{sql}");
    assert!(sql.contains("__dendro_join_0.qty"), "{sql}");

    let _ = fs::remove_dir_all(dir);
}

#[test]
fn paginated_collection_aggregates_push_down_to_grouped_left_joins() {
    let (dir, provider) = fixture();
    let parsed = lower(
        "SELECT order_no, line_count, payment_count, line_qty_total \
         FROM sales_order_report WHERE order_no = 'SO-1' ORDER BY order_no LIMIT 5",
        &provider,
        IrDialect::Pg,
        None,
    );
    let scan = ops_named(&parsed.module, "std.scan")[0];
    assert_eq!(attr_bool(scan, "cost.aggregate_pushdown"), Some(true));
    assert_eq!(
        attr_str(scan, "cost.aggregate_pushdown_reason"),
        Some("pagination_grouped_aggregate")
    );
    assert_eq!(attr_int(scan, "cost.aggregate_pushdown_count"), Some(3));
    let derived = ops_named(&parsed.module, "std.derived_aggregate");
    assert_eq!(derived.len(), 3);
    assert_eq!(ops_named(&parsed.module, "std.join").len(), 3);
    assert!(ops_named(&parsed.module, "std.join")
        .iter()
        .all(|join| attr_str(join, "kind") == Some("left")));
    let sql = parsed.emit_sql().expect("emit pushdown SQL");
    assert!(
        sql.contains("LEFT JOIN (SELECT COUNT(*) AS __value, __dendro_coll_0.order_id AS __k0 FROM order_lines AS __dendro_coll_0 GROUP BY __dendro_coll_0.order_id) AS __dendro_agg_0"),
        "{sql}"
    );
    assert!(
        sql.contains("LEFT JOIN (SELECT COALESCE(SUM(__dendro_coll_0.qty), 0) AS __value, __dendro_coll_0.order_id AS __k0 FROM order_lines AS __dendro_coll_0 GROUP BY __dendro_coll_0.order_id) AS __dendro_agg_2"),
        "{sql}"
    );
    assert!(sql.contains("COALESCE(__dendro_agg_0.__value, 0) AS line_count"), "{sql}");
    assert!(sql.contains("COALESCE(__dendro_agg_1.__value, 0) AS payment_count"), "{sql}");
    assert!(sql.contains("COALESCE(__dendro_agg_2.__value, 0) AS line_qty_total"), "{sql}");
    assert!(sql.contains("LIMIT 5"), "{sql}");
    assert!(
        !sql.contains("WHERE __dendro_coll_0.order_id = sales_order_report.id"),
        "{sql}"
    );
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn large_row_statistics_trigger_aggregate_pushdown_without_pagination() {
    let (dir, provider) = fixture();
    let mut obs = InMemoryObservability::new();
    obs.record_relation(RelationObservation {
        relation: ObjectName::simple("orders"),
        estimated_rows: Some(5000),
        live_rows: Some(5000),
        ..Default::default()
    });
    let parsed = lower(
        "SELECT order_no, line_count, distinct_skus, line_sku_min FROM sales_order_report",
        &provider,
        IrDialect::Sqlite,
        Some(&obs),
    );
    let scan = ops_named(&parsed.module, "std.scan")[0];
    assert_eq!(attr_bool(scan, "cost.aggregate_pushdown"), Some(true));
    assert_eq!(
        attr_str(scan, "cost.aggregate_pushdown_reason"),
        Some("large_result_grouped_aggregate")
    );
    assert_eq!(attr_int(scan, "cost.aggregate_pushdown_count"), Some(3));
    assert_eq!(attr_int(scan, "cost.aggregate_pushdown_rows"), Some(5000));
    let sql = parsed.emit_sql().expect("emit large result SQL");
    assert!(sql.contains("LEFT JOIN (SELECT COUNT(*) AS __value"), "{sql}");
    assert!(sql.contains("COUNT(DISTINCT __dendro_coll_0.sku)"), "{sql}");
    assert!(sql.contains("MIN(__dendro_coll_0.sku)"), "{sql}");
    assert!(sql.contains("GROUP BY __dendro_coll_0.order_id"), "{sql}");

    // Without statistics or pagination the correlated form is retained.
    let plain = lower(
        "SELECT order_no, line_count FROM sales_order_report",
        &provider,
        IrDialect::Pg,
        None,
    );
    let scan = ops_named(&plain.module, "std.scan")[0];
    assert_eq!(attr_bool(scan, "cost.aggregate_pushdown"), None);
    assert!(ops_named(&plain.module, "std.derived_aggregate").is_empty());
    let sql = plain.emit_sql().expect("emit correlated SQL");
    assert!(sql.contains("(SELECT COUNT(*) FROM order_lines AS __dendro_coll_0 WHERE __dendro_coll_0.order_id = sales_order_report.id)"), "{sql}");
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn nested_collection_aggregate_follows_multi_hop_join_chain() {
    let dir = temp_dir("nested");
    fs::write(
        dir.join("model.yaml"),
        r#"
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
id: sales.line
versioning: inherit
keys: [{ fields: [id], primary: true }]
fields:
  - { id: id, type: integer, nullable: false, writable: false }
  - { id: order_id, type: integer, nullable: false, writable: false }
---
apiVersion: dendro.semantic/v1
kind: Entity
id: sales.note
versioning: inherit
keys: [{ fields: [id], primary: true }]
fields:
  - { id: id, type: integer, nullable: false, writable: false }
  - { id: line_id, type: integer, nullable: false, writable: false }
  - { id: body, type: string(32), nullable: true, writable: false }
---
apiVersion: dendro.semantic/v1
kind: Aggregate
id: sales.order
root: entity:sales.order
members:
  - entity: entity:sales.line
    role: child
    parent: entity:sales.order
    ownership: owned
    collection: lines
    cardinality: many
    versioning: inherit
    join:
      member_fields: [entity:sales.line#order_id]
      parent_fields: [entity:sales.order#id]
  - entity: entity:sales.note
    role: detail
    parent: entity:sales.line
    ownership: owned
    collection: notes
    cardinality: many
    versioning: inherit
    join:
      member_fields: [entity:sales.note#line_id]
      parent_fields: [entity:sales.line#id]
---
apiVersion: dendro.semantic/v1
kind: View
id: sales.order.notes
target: aggregate:sales.order
select: ["*"]
fields:
  - id: note_body_max
    type: string(32)
    nullable: true
    writable: false
    derived:
      op: max
      input: { op: collection, ref: notes }
      field: { op: field, ref: "entity:sales.note#body" }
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
target: entity:sales.line
relation: order_lines
fields: { id: id, order_id: order_id }
---
apiVersion: dendro.semantic/v1
kind: Binding
id: b.note
target: entity:sales.note
relation: order_notes
fields: { id: id, line_id: line_id, body: body }
"#,
    )
    .expect("write nested model");
    let snapshot = compile_directory(&dir, "default").expect("compile nested model");
    let provider = InMemorySemanticProvider::new(snapshot);
    let parsed = lower(
        "SELECT order_no, note_body_max FROM sales_order_notes",
        &provider,
        IrDialect::Pg,
        None,
    );
    let sql = parsed.emit_sql().expect("emit nested aggregate");
    assert!(sql.contains("MAX(__dendro_coll_0_1.body)"), "{sql}");
    assert!(
        sql.contains("JOIN order_notes AS __dendro_coll_0_1 ON __dendro_coll_0_0.id = __dendro_coll_0_1.line_id"),
        "{sql}"
    );
    assert!(sql.contains("WHERE __dendro_coll_0_0.order_id = sales_order_notes.id"), "{sql}");
    let aggregate = ops_named(&parsed.module, "std.collection_aggregate");
    assert_eq!(aggregate.len(), 1);
    assert_eq!(attr_str(aggregate[0], "function"), Some("max"));
    assert_eq!(attr_str(aggregate[0], "field"), Some("body"));
    assert_eq!(attr_int(aggregate[0], "hop_len"), Some(2));
    let _ = fs::remove_dir_all(dir);
}
