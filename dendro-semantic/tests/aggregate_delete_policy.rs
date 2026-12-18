//! Aggregate delete policy variants: cascade, restrict and soft-delete on root
//! and owned members, with field/row policy closure and compile validation.

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use dendro_aef::semantic::{
    AggregateMutationKind, AggregateWriteRequest, SemanticAccessContext, SemanticCatalogSnapshot,
};
use dendro_semantic::{compile_directory, AggregateWriteRuntime};
use serde_json::{json, Value as Json};

fn temp_dir(name: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "dendro_semantic_delete_policy_{name}_{}_{nanos}",
        std::process::id()
    ));
    fs::create_dir_all(&dir).expect("temp dir");
    dir
}

fn model_yaml(aggregate_extra: &str, member_extra: &str) -> String {
    format!(
        r#"
apiVersion: dendro.semantic/v1
kind: Entity
id: sales.order
versioning: latest
keys: [{{ fields: [id], primary: true }}]
fields:
  - {{ id: id, type: integer, nullable: false, writable: true }}
  - {{ id: tenant_id, type: integer, nullable: false, writable: true }}
  - {{ id: order_no, type: string(16), nullable: false, writable: true }}
  - {{ id: is_deleted, type: boolean, nullable: true, writable: true, sensitive: true }}
---
apiVersion: dendro.semantic/v1
kind: Entity
id: sales.order_line
versioning: inherit
keys: [{{ fields: [id], primary: true }}]
fields:
  - {{ id: id, type: integer, nullable: false, writable: true }}
  - {{ id: order_id, type: integer, nullable: false, writable: true }}
  - {{ id: qty, type: integer, nullable: false, writable: true }}
  - {{ id: line_deleted, type: boolean, nullable: true, writable: true, sensitive: true }}
---
apiVersion: dendro.semantic/v1
kind: Aggregate
id: sales.order
root: entity:sales.order
{aggregate_extra}
members:
  - entity: entity:sales.order_line
    role: child
    parent: entity:sales.order
    ownership: owned
    collection: lines
    cardinality: many
    versioning: inherit
{member_extra}
    join:
      member_fields: [entity:sales.order_line#order_id]
      parent_fields: [entity:sales.order#id]
---
apiVersion: dendro.semantic/v1
kind: Binding
id: b.order
target: entity:sales.order
relation: orders
fields: {{ id: id, tenant_id: tenant_id, order_no: order_no, is_deleted: is_deleted }}
write: {{ op: update, relation: orders, keys: [id] }}
---
apiVersion: dendro.semantic/v1
kind: Binding
id: b.order_line
target: entity:sales.order_line
relation: order_lines
fields: {{ id: id, order_id: order_id, qty: qty, line_deleted: line_deleted }}
write: {{ op: update, relation: order_lines, keys: [id] }}
---
apiVersion: dendro.semantic/v1
kind: Policy
id: row.tenant
resource: entity:sales.order
actions: [read, write]
effect: allow
roles: [clerk]
condition:
  op: eq
  args:
    - {{ op: field, ref: "entity:sales.order#tenant_id" }}
    - {{ op: literal, value: 42 }}
---
apiVersion: dendro.semantic/v1
kind: Policy
id: allow.root.deleted.write
resource: entity:sales.order
fields: [entity:sales.order#is_deleted]
actions: [write]
effect: allow
roles: [finance]
---
apiVersion: dendro.semantic/v1
kind: Policy
id: allow.line.deleted.write
resource: entity:sales.order_line
fields: [entity:sales.order_line#line_deleted]
actions: [write]
effect: allow
roles: [finance]
"#
    )
}

fn compile(name: &str, aggregate_extra: &str, member_extra: &str) -> SemanticCatalogSnapshot {
    let dir = temp_dir(name);
    fs::write(
        dir.join("model.yaml"),
        model_yaml(aggregate_extra, member_extra),
    )
    .expect("write fixture");
    compile_directory(&dir, "default").expect("compile delete-policy fixture")
}

fn compile_err(
    name: &str,
    aggregate_extra: &str,
    member_extra: &str,
) -> dendro_semantic::SemanticError {
    let dir = temp_dir(name);
    fs::write(
        dir.join("model.yaml"),
        model_yaml(aggregate_extra, member_extra),
    )
    .expect("write fixture");
    compile_directory(&dir, "default").expect_err("fixture must fail compile")
}

fn root(id: i64) -> BTreeMap<String, Json> {
    BTreeMap::from([
        ("id".to_string(), json!(id)),
        ("tenant_id".to_string(), json!(42)),
        ("order_no".to_string(), json!(format!("SO-{id}"))),
    ])
}

fn line(order_id: i64) -> BTreeMap<String, Json> {
    BTreeMap::from([
        ("id".to_string(), json!(10)),
        ("order_id".to_string(), json!(order_id)),
        ("qty".to_string(), json!(2)),
    ])
}

fn upsert_request(id: i64, with_lines: bool) -> AggregateWriteRequest {
    let mut members = BTreeMap::new();
    if with_lines {
        members.insert(
            "entity:sales.order_line".to_string(),
            BTreeMap::from([("line-1".to_string(), line(id))]),
        );
    }
    AggregateWriteRequest {
        aggregate_id: "sales.order".to_string(),
        root_record_key: format!("order-{id}"),
        expected_revision: None,
        idempotency_key: None,
        kind: AggregateMutationKind::Upsert,
        root: root(id),
        members,
    }
}

fn delete_request(id: i64, expected_revision: u64) -> AggregateWriteRequest {
    AggregateWriteRequest {
        aggregate_id: "sales.order".to_string(),
        root_record_key: format!("order-{id}"),
        expected_revision: Some(expected_revision),
        idempotency_key: None,
        kind: AggregateMutationKind::Delete,
        root: BTreeMap::new(),
        members: BTreeMap::new(),
    }
}

fn clerk() -> SemanticAccessContext {
    SemanticAccessContext::with_roles(["clerk"])
}

fn finance() -> SemanticAccessContext {
    SemanticAccessContext::with_roles(["clerk", "finance"])
}

#[test]
fn cascade_default_physically_deletes_root_and_members() {
    let snapshot = compile("cascade", "", "");
    let mut runtime = AggregateWriteRuntime::new(snapshot);
    runtime
        .execute(&upsert_request(1, true), &clerk())
        .expect("insert aggregate");
    let deleted = runtime
        .execute(&delete_request(1, 1), &clerk())
        .expect("cascade delete");
    assert_eq!(deleted.receipt.kind, AggregateMutationKind::Delete);
    assert_eq!(deleted.receipt.revision, 2);
    assert!(deleted.record.is_none());
    assert!(runtime.record("sales.order", "order-1").is_none());
    assert_eq!(runtime.revision("sales.order", "order-1"), Some(2));
    let event = runtime.outbox_events().last().expect("outbox event");
    assert_eq!(event.event_type, "aggregate.deleted");
    assert_eq!(event.payload.get("delete_mode"), Some(&json!("physical")));
}

#[test]
fn restrict_aggregate_and_member_policies_block_only_when_rows_exist() {
    let snapshot = compile("restrict_aggregate", "deletePolicy: restrict", "");
    let mut runtime = AggregateWriteRuntime::new(snapshot);
    runtime
        .execute(&upsert_request(1, true), &clerk())
        .expect("insert with lines");
    let err = runtime
        .execute(&delete_request(1, 1), &clerk())
        .expect_err("aggregate restrict blocks delete");
    assert_eq!(err.code, "semantic_write_delete_restricted");
    let record = runtime.record("sales.order", "order-1").expect("record");
    assert_eq!(record.revision, 1);
    assert_eq!(runtime.outbox_events().len(), 1);

    // Remove member rows via update, then restrict allows physical delete.
    let mut update = upsert_request(1, false);
    update.expected_revision = Some(1);
    runtime
        .execute(&update, &clerk())
        .expect("update without lines");
    let deleted = runtime
        .execute(&delete_request(1, 2), &clerk())
        .expect("delete empty aggregate");
    assert!(deleted.record.is_none());

    // Member-level restrict under cascade root blocks delete if rows exist.
    let snapshot = compile("restrict_member", "", "    deletePolicy: restrict\n");
    let mut runtime = AggregateWriteRuntime::new(snapshot);
    runtime
        .execute(&upsert_request(2, true), &clerk())
        .expect("insert member restrict");
    let err = runtime
        .execute(&delete_request(2, 1), &clerk())
        .expect_err("member restrict blocks delete");
    assert_eq!(err.code, "semantic_write_delete_restricted");
    assert_eq!(runtime.revision("sales.order", "order-2"), Some(1));
    assert!(runtime.record("sales.order", "order-2").is_some());
}

#[test]
fn soft_delete_marks_root_and_respects_member_policies_and_write_policy() {
    let root_soft = "deletePolicy: soft_delete\nsoftDeleteField: is_deleted\nsoftDeleteValue: true";
    let snapshot = compile("soft_root_cascade_member", root_soft, "");
    let mut runtime = AggregateWriteRuntime::new(snapshot);
    runtime
        .execute(&upsert_request(1, true), &clerk())
        .expect("insert");
    let soft = runtime
        .execute(&delete_request(1, 1), &finance())
        .expect("soft delete root with cascade members");
    assert_eq!(soft.receipt.revision, 2);
    assert_eq!(soft.receipt.kind, AggregateMutationKind::Delete);
    let record = soft.record.expect("soft-deleted record retained");
    assert_eq!(record.root.get("is_deleted"), Some(&json!(true)));
    assert!(record.members.is_empty());
    assert_eq!(
        runtime
            .record("sales.order", "order-1")
            .unwrap()
            .root
            .get("is_deleted"),
        Some(&json!(true))
    );
    let event = runtime.outbox_events().last().unwrap();
    assert_eq!(event.event_type, "aggregate.deleted");
    assert_eq!(event.payload.get("delete_mode"), Some(&json!("soft")));

    // Soft-delete marker write requires the sensitive-field allow role.
    runtime
        .execute(&upsert_request(2, true), &clerk())
        .expect("insert second");
    let err = runtime
        .execute(&delete_request(2, 1), &clerk())
        .expect_err("clerk cannot write sensitive marker");
    assert_eq!(err.code, "semantic_write_denied");
    assert_eq!(runtime.revision("sales.order", "order-2"), Some(1));
    assert!(runtime
        .record("sales.order", "order-2")
        .unwrap()
        .root
        .get("is_deleted")
        .is_none());

    // Member-level soft-delete keeps and marks member rows.
    let member_soft = "    deletePolicy: soft_delete\n    softDeleteField: line_deleted\n    softDeleteValue: true\n";
    let snapshot = compile("soft_root_soft_member", root_soft, member_soft);
    let mut runtime = AggregateWriteRuntime::new(snapshot);
    runtime
        .execute(&upsert_request(3, true), &clerk())
        .expect("insert");
    let soft = runtime
        .execute(&delete_request(3, 1), &finance())
        .expect("soft delete aggregate and member");
    let record = soft.record.expect("retained soft record");
    assert_eq!(record.root.get("is_deleted"), Some(&json!(true)));
    let member = &record.members["entity:sales.order_line"]["line-1"];
    assert_eq!(member.get("line_deleted"), Some(&json!(true)));
    assert_eq!(member.get("qty"), Some(&json!(2)));

    // Member restrict blocks aggregate soft delete when rows exist.
    let member_restrict = "    deletePolicy: restrict\n";
    let snapshot = compile("soft_root_restrict_member", root_soft, member_restrict);
    let mut runtime = AggregateWriteRuntime::new(snapshot);
    runtime
        .execute(&upsert_request(4, true), &clerk())
        .expect("insert");
    let err = runtime
        .execute(&delete_request(4, 1), &finance())
        .expect_err("member restrict blocks soft delete");
    assert_eq!(err.code, "semantic_write_delete_restricted");
    assert_eq!(runtime.revision("sales.order", "order-4"), Some(1));
}

#[test]
fn delete_policy_declarations_validate_at_compile_time() {
    let cases = [
        (
            "missing_field",
            "deletePolicy: soft_delete",
            "",
            "requires a non-empty softDeleteField",
        ),
        (
            "field_without_policy",
            "softDeleteField: is_deleted",
            "",
            "require deletePolicy soft_delete",
        ),
        (
            "unknown_field",
            "deletePolicy: soft_delete\nsoftDeleteField: nope",
            "",
            "does not exist",
        ),
        (
            "nonwritable_field",
            "deletePolicy: soft_delete\nsoftDeleteField: missing_flag",
            "",
            "does not exist",
        ),
        (
            "member_soft_under_cascade",
            "",
            "    deletePolicy: soft_delete\n    softDeleteField: line_deleted\n",
            "requires aggregate deletePolicy soft_delete",
        ),
        (
            "bad_policy",
            "deletePolicy: archive",
            "",
            "unknown delete policy",
        ),
    ];
    for (name, aggregate_extra, member_extra, expected) in cases {
        let err = compile_err(name, aggregate_extra, member_extra);
        assert_eq!(err.code, "semantic_aggregate", "{name}: {err}");
        assert!(
            err.message.contains(expected),
            "{name}: expected `{expected}` in `{}`",
            err.message
        );
    }
}
