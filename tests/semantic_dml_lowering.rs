//! SQL INSERT/UPDATE/DELETE through `parse_to_ssa` into `std.insert` /
//! `std.update` / `std.delete` with semantic field/row policy injection.

use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use dendro_ir::channel::Dialect as IrDialect;
use dendro_ir::meta::InMemoryCatalog;
use dendro_ir::observe::RewriteContext;
use dendro_ir::semantic::SemanticAccessContext;
use dendro_ir::{Attr, Module, Operation};
use dendro_parse::parse_to_ssa;
use dendro_semantic::{compile_directory, InMemorySemanticProvider};

fn temp_dir(name: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "dendro_parse_dml_{name}_{}_{nanos}",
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
  - { id: id, type: integer, nullable: false, writable: true }
  - { id: tenant_id, type: integer, nullable: false, writable: true }
  - { id: status, type: string(16), nullable: true, writable: true }
  - { id: order_no, type: string(16), nullable: true, writable: true }
  - { id: note, type: string(32), nullable: true, writable: true }
  - { id: credit, type: integer, nullable: true, writable: true, sensitive: true }
  - { id: immutable_code, type: string(8), nullable: true, writable: false }
---
apiVersion: dendro.semantic/v1
kind: View
id: sales.order.form
target: entity:sales.order
select: ["*"]
---
apiVersion: dendro.semantic/v1
kind: Binding
id: b.order
target: entity:sales.order
relation: orders
fields:
  id: id
  tenant_id: tenant_id
  status: status
  order_no: order_number
  note: note
  credit: credit
  immutable_code: immutable_code
write:
  { op: update, relation: orders, keys: [id] }
---
apiVersion: dendro.semantic/v1
kind: Policy
id: row.write_tenant
resource: entity:sales.order
actions: [write]
effect: allow
roles: [clerk]
condition:
  op: eq
  args:
    - { op: field, ref: "entity:sales.order#tenant_id" }
    - { op: literal, value: 42 }
---
apiVersion: dendro.semantic/v1
kind: Policy
id: deny.credit.write
resource: entity:sales.order
fields: [entity:sales.order#credit]
actions: [write]
effect: deny
roles: []
---
apiVersion: dendro.semantic/v1
kind: Policy
id: allow.credit.read
resource: entity:sales.order
fields: [entity:sales.order#credit]
actions: [read]
effect: allow
roles: [finance]
"#,
    )
    .expect("write fixture");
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

fn op_named<'a>(module: &'a Module, name: &str) -> &'a Operation {
    module
        .ops
        .iter()
        .find(|op| op.name == name)
        .unwrap_or_else(|| panic!("missing {name} op"))
}

fn lower(
    sql: &str,
    provider: &InMemorySemanticProvider,
    roles: &[&str],
) -> Result<(dendro_parse::ParsedSsa, String), String> {
    let meta = InMemoryCatalog::new(true);
    let access = SemanticAccessContext::with_roles(roles.iter().copied());
    let ctx = RewriteContext::with_semantic(&meta, provider).with_access_context(&access);
    let parsed = parse_to_ssa(sql, IrDialect::Sqlite, IrDialect::Sqlite, Some(&ctx))?;
    dendro_ir::verify(&parsed.module).map_err(|errors| format!("{errors:?}"))?;
    let sql = parsed.emit_sql()?;
    Ok((parsed, sql))
}

#[test]
fn insert_lowers_to_std_insert_with_semantic_columns_and_row_policy() {
    let (dir, provider) = fixture();
    let (parsed, sql) = lower(
        "INSERT INTO sales_order (id, tenant_id, status, order_no, note) VALUES (1, 42, 'open', 'SO-1', 'hello')",
        &provider,
        &["clerk"],
    )
    .expect("insert lowers");
    let insert = op_named(&parsed.module, "std.insert");
    assert_eq!(attr_str(insert, "semantic.object_id"), Some("entity:sales.order"));
    assert_eq!(attr_str(insert, "semantic.binding_id"), Some("b.order"));
    assert_eq!(attr_str(insert, "semantic.object_kind"), Some("entity"));
    assert_eq!(attr_bool(insert, "semantic.policy.write_policy_checked"), Some(true));
    assert_eq!(attr_bool(insert, "semantic.policy.row_filtered"), Some(true));
    assert_eq!(attr_str(insert, "columns.3"), Some("order_number"));
    assert_eq!(attr_str(insert, "columns.1"), Some("tenant_id"));
    let table = op_named(&parsed.module, "std.table");
    assert_eq!(attr_str(table, "name"), Some("orders"));
    assert!(sql.contains("INSERT INTO orders"), "{sql}");
    assert!(sql.contains("__dendro_insert"), "{sql}");
    assert!(sql.contains("tenant_id = 42"), "{sql}");
    assert!(sql.contains("'SO-1' AS order_number"), "{sql}");
    assert!(sql.contains("order_number, note)"), "{sql}");
    assert!(sql.contains("WHERE"), "{sql}");

    // Write field deny / non-writable / missing explicit column list fail closed.
    let err = lower(
        "INSERT INTO sales_order (id, tenant_id, credit) VALUES (1, 42, 99)",
        &provider,
        &["clerk", "finance"],
    )
    .expect_err("credit write deny");
    assert!(err.contains("denied write field `credit`"), "{err}");
    let err = lower(
        "INSERT INTO sales_order (id, tenant_id, immutable_code) VALUES (1, 42, 'X')",
        &provider,
        &["clerk"],
    )
    .expect_err("non-writable field");
    assert!(err.contains("not writable"), "{err}");
    let err = lower(
        "INSERT INTO sales_order VALUES (1, 42, 'open', 'SO-1', 'hi', 1, 'X')",
        &provider,
        &["clerk"],
    )
    .expect_err("semantic insert requires columns");
    assert!(err.contains("requires an explicit column list"), "{err}");
    let err = lower(
        "INSERT INTO sales_order (id, tenant_id) VALUES (1, 42), (2, 42)",
        &provider,
        &["clerk"],
    )
    .expect_err("multi-row insert unsupported");
    assert!(err.contains("multi-row"), "{err}");
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn update_lowers_to_std_update_with_assignment_column_mapping_and_row_filter() {
    let (dir, provider) = fixture();
    let (parsed, sql) = lower(
        "UPDATE sales_order SET status = 'done', order_no = 'SO-2' WHERE id = 1",
        &provider,
        &["clerk"],
    )
    .expect("update lowers");
    let update = op_named(&parsed.module, "std.update");
    assert_eq!(attr_str(update, "semantic.object_id"), Some("entity:sales.order"));
    assert_eq!(attr_str(update, "alias"), Some("sales_order"));
    assert_eq!(attr_bool(update, "semantic.policy.row_filtered"), Some(true));
    let logic = op_named(&parsed.module, "std.logic");
    assert_eq!(attr_str(logic, "op"), Some("AND"));
    assert!(sql.contains("UPDATE orders AS sales_order SET"), "{sql}");
    assert!(sql.contains("status = 'done'"), "{sql}");
    assert!(sql.contains("order_number = 'SO-2'"), "{sql}");
    assert!(sql.contains("tenant_id = 42"), "{sql}");
    assert!(sql.contains("WHERE"), "{sql}");

    // Assignment field policy denial and non-writable columns.
    let err = lower(
        "UPDATE sales_order SET credit = 10 WHERE id = 1",
        &provider,
        &["clerk", "finance"],
    )
    .expect_err("credit update denied");
    assert!(err.contains("denied write field `credit`"), "{err}");
    let err = lower(
        "UPDATE sales_order SET immutable_code = 'X' WHERE id = 1",
        &provider,
        &["clerk"],
    )
    .expect_err("non-writable update");
    assert!(err.contains("not writable"), "{err}");

    // Predicate sensitive read field requires allow role.
    let err = lower(
        "UPDATE sales_order SET note = 'audited' WHERE credit > 100",
        &provider,
        &["clerk"],
    )
    .expect_err("sensitive predicate denied without finance");
    assert!(err.contains("sensitive field `credit`"), "{err}");
    let (_, sql) = lower(
        "UPDATE sales_order SET note = 'audited' WHERE credit > 100",
        &provider,
        &["clerk", "finance"],
    )
    .expect("sensitive predicate allowed with finance");
    assert!(sql.contains("credit > 100"), "{sql}");
    assert!(sql.contains("tenant_id = 42"), "{sql}");
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn delete_lowers_to_std_delete_with_write_row_filter_and_predicate_read_policy() {
    let (dir, provider) = fixture();
    let (parsed, sql) = lower(
        "DELETE FROM sales_order WHERE id = 1",
        &provider,
        &["clerk"],
    )
    .expect("delete lowers");
    let delete = op_named(&parsed.module, "std.delete");
    assert_eq!(attr_str(delete, "semantic.object_id"), Some("entity:sales.order"));
    assert_eq!(attr_str(delete, "alias"), Some("sales_order"));
    assert_eq!(attr_bool(delete, "semantic.policy.row_filtered"), Some(true));
    assert!(sql.contains("DELETE FROM orders AS sales_order WHERE"), "{sql}");
    assert!(sql.contains("tenant_id = 42"), "{sql}");

    // No user WHERE still gets the write row policy predicate.
    let (_, sql) = lower("DELETE FROM sales_order", &provider, &["clerk"]).expect("delete all");
    assert!(sql.contains("DELETE FROM orders AS sales_order WHERE"), "{sql}");
    assert!(sql.contains("tenant_id = 42"), "{sql}");

    // Predicate sensitive field read policy is enforced.
    let err = lower(
        "DELETE FROM sales_order WHERE credit > 150",
        &provider,
        &["clerk"],
    )
    .expect_err("sensitive predicate denied");
    assert!(err.contains("sensitive field `credit`"), "{err}");
    let (_, sql) = lower(
        "DELETE FROM sales_order WHERE credit > 150",
        &provider,
        &["clerk", "finance"],
    )
    .expect("sensitive predicate allowed");
    assert!(sql.contains("credit > 150"), "{sql}");
    assert!(sql.contains("tenant_id = 42"), "{sql}");
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn dml_rejects_views_and_unsupported_forms_fail_closed() {
    let (dir, provider) = fixture();
    let err = lower(
        "UPDATE sales_order_form SET status = 'x' WHERE id = 1",
        &provider,
        &["clerk"],
    )
    .expect_err("view target read-only");
    assert!(err.contains("read-only"), "{err}");

    let err = lower(
        "INSERT INTO sales_order (id, tenant_id) VALUES (1, 42) RETURNING id",
        &provider,
        &["clerk"],
    )
    .expect_err("returning unsupported");
    assert!(err.contains("RETURNING"), "{err}");

    let err = lower(
        "INSERT INTO sales_order (id, tenant_id) VALUES (1, 42) ON CONFLICT (id) DO NOTHING",
        &provider,
        &["clerk"],
    )
    .expect_err("upsert unsupported");
    assert!(err.contains("ON CONFLICT"), "{err}");

    let err = lower(
        "UPDATE sales_order SET status = 'x' RETURNING id",
        &provider,
        &["clerk"],
    )
    .expect_err("update returning unsupported");
    assert!(err.contains("RETURNING"), "{err}");

    let err = lower(
        "/* comment */ DELETE FROM sales_order WHERE id = 1",
        &provider,
        &["clerk"],
    )
    .expect_err("comments unsupported");
    assert!(err.contains("comments/trivia"), "{err}");
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn dml_emits_for_all_output_dialects() {
    let (dir, provider) = fixture();
    let meta = InMemoryCatalog::new(true);
    let access = SemanticAccessContext::with_roles(["clerk"]);
    let ctx = RewriteContext::with_semantic(&meta, &provider).with_access_context(&access);
    let statements = [
        ("INSERT INTO sales_order (id, tenant_id, status, order_no) VALUES (1, 42, 'open', 'SO-1')", "INSERT INTO"),
        ("UPDATE sales_order SET status = 'done', order_no = 'SO-2' WHERE id = 1", "UPDATE"),
        ("DELETE FROM sales_order WHERE id = 1", "DELETE FROM"),
    ];
    for output in [IrDialect::Pg, IrDialect::Mysql, IrDialect::Duckdb] {
        for (input, prefix) in statements {
            let parsed = parse_to_ssa(input, IrDialect::Sqlite, output, Some(&ctx))
                .unwrap_or_else(|error| panic!("{output:?} {input}: {error}"));
            dendro_ir::verify(&parsed.module)
                .unwrap_or_else(|errors| panic!("{output:?} verify: {errors:?}"));
            let sql = parsed.emit_sql().expect("emit DML");
            assert!(sql.starts_with(prefix), "{output:?}: {sql}");
            assert!(sql.contains("tenant_id = 42") || sql.contains("orders"), "{output:?}: {sql}");
        }
    }
    let _ = fs::remove_dir_all(dir);
}
