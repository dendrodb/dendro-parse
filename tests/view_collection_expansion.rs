//! View collection field expansion through multi-column member joins and
//! cross-collection queries (multiple collections + multiple correlated counts).

use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use dendro_ir::channel::Dialect as IrDialect;
use dendro_ir::meta::InMemoryCatalog;
use dendro_ir::observe::RewriteContext;
use dendro_ir::semantic::{BindingJoinKind, ResolvedColumnKind};
use dendro_ir::{Attr, Module, Operation};
use dendro_parse::parse_to_ssa;
use dendro_semantic::{compile_directory, InMemorySemanticProvider};

fn temp_dir(name: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "dendro_view_collection_{name}_{}_{nanos}",
        std::process::id()
    ));
    fs::create_dir_all(&dir).expect("temp dir");
    dir
}

const BASE_MODEL: &str = r#"
apiVersion: dendro.semantic/v1
kind: Entity
id: sales.order
versioning: latest
keys: [{ fields: [id], primary: true }]
fields:
  - { id: id, type: integer, nullable: false, writable: false }
  - { id: order_no, type: string(16), nullable: false, writable: false }
  - { id: tenant_id, type: integer, nullable: false, writable: false }
---
apiVersion: dendro.semantic/v1
kind: Entity
id: sales.order_line
versioning: inherit
keys: [{ fields: [id], primary: true }]
fields:
  - { id: id, type: integer, nullable: false, writable: false }
  - { id: order_id, type: integer, nullable: false, writable: false }
  - { id: tenant_id, type: integer, nullable: false, writable: false }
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
      member_fields: [entity:sales.order_line#order_id, entity:sales.order_line#tenant_id]
      parent_fields: [entity:sales.order#id, entity:sales.order#tenant_id]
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
id: sales.order.form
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
---
apiVersion: dendro.semantic/v1
kind: View
id: sales.order.single
target: aggregate:sales.order
select:
  - "*"
  - "lines.qty"
  - "lines.sku"
  - "payments.amount"
exclude:
  - "lines.sku"
---
apiVersion: dendro.semantic/v1
kind: Binding
id: b.order
target: entity:sales.order
relation: orders
fields: { id: id, order_no: order_number, tenant_id: tenant_id }
---
apiVersion: dendro.semantic/v1
kind: Binding
id: b.line
target: entity:sales.order_line
relation: order_lines
fields: { id: id, order_id: order_id, tenant_id: tenant_id, sku: sku, qty: qty }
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
    fs::write(dir.join("model.yaml"), BASE_MODEL).expect("write fixture");
    let snapshot = compile_directory(&dir, "default").expect("compile fixture");
    (dir, InMemorySemanticProvider::new(snapshot))
}

fn attr_str<'a>(op: &'a Operation, key: &str) -> Option<&'a str> {
    match op.attrs.get(key) {
        Some(Attr::Str(value)) => Some(value.as_str()),
        _ => None,
    }
}

fn ops_named<'a>(module: &'a Module, name: &str) -> Vec<&'a Operation> {
    module.ops.iter().filter(|op| op.name == name).collect()
}

#[test]
fn resolved_view_expands_collection_columns_with_multi_column_join_plans() {
    let (dir, provider) = fixture();
    let snapshot = provider.snapshot();
    let view = snapshot
        .resolve_relation("sales_order_form", IrDialect::Sqlite)
        .expect("resolve view")
        .expect("view resolves");
    assert_eq!(view.collections.len(), 2);
    let lines = view
        .collections
        .iter()
        .find(|collection| collection.name == "lines")
        .unwrap();
    assert_eq!(lines.member_columns, vec!["order_id", "tenant_id"]);
    assert_eq!(lines.parent_columns, vec!["id", "tenant_id"]);
    assert!(lines
        .columns
        .iter()
        .any(|column| column.field_id == "qty" && column.physical_column == "qty"));
    let payments = view
        .collections
        .iter()
        .find(|collection| collection.name == "payments")
        .unwrap();
    assert_eq!(payments.member_columns, vec!["order_id"]);
    assert_eq!(payments.parent_columns, vec!["id"]);

    let line_qty = view.column("line_qty").expect("expanded lines.qty");
    assert_eq!(line_qty.kind, ResolvedColumnKind::Collection);
    assert_eq!(line_qty.physical_column.as_deref(), Some("qty"));
    let join = line_qty.join.as_ref().expect("collection join plan");
    assert_eq!(join.join_id, "collection:lines");
    assert_eq!(join.relation.name, "order_lines");
    assert_eq!(join.kind, BindingJoinKind::Left);
    assert_eq!(join.on.len(), 2);
    assert_eq!(join.on[0].left, "id");
    assert_eq!(join.on[0].right, "order_id");
    assert_eq!(join.on[1].left, "tenant_id");
    assert_eq!(join.on[1].right, "tenant_id");

    let pay_amount = view.column("pay_amount").expect("expanded payments.amount");
    assert_eq!(pay_amount.kind, ResolvedColumnKind::Collection);
    let pay_join = pay_amount.join.as_ref().expect("payment join plan");
    assert_eq!(pay_join.join_id, "collection:payments");
    assert_eq!(pay_join.relation.name, "order_payments");
    assert_eq!(pay_join.on.len(), 1);

    // Explicit `<collection>.<field>` plus exclude removes the excluded field.
    let single = snapshot
        .resolve_relation("sales_order_single", IrDialect::Sqlite)
        .expect("resolve single view")
        .expect("single view resolves");
    assert!(single.column("qty").is_some());
    assert!(single.column("amount").is_some());
    assert!(single.column("sku").is_none());
    assert_eq!(
        single.column("qty").unwrap().kind,
        ResolvedColumnKind::Collection
    );
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn cross_collection_view_query_emits_chained_left_joins_and_correlated_counts() {
    let (dir, provider) = fixture();
    let meta = InMemoryCatalog::new(true);
    let ctx = RewriteContext::with_semantic(&meta, &provider);
    for output in [
        IrDialect::Sqlite,
        IrDialect::Pg,
        IrDialect::Mysql,
        IrDialect::Duckdb,
    ] {
        let parsed = parse_to_ssa(
            "SELECT order_no, line_qty, line_sku, pay_amount, line_count, payment_count \
             FROM sales_order_form WHERE line_qty > 0 AND pay_amount >= 10 ORDER BY order_no",
            IrDialect::Sqlite,
            output,
            Some(&ctx),
        )
        .unwrap_or_else(|error| panic!("lower {:?}: {error}", output));
        dendro_ir::verify(&parsed.module)
            .unwrap_or_else(|errors| panic!("verify {:?}: {errors:?}", output));
        let joins = ops_named(&parsed.module, "std.join");
        assert_eq!(joins.len(), 2, "{:?} joins: {:?}", output, joins);
        assert!(joins
            .iter()
            .all(|join| attr_str(join, "kind") == Some("left")));
        let sql = parsed.emit_sql().expect("emit cross collection query");
        assert!(
            sql.contains("LEFT JOIN order_lines AS __dendro_join_0"),
            "{:?} sql: {sql}",
            output
        );
        assert!(
            sql.contains("LEFT JOIN order_payments AS __dendro_join_1"),
            "{:?} sql: {sql}",
            output
        );
        assert!(
            sql.contains("sales_order_form.id = __dendro_join_0.order_id"),
            "{:?} sql: {sql}",
            output
        );
        assert!(
            sql.contains("sales_order_form.tenant_id = __dendro_join_0.tenant_id"),
            "{:?} sql: {sql}",
            output
        );
        assert!(
            sql.contains("sales_order_form.id = __dendro_join_1.order_id"),
            "{:?} sql: {sql}",
            output
        );
        assert!(
            sql.contains("__dendro_join_0.qty"),
            "{:?} sql: {sql}",
            output
        );
        assert!(
            sql.contains("__dendro_join_1.amount"),
            "{:?} sql: {sql}",
            output
        );
        assert!(
            sql.contains("SELECT COUNT(*) FROM order_lines AS __dendro_coll_0"),
            "{:?} sql: {sql}",
            output
        );
        assert!(
            sql.contains("SELECT COUNT(*) FROM order_payments AS __dendro_coll_1"),
            "{:?} sql: {sql}",
            output
        );
        assert!(
            sql.contains("AS line_qty")
                && sql.contains("AS line_sku")
                && sql.contains("AS pay_amount")
                && sql.contains("AS line_count")
                && sql.contains("AS payment_count"),
            "{:?} sql: {sql}",
            output
        );
        assert!(sql.contains("ORDER BY"), "{:?} sql: {sql}", output);
    }

    // Collection kind/join metadata is carried on the semantic scan attrs.
    let parsed = parse_to_ssa(
        "SELECT line_qty FROM sales_order_single WHERE qty > 0",
        IrDialect::Sqlite,
        IrDialect::Pg,
        Some(&ctx),
    )
    .expect("single collection field query");
    dendro_ir::verify(&parsed.module).expect("verifies");
    let scan = ops_named(&parsed.module, "std.scan")[0];
    let field_len = match scan.attrs.get("semantic.field_len") {
        Some(Attr::Int(value)) => *value as usize,
        _ => 0,
    };
    let mut found = false;
    for index in 0..field_len {
        if attr_str(scan, &format!("semantic.field.{index}.field_id")) == Some("lines.qty") {
            assert_eq!(
                attr_str(scan, &format!("semantic.field.{index}.kind")),
                Some("collection")
            );
            assert_eq!(
                attr_str(scan, &format!("semantic.field.{index}.join_id")),
                Some("collection:lines")
            );
            found = true;
        }
    }
    assert!(found, "collection field attrs missing");
    let sql = parsed.emit_sql().expect("emit single collection query");
    assert!(sql.contains("LEFT JOIN order_lines AS __dendro_join_0"), "{sql}");
    assert!(sql.contains("__dendro_join_0.qty"), "{sql}");

    let _ = fs::remove_dir_all(dir);
}

#[test]
fn view_collection_expansion_name_collisions_and_unknown_fields_fail_closed() {
    let dir = temp_dir("bad");
    // Unaliased lines.* collides with root `id` and `tenant_id`.
    let bad_collision = BASE_MODEL.replace(
        r#"select:
  - "*"
  - field: "lines.*"
    as: line
  - field: "payments.*"
    as: pay"#,
        r#"select:
  - "*"
  - "lines.*"
  - field: "payments.*"
    as: pay"#,
    );
    fs::write(dir.join("model.yaml"), &bad_collision).expect("write collision model");
    let err = compile_directory(&dir, "default").expect_err("collision fails");
    assert_eq!(err.code, "semantic_view");
    assert!(err.message.contains("collides"), "{}", err.message);

    fs::write(
        dir.join("model.yaml"),
        BASE_MODEL.replace(
            r#"  - "lines.qty"
  - "lines.sku"
  - "payments.amount""#,
            r#"  - "lines.missing"
  - "payments.amount""#,
        ),
    )
    .expect("write unknown field model");
    let err = compile_directory(&dir, "default").expect_err("unknown collection field fails");
    assert_eq!(err.code, "semantic_view");
    assert!(
        err.message.contains("unknown field `missing` on collection `lines`"),
        "{}",
        err.message
    );
    let _ = fs::remove_dir_all(dir);
}
