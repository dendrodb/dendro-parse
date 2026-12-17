//! Semantic field masking/redaction lowering/emission and RLS lane fail-closed
//! gate in `parse_to_ssa`.

use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use dendro_ir::channel::Dialect as IrDialect;
use dendro_ir::meta::InMemoryCatalog;
use dendro_ir::observe::RewriteContext;
use dendro_ir::semantic::{RlsLane, SemanticAccessContext};
use dendro_ir::{Attr, Operation};
use dendro_parse::parse_to_ssa;
use dendro_semantic::{compile_directory, InMemorySemanticProvider};

fn temp_dir(name: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "dendro_parse_mask_{name}_{}_{nanos}",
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
  - { id: phone, type: string(16), nullable: true, writable: false }
  - { id: credit, type: integer, nullable: true, writable: false, sensitive: true }
---
apiVersion: dendro.semantic/v1
kind: Binding
id: b.order
target: entity:sales.order
relation: orders
fields:
  id: id
  order_no: order_number
  phone: phone
  credit: credit
---
apiVersion: dendro.semantic/v1
kind: Policy
id: allow.credit.read
resource: entity:sales.order
fields: [entity:sales.order#credit]
actions: [read]
effect: allow
roles: [finance]
mask:
  kind: redact
  replacement: "***"
---
apiVersion: dendro.semantic/v1
kind: Policy
id: mask.phone
resource: entity:sales.order
fields: [entity:sales.order#phone]
actions: [read]
effect: allow
roles: [clerk]
mask:
  kind: partial
  keep_prefix: 2
  keep_suffix: 2
  replacement: "***"
"#,
    )
    .expect("write mask fixture");
    let snapshot = compile_directory(&dir, "default").expect("compile mask fixture");
    (dir, InMemorySemanticProvider::new(snapshot))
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

fn lower(
    sql: &str,
    provider: &InMemorySemanticProvider,
    roles: &[&str],
    output: IrDialect,
) -> Result<dendro_parse::ParsedSsa, String> {
    let meta = InMemoryCatalog::new(true);
    let access = SemanticAccessContext::with_roles(roles.iter().copied());
    let ctx = RewriteContext::with_semantic(&meta, provider).with_access_context(&access);
    let parsed = parse_to_ssa(sql, IrDialect::Sqlite, output, Some(&ctx))?;
    dendro_ir::verify(&parsed.module).map_err(|errors| format!("{errors:?}"))?;
    Ok(parsed)
}

#[test]
fn redact_and_partial_masks_rewrite_projections_only() {
    let (dir, provider) = fixture();

    let parsed = lower("SELECT credit FROM sales_order", &provider, &["finance"], IrDialect::Sqlite)
        .expect("redact mask lower");
    let sql = parsed.emit_sql().unwrap();
    assert!(sql.contains("'***' AS credit"), "{sql}");
    let project = parsed
        .module
        .ops
        .iter()
        .find(|op| op.name == "std.project")
        .unwrap();
    assert_eq!(attr_int(project, "semantic.mask_len"), Some(1));
    assert_eq!(attr_str(project, "semantic.mask.0.field_id"), Some("credit"));
    assert_eq!(
        attr_str(project, "semantic.mask.0.policy_id"),
        Some("allow.credit.read")
    );
    assert_eq!(attr_str(project, "semantic.mask.0.kind"), Some("redact"));

    // Sensitive field without matching allow/mask remains denied.
    let err = lower("SELECT credit FROM sales_order", &provider, &[], IrDialect::Sqlite)
        .expect_err("sensitive credit denied without finance");
    assert!(err.contains("sensitive field `credit`"), "{err}");

    // Partial mask emits SUBSTR/LENGTH/CONCAT (SQLite ||) and keeps WHERE
    // predicates on the unmasked physical column.
    let parsed = lower(
        "SELECT phone FROM sales_order WHERE phone = '12345678'",
        &provider,
        &["clerk"],
        IrDialect::Sqlite,
    )
    .expect("partial mask lower");
    let sql = parsed.emit_sql().unwrap();
    assert!(sql.contains("SUBSTR("), "{sql}");
    assert!(sql.contains("LENGTH("), "{sql}");
    assert!(sql.contains("'***'"), "{sql}");
    assert!(sql.contains(" || "), "SQLite concat emission: {sql}");
    assert!(!sql.contains("CONCAT("), "SQLite uses || concat: {sql}");
    assert!(sql.contains("phone = '12345678'"), "WHERE must stay unmasked: {sql}");
    let project = parsed
        .module
        .ops
        .iter()
        .find(|op| op.name == "std.project")
        .unwrap();
    assert_eq!(attr_str(project, "semantic.mask.0.kind"), Some("partial"));

    // Other output dialects emit CONCAT(...) respectively.
    for output in [IrDialect::Pg, IrDialect::Mysql, IrDialect::Duckdb] {
        let parsed = lower("SELECT phone FROM sales_order", &provider, &["clerk"], output)
            .expect("partial mask dialect lower");
        let sql = parsed.emit_sql().unwrap();
        assert!(sql.contains("CONCAT("), "{output:?}: {sql}");
        assert!(sql.contains("SUBSTR("), "{output:?}: {sql}");
    }

    // Masks apply inside nested projection expressions.
    let parsed = lower(
        "SELECT upper(phone) FROM sales_order",
        &provider,
        &["clerk"],
        IrDialect::Sqlite,
    )
    .expect("nested mask lower");
    let sql = parsed.emit_sql().unwrap();
    assert!(sql.to_lowercase().contains("upper("), "{sql}");
    assert!(sql.contains("SUBSTR("), "{sql}");
    assert!(sql.contains(" || "), "{sql}");
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn mask_declaration_validation_fails_closed() {
    let dir = temp_dir("bad_mask");
    fs::write(
        dir.join("model.yaml"),
        r#"
apiVersion: dendro.semantic/v1
kind: Entity
id: t
versioning: latest
fields:
  - { id: id, type: integer, nullable: false, writable: false }
  - { id: secret, type: string(16), nullable: true, writable: false }
---
apiVersion: dendro.semantic/v1
kind: Binding
id: b
target: entity:t
relation: t_phys
fields: { id: id, secret: secret }
---
apiVersion: dendro.semantic/v1
kind: Policy
id: p.bad
resource: entity:t
fields: [entity:t#secret]
actions: [read]
effect: allow
mask:
  kind: partial
  keep_prefix: 0
  keep_suffix: 0
"#,
    )
    .expect("write bad mask");
    let err = compile_directory(&dir, "default").expect_err("partial zero keep fails");
    assert_eq!(err.code, "semantic_policy");
    assert!(err.message.contains("keep_prefix or keep_suffix"), "{err}");

    fs::write(
        dir.join("model.yaml"),
        r#"
apiVersion: dendro.semantic/v1
kind: Entity
id: t
versioning: latest
fields:
  - { id: id, type: integer, nullable: false, writable: false }
  - { id: secret, type: string(16), nullable: true, writable: false }
---
apiVersion: dendro.semantic/v1
kind: Binding
id: b
target: entity:t
relation: t_phys
fields: { id: id, secret: secret }
---
apiVersion: dendro.semantic/v1
kind: Policy
id: p.deny_mask
resource: entity:t
fields: [entity:t#secret]
actions: [read]
effect: deny
mask:
  kind: redact
"#,
    )
    .expect("write deny mask");
    let err = compile_directory(&dir, "default").expect_err("deny mask fails");
    assert_eq!(err.code, "semantic_policy");
    assert!(err.message.contains("effect allow"), "{err}");

    fs::write(
        dir.join("model.yaml"),
        r#"
apiVersion: dendro.semantic/v1
kind: Entity
id: t
versioning: latest
fields:
  - { id: id, type: integer, nullable: false, writable: false }
  - { id: secret, type: string(16), nullable: true, writable: false }
---
apiVersion: dendro.semantic/v1
kind: Binding
id: b
target: entity:t
relation: t_phys
fields: { id: id, secret: secret }
---
apiVersion: dendro.semantic/v1
kind: Policy
id: p.no_fields
resource: entity:t
actions: [read]
effect: allow
mask:
  kind: redact
"#,
    )
    .expect("write mask without fields");
    let err = compile_directory(&dir, "default").expect_err("mask needs fields");
    assert_eq!(err.code, "semantic_policy");
    assert!(err.message.contains("non-empty fields"), "{err}");
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn native_rls_lane_is_compiled_and_parser_lowering_fails_closed_without_attestation() {
    let dir = temp_dir("rls_lane");
    fs::write(
        dir.join("model.yaml"),
        r#"
apiVersion: dendro.semantic/v1
kind: Entity
id: sales.order
versioning: latest
fields:
  - { id: id, type: integer, nullable: false, writable: false }
  - { id: tenant_id, type: integer, nullable: false, writable: false }
---
apiVersion: dendro.semantic/v1
kind: Binding
id: b.order
target: entity:sales.order
relation: orders
fields: { id: id, tenant_id: tenant_id }
---
apiVersion: dendro.semantic/v1
kind: Policy
id: row.native_tenant
resource: entity:sales.order
actions: [read]
effect: allow
roles: [clerk]
lane: native_rls
condition:
  op: eq
  args:
    - { op: field, ref: "entity:sales.order#tenant_id" }
    - { op: literal, value: 42 }
"#,
    )
    .expect("write rls fixture");
    let snapshot = compile_directory(&dir, "default").expect("compile rls fixture");
    assert_eq!(
        snapshot.policies["row.native_tenant"].lane,
        Some(RlsLane::NativeRls)
    );
    let provider = InMemorySemanticProvider::new(snapshot);
    let err = lower(
        "SELECT id FROM sales_order",
        &provider,
        &["clerk"],
        IrDialect::Pg,
    )
    .expect_err("native RLS lane requires explicit attestation");
    assert!(err.contains("native_rls lane"), "{err}");
    assert!(err.contains("attestation"), "{err}");
    let _ = fs::remove_dir_all(dir);
}
