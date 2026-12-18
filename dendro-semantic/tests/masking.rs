//! Field masking / redaction runtime and BO View draft provenance tests.

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use dendro_ir::channel::Dialect;
use dendro_aef::semantic::{FieldMaskApplication, PolicyEffect, RlsLane, SemanticAccessContext};
use dendro_semantic::{apply_mask_value, apply_read_masks, compile_directory, CommittedAggregateRecord, DraftManager};
use dendro_aef::semantic::FieldMaskDef;
use serde_json::{json, Value as Json};

fn temp_dir(name: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "dendro_semantic_masking_{name}_{}_{nanos}",
        std::process::id()
    ));
    fs::create_dir_all(&dir).expect("temp dir");
    dir
}

fn fixture() -> (PathBuf, dendro_aef::semantic::SemanticCatalogSnapshot) {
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
  - { id: phone, type: string(16), nullable: true, writable: true, sensitive: true }
  - { id: credit, type: integer, nullable: true, writable: true, sensitive: true }
---
apiVersion: dendro.semantic/v1
kind: Aggregate
id: sales.order
root: entity:sales.order
---
apiVersion: dendro.semantic/v1
kind: View
id: sales.order.form
target: aggregate:sales.order
select: ["*"]
---
apiVersion: dendro.semantic/v1
kind: Binding
id: b.order
target: entity:sales.order
relation: orders
fields: { id: id, tenant_id: tenant_id, order_no: order_no, phone: phone, credit: credit }
write: { op: update, relation: orders, keys: [id] }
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
    - { op: field, ref: "entity:sales.order#tenant_id" }
    - { op: literal, value: 42 }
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
---
apiVersion: dendro.semantic/v1
kind: Policy
id: allow.phone.write
resource: entity:sales.order
fields: [entity:sales.order#phone]
actions: [write]
effect: allow
roles: [clerk]
---
apiVersion: dendro.semantic/v1
kind: Policy
id: row.native_tenant
resource: entity:sales.order
actions: [read]
effect: allow
roles: [auditor]
lane: native_rls
condition:
  op: eq
  args:
    - { op: field, ref: "entity:sales.order#tenant_id" }
    - { op: literal, value: 42 }
"#,
    )
    .expect("write masking fixture");
    let snapshot = compile_directory(&dir, "default").expect("compile masking fixture");
    (dir, snapshot)
}

fn actor() -> SemanticAccessContext {
    SemanticAccessContext::with_roles(["clerk", "finance"])
}

fn assert_app(apps: &[FieldMaskApplication], field: &str, policy: &str, kind: &str) {
    assert!(
        apps.iter().any(|app| {
            app.field_id == field && app.policy_id == policy && app.kind == kind
        }),
        "missing mask application {field}/{policy}/{kind}: {apps:?}"
    );
}

#[test]
fn mask_value_and_policy_resolution_are_deterministic() {
    let redact = FieldMaskDef::Redact {
        replacement: Some("###".to_string()),
    };
    assert_eq!(apply_mask_value(&json!("secret"), &redact), json!("###"));
    assert_eq!(apply_mask_value(&Json::Null, &redact), Json::Null);
    assert_eq!(
        apply_mask_value(&json!("secret"), &FieldMaskDef::Redact { replacement: None }),
        json!("***")
    );

    let partial = FieldMaskDef::Partial {
        keep_prefix: 2,
        keep_suffix: 2,
        replacement: Some("***".to_string()),
    };
    assert_eq!(apply_mask_value(&json!("12345678"), &partial), json!("12***78"));
    // Short values collapse to replacement; NULL stays NULL.
    assert_eq!(apply_mask_value(&json!("12"), &partial), json!("***"));
    assert_eq!(apply_mask_value(&json!(123456), &partial), json!("12***56"));
    assert_eq!(apply_mask_value(&Json::Null, &partial), Json::Null);
}

#[test]
fn apply_read_masks_masks_matching_fields_with_provenance() {
    let (dir, snapshot) = fixture();
    let mut row = BTreeMap::new();
    row.insert("id".to_string(), json!(1));
    row.insert("order_no".to_string(), json!("SO-1"));
    row.insert("phone".to_string(), json!("12345678"));
    row.insert("credit".to_string(), json!(500));

    let (masked, apps) = apply_read_masks(&snapshot, "sales.order", &row, &actor())
        .expect("apply read masks");
    assert_eq!(masked["id"], json!(1));
    assert_eq!(masked["order_no"], json!("SO-1"));
    assert_eq!(masked["phone"], json!("12***78"));
    assert_eq!(masked["credit"], json!("***"));
    assert_eq!(apps.len(), 2);
    assert_app(&apps, "phone", "mask.phone", "partial");
    assert_app(&apps, "credit", "allow.credit.read", "redact");

    // A role matching neither mask policy still sees unmasked non-sensitive
    // fields and no mask provenance (field-policy denial is a separate gate).
    let (unmasked, no_apps) = apply_read_masks(
        &snapshot,
        "sales.order",
        &row,
        &SemanticAccessContext::with_roles(Vec::<String>::new()),
    )
    .expect("no masks");
    assert_eq!(unmasked["phone"], json!("12345678"));
    assert_eq!(unmasked["credit"], json!(500));
    assert!(no_apps.is_empty());
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn bo_view_draft_and_committed_reads_carry_mask_provenance() {
    let (dir, snapshot) = fixture();
    let row_native = snapshot.policies["row.native_tenant"].clone();
    assert_eq!(row_native.effect, PolicyEffect::Allow);
    assert_eq!(row_native.lane, Some(RlsLane::NativeRls));

    let mut manager = DraftManager::new(snapshot);
    let mut root = BTreeMap::new();
    root.insert("id".to_string(), json!(1));
    root.insert("tenant_id".to_string(), json!(42));
    root.insert("order_no".to_string(), json!("SO-1"));
    root.insert("phone".to_string(), json!("12345678"));
    root.insert("credit".to_string(), json!(500));
    manager
        .put_committed(CommittedAggregateRecord {
            aggregate_id: "aggregate:sales.order".to_string(),
            root_record_key: "root-1".to_string(),
            snapshot_id: String::new(),
            revision: 1,
            root,
            members: BTreeMap::new(),
        })
        .expect("seed committed record");

    let access = actor();
    let committed = manager
        .read_committed_bo_view("sales.order", "root-1", "sales.order.form", Dialect::Sqlite, &access)
        .expect("read committed view")
        .expect("committed record exists");
    assert_eq!(committed.values["phone"], json!("12***78"));
    assert_eq!(committed.values["credit"], json!("***"));
    assert_eq!(committed.values["order_no"], json!("SO-1"));
    assert_eq!(committed.masks.len(), 2);
    assert_app(&committed.masks, "phone", "mask.phone", "partial");
    assert_app(&committed.masks, "credit", "allow.credit.read", "redact");

    let boundary = manager
        .begin_aggregate_draft("sales.order", "root-1")
        .expect("begin draft");
    let draft_id = boundary.draft_id.clone();
    let open = manager
        .read_draft_bo_view(&draft_id, "sales.order.form", Dialect::Sqlite, &access)
        .expect("read open draft view")
        .expect("draft exists");
    assert_eq!(open.values["phone"], json!("12***78"));
    assert_eq!(open.masks.len(), 2);

    manager
        .set_root_field(&draft_id, "phone", json!("87654321"), &access)
        .expect("write draft phone");
    let updated = manager
        .read_draft_bo_view(&draft_id, "sales.order.form", Dialect::Sqlite, &access)
        .expect("read updated draft view")
        .expect("draft exists");
    assert_eq!(updated.values["phone"], json!("87***21"));
    assert_eq!(updated.values["credit"], json!("***"));
    assert_app(&updated.masks, "phone", "mask.phone", "partial");

    // Draft masking does not leak into committed reads before commit.
    let committed_again = manager
        .read_committed_bo_view("sales.order", "root-1", "sales.order.form", Dialect::Sqlite, &access)
        .expect("read committed view again")
        .expect("record exists");
    assert_eq!(committed_again.values["phone"], json!("12***78"));
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn invalid_lane_declaration_fails_closed() {
    let dir = temp_dir("bad_lane");
    fs::write(
        dir.join("model.yaml"),
        r#"
apiVersion: dendro.semantic/v1
kind: Entity
id: t
versioning: latest
fields:
  - { id: id, type: integer, nullable: false, writable: false }
---
apiVersion: dendro.semantic/v1
kind: Binding
id: b
target: entity:t
relation: t_phys
fields: { id: id }
---
apiVersion: dendro.semantic/v1
kind: Policy
id: p.bad_lane
resource: entity:t
actions: [read]
effect: allow
lane: magic_lane
"#,
    )
    .expect("write bad lane");
    let err = compile_directory(&dir, "default").expect_err("unknown lane must fail");
    assert_eq!(err.code, "semantic_policy");
    assert!(err.message.contains("lane"), "{err}");
    let _ = fs::remove_dir_all(dir);
}
