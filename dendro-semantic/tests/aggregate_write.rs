//! M1 transaction adapter, aggregate atomic write/concurrency/idempotency/outbox
//! and persistent pinned-record version carrier regression tests.

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use dendro_aef::semantic::{
    AggregateMutationKind, AggregateWriteRequest, PinnedRecordVersion, RecordVersionCarrier,
    SemanticAccessContext, SemanticCatalogSnapshot,
};
use dendro_semantic::meta_store::{SemanticSqlExecutor, SqlParam, SqlRows};
use dendro_semantic::{
    compile_directory, AggregateWriteRuntime, FileRecordVersionStore, SemanticError,
    SemanticTransaction,
};
use serde_json::{json, Value as Json};

fn temp_dir(name: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "dendro_semantic_m1_{name}_{}_{nanos}",
        std::process::id()
    ));
    fs::create_dir_all(&dir).expect("temp dir");
    dir
}

fn fixture_snapshot() -> (PathBuf, SemanticCatalogSnapshot) {
    let dir = temp_dir("aggregate");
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
id: deny.member.note
resource: entity:sales.order_line
fields: [entity:sales.order_line#internal_note]
actions: [write]
effect: deny
roles: []
"#,
    )
    .expect("write fixture");
    let snapshot = compile_directory(&dir, "default").expect("compile fixture");
    (dir, snapshot)
}

fn actor() -> SemanticAccessContext {
    SemanticAccessContext::with_roles(["clerk"])
}

fn root(id: i64, state: &str) -> BTreeMap<String, Json> {
    BTreeMap::from([
        ("tenant_id".to_string(), json!(42)),
        ("id".to_string(), json!(id)),
        ("order_no".to_string(), json!(format!("SO-{id}"))),
        ("state".to_string(), json!(state)),
    ])
}

fn line(id: i64, order_id: i64, qty: i64) -> BTreeMap<String, Json> {
    BTreeMap::from([
        ("id".to_string(), json!(id)),
        ("order_id".to_string(), json!(order_id)),
        ("qty".to_string(), json!(qty)),
    ])
}

fn lines(order_id: i64) -> BTreeMap<String, BTreeMap<String, BTreeMap<String, Json>>> {
    BTreeMap::from([(
        "entity:sales.order_line".to_string(),
        BTreeMap::from([("l1".to_string(), line(1, order_id, 2))]),
    )])
}

fn upsert_request(id: i64, state: &str) -> AggregateWriteRequest {
    AggregateWriteRequest {
        aggregate_id: "sales.order".to_string(),
        root_record_key: format!("order-{id}"),
        expected_revision: None,
        idempotency_key: None,
        kind: AggregateMutationKind::Upsert,
        root: root(id, state),
        members: lines(id),
    }
}

// --- Transaction adapter ---------------------------------------------------

#[derive(Debug, Default)]
struct MockExecutor {
    log: Mutex<Vec<String>>,
    active: Mutex<bool>,
    fail_commit: bool,
}

impl MockExecutor {
    fn log(&self) -> Vec<String> {
        self.log.lock().unwrap().clone()
    }
    fn push(&self, entry: &str) {
        self.log.lock().unwrap().push(entry.to_string());
    }
}

impl SemanticSqlExecutor for MockExecutor {
    fn execute(&mut self, sql: &str, _params: &[SqlParam]) -> Result<u64, SemanticError> {
        self.push(&format!("execute:{sql}"));
        Ok(1)
    }

    fn query(&mut self, sql: &str, _params: &[SqlParam]) -> Result<SqlRows, SemanticError> {
        self.push(&format!("query:{sql}"));
        Ok(SqlRows::default())
    }

    fn begin_transaction(&mut self) -> Result<(), SemanticError> {
        let mut active = self.active.lock().unwrap();
        if *active {
            return Err(SemanticError::new("semantic_tx", "already active"));
        }
        *active = true;
        self.push("begin");
        Ok(())
    }

    fn commit_transaction(&mut self) -> Result<(), SemanticError> {
        let mut active = self.active.lock().unwrap();
        if !*active {
            return Err(SemanticError::new("semantic_tx", "not active"));
        }
        if self.fail_commit {
            return Err(SemanticError::new("semantic_tx", "commit failed"));
        }
        *active = false;
        self.push("commit");
        Ok(())
    }

    fn rollback_transaction(&mut self) -> Result<(), SemanticError> {
        let mut active = self.active.lock().unwrap();
        if !*active {
            return Err(SemanticError::new("semantic_tx", "not active"));
        }
        *active = false;
        self.push("rollback");
        Ok(())
    }

    fn create_savepoint(&mut self, name: &str) -> Result<(), SemanticError> {
        self.push(&format!("savepoint:{name}"));
        Ok(())
    }

    fn rollback_to_savepoint(&mut self, name: &str) -> Result<(), SemanticError> {
        self.push(&format!("rollback_to:{name}"));
        Ok(())
    }

    fn release_savepoint(&mut self, name: &str) -> Result<(), SemanticError> {
        self.push(&format!("release:{name}"));
        Ok(())
    }
}

#[derive(Debug, Default)]
struct PlainExecutor;

impl SemanticSqlExecutor for PlainExecutor {
    fn execute(&mut self, _sql: &str, _params: &[SqlParam]) -> Result<u64, SemanticError> {
        Ok(0)
    }

    fn query(&mut self, _sql: &str, _params: &[SqlParam]) -> Result<SqlRows, SemanticError> {
        Ok(SqlRows::default())
    }
}

#[test]
fn transaction_wrapper_commits_savepoints_and_rolls_back_on_drop() {
    let mut executor = MockExecutor::default();
    {
        let mut tx = SemanticTransaction::begin(&mut executor).expect("begin");
        tx.execute("INSERT INTO t VALUES (1)", &[])
            .expect("execute");
        tx.savepoint("sp1").expect("savepoint");
        tx.rollback_to("sp1").expect("rollback to");
        tx.release("sp1").expect("release");
        tx.commit().expect("commit");
    }
    assert_eq!(
        executor.log(),
        vec![
            "begin",
            "execute:INSERT INTO t VALUES (1)",
            "savepoint:sp1",
            "rollback_to:sp1",
            "release:sp1",
            "commit"
        ]
    );

    let mut executor = MockExecutor::default();
    {
        let mut tx = SemanticTransaction::begin(&mut executor).expect("begin");
        tx.query("SELECT 1", &[]).expect("query");
        // Dropped without commit: rollback must run.
    }
    assert_eq!(executor.log(), vec!["begin", "query:SELECT 1", "rollback"]);
    assert!(!*executor.active.lock().unwrap());

    let mut executor = MockExecutor::default();
    {
        let tx = SemanticTransaction::begin(&mut executor).expect("begin");
        tx.rollback().expect("explicit rollback");
    }
    assert_eq!(executor.log(), vec!["begin", "rollback"]);
}

#[test]
fn transaction_wrapper_rejects_empty_savepoint_and_unsupported_executor() {
    let mut executor = MockExecutor::default();
    {
        let mut tx = SemanticTransaction::begin(&mut executor).expect("begin");
        assert_eq!(
            tx.savepoint("  ").expect_err("empty savepoint").code,
            "semantic_tx"
        );
        let mut failing = MockExecutor {
            fail_commit: true,
            ..MockExecutor::default()
        };
        // Reuse error paths on the active wrapper first, then commit failure.
        tx.commit().expect("commit");
        let mut failed_executor = SemanticTransaction::begin(&mut failing).expect("begin failing");
        // A failed query keeps the transaction active; drop rolls it back.
        let _ = failed_executor.query("SELECT 2", &[]).expect("query");
        assert_eq!(
            failed_executor.commit().expect_err("commit failure").code,
            "semantic_tx"
        );
    }
    // commit() failed and consumed the handle without rollback; close it cleanly
    // in the test executor log check below only after explicit rollback attempt.
    assert!(executor.log().contains(&"commit".to_string()));

    let mut plain = PlainExecutor;
    let err = SemanticTransaction::begin(&mut plain)
        .err()
        .expect("unsupported");
    assert_eq!(err.code, "semantic_tx_unsupported");
}

// --- Aggregate write runtime ----------------------------------------------

#[test]
fn aggregate_write_insert_update_delete_with_atomic_outbox() {
    let (_dir, snapshot) = fixture_snapshot();
    let snapshot_id = snapshot.snapshot_id.clone();
    let mut runtime = AggregateWriteRuntime::new(snapshot);
    let access = actor();
    let mut request = upsert_request(1, "draft");
    request.idempotency_key = Some("insert-1".to_string());

    let outcome = runtime.execute(&request, &access).expect("insert");
    assert_eq!(outcome.receipt.revision, 1);
    assert_eq!(outcome.receipt.previous_revision, None);
    assert!(!outcome.receipt.replayed);
    assert_eq!(outcome.receipt.snapshot_id, snapshot_id);
    assert_eq!(outcome.receipt.outbox_event_ids.len(), 1);
    let record = runtime.record("sales.order", "order-1").expect("record");
    assert_eq!(record.snapshot_id, snapshot_id);
    assert_eq!(record.revision, 1);
    assert_eq!(record.root.get("state"), Some(&json!("draft")));
    assert_eq!(
        record.members["entity:sales.order_line"]["l1"].get("order_id"),
        Some(&json!(1))
    );
    assert_eq!(runtime.outbox_events().len(), 1);
    assert_eq!(runtime.outbox_events()[0].event_type, "aggregate.upserted");

    // Replay with the same idempotency key and payload returns the original
    // receipt without duplicating records/outbox events.
    let replay = runtime.execute(&request, &access).expect("replay");
    assert!(replay.receipt.replayed);
    assert_eq!(replay.receipt.revision, 1);
    assert_eq!(
        replay.receipt.outbox_event_ids,
        outcome.receipt.outbox_event_ids
    );
    assert_eq!(runtime.outbox_events().len(), 1);
    assert_eq!(runtime.revision("sales.order", "order-1"), Some(1));

    // Same idempotency key with a different payload fails closed.
    let mut conflicting = request.clone();
    conflicting
        .root
        .insert("state".to_string(), json!("posted"));
    let err = runtime
        .execute(&conflicting, &access)
        .expect_err("conflict");
    assert_eq!(err.code, "semantic_write_idempotency");
    assert_eq!(runtime.revision("sales.order", "order-1"), Some(1));

    // Update requires the matching expected revision.
    let mut update = upsert_request(1, "posted");
    update.expected_revision = Some(1);
    update.idempotency_key = None;
    let updated = runtime.execute(&update, &access).expect("update");
    assert_eq!(updated.receipt.revision, 2);
    assert_eq!(updated.receipt.previous_revision, Some(1));
    assert_eq!(runtime.outbox_events().len(), 2);
    assert_eq!(
        runtime.record("sales.order", "order-1").unwrap().root["state"],
        json!("posted")
    );

    // Stale CAS fails without mutating state.
    let mut stale = upsert_request(1, "cancelled");
    stale.expected_revision = Some(1);
    let err = runtime.execute(&stale, &access).expect_err("stale");
    assert_eq!(err.code, "semantic_write_concurrency");
    assert_eq!(runtime.revision("sales.order", "order-1"), Some(2));
    assert_eq!(runtime.outbox_events().len(), 2);
    assert_eq!(
        runtime.record("sales.order", "order-1").unwrap().root["state"],
        json!("posted")
    );

    // Update without expected revision on an existing record is rejected.
    let err = runtime
        .execute(&upsert_request(1, "ignored"), &access)
        .expect_err("missing expected revision");
    assert_eq!(err.code, "semantic_write_concurrency");

    // Delete requires expected revision and an existing record.
    let mut delete = AggregateWriteRequest {
        aggregate_id: "sales.order".to_string(),
        root_record_key: "order-1".to_string(),
        expected_revision: None,
        idempotency_key: None,
        kind: AggregateMutationKind::Delete,
        root: BTreeMap::new(),
        members: BTreeMap::new(),
    };
    assert_eq!(
        runtime
            .execute(&delete, &access)
            .expect_err("delete requires rev")
            .code,
        "semantic_write_concurrency"
    );
    delete.expected_revision = Some(2);
    let deleted = runtime.execute(&delete, &access).expect("delete");
    assert_eq!(deleted.receipt.kind, AggregateMutationKind::Delete);
    assert_eq!(deleted.receipt.revision, 3);
    assert_eq!(deleted.receipt.previous_revision, Some(2));
    assert!(deleted.record.is_none());
    assert!(runtime.record("sales.order", "order-1").is_none());
    assert_eq!(runtime.revision("sales.order", "order-1"), Some(3));
    assert_eq!(runtime.outbox_events().len(), 3);
    assert_eq!(runtime.outbox_events()[2].event_type, "aggregate.deleted");

    delete.expected_revision = Some(3);
    assert_eq!(
        runtime
            .execute(&delete, &access)
            .expect_err("missing record")
            .code,
        "semantic_write_missing"
    );
    delete.expected_revision = Some(3);
    delete.root.insert("state".to_string(), json!("x"));
    assert_eq!(
        runtime.execute(&delete, &access).expect_err("payload").code,
        "semantic_write_validation"
    );
}

#[test]
fn aggregate_write_validation_and_policy_failures_roll_back_atomically() {
    let (_dir, snapshot) = fixture_snapshot();
    let mut runtime = AggregateWriteRuntime::new(snapshot);
    let access = actor();

    let inserted = runtime
        .execute(&upsert_request(2, "draft"), &access)
        .expect("insert");
    assert_eq!(inserted.receipt.revision, 1);
    let outbox_before = runtime.outbox_events().len();

    // Join consistency failure (member order_id != root id): nothing changes.
    let mut bad_join = upsert_request(2, "posted");
    bad_join.expected_revision = Some(1);
    bad_join.members = lines(999);
    let err = runtime
        .execute(&bad_join, &access)
        .expect_err("join mismatch");
    assert_eq!(err.code, "semantic_write_boundary");

    // Unknown member entity boundary.
    let mut foreign_member = upsert_request(2, "posted");
    foreign_member.expected_revision = Some(1);
    foreign_member.members = BTreeMap::from([(
        "entity:sales.foreign".to_string(),
        BTreeMap::from([("x".to_string(), line(1, 2, 1))]),
    )]);
    assert_eq!(
        runtime
            .execute(&foreign_member, &access)
            .expect_err("foreign member")
            .code,
        "semantic_write_boundary"
    );

    // Unknown field / non-writable field policy.
    let mut unknown_field = upsert_request(2, "posted");
    unknown_field.expected_revision = Some(1);
    unknown_field
        .root
        .insert("no_such_field".to_string(), json!(1));
    assert_eq!(
        runtime
            .execute(&unknown_field, &access)
            .expect_err("unknown field")
            .code,
        "semantic_write_field"
    );

    // Field policy denies sensitive credit writes.
    let mut denied_field = upsert_request(2, "posted");
    denied_field.expected_revision = Some(1);
    denied_field.root.insert("credit".to_string(), json!(100));
    assert_eq!(
        runtime
            .execute(&denied_field, &access)
            .expect_err("credit denied")
            .code,
        "semantic_write_denied"
    );

    // Member field policy denies internal_note writes.
    let mut denied_member = upsert_request(2, "posted");
    denied_member.expected_revision = Some(1);
    denied_member
        .members
        .get_mut("entity:sales.order_line")
        .unwrap()
        .get_mut("l1")
        .unwrap()
        .insert("internal_note".to_string(), json!("secret"));
    assert_eq!(
        runtime
            .execute(&denied_member, &access)
            .expect_err("member field denied")
            .code,
        "semantic_write_denied"
    );

    // Row policy denies a write outside the clerk tenant.
    let mut denied_row = upsert_request(2, "posted");
    denied_row.expected_revision = Some(1);
    denied_row.root.insert("tenant_id".to_string(), json!(7));
    assert_eq!(
        runtime
            .execute(&denied_row, &access)
            .expect_err("row denied")
            .code,
        "semantic_write_denied"
    );

    // Required field missing and non-nullable null.
    let mut missing = upsert_request(2, "posted");
    missing.expected_revision = Some(1);
    missing.root.remove("order_no");
    assert_eq!(
        runtime
            .execute(&missing, &access)
            .expect_err("missing field")
            .code,
        "semantic_write_validation"
    );
    let mut null_required = upsert_request(2, "posted");
    null_required.expected_revision = Some(1);
    null_required
        .root
        .insert("order_no".to_string(), Json::Null);
    assert_eq!(
        runtime
            .execute(&null_required, &access)
            .expect_err("null field")
            .code,
        "semantic_write_validation"
    );

    // Every failed attempt left the aggregate instance, revision, and outbox
    // untouched.
    let record = runtime.record("sales.order", "order-2").expect("record");
    assert_eq!(record.revision, 1);
    assert_eq!(record.root["state"], json!("draft"));
    assert_eq!(runtime.revision("sales.order", "order-2"), Some(1));
    assert_eq!(runtime.outbox_events().len(), outbox_before);
    assert_eq!(runtime.outbox_events().len(), 1);
}

// --- Persistent pinned record version carrier ------------------------------

struct TempCleanup(PathBuf);
impl Drop for TempCleanup {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn file_record_version_store_persists_and_fails_closed() {
    let dir = temp_dir("versions");
    let _cleanup = TempCleanup(dir.clone());
    let path = dir.join("versions.json");
    let version = PinnedRecordVersion::new("entity:sales.order", "order-1", "snap-a", "hash-a")
        .with_pinned_at("2026-01-01T00:00:00Z");

    {
        let store = FileRecordVersionStore::open(&path).expect("open");
        store.pin_record(&version).expect("pin");
        assert_eq!(
            store
                .record_version("entity:sales.order", "order-1")
                .expect("lookup"),
            Some(version.clone())
        );
        assert_eq!(
            store
                .record_versions("entity:sales.order")
                .expect("list")
                .len(),
            1
        );
        // Identical retry is idempotent even if pinned_at differs.
        let mut retry = version.clone();
        retry.pinned_at = Some("2026-02-01T00:00:00Z".to_string());
        store.pin_record(&retry).expect("idempotent retry");
        // A different snapshot/hash for the same record fails closed.
        let mut conflict = version.clone();
        conflict.snapshot_id = "snap-b".to_string();
        let err = store.pin_record(&conflict).expect_err("conflict");
        assert!(err.message.contains("already pinned"), "{}", err.message);
        // Invalid version rejected before persisting.
        let mut invalid = version.clone();
        invalid.content_hash.clear();
        assert!(store.pin_record(&invalid).is_err());
        // Stored representation retains the original version.
        assert_eq!(
            store
                .record_version("entity:sales.order", "order-1")
                .unwrap(),
            Some(version.clone())
        );
        assert!(store.path().exists());
    }

    // Reopen from disk: pins survive and conflict checks remain enforced.
    {
        let store = FileRecordVersionStore::open(&path).expect("reopen");
        assert_eq!(
            store
                .record_version("entity:sales.order", "order-1")
                .unwrap(),
            Some(version.clone())
        );
        // Same snapshot/hash is idempotent after reopen.
        store.pin_record(&version).expect("idempotent after reopen");
        let mut conflict = version.clone();
        conflict.content_hash = "hash-b".to_string();
        assert!(store.pin_record(&conflict).is_err());
        assert!(store
            .unpin_record("entity:sales.order", "order-1")
            .expect("unpin"));
        assert!(!store
            .unpin_record("entity:sales.order", "order-1")
            .expect("unpin absent"));
    }
    {
        let store = FileRecordVersionStore::open(&path).expect("reopen after unpin");
        assert!(store
            .record_version("entity:sales.order", "order-1")
            .unwrap()
            .is_none());
        assert!(store.all_versions().is_empty());
    }

    // Corrupt and conflicting persisted files fail closed on open.
    let corrupt = dir.join("corrupt.json");
    fs::write(&corrupt, "{not-json").unwrap();
    assert!(FileRecordVersionStore::open(&corrupt).is_err());

    let conflicting = dir.join("duplicates.json");
    fs::write(
        &conflicting,
        serde_json::to_vec(&json!({
            "versions": [
                PinnedRecordVersion::new("entity:sales.order", "order-1", "snap-a", "hash-a"),
                PinnedRecordVersion::new("entity:sales.order", "order-1", "snap-b", "hash-b"),
            ]
        }))
        .unwrap(),
    )
    .unwrap();
    assert!(FileRecordVersionStore::open(&conflicting).is_err());

    // Invalid reference rejected.
    let mut bad = version;
    bad.object_id = "sales.order".to_string();
    assert!(bad.validate().is_err());
}
