//! OData v4 query-option lowering (`$filter/$select/$expand/$orderby/$top/
//! $skip/$count`) through semantic policy/masking/collection/index pipelines
//! and fail-closed unsupported-form handling.

use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use dendro_ir::channel::Dialect as IrDialect;
use dendro_ir::meta::{
    ColumnDef, ConstraintProvenance, InMemoryCatalog, IndexDef, IndexMethod, Nullable, Scope,
    SqlType, TableDef, TableName,
};
use dendro_ir::observe::RewriteContext;
use dendro_ir::semantic::SemanticAccessContext;
use dendro_ir::{Attr, Operation};
use dendro_parse::parse_odata_to_ssa;
use dendro_semantic::{compile_directory, InMemorySemanticProvider};

fn temp_dir(name: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "dendro_odata_{name}_{}_{nanos}",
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
  - id: order_no
    type: string(16)
    nullable: false
    writable: false
    indexHints:
      - { id: ix_order_no, fields: [order_no], unique: false }
  - { id: state, type: string(16), nullable: false, writable: false }
  - { id: tenant_id, type: integer, nullable: false, writable: false }
  - { id: amount, type: "decimal(18,2)", nullable: true, writable: false }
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
id: b.order
target: entity:sales.order
relation: orders
fields: { id: id, order_no: order_number, state: state, tenant_id: tenant_id, amount: amount }
---
apiVersion: dendro.semantic/v1
kind: Binding
id: b.line
target: entity:sales.order_line
relation: order_lines
fields: { id: id, order_id: order_id, sku: sku, qty: qty }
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
---
apiVersion: dendro.semantic/v1
kind: Policy
id: mask.order_no
resource: entity:sales.order
fields: [entity:sales.order#order_no]
actions: [read]
effect: allow
roles: [clerk]
mask:
  kind: redact
  replacement: "***"
---
apiVersion: dendro.semantic/v1
kind: Policy
id: deny.state
resource: entity:sales.order
fields: [entity:sales.order#state]
actions: [read]
effect: deny
roles: [restricted]
"#,
    )
    .expect("write OData fixture");
    let snapshot = compile_directory(&dir, "default").expect("compile OData fixture");
    (dir, InMemorySemanticProvider::new(snapshot))
}

fn physical_catalog() -> InMemoryCatalog {
    fn column(name: &str, ty: SqlType) -> ColumnDef {
        ColumnDef {
            name: name.to_string(),
            ty,
            raw: None,
            nullable: Nullable::No,
            default: None,
            generated: false,
            collation: None,
        }
    }
    let mut catalog = InMemoryCatalog::new(true);
    catalog.put_table(TableDef {
        name: TableName::simple("orders"),
        scope: Scope::Shared,
        columns: vec![
            column(
                "id",
                SqlType::Int {
                    bits: 64,
                    signed: true,
                },
            ),
            column(
                "order_number",
                SqlType::Text {
                    max: None,
                    padded: false,
                },
            ),
            column(
                "state",
                SqlType::Text {
                    max: None,
                    padded: false,
                },
            ),
            column(
                "tenant_id",
                SqlType::Int {
                    bits: 64,
                    signed: true,
                },
            ),
            column(
                "amount",
                SqlType::Decimal {
                    p: Some(18),
                    s: Some(2),
                },
            ),
        ],
        constraints: Default::default(),
        primary_key: vec!["id".into()],
        primary_key_provenance: ConstraintProvenance::PhysicalEnforced,
        indexes: vec![IndexDef {
            name: "ix_order_no_phys".into(),
            columns: vec!["order_number".into()],
            unique: false,
            method: IndexMethod::BTree,
            provenance: ConstraintProvenance::PhysicalEnforced,
        }],
        value_types: Vec::new(),
        ext_fields: Vec::new(),
        checks: Vec::new(),
        sources: vec!["introspect:pg".into()],
    });
    catalog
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

fn odata_with_roles(
    target: &str,
    query: &str,
    provider: &InMemorySemanticProvider,
    output: IrDialect,
    roles: &[&str],
) -> Result<dendro_parse::ParsedOdata, String> {
    let meta = InMemoryCatalog::new(true);
    let access = SemanticAccessContext::with_roles(roles.iter().copied());
    let ctx = RewriteContext::with_semantic(&meta, provider).with_access_context(&access);
    let parsed = parse_odata_to_ssa(target, query, output, Some(&ctx))?;
    dendro_ir::verify(&parsed.module).map_err(|errors| format!("{errors:?}"))?;
    if let Some(count) = &parsed.count {
        dendro_ir::verify(&count.module).map_err(|errors| format!("count: {errors:?}"))?;
    }
    Ok(parsed)
}

#[test]
fn odata_lowers_filter_select_orderby_paging_count_and_policies() {
    let (dir, provider) = fixture();
    let query = "$filter=tenant_id%20eq%2042%20and%20(state%20ne%20'closed')%20and%20contains(order_no,'SO')%20and%20amount%20ge%2010.5\
                 &$select=id,order_no,tenant_id&$orderby=order_no%20desc,id&$top=5&$skip=2&$count=true";
    let parsed = odata_with_roles(
        "entity:sales.order",
        query,
        &provider,
        IrDialect::Sqlite,
        &["clerk"],
    )
    .expect("OData query lowers");
    let sql = parsed.emit_sql().expect("emit OData SQL");
    assert!(sql.contains("FROM orders"), "{sql}");
    assert!(
        sql.contains("state IS NULL") || sql.contains("state <> 'closed'"),
        "{sql}"
    );
    assert!(sql.contains("LIKE '%SO%' ESCAPE '\\'"), "{sql}");
    assert!(sql.contains("amount >= 10.5"), "{sql}");
    assert!(sql.contains("tenant_id = 42"), "policy row filter: {sql}");
    assert!(sql.contains("'***' AS order_no"), "mask projection: {sql}");
    assert!(sql.contains("ORDER BY"), "{sql}");
    assert!(sql.contains("DESC"), "{sql}");
    assert!(sql.contains("LIMIT 5"), "{sql}");
    assert!(sql.contains("OFFSET 2"), "{sql}");
    assert_eq!(
        parsed.projected_fields,
        vec![
            "id".to_string(),
            "order_no".to_string(),
            "tenant_id".to_string()
        ]
    );
    assert!(parsed.expanded_collections.is_empty());

    let scan = parsed
        .module
        .ops
        .iter()
        .find(|op| op.name == "std.scan")
        .expect("scan");
    assert_eq!(
        attr_str(scan, "semantic.object_id"),
        Some("entity:sales.order")
    );
    assert_eq!(attr_str(scan, "semantic.object_kind"), Some("entity"));

    let count_sql = parsed
        .emit_count_sql()
        .expect("emit count SQL")
        .expect("$count=true companion query");
    assert!(count_sql.contains("COUNT(*)"), "{count_sql}");
    assert!(count_sql.contains("FROM orders"), "{count_sql}");
    assert!(count_sql.contains("tenant_id = 42"), "{count_sql}");
    assert!(!count_sql.contains("LIMIT 5"), "{count_sql}");
    assert!(!count_sql.contains("ORDER BY"), "{count_sql}");
    assert!(!count_sql.contains("'***' AS"), "{count_sql}");

    // Percent-decoded whitespace and single quotes; null comparisons lower to IS [NOT] NULL.
    let parsed = odata_with_roles(
        "sales.order",
        "$filter=order_no%20eq%20'SO%201'%20and%20state%20ne%20null&$select=id&$count=false",
        &provider,
        IrDialect::Pg,
        &[],
    )
    .expect("percent-decoded filter");
    let sql = parsed.emit_sql().expect("emit pg");
    assert!(sql.contains("order_number = 'SO 1'"), "{sql}");
    assert!(sql.contains("IS NOT NULL"), "{sql}");
    assert!(parsed.count.is_none());

    let parsed = odata_with_roles(
        "sales.order",
        "$filter=state%20eq%20null&$select=id&$count=true",
        &provider,
        IrDialect::Pg,
        &[],
    )
    .expect("null equality");
    assert!(parsed.emit_sql().unwrap().contains("IS NULL"));
    let count = parsed.emit_count_sql().unwrap().unwrap();
    assert!(count.contains("COUNT(*)"), "{count}");
    assert!(count.contains("IS NULL"), "{count}");

    // Unsupported/invalid query options fail closed with OData diagnostics.
    let err = odata_with_roles(
        "sales.order",
        "$filter=state%20eq%20'open'&$select=id",
        &provider,
        IrDialect::Pg,
        &["restricted"],
    )
    .expect_err("denied field");
    assert!(err.contains("deny.state"), "{err}");
    let err = odata_with_roles(
        "sales.order",
        "$select=*",
        &provider,
        IrDialect::Pg,
        &["clerk"],
    )
    .expect_err("wildcard with policy");
    assert!(err.contains("wildcard projection is not allowed"), "{err}");
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn odata_view_expand_collections_policies_and_count_fail_closed() {
    let (dir, provider) = fixture();
    let parsed = odata_with_roles(
        "view:sales.order.form",
        "$select=order_no&$expand=lines($select=sku,qty)&$filter=tenant_id%20eq%2042&$orderby=lines/qty%20desc&$top=10",
        &provider,
        IrDialect::Pg,
        &["clerk"],
    )
    .expect("OData view expand lowers");
    let sql = parsed.emit_sql().expect("emit expand SQL");
    assert!(sql.contains("LEFT JOIN order_lines"), "{sql}");
    assert!(sql.contains("lines_sku"), "{}", sql);
    assert!(sql.contains("lines_qty"), "{}", sql);
    assert!(sql.contains("tenant_id = 42"), "{sql}");
    assert!(sql.contains("ORDER BY"), "{sql}");
    assert!(sql.contains("DESC"), "{sql}");
    assert!(sql.contains("LIMIT 10"), "{sql}");
    assert_eq!(
        parsed.projected_fields,
        vec![
            "order_no".to_string(),
            "lines_sku".to_string(),
            "lines_qty".to_string()
        ]
    );
    assert_eq!(parsed.expanded_collections.len(), 1);
    assert_eq!(parsed.expanded_collections[0].collection, "lines");
    assert_eq!(
        parsed.expanded_collections[0].fields,
        vec!["lines_sku".to_string(), "lines_qty".to_string()]
    );

    // Default projection with expand expands root columns explicitly.
    let parsed = odata_with_roles(
        "sales.order.form",
        "$expand=lines($select=sku)&$filter=lines/qty%20gt%200",
        &provider,
        IrDialect::Sqlite,
        &["clerk"],
    )
    .expect("expand with default root projection");
    let sql = parsed.emit_sql().expect("emit");
    assert!(sql.contains("LEFT JOIN order_lines"), "{sql}");
    assert!(sql.contains("lines_sku"), "{sql}");
    assert!(sql.contains("order_no"), "{sql}");
    assert!(
        !sql.contains("SELECT *"),
        "explicit root projection expected: {sql}"
    );

    let common = odata_with_roles(
        "sales.order.form",
        "$select=order_no&$filter=tenant_id%20eq%2042&$count=true",
        &provider,
        IrDialect::Pg,
        &["clerk"],
    )
    .expect("view count without collection join");
    let count = common.emit_count_sql().unwrap().unwrap();
    assert!(count.contains("COUNT(*)"), "{count}");
    assert!(count.contains("tenant_id = 42"), "{count}");

    let err = odata_with_roles(
        "sales.order.form",
        "$select=order_no&$filter=lines/qty%20gt%200&$count=true",
        &provider,
        IrDialect::Pg,
        &["clerk"],
    )
    .expect_err("count with collection join fails closed");
    assert!(err.contains("$count=true"), "{err}");
    assert!(err.contains("collection joins"), "{err}");

    for (query, expected) in [
        ("$expand=missing($select=sku)", "is not exposed"),
        (
            "$expand=lines($filter=sku eq 'A')",
            "unsupported `$expand` option",
        ),
        (
            "$expand=lines($select=sku;$top=1)",
            "unsupported `$expand` option",
        ),
        (
            "$select=*&$expand=lines",
            "cannot be combined with `$select=*`",
        ),
        (
            "$filter=lines/any(q:q/qty gt 0 and q/sku eq 'A')",
            "single comparison",
        ),
        ("$filter=numberof(order_no) gt 0", "not supported"),
        (
            "$filter=contains(order_no, state)",
            "string literal second argument",
        ),
        ("$filter=state has 'x'", "`has` operator is not supported"),
        ("$orderby=", "must not be empty"),
        ("$select=bad%20name", "unsupported characters"),
        ("$top=-1", "non-negative integer"),
        ("$skip=abc", "non-negative integer"),
        ("$count=yes", "`$count` must be `true` or `false`"),
        ("$format=json", "unsupported query option `$format`"),
        ("$top=1&$top=2", "duplicate query option `$top`"),
    ] {
        let err = odata_with_roles(
            "sales.order.form",
            query,
            &provider,
            IrDialect::Pg,
            &["clerk"],
        )
        .expect_err(query);
        assert!(
            err.contains(expected),
            "query `{query}`: expected `{expected}` in `{err}`"
        );
    }
    let err = parse_odata_to_ssa("sales.order.form", "", IrDialect::Pg, None)
        .expect_err("missing semantic context");
    assert!(err.contains("SemanticProvider"), "{err}");
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn odata_reuses_index_selection_and_validates_filter_types() {
    let (dir, provider) = fixture();
    let catalog = physical_catalog();
    let access = SemanticAccessContext::with_roles(["clerk"]);
    let context = RewriteContext::with_semantic(&catalog, &provider).with_access_context(&access);
    let parsed = parse_odata_to_ssa(
        "sales.order",
        "$filter=order_no%20eq%20'SO-1'&$select=id,order_no",
        IrDialect::Sqlite,
        Some(&context),
    )
    .expect("OData index query");
    dendro_ir::verify(&parsed.module).expect("verify");
    let sql = parsed.emit_sql().expect("emit sqlite");
    assert!(sql.contains("INDEXED BY ix_order_no_phys"), "{sql}");
    let scan = parsed
        .module
        .ops
        .iter()
        .find(|op| op.name == "std.scan")
        .expect("scan");
    assert_eq!(attr_bool(scan, "cost.index.selected"), Some(true));
    assert_eq!(attr_str(scan, "cost.index.name"), Some("ix_order_no_phys"));
    assert_eq!(attr_str(scan, "cost.index.relation"), Some("orders"));
    assert!(attr_str(scan, "semantic.index_hints").is_some());

    let err = odata_with_roles(
        "sales.order",
        "$filter=amount",
        &provider,
        IrDialect::Pg,
        &["clerk"],
    )
    .expect_err("non-boolean filter");
    assert!(err.contains("must be a boolean expression"), "{err}");

    let err = odata_with_roles(
        "sales.order",
        "$select=bad%2Fpath%2Ffield",
        &provider,
        IrDialect::Pg,
        &["clerk"],
    )
    .expect_err("unknown selected field");
    assert!(
        err.contains("unknown field path") || err.contains("does not exist"),
        "{err}"
    );

    let err = parse_odata_to_ssa("unknown.object", "", IrDialect::Pg, Some(&context))
        .expect_err("unknown semantic target");
    assert!(err.contains("OData"), "{err}");
    assert!(err.contains("not a known semantic"), "{err}");
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn odata_filter_functions_in_and_arithmetic_lower() {
    let (dir, provider) = fixture();
    let parsed = odata_with_roles(
        "sales.order",
        "$filter=startswith(order_no,'SO')%20and%20endswith(order_no,'1')%20and%20tolower(state)%20eq%20'open'%20and%20length(order_no)%20gt%202%20and%20order_no%20in%20('SO-1','SO-2')%20and%20amount%20sub%201%20gt%200%20and%20substring(order_no,0,2)%20eq%20'SO'&$select=id",
        &provider,
        IrDialect::Pg,
        &[],
    )
    .expect("OData functions/in/arithmetic lower");
    let sql = parsed.emit_sql().expect("emit");
    assert!(sql.contains("LIKE 'SO%' ESCAPE '\\'"), "{sql}");
    assert!(sql.contains("LIKE '%1' ESCAPE '\\'"), "{sql}");
    assert!(sql.contains("LOWER(state) = 'open'"), "{sql}");
    assert!(sql.contains("LENGTH(order_number) > 2"), "{sql}");
    assert!(sql.contains("IN ('SO-1', 'SO-2')"), "{sql}");
    assert!(sql.contains("(amount - 1) > 0"), "{sql}");
    assert!(sql.contains("SUBSTR("), "{sql}");
    let _ = fs::remove_dir_all(dir);
}
