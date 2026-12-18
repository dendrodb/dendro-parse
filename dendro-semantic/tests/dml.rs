//! Minimal INSERT/UPDATE/DELETE semantic field/row policy execution loop.

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use dendro_ir::channel::Dialect;
use dendro_aef::semantic::{SemanticAccessContext, SemanticDmlKind, SemanticExpr};
use dendro_semantic::{compile_directory, SemanticDmlExecutor};
use serde_json::{json, Value};

fn temp_dir() -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "dendro_semantic_dml_{}_{}",
        std::process::id(),
        nanos
    ));
    fs::create_dir_all(&dir).expect("temp dir");
    dir
}

fn compile_fixture() -> (PathBuf, dendro_aef::semantic::SemanticCatalogSnapshot) {
    let dir = temp_dir();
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
  - { id: status, type: string(16), nullable: false, writable: true }
  - { id: note, type: string(32), nullable: true, writable: true }
  - { id: credit, type: integer, nullable: true, writable: true, sensitive: true }
  - { id: immutable_code, type: string(8), nullable: true, writable: false }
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
    .expect("write dml fixture");
    let snapshot = compile_directory(&dir, "default").expect("compile dml fixture");
    (dir, snapshot)
}

fn values(pairs: &[(&str, Value)]) -> BTreeMap<String, Value> {
    pairs
        .iter()
        .map(|(key, value)| ((*key).to_string(), value.clone()))
        .collect()
}

fn field_eq(field: &str, value: i64) -> SemanticExpr {
    SemanticExpr(json!({
        "op": "eq",
        "args": [
            { "op": "field", "ref": format!("entity:sales.order#{field}") },
            { "op": "literal", "value": value }
        ]
    }))
}

fn credit_gt(value: i64) -> SemanticExpr {
    SemanticExpr(json!({
        "op": "gt",
        "args": [
            { "op": "field", "ref": "entity:sales.order#credit" },
            { "op": "literal", "value": value }
        ]
    }))
}

fn actor() -> SemanticAccessContext {
    SemanticAccessContext::with_roles(["clerk"])
}

#[test]
fn insert_enforces_write_fields_required_fields_and_row_policy() {
    let (dir, snapshot) = compile_fixture();
    let mut executor = SemanticDmlExecutor::new(snapshot, Dialect::Sqlite);
    let clerk = actor();
    let finance = SemanticAccessContext::with_roles(["clerk", "finance"]);

    let result = executor
        .execute_insert(
            "sales.order",
            &values(&[
                ("id", json!(1)),
                ("tenant_id", json!(42)),
                ("status", json!("open")),
                ("note", json!("hello")),
            ]),
            &clerk,
        )
        .expect("allowed insert");
    assert_eq!(result.kind, SemanticDmlKind::Insert);
    assert_eq!(result.binding_id.as_deref(), Some("b.order"));
    assert_eq!(result.physical_relation.as_ref().unwrap().name, "orders");
    assert_eq!(result.affected_rows, 1);
    assert!(result.decision.allowed);
    assert_eq!(executor.rows("sales.order").unwrap().len(), 1);
    assert_eq!(
        executor.rows("sales.order").unwrap()[0].get("status"),
        Some(&json!("open"))
    );

    // Out-of-tenant insert fails closed without mutating rows.
    let err = executor
        .execute_insert(
            "sales.order",
            &values(&[
                ("id", json!(2)),
                ("tenant_id", json!(99)),
                ("status", json!("open")),
            ]),
            &clerk,
        )
        .expect_err("row policy rejects insert");
    assert_eq!(err.code, "semantic_dml_denied");
    assert_eq!(executor.rows("sales.order").unwrap().len(), 1);

    // Field write deny policy overrides financial allow and blocks.
    for access in [&clerk, &finance] {
        let err = executor
            .execute_insert(
                "sales.order",
                &values(&[
                    ("id", json!(2)),
                    ("tenant_id", json!(42)),
                    ("status", json!("open")),
                    ("credit", json!(100)),
                ]),
                access,
            )
            .expect_err("credit write deny");
        assert_eq!(err.code, "semantic_dml_denied");
    }
    assert_eq!(executor.rows("sales.order").unwrap().len(), 1);

    // Non-writable / unknown fields fail closed.
    let err = executor
        .execute_insert(
            "sales.order",
            &values(&[
                ("id", json!(2)),
                ("tenant_id", json!(42)),
                ("status", json!("open")),
                ("immutable_code", json!("X")),
            ]),
            &clerk,
        )
        .expect_err("non-writable field");
    assert_eq!(err.code, "semantic_dml_field");
    let err = executor
        .execute_insert(
            "sales.order",
            &values(&[
                ("id", json!(2)),
                ("tenant_id", json!(42)),
                ("status", json!("open")),
                ("missing", json!(1)),
            ]),
            &clerk,
        )
        .expect_err("unknown field");
    assert_eq!(err.code, "semantic_dml_field");

    // Required field validation occurs before mutation.
    let err = executor
        .execute_insert(
            "sales.order",
            &values(&[("id", json!(2)), ("tenant_id", json!(42))]),
            &clerk,
        )
        .expect_err("missing required status");
    assert_eq!(err.code, "semantic_dml_validation");
    assert_eq!(executor.rows("sales.order").unwrap().len(), 1);

    let err = executor
        .execute_insert("missing.entity", &values(&[]), &clerk)
        .expect_err("unknown entity");
    assert_eq!(err.code, "semantic_dml");
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn update_enforces_assignment_write_predicate_read_and_row_check() {
    let (dir, snapshot) = compile_fixture();
    let mut executor = SemanticDmlExecutor::new(snapshot, Dialect::Sqlite);
    let clerk = actor();
    let finance = SemanticAccessContext::with_roles(["clerk", "finance"]);
    executor
        .seed_rows(
            "sales.order",
            vec![
                values(&[
                    ("id", json!(1)),
                    ("tenant_id", json!(42)),
                    ("status", json!("open")),
                    ("credit", json!(100)),
                ]),
                values(&[
                    ("id", json!(2)),
                    ("tenant_id", json!(99)),
                    ("status", json!("open")),
                    ("credit", json!(100)),
                ]),
                values(&[
                    ("id", json!(3)),
                    ("tenant_id", json!(42)),
                    ("status", json!("open")),
                    ("credit", json!(200)),
                ]),
            ],
        )
        .expect("seed rows");

    let result = executor
        .execute_update(
            "sales.order",
            &values(&[("status", json!("done"))]),
            Some(&field_eq("id", 1)),
            &clerk,
        )
        .expect("update allowed row");
    assert_eq!(result.kind, SemanticDmlKind::Update);
    assert_eq!(result.matched_rows, 1);
    assert_eq!(result.affected_rows, 1);
    assert_eq!(result.skipped_rows, 0);
    assert_eq!(executor.rows("sales.order").unwrap()[0]["status"], json!("done"));

    // Row policy filters out rows outside tenant scope.
    let result = executor
        .execute_update(
            "sales.order",
            &values(&[("status", json!("x"))]),
            Some(&field_eq("id", 2)),
            &clerk,
        )
        .expect("update filtered row");
    assert_eq!(result.matched_rows, 1);
    assert_eq!(result.affected_rows, 0);
    assert_eq!(result.skipped_rows, 1);
    assert_eq!(executor.rows("sales.order").unwrap()[1]["status"], json!("open"));

    // No predicate: allowed rows change, filtered row is skipped.
    let result = executor
        .execute_update(
            "sales.order",
            &values(&[("note", json!("bulk"))]),
            None,
            &clerk,
        )
        .expect("bulk update");
    assert_eq!(result.matched_rows, 3);
    assert_eq!(result.affected_rows, 2);
    assert_eq!(result.skipped_rows, 1);
    assert_eq!(result.decision.skipped_rows, 1);
    assert!(!result.decision.reasons.is_empty());
    assert_eq!(executor.rows("sales.order").unwrap()[1].get("note"), None);

    // Field write policy rejections leave store unchanged.
    let before = executor.rows("sales.order").unwrap().to_vec();
    let err = executor
        .execute_update(
            "sales.order",
            &values(&[("credit", json!(5))]),
            Some(&field_eq("id", 1)),
            &finance,
        )
        .expect_err("credit write denied");
    assert_eq!(err.code, "semantic_dml_denied");
    let err = executor
        .execute_update(
            "sales.order",
            &values(&[("immutable_code", json!("X"))]),
            Some(&field_eq("id", 1)),
            &clerk,
        )
        .expect_err("non-writable update");
    assert_eq!(err.code, "semantic_dml_field");

    // Row check closure: candidate row violating write policy aborts atomically.
    let err = executor
        .execute_update(
            "sales.order",
            &values(&[("tenant_id", json!(99))]),
            Some(&field_eq("id", 1)),
            &clerk,
        )
        .expect_err("candidate row policy denial");
    assert_eq!(err.code, "semantic_dml_denied");
    assert_eq!(executor.rows("sales.order").unwrap().to_vec(), before);

    // Predicate referencing a sensitive field requires read allow.
    let err = executor
        .execute_update(
            "sales.order",
            &values(&[("note", json!("audited"))]),
            Some(&credit_gt(150)),
            &clerk,
        )
        .expect_err("sensitive predicate field denied without finance role");
    assert_eq!(err.code, "semantic_dml_denied");
    let result = executor
        .execute_update(
            "sales.order",
            &values(&[("note", json!("audited"))]),
            Some(&credit_gt(150)),
            &finance,
        )
        .expect("sensitive predicate allowed with finance");
    assert_eq!(result.affected_rows, 1);
    assert_eq!(executor.rows("sales.order").unwrap()[2]["note"], json!("audited"));
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn delete_enforces_predicate_read_and_write_row_policy() {
    let (dir, snapshot) = compile_fixture();
    let mut executor = SemanticDmlExecutor::new(snapshot, Dialect::Sqlite);
    let clerk = actor();
    let finance = SemanticAccessContext::with_roles(["clerk", "finance"]);
    executor
        .seed_rows(
            "sales.order",
            vec![
                values(&[
                    ("id", json!(1)),
                    ("tenant_id", json!(42)),
                    ("status", json!("open")),
                    ("credit", json!(100)),
                ]),
                values(&[
                    ("id", json!(2)),
                    ("tenant_id", json!(99)),
                    ("status", json!("open")),
                    ("credit", json!(200)),
                ]),
                values(&[
                    ("id", json!(3)),
                    ("tenant_id", json!(42)),
                    ("status", json!("open")),
                    ("credit", json!(300)),
                ]),
            ],
        )
        .expect("seed rows");

    let result = executor
        .execute_delete("sales.order", Some(&field_eq("id", 1)), &clerk)
        .expect("delete allowed row");
    assert_eq!(result.kind, SemanticDmlKind::Delete);
    assert_eq!(result.matched_rows, 1);
    assert_eq!(result.affected_rows, 1);
    assert_eq!(executor.rows("sales.order").unwrap().len(), 2);

    let result = executor
        .execute_delete("sales.order", Some(&field_eq("id", 2)), &clerk)
        .expect("delete filtered row");
    assert_eq!(result.matched_rows, 1);
    assert_eq!(result.affected_rows, 0);
    assert_eq!(result.skipped_rows, 1);
    assert_eq!(executor.rows("sales.order").unwrap().len(), 2);

    let err = executor
        .execute_delete("sales.order", Some(&credit_gt(150)), &clerk)
        .expect_err("sensitive predicate denied");
    assert_eq!(err.code, "semantic_dml_denied");
    let result = executor
        .execute_delete("sales.order", Some(&credit_gt(250)), &finance)
        .expect("sensitive predicate allowed");
    assert_eq!(result.affected_rows, 1);

    // No predicate still applies row policy: tenant 99 stays untouched.
    let result = executor
        .execute_delete("sales.order", None, &clerk)
        .expect("delete all filtered");
    assert_eq!(result.matched_rows, 1);
    assert_eq!(result.affected_rows, 0);
    assert_eq!(result.skipped_rows, 1);
    let remaining = executor.rows("sales.order").unwrap();
    assert_eq!(remaining.len(), 1);
    assert_eq!(remaining[0]["tenant_id"], json!(99));
    let _ = fs::remove_dir_all(dir);
}
