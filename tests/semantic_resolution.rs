//! Semantic fallback resolution in lowering: physical metadata first, then
//! entity/view resolution through a separate `SemanticProvider`.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use dendro_ir::channel::Dialect as IrDialect;
use dendro_ir::meta::{
    ColumnDef, InMemoryCatalog, Nullable, Scope, SqlType, TableConstraints, TableDef, TableName,
};
use dendro_ir::observe::RewriteContext;
use dendro_parse::sqlite::{emit_sql as emit_sqlite_sql, parse_sqlite_to_ssa};
use dendro_parse::{parse_to_ssa, ParsedSsa};
use dendro_semantic::{compile_directory, InMemorySemanticProvider};

fn temp_dir(name: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "dendro_parse_semantic_{name}_{}_{nanos}",
        std::process::id()
    ));
    fs::create_dir_all(&dir).expect("temp dir");
    dir
}

#[allow(clippy::too_many_arguments)]
fn write_fixture(dir: &Path) {
    fs::write(
        dir.join("semantic.yaml"),
        r#"
apiVersion: dendro.semantic/v1
kind: Entity
id: sales.order
label: Sales Order
versioning: latest
extensible:
  fields: true
keys:
  - fields: [id]
    primary: true
fields:
  - { id: id, type: uuid, nullable: false, writable: false }
  - { id: order_no, type: string(32), nullable: false, writable: false }
  - id: total_with_tax
    type: "decimal(18,2)"
    nullable: false
    writable: false
    derived:
      op: add
      args:
        - { op: field, ref: "entity:sales.order#order_no" }
        - { op: literal, value: "x" }
---
apiVersion: dendro.semantic/v1
kind: Extension
id: acme.esg
version: "1.0.0"
namespace: acme
target: entity:sales.order
fields:
  - { id: eco_level, type: string(1), nullable: true, writable: false }
---
apiVersion: dendro.semantic/v1
kind: Binding
id: any.sales_order
target: entity:sales.order
relation: orders
fields:
  id: id
  order_no: order_number
  eco_level: extmap
---
apiVersion: dendro.semantic/v1
kind: View
id: sales.order_view
target: entity:sales.order
select:
  - "*"
"#,
    )
    .expect("write fixture");
}

fn provider() -> (PathBuf, InMemorySemanticProvider) {
    let dir = temp_dir("fixture");
    write_fixture(&dir);
    let snapshot = compile_directory(&dir, "default").expect("compile semantic fixture");
    (dir, InMemorySemanticProvider::new(snapshot))
}

fn empty_meta() -> InMemoryCatalog {
    InMemoryCatalog::new(true)
}

fn meta_with_physical(table: &str) -> InMemoryCatalog {
    let mut catalog = InMemoryCatalog::new(true);
    catalog.put_table(TableDef {
        name: TableName::simple(table),
        scope: Scope::Shared,
        columns: vec![ColumnDef {
            name: "order_no".into(),
            ty: SqlType::Text {
                max: None,
                padded: false,
            },
            raw: Some("text".into()),
            nullable: Nullable::Yes,
            default: None,
            generated: false,
            collation: None,
        }],
        constraints: TableConstraints::default(),
        primary_key: Vec::new(),
        indexes: Vec::new(),
        value_types: Vec::new(),
        ext_fields: Vec::new(),
        checks: Vec::new(),
        sources: vec!["introspect:pg".into()],
    });
    catalog
}

fn lower_with_context(sql: &str, ctx: &RewriteContext<'_>) -> Result<ParsedSsa, String> {
    parse_to_ssa(sql, IrDialect::Sqlite, IrDialect::Sqlite, Some(ctx))
}

fn attr_str<'a>(op: &'a dendro_ir::Operation, key: &str) -> Option<&'a str> {
    match op.attrs.get(key) {
        Some(dendro_ir::Attr::Str(value)) => Some(value.as_str()),
        _ => None,
    }
}

#[test]
fn sqlite_falls_back_to_semantic_entity_binding_and_maps_fields() {
    let (dir, provider) = provider();
    let meta = empty_meta();
    let ctx = RewriteContext::with_semantic(&meta, &provider);

    let parsed = lower_with_context(
        "SELECT sales_order.order_no, eco_level FROM sales_order",
        &ctx,
    )
    .expect("semantic resolution lowering");
    let (module, root) = (parsed.module, parsed.root);
    dendro_ir::verify(&module).expect("verified IR");

    let scan = module
        .ops
        .iter()
        .find(|op| op.name == "std.scan")
        .expect("scan op");
    assert_eq!(attr_str(scan, "table"), Some("orders"));
    assert_eq!(attr_str(scan, "alias"), Some("sales_order"));
    assert_eq!(attr_str(scan, "semantic.object_id"), Some("entity:sales.order"));
    assert_eq!(attr_str(scan, "semantic.object_kind"), Some("entity"));
    assert_eq!(
        attr_str(scan, "semantic.binding_id"),
        Some("any.sales_order")
    );
    assert_eq!(attr_str(scan, "semantic.snapshot_id"), Some(provider.snapshot_id()));

    let field_ops: Vec<_> = module
        .ops
        .iter()
        .filter(|op| op.name == "std.field")
        .collect();
    assert_eq!(field_ops.len(), 2);
    assert_eq!(attr_str(field_ops[0], "name"), Some("order_number"));
    assert_eq!(attr_str(field_ops[0], "semantic.field_id"), Some("order_no"));
    assert_eq!(attr_str(field_ops[1], "name"), Some("extmap"));
    assert_eq!(attr_str(field_ops[1], "semantic.field_id"), Some("eco_level"));
    assert!(field_ops[1]
        .attrs
        .values()
        .any(|value| matches!(value, dendro_ir::Attr::Str(text) if text == "extmap")));

    let sql = emit_sqlite_sql(&module, root).expect("emit sqlite");
    assert!(sql.contains("order_number"), "sql: {sql}");
    assert!(sql.contains("extmap"), "sql: {sql}");
    assert!(sql.contains("FROM orders AS sales_order"), "sql: {sql}");
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn unqualified_and_view_resolution_work_without_physical_table() {
    let (dir, provider) = provider();
    let meta = empty_meta();
    let ctx = RewriteContext::with_semantic(&meta, &provider);

    let parsed = lower_with_context("SELECT order_no, eco_level FROM sales_order", &ctx)
        .expect("unqualified semantic columns");
    let (module, root) = (parsed.module, parsed.root);
    let sql = emit_sqlite_sql(&module, root).expect("emit");
    assert!(sql.contains("order_number"), "sql: {sql}");
    assert!(sql.contains("extmap"), "sql: {sql}");
    assert!(sql.contains("FROM orders AS sales_order"), "sql: {sql}");

    let parsed = lower_with_context("SELECT order_no FROM sales_order_view", &ctx)
        .expect("semantic view resolution");
    let (module, root) = (parsed.module, parsed.root);
    let scan = module
        .ops
        .iter()
        .find(|op| op.name == "std.scan")
        .expect("scan");
    assert_eq!(attr_str(scan, "semantic.object_kind"), Some("view"));
    assert_eq!(attr_str(scan, "semantic.object_id"), Some("view:sales.order_view"));
    let sql = emit_sqlite_sql(&module, root).expect("emit");
    assert!(sql.contains("order_number"), "sql: {sql}");
    assert!(sql.contains("FROM orders AS sales_order_view"), "sql: {sql}");
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn physical_table_resolution_wins_over_semantic_entity() {
    let (dir, provider) = provider();
    let meta = meta_with_physical("sales_order");
    let ctx = RewriteContext::with_semantic(&meta, &provider);

    let parsed = lower_with_context("SELECT order_no FROM sales_order", &ctx)
        .expect("physical first");
    let (module, root) = (parsed.module, parsed.root);
    let scan = module
        .ops
        .iter()
        .find(|op| op.name == "std.scan")
        .expect("scan");
    assert_eq!(attr_str(scan, "table"), Some("sales_order"));
    assert_eq!(attr_str(scan, "alias"), None);
    assert_eq!(attr_str(scan, "semantic.object_id"), None);
    assert!(module.ops.iter().any(|op| {
        op.name == "std.field"
            && op.attrs.values().any(|value| {
                matches!(value, dendro_ir::Attr::Str(text) if text == "order_no")
            })
    }));
    let sql = emit_sqlite_sql(&module, root).expect("emit");
    assert_eq!(sql, "SELECT order_no FROM sales_order");
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn derived_semantic_field_fails_closed_and_no_provider_preserves_behavior() {
    let (dir, provider) = provider();
    let meta = empty_meta();
    let ctx = RewriteContext::with_semantic(&meta, &provider);
    let err = lower_with_context("SELECT total_with_tax FROM sales_order", &ctx)
        .expect_err("derived field cannot be emitted as a physical column");
    assert!(err.contains("unsupported semantic field"), "err: {err}");

    // Without a semantic provider, lowering keeps the existing unresolved-name
    // behavior (no semantic rewrite, no error for an unknown table).
    let (module, root) = parse_sqlite_to_ssa("SELECT order_no FROM sales_order")
        .expect("legacy behavior");
    let sql = emit_sqlite_sql(&module, root).expect("emit");
    assert_eq!(sql, "SELECT order_no FROM sales_order");
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn output_dialect_selects_semantic_binding_and_emit_target() {
    let dir = temp_dir("output_dialect");
    fs::write(
        dir.join("model.yaml"),
        r#"
apiVersion: dendro.semantic/v1
kind: Entity
id: sales.order
versioning: latest
keys: [{ fields: [id], primary: true }]
fields:
  - { id: id, type: uuid, nullable: false, writable: false }
  - { id: order_no, type: string(32), nullable: false, writable: false }
---
apiVersion: dendro.semantic/v1
kind: Binding
id: pg.sales_order
target: entity:sales.order
scope: { dialect: pg }
relation: orders
fields:
  id: id
  order_no: order_number
"#,
    )
    .expect("write fixture");
    let snapshot = compile_directory(&dir, "default").expect("compile");
    let provider = InMemorySemanticProvider::new(snapshot);
    let meta = empty_meta();
    let ctx = RewriteContext::with_semantic(&meta, &provider);

    // Input SQLite syntax, PostgreSQL backend binding/emit target.
    let parsed = parse_to_ssa(
        "SELECT order_no FROM sales_order",
        IrDialect::Sqlite,
        IrDialect::Pg,
        Some(&ctx),
    )
    .expect("output dialect pg binding resolves");
    assert_eq!(parsed.input_dialect, IrDialect::Sqlite);
    assert_eq!(parsed.output_dialect, IrDialect::Pg);
    let sql = parsed.emit_sql().expect("emit target dialect");
    assert!(sql.contains("order_number"), "sql: {sql}");
    assert!(sql.contains("FROM orders AS sales_order"), "sql: {sql}");

    // Same input but SQLite backend: no semantic binding for that dialect,
    // and the provider must fail closed instead of falling through.
    let err = parse_to_ssa(
        "SELECT order_no FROM sales_order",
        IrDialect::Sqlite,
        IrDialect::Sqlite,
        Some(&ctx),
    )
    .expect_err("missing sqlite binding must fail");
    assert!(err.contains("no binding for dialect sqlite"), "err: {err}");
    let _ = fs::remove_dir_all(dir);
}
