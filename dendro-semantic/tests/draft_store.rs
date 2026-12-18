//! Persistent file DraftStore: cross-process lock, atomic persistence/reopen,
//! revision CAS, recovery policy and discard/prune strategies.

use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use dendro_ir::channel::Dialect;
use dendro_aef::semantic::{
    DraftStatus, DraftStoreRecoveryPolicy, SemanticAccessContext, SemanticCatalogSnapshot,
};
use dendro_semantic::{
    compile_directory, CommittedAggregateRecord, FileDraftStore, DRAFT_STORE_LOCK_FILE,
    DRAFT_STORE_STATE_FILE,
};
use serde_json::json;

fn temp_dir(name: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "dendro_semantic_draft_store_{name}_{}_{nanos}",
        std::process::id()
    ));
    fs::create_dir_all(&dir).expect("temp dir");
    dir
}

fn fixture_snapshot(extra_field: bool) -> (PathBuf, SemanticCatalogSnapshot) {
    let dir = temp_dir(if extra_field {
        "fixture_extra"
    } else {
        "fixture"
    });
    let extra_decl = if extra_field {
        "  - { id: extra, type: string(16), nullable: true, writable: false }\n"
    } else {
        ""
    };
    let extra_bind = if extra_field { "  extra: extra\n" } else { "" };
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
  - {{ id: id, type: integer, nullable: false, writable: true }}
  - {{ id: tenant_id, type: integer, nullable: false, writable: true }}
  - {{ id: order_no, type: string(16), nullable: false, writable: true }}
  - {{ id: state, type: string(16), nullable: false, writable: true }}
  - {{ id: credit, type: integer, nullable: true, writable: true, sensitive: true }}
{extra_decl}---
apiVersion: dendro.semantic/v1
kind: Entity
id: sales.order_line
versioning: inherit
keys: [{{ fields: [id], primary: true }}]
fields:
  - {{ id: id, type: integer, nullable: false, writable: true }}
  - {{ id: order_id, type: integer, nullable: false, writable: true }}
  - {{ id: qty, type: integer, nullable: false, writable: true }}
  - {{ id: internal_note, type: string(32), nullable: true, writable: true }}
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
fields:
  id: id
  tenant_id: tenant_id
  order_no: order_no
  state: state
  credit: credit
{extra_bind}write: {{ op: update, relation: orders, keys: [id] }}
---
apiVersion: dendro.semantic/v1
kind: Binding
id: b.order_line
target: entity:sales.order_line
relation: order_lines
fields: {{ id: id, order_id: order_id, qty: qty, internal_note: internal_note }}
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
"#
        ),
    )
    .expect("write draft store fixture");
    let snapshot = compile_directory(&dir, "default").expect("compile fixture");
    (dir, snapshot)
}

fn actor() -> SemanticAccessContext {
    SemanticAccessContext::with_roles(["clerk", "finance"])
}

fn fill_root(store: &mut FileDraftStore, draft_id: &str, id: i64, order_no: &str) {
    let access = actor();
    store
        .set_root_field(draft_id, "tenant_id", json!(42), &access)
        .expect("tenant");
    store
        .set_root_field(draft_id, "id", json!(id), &access)
        .expect("id");
    store
        .set_root_field(draft_id, "order_no", json!(order_no), &access)
        .expect("order_no");
    store
        .set_root_field(draft_id, "state", json!("draft"), &access)
        .expect("state");
}

fn committed_seed(
    snapshot: &SemanticCatalogSnapshot,
    root_key: &str,
    revision: u64,
) -> CommittedAggregateRecord {
    CommittedAggregateRecord {
        aggregate_id: "sales.order".to_string(),
        root_record_key: root_key.to_string(),
        snapshot_id: snapshot.snapshot_id.clone(),
        revision,
        root: Default::default(),
        members: Default::default(),
    }
}

#[test]
fn persistent_draft_lifecycle_reopen_commit_discard_and_prune() {
    let (model_dir, snapshot) = fixture_snapshot(false);
    let root = temp_dir("persist");
    let access = actor();
    let (mut store, report) = FileDraftStore::open_with_report(
        &root,
        snapshot.clone(),
        DraftStoreRecoveryPolicy::FailOnSnapshotMismatch,
    )
    .expect("open store");
    assert_eq!(report.store_revision, 0);
    assert_eq!(report.active_draft_count, 0);
    assert!(!report.stale_lock_recovered);
    assert_eq!(report.incompatible_drafts_discarded, 0);

    let boundary = store
        .begin_aggregate_draft("sales.order", "root-1")
        .expect("begin draft");
    assert_eq!(boundary.status, DraftStatus::Open);
    assert_eq!(boundary.base_revision, 0);
    let draft_id = boundary.draft_id.clone();
    assert_eq!(store.status().unwrap().active_draft_count, 1);
    assert!(store.store_revision().unwrap() >= 1);

    fill_root(&mut store, &draft_id, 1, "SO-1");
    store
        .set_member_field(
            &draft_id,
            "sales.order_line",
            "line-1",
            "id",
            json!(10),
            &access,
        )
        .expect("member id");
    store
        .set_member_field(
            &draft_id,
            "sales.order_line",
            "line-1",
            "order_id",
            json!(1),
            &access,
        )
        .expect("member join");
    store
        .set_member_field(
            &draft_id,
            "sales.order_line",
            "line-1",
            "qty",
            json!(3),
            &access,
        )
        .expect("member qty");
    let err = store
        .set_member_field(
            &draft_id,
            "sales.order_line",
            "line-1",
            "internal_note",
            json!("secret"),
            &access,
        )
        .expect_err("denied member field");
    assert_eq!(err.code, "semantic_draft_denied");

    // State is persisted on disk after every mutation; a fresh handle sees it.
    drop(store);
    let mut reopened = FileDraftStore::open(&root, snapshot.clone()).expect("reopen");
    assert_eq!(
        reopened.draft_boundary(&draft_id).unwrap().status,
        DraftStatus::Open
    );
    let view = reopened
        .read_draft_bo_view(&draft_id, "sales.order.form", Dialect::Sqlite, &access)
        .expect("draft view")
        .expect("visible draft row");
    assert_eq!(view.values.get("order_no"), Some(&json!("SO-1")));
    assert!(reopened
        .read_committed_bo_view(
            "sales.order",
            "root-1",
            "sales.order.form",
            Dialect::Sqlite,
            &access
        )
        .unwrap()
        .is_none());

    reopened
        .validate_draft(&draft_id, &access)
        .expect("validate draft");
    drop(reopened);
    let mut reopened = FileDraftStore::open(&root, snapshot.clone()).expect("reopen validated");
    assert_eq!(
        reopened.draft_boundary(&draft_id).unwrap().status,
        DraftStatus::Validated
    );
    let err = reopened
        .set_root_field(&draft_id, "order_no", json!("SO-2"), &access)
        .expect_err("validated draft immutable");
    assert_eq!(err.code, "semantic_draft_state");
    let committed = reopened
        .commit_draft(&draft_id, &access)
        .expect("commit draft");
    assert_eq!(committed.revision, 1);
    assert_eq!(committed.root.get("order_no"), Some(&json!("SO-1")));
    assert_eq!(
        committed.members["entity:sales.order_line"]["line-1"].get("qty"),
        Some(&json!(3))
    );
    assert_eq!(
        reopened.draft_boundary(&draft_id).unwrap().status,
        DraftStatus::Committed
    );

    drop(reopened);
    let mut reopened = FileDraftStore::open(&root, snapshot.clone()).expect("reopen committed");
    assert_eq!(
        reopened
            .committed_record("sales.order", "root-1")
            .unwrap()
            .unwrap()
            .revision,
        1
    );
    let committed_view = reopened
        .read_committed_bo_view(
            "sales.order",
            "root-1",
            "sales.order.form",
            Dialect::Sqlite,
            &access,
        )
        .unwrap()
        .expect("committed row");
    assert_eq!(committed_view.values.get("order_no"), Some(&json!("SO-1")));

    // Second draft starts from revision 1; discard keeps committed state.
    let second = reopened
        .begin_aggregate_draft("sales.order", "root-1")
        .expect("second draft");
    assert_eq!(second.base_revision, 1);
    reopened
        .set_root_field(&second.draft_id, "order_no", json!("SO-DISCARD"), &access)
        .unwrap();
    reopened.validate_draft(&second.draft_id, &access).unwrap();
    reopened.discard_draft(&second.draft_id).expect("discard");
    assert_eq!(
        reopened.draft_boundary(&second.draft_id).unwrap().status,
        DraftStatus::Discarded
    );
    assert_eq!(
        reopened
            .committed_record("sales.order", "root-1")
            .unwrap()
            .unwrap()
            .root
            .get("order_no"),
        Some(&json!("SO-1"))
    );
    let status = reopened.status().unwrap();
    assert_eq!(status.active_draft_count, 0);
    assert_eq!(status.terminal_draft_count, 2);
    assert_eq!(status.committed_aggregate_count, 1);

    // Explicit prune removes terminal drafts only; committed state remains.
    assert_eq!(reopened.prune_terminal_drafts().unwrap(), 2);
    let status = reopened.status().unwrap();
    assert_eq!(status.terminal_draft_count, 0);
    assert_eq!(status.committed_aggregate_count, 1);
    assert!(reopened
        .committed_record("sales.order", "root-1")
        .unwrap()
        .is_some());
    let next = reopened
        .begin_aggregate_draft("sales.order", "root-1")
        .expect("draft after prune");
    assert_eq!(next.base_revision, 1);
    let _ = model_dir;
}

#[test]
fn cross_process_lock_temp_recovery_and_corrupt_state_fail_closed() {
    let (model_dir, snapshot) = fixture_snapshot(false);
    let root = temp_dir("lock");
    let mut store = FileDraftStore::open(&root, snapshot.clone()).expect("open");
    assert!(!root.join(DRAFT_STORE_LOCK_FILE).exists());

    // A live foreign PID holding the lock fails closed and leaves the lock.
    fs::write(root.join(DRAFT_STORE_LOCK_FILE), "1").unwrap();
    let err = store
        .begin_aggregate_draft("sales.order", "root-lock")
        .expect_err("live lock");
    assert_eq!(err.code, "semantic_draft_locked");
    assert!(root.join(DRAFT_STORE_LOCK_FILE).exists());
    fs::remove_file(root.join(DRAFT_STORE_LOCK_FILE)).unwrap();

    // Two independent handles observe each other: duplicate active draft fails
    // closed; the failed operation releases its lock file.
    let mut first = FileDraftStore::open(&root, snapshot.clone()).expect("open first");
    let mut second = FileDraftStore::open(&root, snapshot.clone()).expect("open second");
    let boundary = first
        .begin_aggregate_draft("sales.order", "root-shared")
        .expect("begin from first");
    let err = second
        .begin_aggregate_draft("sales.order", "root-shared")
        .expect_err("active draft conflict across handles");
    assert_eq!(err.code, "semantic_draft_conflict");
    assert!(!root.join(DRAFT_STORE_LOCK_FILE).exists());
    assert_eq!(
        second.draft_boundary(&boundary.draft_id).unwrap().status,
        DraftStatus::Open
    );

    // Stale lock + stale temp file are recovered explicitly on open.
    drop(first);
    drop(second);
    drop(store);
    fs::write(root.join(DRAFT_STORE_LOCK_FILE), "4294967294").unwrap();
    let temp = root.join(".drafts.json.tmp-999-1");
    fs::write(&temp, "{incomplete").unwrap();
    let (mut recovered, report) = FileDraftStore::open_with_report(
        &root,
        snapshot.clone(),
        DraftStoreRecoveryPolicy::FailOnSnapshotMismatch,
    )
    .expect("recover stale lock/temp");
    assert!(report.stale_lock_recovered);
    assert!(report.removed_temp_files >= 1);
    assert!(!root.join(DRAFT_STORE_LOCK_FILE).exists());
    assert!(!temp.exists());
    assert!(root.join(DRAFT_STORE_STATE_FILE).exists());
    let recovered_report = recovered.recover().expect("recover");
    assert!(!recovered_report.stale_lock_recovered);
    assert_eq!(
        recovered.draft_boundary(&boundary.draft_id).unwrap().status,
        DraftStatus::Open
    );

    // Corrupt state file fails closed without discarding persisted data.
    let corrupt_root = temp_dir("corrupt");
    fs::write(corrupt_root.join(DRAFT_STORE_STATE_FILE), "{not-json").unwrap();
    let err = FileDraftStore::open(&corrupt_root, snapshot.clone())
        .expect_err("corrupt state fails closed");
    assert_eq!(err.code, "semantic_draft_store");

    let version_root = temp_dir("version");
    fs::write(
        version_root.join(DRAFT_STORE_STATE_FILE),
        serde_json::to_vec(&json!({
            "format_version": 99,
            "store_revision": 0,
            "state": {
                "snapshot_id": snapshot.snapshot_id,
                "committed": [],
                "drafts": {},
                "next_id": 1
            }
        }))
        .unwrap(),
    )
    .unwrap();
    let err = FileDraftStore::open(&version_root, snapshot.clone())
        .expect_err("unknown format version fails closed");
    assert_eq!(err.code, "semantic_draft_store");
    let _ = (model_dir, recovered);
}

#[test]
fn revision_cas_store_cas_and_snapshot_recovery_policy() {
    let (model_dir, snapshot) = fixture_snapshot(false);
    let root = temp_dir("cas");
    let access = actor();
    let mut store = FileDraftStore::open(&root, snapshot.clone()).expect("open");

    // Draft based on revision 0; an external committed write advances the
    // aggregate to revision 5, so commit fails revision CAS without mutation.
    let draft = store
        .begin_aggregate_draft("sales.order", "root-cas")
        .expect("begin");
    fill_root(&mut store, &draft.draft_id, 5, "SO-CAS");
    store.validate_draft(&draft.draft_id, &access).unwrap();
    store
        .put_committed(committed_seed(&snapshot, "root-cas", 5))
        .expect("external committed seed");
    let before_revision = store.store_revision().unwrap();
    let err = store
        .commit_draft(&draft.draft_id, &access)
        .expect_err("stale base revision");
    assert_eq!(err.code, "semantic_draft_revision_conflict");
    assert_eq!(store.store_revision().unwrap(), before_revision);
    assert_eq!(
        store
            .committed_record("sales.order", "root-cas")
            .unwrap()
            .unwrap()
            .revision,
        5
    );
    assert_eq!(
        store.draft_boundary(&draft.draft_id).unwrap().status,
        DraftStatus::Validated
    );
    store
        .discard_draft(&draft.draft_id)
        .expect("discard stale draft");

    // Build a commit-ready draft from revision 5.
    let tracked = store
        .begin_aggregate_draft("sales.order", "root-tracked")
        .expect("begin tracked");
    fill_root(&mut store, &tracked.draft_id, 6, "SO-TRACKED");
    store.validate_draft(&tracked.draft_id, &access).unwrap();
    let expected_store_revision = store.store_revision().unwrap();

    // Another handle advances the store revision with an unrelated draft.
    let mut other = FileDraftStore::open(&root, snapshot.clone()).expect("open other");
    other
        .begin_aggregate_draft("sales.order", "root-other")
        .expect("other handle works on unrelated key");
    let err = store
        .commit_draft_cas(&tracked.draft_id, expected_store_revision, 0, &access)
        .expect_err("stale store revision");
    assert_eq!(err.code, "semantic_draft_store_conflict");
    assert_eq!(
        store.draft_boundary(&tracked.draft_id).unwrap().status,
        DraftStatus::Validated
    );

    // Normal commit CAS checks current committed revision (0 for root-tracked)
    // and succeeds once store CAS is not constrained.
    let committed = store
        .commit_draft(&tracked.draft_id, &access)
        .expect("commit tracked");
    assert_eq!(committed.revision, 1);
    let current_store_revision = store.store_revision().unwrap();
    let tracked2 = store
        .begin_aggregate_draft("sales.order", "root-tracked2")
        .expect("begin tracked2");
    fill_root(&mut store, &tracked2.draft_id, 7, "SO-TRACKED2");
    store.validate_draft(&tracked2.draft_id, &access).unwrap();
    let rev_for_cas = store.store_revision().unwrap();
    let committed2 = store
        .commit_draft_cas(&tracked2.draft_id, rev_for_cas, 0, &access)
        .expect("matching CAS");
    assert_eq!(committed2.revision, 1);
    assert!(store.store_revision().unwrap() > rev_for_cas);
    assert!(current_store_revision <= rev_for_cas);

    // Snapshot mismatch fails closed by default; explicit discard policy marks
    // old non-terminal drafts discarded while preserving committed records.
    let (model_b_dir, snapshot_b) = fixture_snapshot(true);
    assert_ne!(snapshot.snapshot_id, snapshot_b.snapshot_id);
    let mismatch_root = temp_dir("mismatch");
    let mut old_store = FileDraftStore::open(&mismatch_root, snapshot.clone()).expect("open old");
    old_store
        .put_committed(committed_seed(&snapshot, "root-old", 3))
        .expect("seed old committed");
    let old_draft = old_store
        .begin_aggregate_draft("sales.order", "root-open")
        .expect("old open draft");

    let err = FileDraftStore::open(&mismatch_root, snapshot_b.clone())
        .expect_err("snapshot mismatch fail closed");
    assert_eq!(err.code, "semantic_draft_snapshot_mismatch");
    let (mut new_store, report) = FileDraftStore::open_with_report(
        &mismatch_root,
        snapshot_b.clone(),
        DraftStoreRecoveryPolicy::DiscardIncompatibleDrafts,
    )
    .expect("explicit discard recovery");
    assert_eq!(
        report.policy,
        DraftStoreRecoveryPolicy::DiscardIncompatibleDrafts
    );
    assert!(report.incompatible_drafts_discarded >= 1);
    assert_eq!(
        new_store
            .draft_boundary(&old_draft.draft_id)
            .unwrap()
            .status,
        DraftStatus::Discarded
    );
    assert_eq!(
        new_store
            .committed_record("sales.order", "root-old")
            .unwrap()
            .unwrap()
            .revision,
        3
    );
    assert_eq!(
        new_store.status().unwrap().snapshot_id,
        snapshot_b.snapshot_id
    );
    let new_draft = new_store
        .begin_aggregate_draft("sales.order", "root-new")
        .expect("begin on new snapshot");
    assert_eq!(new_draft.snapshot_id, snapshot_b.snapshot_id);
    drop(new_store);
    drop(old_store);
    FileDraftStore::open(&mismatch_root, snapshot_b).expect("reopen new snapshot");
    let err =
        FileDraftStore::open(&mismatch_root, snapshot).expect_err("re-open old snapshot fails");
    assert_eq!(err.code, "semantic_draft_snapshot_mismatch");
    let _ = (model_dir, model_b_dir);
}
