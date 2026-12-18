//! OQL parser/lowering entry (`parse_oql_to_ssa`): semantic-only targets,
//! standard IR SSA expressions, policy reuse, collection expansion and
//! fail-closed diagnostics.

use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use dendro_ir::channel::Dialect as IrDialect;
use dendro_ir::meta::InMemoryCatalog;
use dendro_ir::observe::RewriteContext;
use dendro_ir::semantic::SemanticAccessContext;
use dendro_ir::{Attr, Module, Operation};
use dendro_parse::parse_oql_to_ssa;
use dendro_semantic::{compile_directory, InMemorySemanticProvider};

fn temp_dir(name: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "dendro_oql_{name}_{}_{nanos}",
        std::process::id()
    ));
    fs::create_dir_all(&dir).expect("temp dir");
    dir
}

fn fixture() -> (PathBuf, InMemorySemanticProvider) {
    let dir = temp_dir("fixture");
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
  - { id: state, type: string(16), nullable: false, writable: false }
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
id: sales.order.form
target: aggregate:sales.order
select:
  - "*"
  - field: "lines.qty"
    as: line_qty
  - field: "lines.sku"
    as: line_sku
  - field: "payments.amount"
    as: pay_amount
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
kind: Binding
id: b.order
target: entity:sales.order
relation: orders
fields: { id: id, order_no: order_number, state: state, tenant_id: tenant_id }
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
---
apiVersion: dendro.semantic/v1
kind: Policy
id: row.tenant
resource: entity:sales.order
actions: [read]
effect: allow
roles: [clerk]
condition:
  op: eq
  args:
    - { op: field, ref: "entity:sales.order#tenant_id" }
    - { op: literal, value: 42 }
"#,
    )
    .expect("write OQL fixture");
    let snapshot = compile_directory(&dir, "default").expect("compile OQL fixture");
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

fn oql_with_roles(
    text: &str,
    provider: &InMemorySemanticProvider,
    output: IrDialect,
    roles: &[&str],
) -> Result<dendro_parse::ParsedOql, String> {
    let meta = InMemoryCatalog::new(true);
    let access = SemanticAccessContext::with_roles(roles.iter().copied());
    let ctx = RewriteContext::with_semantic(&meta, provider).with_access_context(&access);
    let parsed = parse_oql_to_ssa(text, output, Some(&ctx))?;
    dendro_ir::verify(&parsed.module).map_err(|errors| format!("{errors:?}"))?;
    Ok(parsed)
}

#[test]
fn oql_lowers_semantic_view_collections_counts_policies_and_clause_order() {
    let (dir, provider) = fixture();
    let parsed = oql_with_roles(
        "SELECT order_no, lines.qty AS qty, pay_amount, line_count, payment_count \
         FROM sales.order.form \
         WHERE lines.qty > 0 AND line_count BETWEEN 1 AND 5 AND order_no IN ('SO-1', 'SO-2') \
         ORDER BY order_no DESC LIMIT 10 OFFSET 2",
        &provider,
        IrDialect::Pg,
        &["clerk"],
    )
    .expect("OQL view query lowers");
    let sql = parsed.emit_sql().expect("emit OQL SQL");
    assert!(sql.contains("FROM orders AS form"), "{sql}");
    assert!(
        sql.contains("LEFT JOIN order_lines AS __dendro_join_0"),
        "{sql}"
    );
    assert!(
        sql.contains("LEFT JOIN order_payments AS __dendro_join_1"),
        "{sql}"
    );
    assert!(
        sql.contains("sales_order_form") || sql.contains("form.id"),
        "join base alias expected: {sql}"
    );
    assert!(sql.contains("tenant_id = 42"), "policy filter injected: {sql}");
    assert!(sql.contains("COUNT(*) FROM order_lines"), "{sql}");
    assert!(sql.contains("COUNT(*) FROM order_payments"), "{sql}");
    assert!(sql.contains("BETWEEN 1 AND 5"), "{sql}");
    assert!(sql.contains("IN ('SO-1', 'SO-2')"), "{sql}");
    assert!(sql.contains("ORDER BY"), "{sql}");
    assert!(sql.contains("DESC"), "{sql}");
    assert!(sql.contains("LIMIT 10"), "{sql}");
    assert!(sql.contains("OFFSET 2"), "{sql}");
    assert!(
        sql.contains("__dendro_join_0.qty AS qty"),
        "projection alias and joined column mapping: {sql}"
    );

    let scan = ops_named(&parsed.module, "std.scan")[0];
    assert_eq!(
        attr_str(scan, "semantic.object_id"),
        Some("view:sales.order.form")
    );
    assert_eq!(attr_str(scan, "semantic.object_kind"), Some("view"));
    assert_eq!(ops_named(&parsed.module, "std.join").len(), 2);
    let counts = ops_named(&parsed.module, "std.collection_count");
    assert!(counts.len() >= 2, "collection counts: {counts:?}");
    assert!(counts
        .iter()
        .any(|op| attr_str(op, "relation") == Some("order_lines")));
    assert!(counts
        .iter()
        .any(|op| attr_str(op, "relation") == Some("order_payments")));
    assert!(!ops_named(&parsed.module, "std.filter").is_empty());
    assert_eq!(ops_named(&parsed.module, "std.sort").len(), 1);
    assert_eq!(ops_named(&parsed.module, "std.limit").len(), 1);
    assert_eq!(ops_named(&parsed.module, "std.project").len(), 1);

    // The same OQL query lowers across every output dialect.
    for output in [
        IrDialect::Sqlite,
        IrDialect::Mysql,
        IrDialect::Duckdb,
        IrDialect::Pg,
    ] {
        let parsed = oql_with_roles(
            "SELECT line_qty FROM sales.order.form WHERE line_qty > 0 LIMIT 1",
            &provider,
            output,
            &["clerk"],
        )
        .unwrap_or_else(|error| panic!("OQL {:?}: {error}", output));
        let sql = parsed.emit_sql().expect("emit OQL dialect SQL");
        assert!(
            sql.contains("LEFT JOIN order_lines AS __dendro_join_0"),
            "{:?} sql: {sql}",
            output
        );
        assert!(sql.contains("LIMIT 1"), "{:?} sql: {sql}", output);
        assert!(sql.contains("tenant_id = 42"), "{:?} sql: {sql}", output);
    }

    // Entity target + expression operators.
    let parsed = oql_with_roles(
        "SELECT order_no, state FROM sales.order \
         WHERE tenant_id >= 40 AND NOT (state = 'closed') AND state NOT IN ('x', 'y') \
           AND order_no IS NOT NULL AND (state BETWEEN 'a' AND 'z')",
        &provider,
        IrDialect::Pg,
        &["clerk"],
    )
    .expect("OQL entity query lowers");
    let sql = parsed.emit_sql().expect("emit entity OQL SQL");
    assert!(sql.contains("FROM orders AS"), "{sql}");
    assert!(sql.contains("tenant_id >= 40"), "{sql}");
    assert!(sql.contains("NOT ((state = 'closed'))"), "{sql}");
    assert!(sql.contains("NOT IN ('x', 'y')"), "{sql}");
    assert!(sql.contains("IS NOT NULL"), "{sql}");
    assert!(sql.contains("BETWEEN 'a' AND 'z'"), "{sql}");
    assert!(sql.contains("tenant_id = 42"), "policy still injected: {sql}");
    let scan = ops_named(&parsed.module, "std.scan")[0];
    assert_eq!(attr_str(scan, "semantic.object_id"), Some("entity:sales.order"));
    assert_eq!(attr_str(scan, "semantic.object_kind"), Some("entity"));

    // DISTINCT projection and arithmetic projection alias.
    let parsed = oql_with_roles(
        "SELECT DISTINCT order_no AS code, tenant_id + 1 AS next_tenant FROM sales.order WHERE tenant_id = 42",
        &provider,
        IrDialect::Sqlite,
        &["clerk"],
    )
    .expect("OQL distinct/arithmetic lowers");
    let sql = parsed.emit_sql().expect("emit distinct OQL SQL");
    assert!(sql.contains("DISTINCT"), "{sql}");
    assert!(sql.contains("AS code"), "{sql}");
    assert!(sql.contains("AS next_tenant"), "{sql}");
    assert_eq!(ops_named(&parsed.module, "std.distinct").len(), 1);
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn oql_fails_closed_for_missing_semantics_unknown_fields_and_unsupported_syntax() {
    let (dir, provider) = fixture();
    let meta = InMemoryCatalog::new(true);
    let ctx = RewriteContext::with_semantic(&meta, &provider);

    // No context / no semantics: OQL never falls back to physical tables.
    let err = parse_oql_to_ssa("SELECT order_no FROM sales.order", IrDialect::Pg, None)
        .expect_err("OQL requires semantic context");
    assert!(err.contains("SemanticProvider"), "{err}");
    let err = parse_oql_to_ssa(
        "SELECT order_no FROM orders",
        IrDialect::Pg,
        Some(&ctx),
    )
    .expect_err("unknown semantic object");
    assert!(err.contains("is not a known semantic entity or view"), "{err}");

    let err = oql_with_roles(
        "SELECT nope FROM sales.order.form",
        &provider,
        IrDialect::Pg,
        &["clerk"],
    )
    .expect_err("unknown field");
    assert!(err.contains("does not exist"), "{err}");

    let err = oql_with_roles(
        "SELECT other.order_no FROM sales.order.form",
        &provider,
        IrDialect::Pg,
        &["clerk"],
    )
    .expect_err("unknown qualifier");
    assert!(err.contains("does not match"), "{err}");

    let err = oql_with_roles(
        "SELECT order_no FROM sales.order WHERE order_no",
        &provider,
        IrDialect::Pg,
        &["clerk"],
    )
    .expect_err("non-boolean WHERE");
    assert!(err.contains("WHERE clause must be a boolean"), "{err}");

    let err = oql_with_roles(
        "SELECT order_no AS x, state AS x FROM sales.order",
        &provider,
        IrDialect::Pg,
        &["clerk"],
    )
    .expect_err("duplicate alias");
    assert!(err.contains("duplicate projection output name"), "{err}");

    let err = oql_with_roles(
        "SELECT tenant_id + 1 FROM sales.order",
        &provider,
        IrDialect::Pg,
        &["clerk"],
    )
    .expect_err("non-field projection needs alias");
    assert!(err.contains("require an AS alias"), "{err}");

    let err = oql_with_roles(
        "SELECT upper(order_no) FROM sales.order",
        &provider,
        IrDialect::Pg,
        &["clerk"],
    )
    .expect_err("function calls unsupported");
    assert!(err.contains("function calls are not supported"), "{err}");

    let err = oql_with_roles(
        "SELECT order_no FROM sales.order WHERE state = 'open' trailing",
        &provider,
        IrDialect::Pg,
        &["clerk"],
    )
    .expect_err("trailing tokens");
    assert!(err.contains("unexpected trailing tokens"), "{err}");

    let err = oql_with_roles(
        "SELECT order_no FROM sales.order WHERE state = 'unterminated",
        &provider,
        IrDialect::Pg,
        &["clerk"],
    )
    .expect_err("unterminated string");
    assert!(err.contains("unterminated string literal"), "{err}");

    // Policy-protected semantic scans reject wildcard projection even in OQL.
    let err = oql_with_roles(
        "SELECT * FROM sales.order.form",
        &provider,
        IrDialect::Pg,
        &["clerk"],
    )
    .expect_err("wildcard policy protection");
    assert!(err.contains("wildcard projection is not allowed"), "{err}");

    let _ = fs::remove_dir_all(dir);
}
