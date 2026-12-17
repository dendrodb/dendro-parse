//! Database-native RLS attestation wiring and PG pushdown behavior through
//! `dendro_parse::parse_to_ssa` (non-PG lanes fail closed).

use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use dendro_ir::channel::Dialect as IrDialect;
use dendro_ir::meta::InMemoryCatalog;
use dendro_ir::observe::RewriteContext;
use dendro_ir::semantic::{NativeRlsAttestation, SemanticAccessContext};
use dendro_ir::{Attr, Module, Operation};
use dendro_parse::parse_to_ssa;
use dendro_semantic::{compile_directory, InMemorySemanticProvider};

fn temp_dir(name: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "dendro_parse_native_rls_{name}_{}_{nanos}",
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
  - { id: state, type: string(16), nullable: false, writable: true }
  - { id: order_no, type: string(16), nullable: false, writable: true }
---
apiVersion: dendro.semantic/v1
kind: Binding
id: b.order
target: entity:sales.order
relation: orders
fields: { id: id, tenant_id: tenant_id, state: state, order_no: order_number }
write: { op: update, relation: orders, keys: [id] }
---
apiVersion: dendro.semantic/v1
kind: Policy
id: row.native_tenant
resource: entity:sales.order
actions: [read, write]
effect: allow
roles: [clerk]
lane: native_rls
condition:
  op: eq
  args:
    - { op: field, ref: "entity:sales.order#tenant_id" }
    - { op: literal, value: 42 }
---
apiVersion: dendro.semantic/v1
kind: Policy
id: row.semantic_open
resource: entity:sales.order
actions: [read, write]
effect: allow
roles: [auditor]
condition:
  op: eq
  args:
    - { op: field, ref: "entity:sales.order#state" }
    - { op: literal, value: "open" }
"#,
    )
    .expect("write native rls fixture");
    let snapshot = compile_directory(&dir, "default").expect("compile native rls fixture");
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
    input: IrDialect,
    output: IrDialect,
    roles: &[&str],
    attestation: Option<&NativeRlsAttestation>,
) -> Result<dendro_parse::ParsedSsa, String> {
    let meta = InMemoryCatalog::new(true);
    let access = SemanticAccessContext::with_roles(roles.iter().copied());
    let mut ctx = RewriteContext::with_semantic(&meta, provider).with_access_context(&access);
    if let Some(attestation) = attestation {
        ctx = ctx.with_native_rls_attestation(attestation);
    }
    let parsed = parse_to_ssa(sql, input, output, Some(&ctx))?;
    dendro_ir::verify(&parsed.module).map_err(|errors| format!("{errors:?}"))?;
    Ok(parsed)
}

fn pg_attestation(relation: &str) -> NativeRlsAttestation {
    NativeRlsAttestation::new(IrDialect::Pg, ["row.native_tenant"])
        .with_relation(relation)
        .with_provenance(["test:pg-native-rls"])
}

fn assert_native_scan_attrs(scan: &Operation, action: &str) {
    assert_eq!(attr_bool(scan, "semantic.policy.native_rls"), Some(true));
    assert_eq!(attr_bool(scan, "pg.rls.native"), Some(true));
    assert_eq!(attr_str(scan, "pg.rls.lane"), Some("native_rls"));
    assert_eq!(attr_int(scan, "pg.rls.policy_len"), Some(1));
    assert_eq!(attr_str(scan, "pg.rls.policy.0"), Some("row.native_tenant"));
    assert_eq!(
        attr_str(scan, "pg.rls.policy.0.action"),
        Some(action)
    );
    assert_eq!(attr_str(scan, "pg.rls.policy.0.relation"), Some("orders"));
    assert_eq!(attr_bool(scan, "pg.rls.policy.0.enforced"), Some(true));
    assert_eq!(
        attr_str(scan, "pg.rls.attestation.dialect"),
        Some("pg")
    );
    assert_eq!(
        attr_str(scan, "pg.rls.attestation.provenance.0"),
        Some("test:pg-native-rls")
    );
}

#[test]
fn attested_pg_select_pushes_native_policy_without_semantic_filter() {
    let (dir, provider) = fixture();
    let attestation = pg_attestation("orders");
    let parsed = lower(
        "SELECT id, order_no FROM sales_order",
        &provider,
        IrDialect::Sqlite,
        IrDialect::Pg,
        &["clerk"],
        Some(&attestation),
    )
    .expect("attested native rls select");
    let sql = parsed.emit_sql().expect("emit sql");
    assert!(sql.contains("FROM orders AS sales_order"), "{sql}");
    assert!(!sql.contains("tenant_id = 42"), "native lane must not synthesize semantic filter: {sql}");
    assert!(!sql.contains("WHERE"), "clerk-only native policy emits no semantic filter: {sql}");
    assert!(
        ops_named(&parsed.module, "std.filter").is_empty(),
        "native lane must not emit std.filter"
    );
    let scans = ops_named(&parsed.module, "std.scan");
    assert_eq!(scans.len(), 1);
    assert_native_scan_attrs(scans[0], "read");

    // Same flow through the PG input frontend reaches the same lowering path.
    let parsed = lower(
        "SELECT id, order_no FROM sales_order",
        &provider,
        IrDialect::Pg,
        IrDialect::Pg,
        &["clerk"],
        Some(&attestation),
    )
    .expect("attested native rls select via PG input");
    let scans = ops_named(&parsed.module, "std.scan");
    assert_eq!(scans.len(), 1);
    assert_native_scan_attrs(scans[0], "read");
    let sql = parsed.emit_sql().expect("emit pg sql");
    assert!(!sql.contains("tenant_id = 42"), "{sql}");

    let _ = fs::remove_dir_all(dir);
}

#[test]
fn attested_pg_select_keeps_semantic_filter_alongside_native_policy() {
    let (dir, provider) = fixture();
    let attestation = pg_attestation("orders");
    let parsed = lower(
        "SELECT id, state FROM sales_order",
        &provider,
        IrDialect::Sqlite,
        IrDialect::Pg,
        &["clerk", "auditor"],
        Some(&attestation),
    )
    .expect("mixed native + semantic policy");
    let sql = parsed.emit_sql().expect("emit sql");
    assert!(sql.contains("state = 'open'"), "semantic policy filter remains: {sql}");
    assert!(!sql.contains("tenant_id = 42"), "native policy stays out of SQL: {sql}");
    assert!(!ops_named(&parsed.module, "std.filter").is_empty());
    let scans = ops_named(&parsed.module, "std.scan");
    assert_eq!(scans.len(), 1);
    assert_native_scan_attrs(scans[0], "read");

    // Auditor-only has no native policy: no attestation needed and clean SQL.
    let parsed = lower(
        "SELECT id, state FROM sales_order",
        &provider,
        IrDialect::Sqlite,
        IrDialect::Pg,
        &["auditor"],
        None,
    )
    .expect("auditor semantic filter without attestation");
    let sql = parsed.emit_sql().expect("emit sql");
    assert!(sql.contains("state = 'open'"), "{sql}");
    assert!(!sql.contains("tenant_id = 42"), "{sql}");
    let scans = ops_named(&parsed.module, "std.scan");
    assert_eq!(attr_bool(scans[0], "semantic.policy.native_rls"), None);
    assert_eq!(attr_bool(scans[0], "pg.rls.native"), None);

    let _ = fs::remove_dir_all(dir);
}

#[test]
fn native_rls_attestation_and_dialect_gates_fail_closed() {
    let (dir, provider) = fixture();

    // Missing attestation.
    let err = lower(
        "SELECT id FROM sales_order",
        &provider,
        IrDialect::Sqlite,
        IrDialect::Pg,
        &["clerk"],
        None,
    )
    .expect_err("native lane requires attestation");
    assert!(err.contains("explicit database-native RLS attestation"), "{err}");

    // Policy not covered by attestation scope.
    let other_policy = NativeRlsAttestation::new(IrDialect::Pg, ["row.semantic_open"])
        .with_relation("orders");
    let err = lower(
        "SELECT id FROM sales_order",
        &provider,
        IrDialect::Sqlite,
        IrDialect::Pg,
        &["clerk"],
        Some(&other_policy),
    )
    .expect_err("policy not attested");
    assert!(err.contains("not covered by native RLS attestation"), "{err}");

    // Physical relation not covered.
    let wrong_relation = pg_attestation("other_orders");
    let err = lower(
        "SELECT id FROM sales_order",
        &provider,
        IrDialect::Sqlite,
        IrDialect::Pg,
        &["clerk"],
        Some(&wrong_relation),
    )
    .expect_err("relation not attested");
    assert!(err.contains("not covered by native RLS attestation"), "{err}");

    // Empty attestation is never treated as wildcard.
    let empty = NativeRlsAttestation::new(IrDialect::Pg, Vec::<String>::new());
    let err = lower(
        "SELECT id FROM sales_order",
        &provider,
        IrDialect::Sqlite,
        IrDialect::Pg,
        &["clerk"],
        Some(&empty),
    )
    .expect_err("empty attestation");
    assert!(err.contains("at least one policy id"), "{err}");

    // Attestation dialect must equal the output dialect.
    let mysql_attestation = NativeRlsAttestation::new(IrDialect::Mysql, ["row.native_tenant"])
        .with_relation("orders");
    let err = lower(
        "SELECT id FROM sales_order",
        &provider,
        IrDialect::Sqlite,
        IrDialect::Pg,
        &["clerk"],
        Some(&mysql_attestation),
    )
    .expect_err("dialect mismatch");
    assert!(err.contains("does not match output dialect"), "{err}");

    // Non-PG output dialects fail closed as unsupported even with matching
    // dialect attestation (native RLS capability is PG-only).
    for output in [IrDialect::Mysql, IrDialect::Sqlite, IrDialect::Duckdb] {
        let attestation = NativeRlsAttestation::new(output, ["row.native_tenant"])
            .with_relation("orders");
        let err = lower(
            "SELECT id FROM sales_order",
            &provider,
            IrDialect::Sqlite,
            output,
            &["clerk"],
            Some(&attestation),
        )
        .expect_err("non-PG native lane unsupported");
        assert!(
            err.contains("unsupported for dialect"),
            "{output:?}: {err}"
        );
    }

    let _ = fs::remove_dir_all(dir);
}

#[test]
fn attested_pg_dml_pushes_native_write_policy_for_insert_update_delete() {
    let (dir, provider) = fixture();
    let attestation = pg_attestation("orders");

    // INSERT with native write policy only: no row-filter derived table.
    let parsed = lower(
        "INSERT INTO sales_order (id, tenant_id, state, order_no) VALUES (1, 42, 'open', 'SO-1')",
        &provider,
        IrDialect::Sqlite,
        IrDialect::Pg,
        &["clerk"],
        Some(&attestation),
    )
    .expect("attested pg insert");
    let sql = parsed.emit_sql().expect("emit insert");
    assert!(sql.contains("INSERT INTO orders"), "{sql}");
    assert!(!sql.contains("tenant_id = 42"), "native insert check not emitted as filter: {sql}");
    assert!(!sql.contains("__dendro_insert"), "{sql}");
    let insert = ops_named(&parsed.module, "std.insert")[0];
    assert_eq!(attr_bool(insert, "semantic.policy.row_filtered"), Some(false));
    assert_eq!(attr_bool(insert, "semantic.policy.native_rls"), Some(true));
    assert_eq!(attr_bool(insert, "pg.rls.native"), Some(true));
    assert_eq!(attr_int(insert, "pg.rls.policy_len"), Some(1));
    assert_eq!(attr_str(insert, "pg.rls.policy.0"), Some("row.native_tenant"));
    assert_eq!(attr_str(insert, "pg.rls.policy.0.action"), Some("write"));
    let scan = ops_named(&parsed.module, "std.scan")[0];
    assert_native_scan_attrs(scan, "write");

    // UPDATE native write policy: user predicate remains, policy predicate not synthesized.
    let parsed = lower(
        "UPDATE sales_order SET order_no = 'SO-2' WHERE id = 1",
        &provider,
        IrDialect::Sqlite,
        IrDialect::Pg,
        &["clerk"],
        Some(&attestation),
    )
    .expect("attested pg update");
    let sql = parsed.emit_sql().expect("emit update");
    assert!(sql.contains("UPDATE orders AS sales_order"), "{sql}");
    assert!(sql.contains("order_number = 'SO-2'"), "{sql}");
    assert!(sql.contains("id = 1"), "{sql}");
    assert!(!sql.contains("tenant_id = 42"), "{sql}");
    let update = ops_named(&parsed.module, "std.update")[0];
    assert_eq!(attr_bool(update, "semantic.policy.row_filtered"), Some(false));
    assert_eq!(attr_bool(update, "semantic.policy.native_rls"), Some(true));
    assert_eq!(attr_bool(update, "pg.rls.native"), Some(true));
    assert_eq!(attr_str(update, "pg.rls.policy.0.action"), Some("write"));

    // DELETE native write policy: predicate stays, policy predicate not synthesized.
    let parsed = lower(
        "DELETE FROM sales_order WHERE id = 1",
        &provider,
        IrDialect::Sqlite,
        IrDialect::Pg,
        &["clerk"],
        Some(&attestation),
    )
    .expect("attested pg delete");
    let sql = parsed.emit_sql().expect("emit delete");
    assert!(sql.contains("DELETE FROM orders AS sales_order"), "{sql}");
    assert!(sql.contains("id = 1"), "{sql}");
    assert!(!sql.contains("tenant_id = 42"), "{sql}");
    let delete = ops_named(&parsed.module, "std.delete")[0];
    assert_eq!(attr_bool(delete, "semantic.policy.row_filtered"), Some(false));
    assert_eq!(attr_bool(delete, "semantic.policy.native_rls"), Some(true));
    assert_eq!(attr_str(delete, "pg.rls.policy.0"), Some("row.native_tenant"));
    assert_eq!(attr_str(delete, "pg.rls.policy.0.action"), Some("write"));

    // Mixed semantic + native write policies: semantic predicate remains.
    let parsed = lower(
        "UPDATE sales_order SET order_no = 'SO-3' WHERE id = 1",
        &provider,
        IrDialect::Sqlite,
        IrDialect::Pg,
        &["clerk", "auditor"],
        Some(&attestation),
    )
    .expect("mixed write policies");
    let sql = parsed.emit_sql().expect("emit mixed update");
    assert!(sql.contains("state = 'open'"), "{sql}");
    assert!(!sql.contains("tenant_id = 42"), "{sql}");
    let update = ops_named(&parsed.module, "std.update")[0];
    assert_eq!(attr_bool(update, "semantic.policy.row_filtered"), Some(true));
    assert_eq!(attr_bool(update, "pg.rls.native"), Some(true));

    // DML also fails closed without attestation and on non-PG output.
    let err = lower(
        "DELETE FROM sales_order WHERE id = 1",
        &provider,
        IrDialect::Sqlite,
        IrDialect::Pg,
        &["clerk"],
        None,
    )
    .expect_err("delete missing attestation");
    assert!(err.contains("explicit database-native RLS attestation"), "{err}");
    let sqlite_att = NativeRlsAttestation::new(IrDialect::Sqlite, ["row.native_tenant"])
        .with_relation("orders");
    let err = lower(
        "UPDATE sales_order SET order_no = 'SO-2' WHERE id = 1",
        &provider,
        IrDialect::Sqlite,
        IrDialect::Sqlite,
        &["clerk"],
        Some(&sqlite_att),
    )
    .expect_err("sqlite native lane unsupported");
    assert!(err.contains("unsupported for dialect"), "{err}");

    let _ = fs::remove_dir_all(dir);
}
