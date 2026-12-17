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
  - { id: subtotal, type: "decimal(18,2)", nullable: false, writable: false }
  - { id: tax, type: "decimal(18,2)", nullable: false, writable: false }
  - id: total_with_tax
    type: "decimal(18,2)"
    nullable: false
    writable: false
    derived:
      op: add
      args:
        - { op: field, ref: "entity:sales.order#subtotal" }
        - { op: field, ref: "entity:sales.order#tax" }
  - id: is_large
    type: boolean
    nullable: false
    writable: false
    derived:
      op: gt
      args:
        - { op: field, ref: "entity:sales.order#subtotal" }
        - { op: literal, value: 100 }
  - id: needs_attention
    type: boolean
    nullable: false
    writable: false
    derived:
      op: not
      args:
        - { op: field, ref: "entity:sales.order#is_large" }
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
  subtotal: subtotal
  tax: tax
  eco_level: extmap
---
apiVersion: dendro.semantic/v1
kind: View
id: sales.order_view
target: entity:sales.order
select:
  - "*"
fields:
  - id: order_code
    type: string(32)
    nullable: false
    writable: false
    derived:
      op: upper
      args:
        - { op: field, ref: "entity:sales.order#order_no" }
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
        primary_key_provenance: dendro_ir::meta::ConstraintProvenance::Logical,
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
fn derived_semantic_fields_lower_to_expression_ir_and_no_provider_preserves_behavior() {
    let (dir, provider) = provider();
    let meta = empty_meta();
    let ctx = RewriteContext::with_semantic(&meta, &provider);

    let parsed = lower_with_context(
        "SELECT total_with_tax FROM sales_order WHERE total_with_tax > 10",
        &ctx,
    )
    .expect("derived field expands into expression ops");
    dendro_ir::verify(&parsed.module).expect("derived IR verifies");
    let sql = parsed.emit_sql().expect("emit derived sql");
    assert!(
        sql.contains("sales_order.subtotal + sales_order.tax"),
        "sql: {sql}"
    );
    assert!(sql.contains("> 10"), "sql: {sql}");
    assert!(
        parsed
            .module
            .ops
            .iter()
            .any(|op| op.name == "std.arith"
                && op.attrs.get("op") == Some(&dendro_ir::Attr::Str("+".into()))),
        "expected std.arith op"
    );

    let parsed = lower_with_context("SELECT order_code FROM sales_order_view", &ctx)
        .expect("view derived field expands");
    dendro_ir::verify(&parsed.module).expect("view derived IR verifies");
    let sql = parsed.emit_sql().expect("emit view derived sql");
    assert!(sql.contains("UPPER("), "sql: {sql}");
    assert!(sql.contains("order_number"), "sql: {sql}");

    let parsed = lower_with_context(
        "SELECT order_no FROM sales_order WHERE needs_attention",
        &ctx,
    )
    .expect("nested boolean derived field expands");
    dendro_ir::verify(&parsed.module).expect("boolean derived IR verifies");
    let sql = parsed.emit_sql().expect("emit boolean derived sql");
    assert!(sql.contains("NOT ("), "sql: {sql}");
    assert!(sql.contains("sales_order.subtotal > 100"), "sql: {sql}");

    // Without a semantic provider, lowering keeps the existing unresolved-name
    // behavior (no semantic rewrite, no error for an unknown table).
    let (module, root) = parse_sqlite_to_ssa("SELECT order_no FROM sales_order")
        .expect("legacy behavior");
    let sql = emit_sqlite_sql(&module, root).expect("emit");
    assert_eq!(sql, "SELECT order_no FROM sales_order");
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn binding_expr_field_lowers_without_physical_column() {
    let dir = temp_dir("binding_expr");
    fs::write(
        dir.join("model.yaml"),
        r#"
apiVersion: dendro.semantic/v1
kind: Entity
id: calc.value
versioning: latest
keys: [{ fields: [id], primary: true }]
fields:
  - { id: id, type: integer, nullable: false, writable: false }
  - { id: amount, type: integer, nullable: false, writable: false }
  - { id: next_amount, type: integer, nullable: false, writable: false }
---
apiVersion: dendro.semantic/v1
kind: Binding
id: any.calc_value
target: entity:calc.value
relation: values
fields:
  id: id
  amount: amount
  next_amount:
    expr:
      op: add
      args:
        - { op: field, ref: "entity:calc.value#amount" }
        - { op: literal, value: 1 }
"#,
    )
    .expect("write binding expr fixture");
    let snapshot = compile_directory(&dir, "default").expect("compile binding expr fixture");
    let provider = InMemorySemanticProvider::new(snapshot);
    let meta = empty_meta();
    let ctx = RewriteContext::with_semantic(&meta, &provider);
    let parsed = lower_with_context("SELECT next_amount FROM calc_value", &ctx)
        .expect("binding expr lowers");
    dendro_ir::verify(&parsed.module).expect("binding expr IR verifies");
    let sql = parsed.emit_sql().expect("emit binding expr");
    assert!(sql.contains("calc_value.amount + 1"), "sql: {sql}");
    assert!(sql.contains("AS calc_value"), "sql: {sql}");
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

#[test]
fn json_path_binding_and_json_get_lower_per_output_dialect() {
    let dir = temp_dir("json_path");
    fs::write(
        dir.join("model.yaml"),
        r#"
apiVersion: dendro.semantic/v1
kind: Entity
id: json.item
versioning: latest
keys: [{ fields: [id], primary: true }]
fields:
  - { id: id, type: integer, nullable: false, writable: false }
  - { id: raw, type: string(64), nullable: true, writable: false }
  - { id: tier, type: string(16), nullable: true, writable: false }
  - id: nested_code
    type: string(16)
    nullable: true
    writable: false
    derived:
      op: json_get
      args:
        - { op: field, ref: "entity:json.item#raw" }
        - { op: literal, value: "meta.code" }
---
apiVersion: dendro.semantic/v1
kind: Binding
id: any.json_item
target: entity:json.item
relation: items
fields:
  id: id
  raw: raw
  tier:
    column: payload
    jsonPath: account.tier
"#,
    )
    .expect("write json path fixture");
    let snapshot = compile_directory(&dir, "default").expect("compile json path fixture");
    let provider = InMemorySemanticProvider::new(snapshot);
    let meta = empty_meta();
    let ctx = RewriteContext::with_semantic(&meta, &provider);
    let cases = [
        (IrDialect::Sqlite, "json_extract(", "'$.account.tier'", "'$.meta.code'"),
        (IrDialect::Pg, "#>>", "'{account,tier}'", "'{meta,code}'"),
        (
            IrDialect::Mysql,
            "JSON_UNQUOTE(JSON_EXTRACT(",
            "'$.account.tier'",
            "'$.meta.code'",
        ),
        (
            IrDialect::Duckdb,
            "json_extract_string(",
            "'$.account.tier'",
            "'$.meta.code'",
        ),
    ];
    for (dialect, function, tier_path, code_path) in cases {
        let parsed = parse_to_ssa(
            "SELECT tier, nested_code FROM json_item",
            IrDialect::Sqlite,
            dialect,
            Some(&ctx),
        )
        .unwrap_or_else(|error| panic!("lower {:?}: {error}", dialect));
        dendro_ir::verify(&parsed.module).unwrap_or_else(|errors| {
            panic!("verify {:?}: {errors:?}", dialect)
        });
        let sql = parsed.emit_sql().expect("emit json path sql");
        assert!(sql.contains(function), "{:?} sql: {sql}", dialect);
        assert!(sql.contains(tier_path), "{:?} sql: {sql}", dialect);
        assert!(sql.contains(code_path), "{:?} sql: {sql}", dialect);
    }
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn composite_type_member_fields_lower_through_json_paths() {
    let dir = temp_dir("composite_lowering");
    fs::write(
        dir.join("model.yaml"),
        r#"
apiVersion: dendro.semantic/v1
kind: Type
id: common.Money
form: struct
fields:
  - { id: amount, type: "decimal(18,2)", nullable: false }
  - { id: currency, type: string(3), nullable: false }
---
apiVersion: dendro.semantic/v1
kind: Entity
id: invoice
versioning: latest
keys: [{ fields: [id], primary: true }]
fields:
  - { id: id, type: integer, nullable: false, writable: false }
  - { id: price, type: "type:common.Money", nullable: true, writable: false }
  - { id: direct_price, type: "type:common.Money", nullable: true, writable: false }
  - id: amount
    type: "decimal(18,2)"
    nullable: true
    writable: false
    derived:
      op: member
      args:
        - { op: field, ref: "entity:invoice#price" }
      member: amount
  - id: direct_amount
    type: "decimal(18,2)"
    nullable: true
    writable: false
    derived:
      op: member
      args:
        - { op: field, ref: "entity:invoice#direct_price" }
      member: amount
---
apiVersion: dendro.semantic/v1
kind: Binding
id: any.invoice
target: entity:invoice
relation: invoices
fields:
  id: id
  price:
    column: payload
    jsonPath: price
  direct_price: payload2
"#,
    )
    .expect("write composite fixture");
    let snapshot = compile_directory(&dir, "default").expect("compile composite fixture");
    let provider = InMemorySemanticProvider::new(snapshot);
    let meta = empty_meta();
    let ctx = RewriteContext::with_semantic(&meta, &provider);
    let cases = [
        (IrDialect::Sqlite, "json_extract(", "'$.price.amount'", "'$.amount'"),
        (IrDialect::Pg, "#>>", "'{price,amount}'", "'{amount}'"),
        (
            IrDialect::Mysql,
            "JSON_UNQUOTE(JSON_EXTRACT(",
            "'$.price.amount'",
            "'$.amount'",
        ),
        (
            IrDialect::Duckdb,
            "json_extract_string(",
            "'$.price.amount'",
            "'$.amount'",
        ),
    ];
    for (dialect, function, mixed_path, direct_path) in cases {
        let parsed = parse_to_ssa(
            "SELECT amount, direct_amount FROM invoice",
            IrDialect::Sqlite,
            dialect,
            Some(&ctx),
        )
        .unwrap_or_else(|error| panic!("lower {:?}: {error}", dialect));
        dendro_ir::verify(&parsed.module)
            .unwrap_or_else(|errors| panic!("verify {:?}: {errors:?}", dialect));
        let sql = parsed.emit_sql().expect("emit composite sql");
        assert!(sql.contains(function), "{:?} sql: {sql}", dialect);
        assert!(sql.contains(mixed_path), "{:?} sql: {sql}", dialect);
        assert!(sql.contains(direct_path), "{:?} sql: {sql}", dialect);
    }
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn view_collection_count_lowers_to_correlated_scalar_subquery() {
    let dir = temp_dir("view_collection_count");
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
---
apiVersion: dendro.semantic/v1
kind: View
id: sales.order.form
target: aggregate:sales.order
select: ["*"]
fields:
  - id: line_count
    type: integer
    nullable: false
    writable: false
    derived:
      op: count
      input: { op: collection, ref: lines }
---
apiVersion: dendro.semantic/v1
kind: Binding
id: any.sales_order
target: entity:sales.order
relation: orders
fields:
  id: id
  order_no: order_no
  tenant_id: tenant_id
---
apiVersion: dendro.semantic/v1
kind: Binding
id: any.sales_order_line
target: entity:sales.order_line
relation: order_lines
fields:
  id: id
  order_id: order_id
  tenant_id: tenant_id
"#,
    )
    .expect("write view count fixture");
    let snapshot = compile_directory(&dir, "default").expect("compile view count fixture");
    let view = snapshot
        .resolve_relation("sales_order_form", IrDialect::Sqlite)
        .expect("resolve view")
        .expect("view resolves");
    assert_eq!(view.collections.len(), 1);
    assert_eq!(
        view.collections[0].member_columns,
        vec!["order_id".to_string(), "tenant_id".to_string()]
    );
    assert_eq!(
        view.collections[0].parent_fields,
        vec![
            "entity:sales.order#id".to_string(),
            "entity:sales.order#tenant_id".to_string()
        ]
    );
    let provider = InMemorySemanticProvider::new(snapshot.clone());
    let meta = empty_meta();
    let ctx = RewriteContext::with_semantic(&meta, &provider);
    for dialect in [
        IrDialect::Sqlite,
        IrDialect::Pg,
        IrDialect::Mysql,
        IrDialect::Duckdb,
    ] {
        let parsed = parse_to_ssa(
            "SELECT order_no, line_count FROM sales_order_form",
            IrDialect::Sqlite,
            dialect,
            Some(&ctx),
        )
        .unwrap_or_else(|error| panic!("lower {:?}: {error}", dialect));
        dendro_ir::verify(&parsed.module)
            .unwrap_or_else(|errors| panic!("verify {:?}: {errors:?}", dialect));
        let count_op = parsed
            .module
            .ops
            .iter()
            .find(|op| op.name == "std.collection_count")
            .expect("collection_count op");
        assert_eq!(attr_str(count_op, "relation"), Some("order_lines"));
        assert_eq!(attr_str(count_op, "alias"), Some("__dendro_coll_0"));
        assert_eq!(
            count_op.attrs.get("member_len"),
            Some(&dendro_ir::Attr::Int(2))
        );
        assert_eq!(attr_str(count_op, "member.0"), Some("order_id"));
        assert_eq!(attr_str(count_op, "member.1"), Some("tenant_id"));
        let sql = parsed.emit_sql().expect("emit view count sql");
        assert!(
            sql.contains("SELECT COUNT(*) FROM order_lines AS __dendro_coll_0"),
            "{:?} sql: {sql}",
            dialect
        );
        assert!(
            sql.contains(
                "__dendro_coll_0.order_id = sales_order_form.id AND __dendro_coll_0.tenant_id = sales_order_form.tenant_id"
            ),
            "{:?} sql: {sql}",
            dialect
        );
        assert!(sql.contains("AS line_count"), "{:?} sql: {sql}", dialect);
    }

    let parsed = parse_to_ssa(
        "SELECT order_no FROM sales_order_form WHERE line_count > 0",
        IrDialect::Sqlite,
        IrDialect::Pg,
        Some(&ctx),
    )
    .expect("count in predicate lowers");
    dendro_ir::verify(&parsed.module).expect("predicate IR verifies");
    let sql = parsed.emit_sql().expect("emit predicate count sql");
    assert!(sql.contains("SELECT COUNT(*) FROM order_lines"), "sql: {sql}");
    assert!(sql.contains("> 0"), "sql: {sql}");

    // Missing member binding fails closed during view collection resolution.
    let mut missing_binding = snapshot;
    missing_binding.bindings.remove("any.sales_order_line");
    let provider = InMemorySemanticProvider::new(missing_binding);
    let ctx = RewriteContext::with_semantic(&meta, &provider);
    let err = parse_to_ssa(
        "SELECT line_count FROM sales_order_form",
        IrDialect::Sqlite,
        IrDialect::Sqlite,
        Some(&ctx),
    )
    .expect_err("missing member binding must fail");
    assert!(err.contains("collection `lines`"), "err: {err}");
    assert!(err.contains("has no binding for dialect sqlite"), "err: {err}");
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn extension_table_join_binding_lowers_lazily_and_emits_sql() {
    let dir = temp_dir("extension_join");
    fs::write(
        dir.join("model.yaml"),
        r#"
apiVersion: dendro.semantic/v1
kind: Entity
id: sales.order
versioning: latest
extensible: { fields: true }
keys: [{ fields: [id], primary: true }]
fields:
  - { id: id, type: integer, nullable: false, writable: false }
  - { id: order_no, type: string(16), nullable: false, writable: false }
  - { id: tenant_id, type: integer, nullable: false, writable: false }
  - { id: eco_level, type: string(1), nullable: true, writable: false }
  - { id: eco_score, type: string(8), nullable: true, writable: false }
  - { id: audit_flag, type: integer, nullable: true, writable: false }
  - id: eco_display
    type: string(1)
    nullable: true
    writable: false
    derived:
      op: upper
      args:
        - { op: field, ref: "entity:sales.order#eco_level" }
---
apiVersion: dendro.semantic/v1
kind: Extension
id: acme.join
target: entity:sales.order
fields:
  - { id: ext_note, type: string(16), nullable: true, writable: false }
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
  - id: audit
    relation: order_audit
    kind: inner
    on:
      - { left: id, right: order_id }
      - { left: tenant_id, right: tenant_id }
fields:
  id: id
  order_no: order_number
  tenant_id: tenant_id
  eco_level:
    join: esg
    column: eco_level
  eco_score:
    join: esg
    column: payload
    jsonPath: metrics.score
  audit_flag:
    join: audit
    column: flag
  ext_note:
    join: esg
    column: note
"#,
    )
    .expect("write extension join fixture");
    let snapshot = compile_directory(&dir, "default").expect("compile extension join fixture");
    let provider = InMemorySemanticProvider::new(snapshot);
    let meta = empty_meta();
    let ctx = RewriteContext::with_semantic(&meta, &provider);

    // Shared join plan is inserted once and JSON path applies to joined column.
    let parsed = parse_to_ssa(
        "SELECT order_no, eco_level, eco_score, eco_display, ext_note FROM sales_order",
        IrDialect::Sqlite,
        IrDialect::Sqlite,
        Some(&ctx),
    )
    .expect("joined fields lower");
    dendro_ir::verify(&parsed.module).expect("join IR verifies");
    let joins: Vec<_> = parsed
        .module
        .ops
        .iter()
        .filter(|op| op.name == "std.join")
        .collect();
    assert_eq!(joins.len(), 1, "shared join plan must be inserted once");
    assert_eq!(attr_str(joins[0], "kind"), Some("left"));
    let sql = parsed.emit_sql().expect("emit join sql");
    assert!(
        sql.contains("LEFT JOIN order_esg AS __dendro_join_0"),
        "sql: {sql}"
    );
    assert!(
        sql.contains(
            "ON (sales_order.id = __dendro_join_0.order_id)"
        ),
        "sql: {sql}"
    );
    assert!(sql.contains("__dendro_join_0.eco_level"), "sql: {sql}");
    assert!(sql.contains("__dendro_join_0.note AS ext_note"), "sql: {sql}");
    assert!(sql.contains("UPPER(__dendro_join_0.eco_level)"), "sql: {sql}");
    assert!(
        sql.contains("json_extract(__dendro_join_0.payload, '$.metrics.score')"),
        "sql: {sql}"
    );

    // Multiple distinct joins chain deterministically (audit < esg).
    let parsed = parse_to_ssa(
        "SELECT eco_level, audit_flag FROM sales_order",
        IrDialect::Sqlite,
        IrDialect::Pg,
        Some(&ctx),
    )
    .expect("multiple joins lower");
    dendro_ir::verify(&parsed.module).expect("multiple join IR verifies");
    let sql = parsed.emit_sql().expect("emit multiple joins sql");
    assert!(
        sql.contains("JOIN order_audit AS __dendro_join_0"),
        "sql: {sql}"
    );
    assert!(
        sql.contains("LEFT JOIN order_esg AS __dendro_join_1"),
        "sql: {sql}"
    );
    assert!(
        sql.contains("sales_order.tenant_id = __dendro_join_0.tenant_id"),
        "sql: {sql}"
    );
    assert!(sql.contains("__dendro_join_1.eco_level"), "sql: {sql}");
    assert!(sql.contains("__dendro_join_0.flag"), "sql: {sql}");

    // Joined fields work in predicates too.
    let parsed = parse_to_ssa(
        "SELECT order_no FROM sales_order WHERE eco_level = 'A'",
        IrDialect::Sqlite,
        IrDialect::Pg,
        Some(&ctx),
    )
    .expect("joined field predicate lowers");
    dendro_ir::verify(&parsed.module).expect("joined predicate IR verifies");
    let sql = parsed.emit_sql().expect("emit joined predicate sql");
    assert!(sql.contains("LEFT JOIN order_esg AS __dendro_join_0"), "sql: {sql}");
    assert!(sql.contains("__dendro_join_0.eco_level = 'A'"), "sql: {sql}");

    // Generated join aliases avoid user table aliases.
    let parsed = parse_to_ssa(
        "SELECT eco_level FROM sales_order AS __dendro_join_0",
        IrDialect::Sqlite,
        IrDialect::Sqlite,
        Some(&ctx),
    )
    .expect("alias collision lowering");
    dendro_ir::verify(&parsed.module).expect("alias collision IR verifies");
    let sql = parsed.emit_sql().expect("emit alias collision sql");
    assert!(sql.contains("FROM orders AS __dendro_join_0"), "sql: {sql}");
    assert!(
        sql.contains("LEFT JOIN order_esg AS __dendro_join_0_"),
        "sql: {sql}"
    );
    assert!(sql.contains("__dendro_join_0_.eco_level"), "sql: {sql}");

    // Unused join plans are not inserted.
    let parsed = parse_to_ssa(
        "SELECT order_no FROM sales_order",
        IrDialect::Sqlite,
        IrDialect::Sqlite,
        Some(&ctx),
    )
    .expect("base field only");
    dendro_ir::verify(&parsed.module).expect("base IR verifies");
    let sql = parsed.emit_sql().expect("emit base sql");
    assert!(!sql.contains("JOIN"), "sql: {sql}");
    assert!(!sql.contains("order_esg"), "sql: {sql}");
    assert!(!sql.contains("order_audit"), "sql: {sql}");
    assert!(sql.contains("FROM orders AS sales_order"), "sql: {sql}");
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn field_policies_and_row_filters_are_enforced_and_pushed_down() {
    let dir = temp_dir("runtime_policies");
    fs::write(
        dir.join("model.yaml"),
        r#"
apiVersion: dendro.semantic/v1
kind: Entity
id: sales.order
versioning: latest
extensible:
  fields: true
  fieldPolicies: true
keys: [{ fields: [id], primary: true }]
fields:
  - { id: id, type: integer, nullable: false, writable: false }
  - { id: tenant_id, type: integer, nullable: false, writable: false }
  - { id: order_no, type: string(16), nullable: false, writable: false }
  - { id: credit_limit, type: "decimal(18,2)", nullable: true, writable: false, sensitive: true }
  - { id: status, type: string(16), nullable: true, writable: false }
  - id: credit_plus
    type: "decimal(18,2)"
    nullable: true
    writable: false
    derived:
      op: add
      args:
        - { op: field, ref: "entity:sales.order#credit_limit" }
        - { op: literal, value: 1 }
---
apiVersion: dendro.semantic/v1
kind: Extension
id: acme.esg
target: entity:sales.order
fields:
  - { id: eco_level, type: string(1), nullable: true, writable: false }
policies:
  - id: acme.esg.deny_eco
    fields: [extension:acme.esg#eco_level]
    actions: [read]
    effect: deny
---
apiVersion: dendro.semantic/v1
kind: Binding
id: any.sales_order
target: entity:sales.order
relation: orders
fields:
  id: id
  tenant_id: tenant_id
  order_no: order_number
  credit_limit: credit_limit
  status: status
  eco_level: eco_level
---
apiVersion: dendro.semantic/v1
kind: Policy
id: finance.credit
resource: entity:sales.order
fields: [entity:sales.order#credit_limit]
actions: [read]
effect: allow
roles: [finance.reader]
---
apiVersion: dendro.semantic/v1
kind: Policy
id: finance.suspended
resource: entity:sales.order
fields: [entity:sales.order#credit_limit]
actions: [read]
effect: deny
roles: [suspended]
---
apiVersion: dendro.semantic/v1
kind: Policy
id: row.tenant
resource: entity:sales.order
actions: [read]
effect: allow
roles: []
condition:
  op: eq
  args:
    - { op: field, ref: "entity:sales.order#tenant_id" }
    - { op: literal, value: 42 }
---
apiVersion: dendro.semantic/v1
kind: Policy
id: row.deny_blocked
resource: entity:sales.order
actions: [read]
effect: deny
roles: []
condition:
  op: eq
  args:
    - { op: field, ref: "entity:sales.order#status" }
    - { op: literal, value: blocked }
---
apiVersion: dendro.semantic/v1
kind: Policy
id: row.write_only
resource: entity:sales.order
actions: [write]
effect: allow
roles: []
condition:
  op: eq
  args:
    - { op: field, ref: "entity:sales.order#tenant_id" }
    - { op: literal, value: 999 }
"#,
    )
    .expect("write policy fixture");
    let snapshot = compile_directory(&dir, "default").expect("compile policy fixture");
    let provider = InMemorySemanticProvider::new(snapshot);
    let meta = empty_meta();

    // No roles: public non-sensitive field allowed, row filters pushed down.
    let ctx = RewriteContext::with_semantic(&meta, &provider);
    let parsed = parse_to_ssa(
        "SELECT order_no FROM sales_order",
        IrDialect::Sqlite,
        IrDialect::Sqlite,
        Some(&ctx),
    )
    .expect("public read with row filters");
    dendro_ir::verify(&parsed.module).expect("policy filter IR verifies");
    let sql = parsed.emit_sql().expect("emit policy-filtered sql");
    assert!(sql.contains("sales_order.tenant_id = 42"), "sql: {sql}");
    assert!(
        sql.contains("NOT ((sales_order.status = 'blocked'))"),
        "sql: {sql}"
    );
    assert!(!sql.contains("999"), "write-only policy leaked: {sql}");

    // Sensitive field requires explicit allow policy.
    let err = parse_to_ssa(
        "SELECT credit_limit FROM sales_order",
        IrDialect::Sqlite,
        IrDialect::Sqlite,
        Some(&ctx),
    )
    .expect_err("sensitive field must be denied without role");
    assert!(err.contains("sensitive field `credit_limit`"), "err: {err}");

    // Derived field referencing a denied sensitive field also fails closed.
    let err = parse_to_ssa(
        "SELECT credit_plus FROM sales_order",
        IrDialect::Sqlite,
        IrDialect::Sqlite,
        Some(&ctx),
    )
    .expect_err("derived field must enforce referenced field policy");
    assert!(err.contains("sensitive field `credit_limit`"), "err: {err}");

    // Extension field deny policy blocks the field for everyone.
    let err = parse_to_ssa(
        "SELECT eco_level FROM sales_order",
        IrDialect::Sqlite,
        IrDialect::Sqlite,
        Some(&ctx),
    )
    .expect_err("extension field policy deny must block field");
    assert!(err.contains("denied field `eco_level`"), "err: {err}");
    assert!(err.contains("acme.esg.deny_eco"), "err: {err}");

    // Wildcard projection on policy-protected relation fails closed.
    let err = parse_to_ssa(
        "SELECT * FROM sales_order",
        IrDialect::Sqlite,
        IrDialect::Sqlite,
        Some(&ctx),
    )
    .expect_err("wildcard on policy-protected relation must fail");
    assert!(err.contains("wildcard projection"), "err: {err}");

    // finance.reader may read the sensitive field with the same row filters.
    let finance = dendro_ir::semantic::SemanticAccessContext::with_roles(["finance.reader"]);
    let ctx_finance = RewriteContext::with_semantic(&meta, &provider)
        .with_access_context(&finance);
    let parsed = parse_to_ssa(
        "SELECT credit_limit, credit_plus FROM sales_order",
        IrDialect::Sqlite,
        IrDialect::Pg,
        Some(&ctx_finance),
    )
    .expect("finance role allows sensitive field");
    dendro_ir::verify(&parsed.module).expect("finance IR verifies");
    let sql = parsed.emit_sql().expect("emit finance sql");
    assert!(sql.contains("credit_limit"), "sql: {sql}");
    assert!(sql.contains("sales_order.tenant_id = 42"), "sql: {sql}");

    // Deny overrides allow when both roles match.
    let both = dendro_ir::semantic::SemanticAccessContext::with_roles(["finance.reader", "suspended"]);
    let ctx_both = RewriteContext::with_semantic(&meta, &provider).with_access_context(&both);
    let err = parse_to_ssa(
        "SELECT credit_limit FROM sales_order",
        IrDialect::Sqlite,
        IrDialect::Sqlite,
        Some(&ctx_both),
    )
    .expect_err("deny policy must override allow");
    assert!(err.contains("finance.suspended"), "err: {err}");
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn row_policy_condition_can_reference_joined_extension_field() {
    let dir = temp_dir("policy_join_filter");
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
  - { id: tier, type: string(8), nullable: true, writable: false }
---
apiVersion: dendro.semantic/v1
kind: Binding
id: any.t
target: entity:t
relation: t_base
joins:
  - id: ext
    relation: t_ext
    kind: left
    on:
      - { left: id, right: t_id }
fields:
  id: id
  tier:
    join: ext
    column: tier
---
apiVersion: dendro.semantic/v1
kind: Policy
id: row.tier
resource: entity:t
actions: [read]
effect: allow
roles: []
condition:
  op: eq
  args:
    - { op: field, ref: "entity:t#tier" }
    - { op: literal, value: gold }
"#,
    )
    .expect("write policy join fixture");
    let snapshot = compile_directory(&dir, "default").expect("compile policy join fixture");
    let provider = InMemorySemanticProvider::new(snapshot);
    let meta = empty_meta();
    let ctx = RewriteContext::with_semantic(&meta, &provider);
    let parsed = parse_to_ssa(
        "SELECT id FROM t",
        IrDialect::Sqlite,
        IrDialect::Sqlite,
        Some(&ctx),
    )
    .expect("policy condition join lowers");
    dendro_ir::verify(&parsed.module).expect("policy join filter IR verifies");
    let sql = parsed.emit_sql().expect("emit policy join filter sql");
    assert!(
        sql.contains("LEFT JOIN t_ext AS __dendro_join_0"),
        "sql: {sql}"
    );
    assert!(sql.contains("__dendro_join_0.tier = 'gold'"), "sql: {sql}");
    let _ = fs::remove_dir_all(dir);
}
