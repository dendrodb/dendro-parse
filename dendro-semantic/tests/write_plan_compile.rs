//! Compile-time validation and canonicalization of multi-step/upsert/merge
//! Binding write plans.

use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use dendro_aef::semantic::BindingWriteOp;
use dendro_semantic::compile_directory;

fn temp_dir(name: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "dendro_semantic_write_plan_{name}_{}_{nanos}",
        std::process::id()
    ));
    fs::create_dir_all(&dir).expect("temp dir");
    dir
}

fn write_model(dir: &PathBuf, id_writable: bool, write: &str) -> () {
    fs::write(
        dir.join("model.yaml"),
        format!(
            r#"
apiVersion: dendro.semantic/v1
kind: Entity
id: sales.order
versioning: latest
keys: [{{ fields: [id], primary: true }}]
fields:
  - {{ id: id, type: integer, nullable: false, writable: {id_writable} }}
  - {{ id: tenant_id, type: integer, nullable: false, writable: true }}
  - {{ id: order_no, type: string(16), nullable: false, writable: true }}
  - {{ id: status, type: string(16), nullable: true, writable: true }}
  - {{ id: audit_note, type: string(32), nullable: true, writable: true }}
  - {{ id: audit_order_id, type: integer, nullable: false, writable: true }}
  - {{ id: derived_note, type: string(16), nullable: true, writable: false }}
  - {{ id: expr_note, type: string(16), nullable: true, writable: true }}
---
apiVersion: dendro.semantic/v1
kind: Binding
id: b.order
target: entity:sales.order
relation: orders
joins:
  - id: audit
    relation: order_audit
    kind: left
    on:
      - {{ left: id, right: order_id }}
fields:
  id: id
  tenant_id: tenant_id
  order_no: order_number
  status: status
  audit_note: {{ join: audit, column: audit_note }}
  audit_order_id: {{ join: audit, column: order_id }}
  derived_note: derived_note
  expr_note: {{ expr: {{ op: concat, args: [{{ op: field, ref: "entity:sales.order#status" }}, {{ op: literal, value: "-x" }}] }} }}
write:
{write}
"#
        ),
    )
    .expect("write model");
}

fn compile(
    name: &str,
    id_writable: bool,
    write: &str,
) -> Result<dendro_aef::semantic::SemanticCatalogSnapshot, dendro_semantic::SemanticError> {
    let dir = temp_dir(name);
    write_model(&dir, id_writable, write);
    compile_directory(&dir, "default")
}

#[test]
fn multi_step_upsert_merge_and_legacy_plan_compile_and_canonicalize() {
    let snapshot = compile(
        "multi",
        true,
        r#"  steps:
    - op: upsert
      keys: [id]
      assignments: [tenant_id, order_no, status]
    - op: merge
      relation: order_audit
      keys: [audit_order_id]
      conflict: [audit_order_id]
      assignments: [audit_note]
    - op: update
      keys: [id]
      assignments: [status]
    - op: delete
      keys: [id]
"#,
    )
    .expect("multi-step plan compiles");
    let plan = snapshot.bindings["b.order"]
        .write
        .as_ref()
        .expect("write plan");
    assert_eq!(plan.steps.len(), 4);
    assert_eq!(plan.steps[0].op, BindingWriteOp::Upsert);
    assert_eq!(plan.steps[0].relation, None);
    assert_eq!(plan.steps[0].keys, vec!["id"]);
    assert_eq!(plan.steps[0].conflict_keys, vec!["id"]);
    assert_eq!(
        plan.steps[0].assignments,
        vec!["tenant_id", "order_no", "status"]
    );
    assert_eq!(plan.steps[1].op, BindingWriteOp::Merge);
    assert_eq!(plan.steps[1].relation.as_deref(), Some("order_audit"));
    assert_eq!(plan.steps[1].conflict_keys, vec!["audit_order_id"]);
    assert_eq!(plan.steps[1].assignments, vec!["audit_note"]);
    assert_eq!(plan.steps[2].op, BindingWriteOp::Update);
    assert_eq!(plan.steps[3].op, BindingWriteOp::Delete);
    assert!(plan.steps[3].assignments.is_empty());

    let legacy = compile(
        "legacy",
        true,
        "  { op: update, relation: orders, keys: [id], assignments: [status] }\n",
    )
    .expect("legacy single-step plan compiles");
    let legacy_plan = legacy.bindings["b.order"].write.as_ref().unwrap();
    assert_eq!(legacy_plan.steps.len(), 1);
    assert_eq!(legacy_plan.steps[0].op, BindingWriteOp::Update);
    assert_eq!(legacy_plan.steps[0].relation.as_deref(), Some("orders"));
}

#[test]
fn delete_and_update_keys_may_be_nonwritable_but_upsert_keys_must_be_writable() {
    compile(
        "nonwritable_key_update",
        false,
        "  { op: update, keys: [id], assignments: [status] }\n",
    )
    .expect("update key may be read-only");
    compile(
        "nonwritable_key_delete",
        false,
        "  { op: delete, keys: [id] }\n",
    )
    .expect("delete key may be read-only");
    let err = compile(
        "nonwritable_key_upsert",
        false,
        "  { op: upsert, keys: [id], assignments: [status] }\n",
    )
    .expect_err("upsert key must be writable");
    assert_eq!(err.code, "semantic_binding");
    assert!(err.message.contains("not writable"), "{}", err.message);
}

#[test]
fn invalid_write_plans_fail_closed() {
    let cases = [
        (
            "insert_keys",
            "  { op: insert, keys: [id], assignments: [status] }\n",
            "must not declare `keys`",
        ),
        (
            "insert_conflict",
            "  { op: insert, conflict: [id], assignments: [status] }\n",
            "must not declare a conflict",
        ),
        (
            "update_no_keys",
            "  { op: update, assignments: [status] }\n",
            "requires non-empty `keys`",
        ),
        (
            "update_conflict",
            "  { op: update, keys: [id], conflict: [id] }\n",
            "must not declare a conflict",
        ),
        (
            "delete_assignments",
            "  { op: delete, keys: [id], assignments: [status] }\n",
            "must not declare conflict/assignments",
        ),
        (
            "unknown_relation",
            "  { op: update, relation: other_table, keys: [id] }\n",
            "not the binding relation or a declared join relation",
        ),
        (
            "wrong_relation_field",
            "  { op: update, relation: orders, keys: [id], assignments: [audit_note] }\n",
            "maps to relation `order_audit`",
        ),
        (
            "conflict_not_subset",
            "  { op: upsert, keys: [id], conflict: [order_no], assignments: [status] }\n",
            "subset of keys",
        ),
        (
            "key_as_assignment",
            "  { op: update, keys: [id], assignments: [id, status] }\n",
            "key fields cannot also be assignments",
        ),
        (
            "unknown_field",
            "  { op: update, keys: [nope] }\n",
            "unknown field",
        ),
        (
            "nonwritable_assignment",
            "  { op: update, keys: [id], assignments: [derived_note] }\n",
            "is not writable",
        ),
        (
            "expr_assignment",
            "  { op: update, keys: [id], assignments: [expr_note] }\n",
            "must use a direct physical column mapping",
        ),
        (
            "missing_plan",
            "  { keys: [id] }\n",
            "declaration schema validation failed",
        ),
        (
            "empty_steps",
            "  steps: []\n",
            "declaration schema validation failed",
        ),
        (
            "unknown_key",
            "  { op: update, keys: [id], bogus: [x] }\n",
            "declaration schema validation failed",
        ),
        (
            "duplicate_key",
            "  { op: update, keys: [id, id] }\n",
            "duplicate field",
        ),
    ];
    for (name, write, expected) in cases {
        let err = compile(name, true, write).expect_err(name);
        assert!(
            err.code == "semantic_binding"
                || err.code == "semantic_expr"
                || err.code == "semantic_parse",
            "{name}: unexpected code {err}"
        );
        assert!(
            err.message.contains(expected),
            "{name}: expected `{expected}` in `{}`",
            err.message
        );
    }
}
