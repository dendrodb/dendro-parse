//! Explicit breaking-change upcast/migration executor and activation gate.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use dendro_ir::channel::Dialect;
use dendro_aef::semantic::{SemanticCatalogSnapshot, SemanticExpr};
use dendro_semantic::{
    compile_directory, execute_migration, validate_migration_receipt, MigrationAction,
    MigrationActionKind, MigrationRecord, SemanticStorageAdapter,
};
use serde_json::{json, Value as Json};

fn temp_dir(name: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "dendro_semantic_migration_{name}_{}_{nanos}",
        std::process::id()
    ));
    fs::create_dir_all(&dir).expect("temp dir");
    dir
}

fn write_models(old_dir: &Path, new_dir: &Path) {
    fs::write(
        old_dir.join("model.yaml"),
        r#"
apiVersion: dendro.semantic/v1
kind: Entity
id: sales.order
versioning: latest
keys: [{ fields: [id], primary: true }]
fields:
  - { id: id, type: integer, nullable: false, writable: false }
  - { id: amount, type: string(16), nullable: true, writable: false }
---
apiVersion: dendro.semantic/v1
kind: Binding
id: b.order
target: entity:sales.order
relation: sales.orders
fields: { id: id, amount: amount }
---
apiVersion: dendro.semantic/v1
kind: Policy
id: row.only
resource: entity:sales.order
actions: [read]
effect: allow
roles: [clerk]
condition:
  op: eq
  args:
    - { op: field, ref: "entity:sales.order#amount" }
    - { op: literal, value: "12" }
"#,
    )
    .expect("write old model");
    fs::write(
        new_dir.join("model.yaml"),
        r#"
apiVersion: dendro.semantic/v1
kind: Entity
id: sales.order
versioning: pinned
keys: [{ fields: [id], primary: true }]
fields:
  - { id: id, type: integer, nullable: false, writable: false }
  - { id: amount, type: integer, nullable: false, writable: false }
  - { id: tenant_id, type: integer, nullable: false, writable: false }
---
apiVersion: dendro.semantic/v1
kind: Binding
id: b.order
target: entity:sales.order
relation: sales.orders
fields: { id: id, amount: amount, tenant_id: tenant_id }
---
apiVersion: dendro.semantic/v1
kind: Policy
id: row.only
resource: entity:sales.order
actions: [read]
effect: allow
roles: [clerk]
condition:
  op: eq
  args:
    - { op: field, ref: "entity:sales.order#tenant_id" }
    - { op: literal, value: 7 }
"#,
    )
    .expect("write new model");
}

fn snapshots() -> (PathBuf, PathBuf, SemanticCatalogSnapshot, SemanticCatalogSnapshot) {
    let old_dir = temp_dir("old");
    let new_dir = temp_dir("new");
    write_models(&old_dir, &new_dir);
    let old = compile_directory(&old_dir, "default").expect("compile old");
    let new = compile_directory(&new_dir, "default").expect("compile new");
    (old_dir, new_dir, old, new)
}

fn expression(value: Json) -> SemanticExpr {
    SemanticExpr(value)
}

fn field_ref(owner: &str, field: &str) -> Json {
    json!({ "op": "field", "ref": format!("{owner}#{field}") })
}

fn actions() -> Vec<MigrationAction> {
    vec![
        MigrationAction {
            kind: MigrationActionKind::UpcastField,
            object: "entity:sales.order#amount".to_string(),
            code: "field_type_changed".to_string(),
            target_field: None,
            expression: Some(expression(json!({
                "op": "cast",
                "type": "integer",
                "args": [field_ref("entity:sales.order", "amount")]
            }))),
            snapshot_id: None,
            note: None,
        },
        MigrationAction {
            kind: MigrationActionKind::BackfillNullValues,
            object: "entity:sales.order#amount".to_string(),
            code: "field_nullability_tightened".to_string(),
            target_field: None,
            expression: Some(expression(json!({ "op": "literal", "value": 0 }))),
            snapshot_id: None,
            note: None,
        },
        MigrationAction {
            kind: MigrationActionKind::BackfillField,
            object: "entity:sales.order#tenant_id".to_string(),
            code: "required_field_added".to_string(),
            target_field: None,
            expression: Some(expression(json!({
                "op": "add",
                "args": [
                    field_ref("entity:sales.order", "id"),
                    { "op": "literal", "value": 6 }
                ]
            }))),
            snapshot_id: None,
            note: None,
        },
        MigrationAction {
            kind: MigrationActionKind::EstablishVersionBaseline,
            object: "entity:sales.order".to_string(),
            code: "entity_versioning_changed".to_string(),
            target_field: None,
            expression: None,
            snapshot_id: None,
            note: Some("pin existing aggregates to the target snapshot".to_string()),
        },
        MigrationAction {
            kind: MigrationActionKind::ReviewPolicyMigration,
            object: "policy:row.only".to_string(),
            code: "policy_changed".to_string(),
            target_field: None,
            expression: None,
            snapshot_id: None,
            note: Some("policy condition reviewed for tenant_id".to_string()),
        },
    ]
}

fn record(key: &str, id: i64, amount: Option<&str>) -> MigrationRecord {
    let mut fields = BTreeMap::new();
    fields.insert("id".to_string(), json!(id));
    fields.insert(
        "amount".to_string(),
        amount.map(|text| json!(text)).unwrap_or(Json::Null),
    );
    MigrationRecord {
        entity: "entity:sales.order".to_string(),
        record_key: key.to_string(),
        snapshot_id: Some("snap_old".to_string()),
        fields,
    }
}

#[test]
fn executes_explicit_upcast_backfill_baseline_and_policy_review() {
    let (old_dir, new_dir, old, new) = snapshots();
    let records = vec![
        record("o2", 2, None),
        record("o1", 1, Some("12")),
    ];
    let outcome = execute_migration(&old, &new, &actions(), &records).expect("execute migration");
    validate_migration_receipt(&old, &new, &outcome.receipt).expect("receipt validates");

    assert!(!outcome.receipt.compatible);
    assert_eq!(outcome.receipt.previous_snapshot_id, old.snapshot_id);
    assert_eq!(outcome.receipt.next_snapshot_id, new.snapshot_id);
    assert_eq!(outcome.receipt.record_count, 2);
    assert_eq!(outcome.receipt.transformed_record_count, 2);
    assert_eq!(outcome.receipt.output_digest.len(), 64);
    assert!(outcome
        .receipt
        .output_digest
        .chars()
        .all(|ch| ch.is_ascii_hexdigit()));
    let step_keys: Vec<(&str, &str)> = outcome
        .receipt
        .steps
        .iter()
        .map(|step| (step.object.as_str(), step.code.as_str()))
        .collect();
    assert!(step_keys.contains(&("entity:sales.order#amount", "field_type_changed")));
    assert!(step_keys.contains(&("entity:sales.order#amount", "field_nullability_tightened")));
    assert!(step_keys.contains(&("entity:sales.order#tenant_id", "required_field_added")));
    assert!(step_keys.contains(&("entity:sales.order", "entity_versioning_changed")));
    assert!(step_keys.contains(&("policy:row.only", "policy_changed")));
    let amount_step = outcome
        .receipt
        .steps
        .iter()
        .find(|step| step.code == "field_nullability_tightened")
        .unwrap();
    assert_eq!(amount_step.affected_records, 1);

    // Output is sorted deterministically and transformed to target shape.
    assert_eq!(
        outcome
            .records
            .iter()
            .map(|record| record.record_key.as_str())
            .collect::<Vec<_>>(),
        vec!["o1", "o2"]
    );
    let o1 = &outcome.records[0];
    assert_eq!(o1.entity, "sales.order");
    assert_eq!(o1.fields.get("amount"), Some(&json!(12)));
    assert_eq!(o1.fields.get("tenant_id"), Some(&json!(7)));
    assert_eq!(o1.snapshot_id.as_deref(), Some(new.snapshot_id.as_str()));
    let o2 = &outcome.records[1];
    assert_eq!(o2.fields.get("amount"), Some(&json!(0)));
    assert_eq!(o2.fields.get("tenant_id"), Some(&json!(8)));
    assert_eq!(o2.snapshot_id.as_deref(), Some(new.snapshot_id.as_str()));
    let mut keys: Vec<&String> = o1.fields.keys().collect();
    keys.sort();
    assert_eq!(
        keys,
        vec![
            &"amount".to_string(),
            &"id".to_string(),
            &"tenant_id".to_string()
        ]
    );

    // Action input order does not affect deterministic execution.
    let mut reordered = actions();
    reordered.reverse();
    let second = execute_migration(&old, &new, &reordered, &records).expect("reordered actions");
    assert_eq!(outcome, second);

    let _ = fs::remove_dir_all(old_dir);
    let _ = fs::remove_dir_all(new_dir);
}

#[test]
fn fails_closed_on_missing_duplicate_unknown_or_invalid_actions() {
    let (old_dir, new_dir, old, new) = snapshots();
    let records = vec![record("o1", 1, Some("12"))];

    let mut missing = actions();
    missing.pop();
    let err = execute_migration(&old, &new, &missing, &records).expect_err("missing action");
    assert_eq!(err.code, "semantic_migration");
    assert!(err.message.contains("missing for breaking steps"), "{}", err.message);

    let mut duplicate = actions();
    duplicate.push(actions()[0].clone());
    let err = execute_migration(&old, &new, &duplicate, &records).expect_err("duplicate action");
    assert_eq!(err.code, "semantic_migration");
    assert!(err.message.contains("duplicate migration action"), "{}", err.message);

    let mut extra = actions();
    extra.push(MigrationAction {
        kind: MigrationActionKind::ManualMigration,
        object: "entity:sales.order#unknown".to_string(),
        code: "unknown_change".to_string(),
        target_field: None,
        expression: None,
        snapshot_id: None,
        note: None,
    });
    let err = execute_migration(&old, &new, &extra, &records).expect_err("unknown action");
    assert_eq!(err.code, "semantic_migration");
    assert!(err.message.contains("does not match any breaking plan step"), "{}", err.message);

    let mut wrong_kind = actions();
    wrong_kind[0].kind = MigrationActionKind::RecomputeField;
    let err = execute_migration(&old, &new, &wrong_kind, &records).expect_err("wrong kind");
    assert_eq!(err.code, "semantic_migration");
    assert!(err.message.contains("does not match plan step kind"), "{}", err.message);

    let mut no_expression = actions();
    no_expression[0].expression = None;
    let err = execute_migration(&old, &new, &no_expression, &records).expect_err("no expression");
    assert_eq!(err.code, "semantic_migration");
    assert!(err.message.contains("requires an explicit"), "{}", err.message);

    let mut unsupported = actions();
    unsupported[0].expression = Some(expression(json!({ "op": "json_get", "args": [] })));
    let err = execute_migration(&old, &new, &unsupported, &records).expect_err("bad expression");
    assert_eq!(err.code, "semantic_migration_expr");
    assert!(err.message.contains("unsupported migration expression op"), "{}", err.message);

    let mut null_amount = actions();
    null_amount[1].expression = Some(expression(json!({ "op": "literal", "value": null })));
    let records_with_null = vec![record("o2", 2, None)];
    let err = execute_migration(&old, &new, &null_amount, &records_with_null)
        .expect_err("null after migration must fail validation");
    assert_eq!(err.code, "semantic_migration_validation");
    assert!(err.message.contains("is null after migration"), "{}", err.message);

    let bad_record = MigrationRecord {
        entity: "entity:sales.order".to_string(),
        record_key: "o1".to_string(),
        snapshot_id: None,
        fields: BTreeMap::from([("legacy".to_string(), json!(1))]),
    };
    let err = execute_migration(&old, &new, &actions(), &[bad_record])
        .expect_err("unknown previous field");
    assert_eq!(err.code, "semantic_migration_record");

    let mut forged = execute_migration(&old, &new, &actions(), &records)
        .expect("valid for forge")
        .receipt;
    forged.next_snapshot_id = "snap_other".to_string();
    let err = validate_migration_receipt(&old, &new, &forged).expect_err("forged receipt");
    assert_eq!(err.code, "semantic_migration");
    assert!(err.message.contains("do not match"), "{}", err.message);

    let _ = fs::remove_dir_all(old_dir);
    let _ = fs::remove_dir_all(new_dir);
}

#[test]
fn compatible_snapshot_requires_no_actions_and_rejects_supplied_actions() {
    let old_dir = temp_dir("compat_old");
    let new_dir = temp_dir("compat_new");
    fs::write(
        old_dir.join("model.yaml"),
        r#"
apiVersion: dendro.semantic/v1
kind: Entity
id: t
versioning: latest
keys: [{ fields: [id], primary: true }]
fields:
  - { id: id, type: integer, nullable: false, writable: false }
---
apiVersion: dendro.semantic/v1
kind: Binding
id: b
target: entity:t
relation: t_phys
fields: { id: id }
"#,
    )
    .unwrap();
    fs::write(
        new_dir.join("model.yaml"),
        r#"
apiVersion: dendro.semantic/v1
kind: Entity
id: t
versioning: latest
keys: [{ fields: [id], primary: true }]
fields:
  - { id: id, type: integer, nullable: false, writable: false }
  - { id: extra, type: string(8), nullable: true, writable: false }
---
apiVersion: dendro.semantic/v1
kind: Binding
id: b
target: entity:t
relation: t_phys
fields: { id: id, extra: extra }
"#,
    )
    .unwrap();
    let old = compile_directory(&old_dir, "default").unwrap();
    let new = compile_directory(&new_dir, "default").unwrap();
    let records = vec![MigrationRecord {
        entity: "t".to_string(),
        record_key: "r1".to_string(),
        snapshot_id: None,
        fields: BTreeMap::from([("id".to_string(), json!(1))]),
    }];
    let outcome = execute_migration(&old, &new, &[], &records).expect("compatible no-op");
    assert!(outcome.receipt.compatible);
    assert!(outcome.receipt.steps.is_empty());
    assert_eq!(outcome.receipt.record_count, 1);
    assert_eq!(outcome.records[0].fields.get("id"), Some(&json!(1)));
    validate_migration_receipt(&old, &new, &outcome.receipt).expect("compatible receipt");

    let err = execute_migration(
        &old,
        &new,
        &[MigrationAction {
            kind: MigrationActionKind::ManualMigration,
            object: "snapshot".to_string(),
            code: "manual_migration".to_string(),
            target_field: None,
            expression: None,
            snapshot_id: None,
            note: None,
        }],
        &records,
    )
    .expect_err("compatible plan rejects actions");
    assert_eq!(err.code, "semantic_migration");
    assert!(err.message.contains("does not accept migration actions"), "{}", err.message);

    let _ = fs::remove_dir_all(old_dir);
    let _ = fs::remove_dir_all(new_dir);
}

#[test]
fn storage_activation_requires_explicit_receipt_for_breaking_changes() {
    let (old_dir, new_dir, old, new) = snapshots();
    let store_root = temp_dir("store");
    let adapter = SemanticStorageAdapter::open(&store_root).expect("open adapter");
    adapter
        .sync_directory(&old_dir, "default", true, "t0")
        .expect("activate old");
    let records = vec![record("o1", 1, Some("12"))];
    let outcome = execute_migration(&old, &new, &actions(), &records).expect("migration");
    assert_eq!(outcome.receipt.previous_snapshot_id, old.snapshot_id);

    // Without a receipt, breaking activation remains fail-closed.
    let err = adapter
        .sync_directory(&new_dir, "default", true, "t1")
        .expect_err("breaking activation without receipt");
    assert_eq!(err.code, "semantic_compat");

    // A receipt for another target is rejected.
    let mut wrong = outcome.receipt.clone();
    wrong.next_content_hash = "wrong".to_string();
    let err = adapter
        .sync_snapshot_with_migration(&new, &wrong, true, "t1")
        .expect_err("invalid receipt");
    assert_eq!(err.code, "semantic_migration");

    let activated = adapter
        .sync_snapshot_with_migration(&new, &outcome.receipt, true, "t1")
        .expect("activate with explicit receipt");
    assert!(activated.inserted);
    assert!(activated.activated);
    assert_eq!(activated.epoch, 2);
    assert_eq!(activated.active_snapshot_id.as_deref(), Some(new.snapshot_id.as_str()));
    let audit = adapter.audit_log(Some("default")).expect("audit");
    assert_eq!(audit.last().map(|event| event.action.as_str()), Some("publish_activate_migrated"));

    // Independent activation path with a pre-published candidate.
    let store2_root = temp_dir("store2");
    let adapter2 = SemanticStorageAdapter::open(&store2_root).expect("open adapter2");
    adapter2
        .sync_directory(&old_dir, "default", true, "t0")
        .expect("activate old2");
    adapter2
        .sync_snapshot(&new, false, "t1")
        .expect("publish candidate");
    let err = adapter2
        .activate_snapshot("default", &new.snapshot_id, "t2")
        .expect_err("breaking activation without receipt");
    assert_eq!(err.code, "semantic_compat");
    let activated = adapter2
        .activate_snapshot_with_migration("default", &new.snapshot_id, "t2", &outcome.receipt)
        .expect("activate with receipt");
    assert!(activated.activated);
    let audit = adapter2.audit_log(Some("default")).expect("audit2");
    assert_eq!(audit.last().map(|event| event.action.as_str()), Some("activate_migrated"));

    let _ = fs::remove_dir_all(old_dir);
    let _ = fs::remove_dir_all(new_dir);
    let _ = fs::remove_dir_all(store_root);
    let _ = fs::remove_dir_all(store2_root);
}

#[test]
fn descriptor_kind_and_dialect_roundtrip_helpers_are_stable() {
    assert_eq!(Dialect::Pg.name(), "pg");
    for kind in [
        MigrationActionKind::UpcastField,
        MigrationActionKind::BackfillField,
        MigrationActionKind::BackfillNullValues,
        MigrationActionKind::RecomputeField,
        MigrationActionKind::RetireOrAliasField,
        MigrationActionKind::EstablishVersionBaseline,
        MigrationActionKind::RebindPhysicalPlan,
        MigrationActionKind::ReviewPolicyMigration,
        MigrationActionKind::ReviewConstraintOrSecurity,
        MigrationActionKind::UpcastType,
        MigrationActionKind::MigrateSemanticObject,
        MigrationActionKind::RetireSemanticObject,
        MigrationActionKind::ManualMigration,
    ] {
        assert_eq!(MigrationActionKind::parse(kind.as_str()), Some(kind));
        let encoded = serde_json::to_string(&kind).unwrap();
        let decoded: MigrationActionKind = serde_json::from_str(&encoded).unwrap();
        assert_eq!(decoded, kind);
    }
}

#[test]
fn extension_retirement_removes_extension_fields_and_validates_shape() {
    let old_dir = temp_dir("ext_old");
    let new_dir = temp_dir("ext_new");
    fs::write(
        old_dir.join("model.yaml"),
        r#"
apiVersion: dendro.semantic/v1
kind: Entity
id: t
versioning: latest
extensible: { fields: true }
keys: [{ fields: [id], primary: true }]
fields:
  - { id: id, type: integer, nullable: false, writable: false }
---
apiVersion: dendro.semantic/v1
kind: Binding
id: b
target: entity:t
relation: t_phys
fields: { id: id, ext_code: ext_code }
---
apiVersion: dendro.semantic/v1
kind: Extension
id: ext.one
version: "1"
target: entity:t
fields:
  - { id: ext_code, type: string(8), nullable: true, writable: false }
"#,
    )
    .unwrap();
    fs::write(
        new_dir.join("model.yaml"),
        r#"
apiVersion: dendro.semantic/v1
kind: Entity
id: t
versioning: latest
extensible: { fields: true }
keys: [{ fields: [id], primary: true }]
fields:
  - { id: id, type: integer, nullable: false, writable: false }
---
apiVersion: dendro.semantic/v1
kind: Binding
id: b
target: entity:t
relation: t_phys
fields: { id: id }
"#,
    )
    .unwrap();
    let old = compile_directory(&old_dir, "default").unwrap();
    let new = compile_directory(&new_dir, "default").unwrap();
    let actions = vec![
        MigrationAction {
            kind: MigrationActionKind::RetireSemanticObject,
            object: "extension:ext.one".to_string(),
            code: "extension_removed".to_string(),
            target_field: None,
            expression: None,
            snapshot_id: None,
            note: None,
        },
        MigrationAction {
            kind: MigrationActionKind::RebindPhysicalPlan,
            object: "binding:b#ext_code".to_string(),
            code: "binding_field_removed".to_string(),
            target_field: None,
            expression: None,
            snapshot_id: None,
            note: None,
        },
    ];
    let records = vec![MigrationRecord {
        entity: "t".to_string(),
        record_key: "r1".to_string(),
        snapshot_id: None,
        fields: BTreeMap::from([
            ("id".to_string(), json!(1)),
            ("ext_code".to_string(), json!("X")),
        ]),
    }];
    let outcome = execute_migration(&old, &new, &actions, &records).expect("retire extension");
    assert_eq!(outcome.receipt.steps.len(), 2);
    let extension_step = outcome
        .receipt
        .steps
        .iter()
        .find(|step| step.code == "extension_removed")
        .unwrap();
    assert_eq!(extension_step.affected_records, 1);
    assert_eq!(outcome.records[0].fields.len(), 1);
    assert_eq!(outcome.records[0].fields.get("id"), Some(&json!(1)));
    validate_migration_receipt(&old, &new, &outcome.receipt).expect("receipt valid");
    let _ = fs::remove_dir_all(old_dir);
    let _ = fs::remove_dir_all(new_dir);
}
