//! BO View draft lifecycle, aggregate-instance transaction boundary and
//! field/row policy closure for draft reads/writes.

use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use dendro_ir::channel::Dialect;
use dendro_aef::semantic::{DraftStatus, SemanticAccessContext};
use dendro_semantic::{compile_directory, CommittedAggregateRecord, DraftManager};
use serde_json::json;

fn temp_dir(name: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "dendro_semantic_draft_{name}_{}_{nanos}",
        std::process::id()
    ));
    fs::create_dir_all(&dir).expect("temp dir");
    dir
}

fn fixture_snapshot() -> (PathBuf, dendro_aef::semantic::SemanticCatalogSnapshot) {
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
  - { id: state, type: string(16), nullable: false, writable: true }
  - { id: credit, type: integer, nullable: true, writable: true, sensitive: true }
---
apiVersion: dendro.semantic/v1
kind: Entity
id: sales.order_line
versioning: inherit
keys: [{ fields: [id], primary: true }]
fields:
  - { id: id, type: integer, nullable: false, writable: true }
  - { id: order_id, type: integer, nullable: false, writable: true }
  - { id: qty, type: integer, nullable: false, writable: true }
  - { id: internal_note, type: string(32), nullable: true, writable: true }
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
select: ["*"]
---
apiVersion: dendro.semantic/v1
kind: Binding
id: b.order
target: entity:sales.order
relation: orders
fields: { id: id, tenant_id: tenant_id, order_no: order_no, state: state, credit: credit }
write: { op: update, relation: orders, keys: [id] }
---
apiVersion: dendro.semantic/v1
kind: Binding
id: b.order_line
target: entity:sales.order_line
relation: order_lines
fields: { id: id, order_id: order_id, qty: qty, internal_note: internal_note }
write: { op: update, relation: order_lines, keys: [id] }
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
---
apiVersion: dendro.semantic/v1
kind: Policy
id: deny.member.note
resource: entity:sales.order_line
fields: [entity:sales.order_line#internal_note]
actions: [write]
effect: deny
roles: []
"#,
    )
    .expect("write draft fixture");
    let snapshot = compile_directory(&dir, "default").expect("compile draft fixture");
    (dir, snapshot)
}

fn actor() -> SemanticAccessContext {
    SemanticAccessContext::with_roles(["clerk", "finance"])
}

#[test]
fn draft_lifecycle_commit_discard_and_atomic_aggregate_boundary() {
    let (dir, snapshot) = fixture_snapshot();
    let snapshot_id = snapshot.snapshot_id.clone();
    let mut manager = DraftManager::new(snapshot);
    let access = actor();

    let boundary = manager
        .begin_aggregate_draft("sales.order", "root-1")
        .expect("begin draft");
    assert_eq!(boundary.status, DraftStatus::Open);
    assert_eq!(boundary.aggregate_id, "sales.order");
    assert_eq!(boundary.root_entity, "entity:sales.order");
    assert_eq!(boundary.snapshot_id, snapshot_id);
    assert_eq!(boundary.base_revision, 0);
    assert!(boundary.member_entities.contains(&"entity:sales.order".to_string()));
    assert!(boundary
        .member_entities
        .contains(&"entity:sales.order_line".to_string()));
    let draft_id = boundary.draft_id.clone();

    // One active draft per aggregate instance.
    let err = manager
        .begin_aggregate_draft("sales.order", "root-1")
        .expect_err("duplicate active draft must conflict");
    assert_eq!(err.code, "semantic_draft_conflict");

    // New aggregate instance: write-policy closure requires tenant first.
    manager
        .set_root_field(&draft_id, "tenant_id", json!(42), &access)
        .expect("tenant write allowed");
    manager
        .set_root_field(&draft_id, "id", json!(1), &access)
        .expect("id write");
    manager
        .set_root_field(&draft_id, "order_no", json!("SO-1"), &access)
        .expect("order write");
    manager
        .set_root_field(&draft_id, "state", json!("draft"), &access)
        .expect("state write");
    let err = manager
        .set_root_field(&draft_id, "credit", json!(100), &access)
        .expect_err("credit write denied by policy");
    assert_eq!(err.code, "semantic_draft_denied");

    manager
        .set_member_field(&draft_id, "sales.order_line", "line-10", "id", json!(10), &access)
        .expect("member id write");
    manager
        .set_member_field(
            &draft_id,
            "sales.order_line",
            "line-10",
            "order_id",
            json!(1),
            &access,
        )
        .expect("member join field write");
    manager
        .set_member_field(&draft_id, "sales.order_line", "line-10", "qty", json!(3), &access)
        .expect("member qty write");
    let err = manager
        .set_member_field(
            &draft_id,
            "sales.order_line",
            "line-10",
            "internal_note",
            json!("secret"),
            &access,
        )
        .expect_err("member field write deny policy");
    assert_eq!(err.code, "semantic_draft_denied");

    // Cross-aggregate / unknown member entity fails closed.
    let err = manager
        .set_member_field(&draft_id, "other.entity", "x-1", "id", json!(1), &access)
        .expect_err("outside aggregate boundary");
    assert_eq!(err.code, "semantic_draft_boundary");

    // Draft BO View read sees uncommitted overlay; committed read is empty.
    let draft_view = manager
        .read_draft_bo_view(&draft_id, "sales.order.form", Dialect::Sqlite, &access)
        .expect("draft view read")
        .expect("draft row visible");
    assert_eq!(draft_view.values.get("order_no"), Some(&json!("SO-1")));
    assert_eq!(draft_view.values.get("tenant_id"), Some(&json!(42)));
    assert!(manager
        .read_committed_bo_view("sales.order", "root-1", "sales.order.form", Dialect::Sqlite, &access)
        .expect("committed read")
        .is_none());

    // Commit requires validation; mutation after validation fails closed.
    let err = manager
        .commit_draft(&draft_id, &access)
        .expect_err("unvalidated commit must fail");
    assert_eq!(err.code, "semantic_draft_state");
    manager
        .validate_draft(&draft_id, &access)
        .expect("validate draft");
    assert_eq!(manager.draft_status(&draft_id), Some(DraftStatus::Validated));
    let err = manager
        .set_root_field(&draft_id, "order_no", json!("SO-2"), &access)
        .expect_err("validated draft is immutable");
    assert_eq!(err.code, "semantic_draft_state");

    let committed = manager
        .commit_draft(&draft_id, &access)
        .expect("commit validated draft");
    assert_eq!(committed.revision, 1);
    assert_eq!(committed.snapshot_id, snapshot_id);
    assert_eq!(committed.root.get("order_no"), Some(&json!("SO-1")));
    assert_eq!(
        committed
            .members
            .get("entity:sales.order_line")
            .and_then(|rows| rows.get("line-10"))
            .and_then(|row| row.get("qty")),
        Some(&json!(3))
    );
    assert_eq!(manager.draft_status(&draft_id), Some(DraftStatus::Committed));
    let committed_view = manager
        .read_committed_bo_view("sales.order", "root-1", "sales.order.form", Dialect::Sqlite, &access)
        .expect("committed view")
        .expect("committed row visible");
    assert_eq!(committed_view.values.get("order_no"), Some(&json!("SO-1")));

    // Terminal states reject further lifecycle mutations.
    assert_eq!(
        manager
            .discard_draft(&draft_id)
            .expect_err("cannot discard committed draft")
            .code,
        "semantic_draft_state"
    );
    assert_eq!(
        manager
            .validate_draft(&draft_id, &access)
            .expect_err("cannot validate committed draft")
            .code,
        "semantic_draft_state"
    );

    // Second draft starts from committed aggregate state and discard leaves
    // committed state unchanged.
    let second = manager
        .begin_aggregate_draft("sales.order", "root-1")
        .expect("begin after commit");
    assert_eq!(second.base_revision, 1);
    manager
        .set_root_field(&second.draft_id, "order_no", json!("SO-DISCARD"), &access)
        .expect("update draft");
    manager
        .validate_draft(&second.draft_id, &access)
        .expect("validate second");
    manager
        .discard_draft(&second.draft_id)
        .expect("discard validated draft");
    assert_eq!(manager.draft_status(&second.draft_id), Some(DraftStatus::Discarded));
    let committed_after_discard = manager
        .read_committed_bo_view("sales.order", "root-1", "sales.order.form", Dialect::Sqlite, &access)
        .unwrap()
        .unwrap();
    assert_eq!(
        committed_after_discard.values.get("order_no"),
        Some(&json!("SO-1"))
    );
    assert_eq!(
        manager
            .begin_aggregate_draft("sales.order", "root-1")
            .expect("new draft after discard")
            .base_revision,
        1
    );

    // Validation failure: missing required field keeps draft Open.
    let broken = manager
        .begin_aggregate_draft("sales.order", "root-broken")
        .unwrap();
    manager
        .set_root_field(&broken.draft_id, "tenant_id", json!(42), &access)
        .unwrap();
    let err = manager
        .validate_draft(&broken.draft_id, &access)
        .expect_err("missing required fields");
    assert_eq!(err.code, "semantic_draft_validation");
    assert_eq!(manager.draft_status(&broken.draft_id), Some(DraftStatus::Open));

    // Member join field must match root instance key at validation.
    let bad_member = manager
        .begin_aggregate_draft("sales.order", "root-member")
        .unwrap();
    manager
        .set_root_field(&bad_member.draft_id, "tenant_id", json!(42), &access)
        .unwrap();
    manager
        .set_root_field(&bad_member.draft_id, "id", json!(2), &access)
        .unwrap();
    manager
        .set_root_field(&bad_member.draft_id, "order_no", json!("SO-2"), &access)
        .unwrap();
    manager
        .set_root_field(&bad_member.draft_id, "state", json!("draft"), &access)
        .unwrap();
    manager
        .set_member_field(
            &bad_member.draft_id,
            "sales.order_line",
            "line-20",
            "id",
            json!(20),
            &access,
        )
        .unwrap();
    manager
        .set_member_field(
            &bad_member.draft_id,
            "sales.order_line",
            "line-20",
            "order_id",
            json!(99),
            &access,
        )
        .unwrap();
    manager
        .set_member_field(
            &bad_member.draft_id,
            "sales.order_line",
            "line-20",
            "qty",
            json!(1),
            &access,
        )
        .unwrap();
    let err = manager
        .validate_draft(&bad_member.draft_id, &access)
        .expect_err("member join must match aggregate root");
    assert_eq!(err.code, "semantic_draft_boundary");

    let _ = fs::remove_dir_all(dir);
}

fn seed_committed(
    manager: &mut DraftManager,
    snapshot_id: &str,
    key: &str,
    tenant: i64,
    order_no: &str,
    credit: i64,
) {
    manager
        .put_committed(CommittedAggregateRecord {
            aggregate_id: "sales.order".into(),
            root_record_key: key.into(),
            snapshot_id: snapshot_id.into(),
            revision: 1,
            root: std::collections::BTreeMap::from([
                ("id".into(), json!(2)),
                ("tenant_id".into(), json!(tenant)),
                ("order_no".into(), json!(order_no)),
                ("state".into(), json!("confirmed")),
                ("credit".into(), json!(credit)),
            ]),
            members: std::collections::BTreeMap::new(),
        })
        .expect("seed committed");
}

#[test]
fn draft_and_bo_view_policies_close_read_and_write_paths() {
    let (dir, snapshot) = fixture_snapshot();
    let snapshot_id = snapshot.snapshot_id.clone();
    let mut manager = DraftManager::new(snapshot);
    let access = actor();
    let clerk = SemanticAccessContext::with_roles(["clerk"]);

    seed_committed(&mut manager, &snapshot_id, "root-good", 42, "OLD", 100);
    seed_committed(&mut manager, &snapshot_id, "root-bad", 99, "BAD", 100);

    // Sensitive field read requires finance allow role.
    let good = manager
        .read_committed_bo_view("sales.order", "root-good", "sales.order.form", Dialect::Sqlite, &access)
        .expect("authorized committed read")
        .expect("row visible");
    assert_eq!(good.values.get("order_no"), Some(&json!("OLD")));
    assert_eq!(good.values.get("credit"), Some(&json!(100)));
    let err = manager
        .read_committed_bo_view("sales.order", "root-good", "sales.order.form", Dialect::Sqlite, &clerk)
        .expect_err("sensitive field requires allow policy");
    assert_eq!(err.code, "semantic_draft_denied");

    // Row policy hides out-of-tenant committed row.
    assert!(manager
        .read_committed_bo_view("sales.order", "root-bad", "sales.order.form", Dialect::Sqlite, &access)
        .expect("row filter read")
        .is_none());

    // Draft write row policy denies touching an out-of-tenant aggregate.
    let bad_draft = manager
        .begin_aggregate_draft("sales.order", "root-bad")
        .unwrap();
    let err = manager
        .set_root_field(&bad_draft.draft_id, "order_no", json!("HACK"), &access)
        .expect_err("out-of-tenant write must be denied");
    assert_eq!(err.code, "semantic_draft_denied");
    assert_eq!(
        manager
            .read_committed_bo_view("sales.order", "root-bad", "sales.order.form", Dialect::Sqlite, &access)
            .unwrap(),
        None
    );
    manager.discard_draft(&bad_draft.draft_id).unwrap();

    // Good draft: draft overlay is visible to draft reads, while committed
    // reads stay unchanged until commit.
    let draft = manager
        .begin_aggregate_draft("sales.order", "root-good")
        .unwrap();
    manager
        .set_root_field(&draft.draft_id, "order_no", json!("NEW"), &access)
        .expect("allowed write");
    let draft_view = manager
        .read_draft_bo_view(&draft.draft_id, "sales.order.form", Dialect::Sqlite, &access)
        .expect("draft read")
        .expect("draft row visible");
    assert_eq!(draft_view.values.get("order_no"), Some(&json!("NEW")));
    let still_old = manager
        .read_committed_bo_view("sales.order", "root-good", "sales.order.form", Dialect::Sqlite, &access)
        .unwrap()
        .unwrap();
    assert_eq!(still_old.values.get("order_no"), Some(&json!("OLD")));

    // Sensitive credit write is denied by deny policy even with finance role.
    let err = manager
        .set_root_field(&draft.draft_id, "credit", json!(999), &access)
        .expect_err("deny write policy overrides allow");
    assert_eq!(err.code, "semantic_draft_denied");

    // Member writes are subject to member field write policies; valid member
    // data can be added and the whole aggregate committed atomically.
    manager
        .set_member_field(&draft.draft_id, "sales.order_line", "line-1", "id", json!(10), &access)
        .unwrap();
    manager
        .set_member_field(&draft.draft_id, "sales.order_line", "line-1", "order_id", json!(2), &access)
        .unwrap();
    manager
        .set_member_field(&draft.draft_id, "sales.order_line", "line-1", "qty", json!(4), &access)
        .unwrap();
    let err = manager
        .set_member_field(
            &draft.draft_id,
            "sales.order_line",
            "line-1",
            "internal_note",
            json!("nope"),
            &access,
        )
        .expect_err("member field deny policy");
    assert_eq!(err.code, "semantic_draft_denied");
    manager
        .validate_draft(&draft.draft_id, &access)
        .expect("validate good draft");
    let committed = manager
        .commit_draft(&draft.draft_id, &access)
        .expect("commit good draft");
    assert_eq!(committed.revision, 2);
    assert_eq!(committed.root.get("order_no"), Some(&json!("NEW")));
    let new_view = manager
        .read_committed_bo_view("sales.order", "root-good", "sales.order.form", Dialect::Sqlite, &access)
        .unwrap()
        .unwrap();
    assert_eq!(new_view.values.get("order_no"), Some(&json!("NEW")));

    // New draft for a new aggregate cannot bypass row policy by writing a
    // non-tenant field first or a wrong tenant.
    let fresh = manager
        .begin_aggregate_draft("sales.order", "root-new")
        .unwrap();
    let err = manager
        .set_root_field(&fresh.draft_id, "tenant_id", json!(99), &access)
        .expect_err("wrong tenant write denied");
    assert_eq!(err.code, "semantic_draft_denied");
    manager
        .set_root_field(&fresh.draft_id, "tenant_id", json!(42), &access)
        .expect("right tenant write");
    manager
        .set_root_field(&fresh.draft_id, "id", json!(9), &access)
        .unwrap();
    manager
        .set_root_field(&fresh.draft_id, "order_no", json!("SO-9"), &access)
        .unwrap();
    manager
        .set_root_field(&fresh.draft_id, "state", json!("draft"), &access)
        .unwrap();
    manager
        .validate_draft(&fresh.draft_id, &access)
        .expect("valid new draft");
    manager.commit_draft(&fresh.draft_id, &access).unwrap();
    assert_eq!(
        manager
            .draft_status(&fresh.draft_id),
        Some(DraftStatus::Committed)
    );

    let _ = fs::remove_dir_all(dir);
}
