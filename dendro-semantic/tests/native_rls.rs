//! Semantic DML executor native RLS attestation gate and fail-closed behavior.

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use dendro_ir::channel::Dialect;
use dendro_aef::semantic::{NativeRlsAttestation, SemanticAccessContext, SemanticCatalogSnapshot};
use dendro_semantic::{compile_directory, SemanticDmlExecutor};
use serde_json::{json, Value as Json};

fn temp_dir(name: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "dendro_semantic_native_rls_{name}_{}_{nanos}",
        std::process::id()
    ));
    fs::create_dir_all(&dir).expect("temp dir");
    dir
}

fn fixture() -> (PathBuf, SemanticCatalogSnapshot) {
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
  - { id: order_no, type: string(16), nullable: false, writable: true }
---
apiVersion: dendro.semantic/v1
kind: Binding
id: b.order
target: entity:sales.order
relation: orders
fields: { id: id, tenant_id: tenant_id, order_no: order_number }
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
"#,
    )
    .expect("write fixture");
    let snapshot = compile_directory(&dir, "default").expect("compile fixture");
    (dir, snapshot)
}

fn actor() -> SemanticAccessContext {
    SemanticAccessContext::with_roles(["clerk"])
}

fn row(id: i64, tenant_id: i64) -> BTreeMap<String, Json> {
    let mut row = BTreeMap::new();
    row.insert("id".to_string(), json!(id));
    row.insert("tenant_id".to_string(), json!(tenant_id));
    row.insert("order_no".to_string(), json!(format!("SO-{id}")));
    row
}

fn pg_attestation() -> NativeRlsAttestation {
    NativeRlsAttestation::new(Dialect::Pg, ["row.native_tenant"]).with_relation("orders")
}

#[test]
fn executor_native_rls_lane_fails_closed_without_pg_attestation() {
    let (dir, snapshot) = fixture();
    let mut insert = BTreeMap::new();
    insert.insert("id".to_string(), json!(1));
    insert.insert("tenant_id".to_string(), json!(42));
    insert.insert("order_no".to_string(), json!("SO-1"));

    // Non-PG dialect fails closed as unsupported, with or without attestation.
    for dialect in [Dialect::Mysql, Dialect::Sqlite, Dialect::Duckdb] {
        let mut executor = SemanticDmlExecutor::new(snapshot.clone(), dialect);
        let err = executor
            .execute_insert("sales.order", &insert, &actor())
            .expect_err("non-PG native lane unsupported");
        assert_eq!(err.code, "semantic_dml_rls");
        assert!(err.message.contains("unsupported for dialect"), "{}", err.message);
        let attestation = NativeRlsAttestation::new(dialect, ["row.native_tenant"])
            .with_relation("orders");
        let mut executor = SemanticDmlExecutor::new(snapshot.clone(), dialect)
            .with_native_rls_attestation(attestation);
        let err = executor
            .execute_insert("sales.order", &insert, &actor())
            .expect_err("non-PG native lane unsupported even when attested");
        assert_eq!(err.code, "semantic_dml_rls");
        assert!(err.message.contains("unsupported for dialect"), "{}", err.message);
    }

    // PG requires explicit attestation naming the policy and bound relation.
    let mut executor = SemanticDmlExecutor::new(snapshot.clone(), Dialect::Pg);
    let err = executor
        .execute_insert("sales.order", &insert, &actor())
        .expect_err("missing attestation");
    assert_eq!(err.code, "semantic_dml_rls");
    assert!(err.message.contains("explicit database-native RLS attestation"), "{}", err.message);

    let wrong_policy = NativeRlsAttestation::new(Dialect::Pg, ["row.other"]).with_relation("orders");
    let err = SemanticDmlExecutor::new(snapshot.clone(), Dialect::Pg)
        .with_native_rls_attestation(wrong_policy)
        .execute_insert("sales.order", &insert, &actor())
        .expect_err("policy not covered");
    assert_eq!(err.code, "semantic_dml_rls");
    assert!(err.message.contains("not covered by native RLS attestation"), "{}", err.message);

    let wrong_relation =
        NativeRlsAttestation::new(Dialect::Pg, ["row.native_tenant"]).with_relation("other");
    let err = SemanticDmlExecutor::new(snapshot.clone(), Dialect::Pg)
        .with_native_rls_attestation(wrong_relation)
        .execute_insert("sales.order", &insert, &actor())
        .expect_err("relation not covered");
    assert_eq!(err.code, "semantic_dml_rls");
    assert!(err.message.contains("not covered by native RLS attestation"), "{}", err.message);

    let _ = fs::remove_dir_all(dir);
}

#[test]
fn attested_pg_executor_validates_native_lane_and_keeps_semantic_enforcement() {
    let (dir, snapshot) = fixture();
    let mut executor = SemanticDmlExecutor::new(snapshot, Dialect::Pg)
        .with_native_rls_attestation(pg_attestation().with_provenance(["test:executor"]));

    // Allowed write matches native tenant; disallowed tenant still fails the
    // reference executor's semantic condition check.
    let mut allowed = BTreeMap::new();
    allowed.insert("id".to_string(), json!(1));
    allowed.insert("tenant_id".to_string(), json!(42));
    allowed.insert("order_no".to_string(), json!("SO-1"));
    let result = executor
        .execute_insert("sales.order", &allowed, &actor())
        .expect("attested allowed insert");
    assert_eq!(result.affected_rows, 1);
    assert_eq!(result.decision.allowed, true);

    let mut denied = BTreeMap::new();
    denied.insert("id".to_string(), json!(2));
    denied.insert("tenant_id".to_string(), json!(7));
    denied.insert("order_no".to_string(), json!("SO-2"));
    let err = executor
        .execute_insert("sales.order", &denied, &actor())
        .expect_err("native policy condition still enforced in reference executor");
    assert_eq!(err.code, "semantic_dml_denied");

    // UPDATE with attestation skips disallowed tenant rows semantically.
    executor
        .seed_rows("sales.order", vec![row(1, 42), row(2, 7)])
        .expect("seed rows");
    let mut assignments = BTreeMap::new();
    assignments.insert("order_no".to_string(), json!("SO-3"));
    let result = executor
        .execute_update("sales.order", &assignments, None, &actor())
        .expect("attested update");
    assert_eq!(result.matched_rows, 2);
    assert_eq!(result.affected_rows, 1);
    assert_eq!(result.skipped_rows, 1);

    let _ = fs::remove_dir_all(dir);
}
