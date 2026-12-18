//! Batched migration execution, checkpoint resume, failure rollback policy,
//! checkpoint conflict checks and persistent audit trail.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use dendro_aef::semantic::{SemanticCatalogSnapshot, SemanticExpr};
use dendro_semantic::{
    compile_directory, execute_migration, FileMigrationBatchStore, MigrationAction,
    MigrationActionKind, MigrationBatchOptions, MigrationBatchStatus, MigrationFailurePolicy,
    MigrationRecord, MIGRATION_CHECKPOINT_FILE, MIGRATION_LOCK_FILE, MIGRATION_TARGET_FILE,
};
use serde_json::{json, Value as Json};

fn temp_dir(name: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "dendro_semantic_migration_batch_{name}_{}_{nanos}",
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

fn snapshots() -> (
    PathBuf,
    PathBuf,
    SemanticCatalogSnapshot,
    SemanticCatalogSnapshot,
) {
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
                "args": [{ "op": "field", "ref": "entity:sales.order#amount" }]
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
                    { "op": "field", "ref": "entity:sales.order#id" },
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
            note: Some("pin existing aggregates to target snapshot".to_string()),
        },
        MigrationAction {
            kind: MigrationActionKind::ReviewPolicyMigration,
            object: "policy:row.only".to_string(),
            code: "policy_changed".to_string(),
            target_field: None,
            expression: None,
            snapshot_id: None,
            note: Some("policy condition reviewed".to_string()),
        },
    ]
}

fn record(key: &str, id: i64, amount: &str) -> MigrationRecord {
    let mut fields = BTreeMap::new();
    fields.insert("id".to_string(), json!(id));
    fields.insert("amount".to_string(), json!(amount));
    MigrationRecord {
        entity: "entity:sales.order".to_string(),
        record_key: key.to_string(),
        snapshot_id: Some("snap_old".to_string()),
        fields,
    }
}

fn records() -> Vec<MigrationRecord> {
    vec![
        record("o1", 1, "11"),
        record("o2", 2, "12"),
        record("o3", 3, "13"),
        record("o4", 4, "14"),
        record("o5", 5, "15"),
    ]
}

fn read_target(path: &Path) -> Option<Vec<MigrationRecord>> {
    let text = fs::read_to_string(path).ok()?;
    serde_json::from_str(&text).ok()
}

#[test]
fn batch_pause_resume_reopen_idempotent_replay_and_target_commit() {
    let (old_dir, new_dir, old, new) = snapshots();
    let root = temp_dir("resume");
    let input = records();
    let baseline = execute_migration(&old, &new, &actions(), &input).expect("baseline migration");

    let mut options = MigrationBatchOptions::new(2);
    options.max_batches = Some(1);
    let mut store = FileMigrationBatchStore::open(&root).expect("open store");
    let first = store
        .run(&old, &new, &actions(), &input, &options)
        .expect("first batch");
    assert_eq!(first.status, MigrationBatchStatus::Paused);
    assert_eq!(first.batches_executed, 1);
    assert_eq!(first.resumed_from_batch, 0);
    assert_eq!(first.progress.total_records, 5);
    assert_eq!(first.progress.total_batches, 3);
    assert_eq!(first.progress.completed_batches, 1);
    assert_eq!(first.progress.processed_records, 2);
    assert_eq!(first.progress.staged_record_count, 2);
    assert!(first.outcome.is_none());
    assert!(store.checkpoint().unwrap().is_some());
    assert!(store.target_records().unwrap().is_none());
    assert!(read_target(&root.join(MIGRATION_TARGET_FILE)).is_none());

    // A paused checkpoint requires explicit resume/rollback; run cannot clobber it.
    let err = store
        .run(&old, &new, &actions(), &input, &options)
        .expect_err("paused checkpoint blocks run");
    assert_eq!(err.code, "semantic_migration_checkpoint");
    assert_eq!(store.checkpoint().unwrap().unwrap().completed_batches, 1);

    // Reopen the store (simulated process restart) and resume one more batch.
    drop(store);
    let mut store = FileMigrationBatchStore::open(&root).expect("reopen");
    let second = store
        .resume(&old, &new, &actions(), &input, &options)
        .expect("second batch");
    assert_eq!(second.status, MigrationBatchStatus::Paused);
    assert_eq!(second.resumed_from_batch, 1);
    assert_eq!(second.batches_executed, 1);
    assert_eq!(second.progress.completed_batches, 2);
    assert_eq!(second.progress.processed_records, 4);

    let mut full = MigrationBatchOptions::new(2);
    full.max_batches = None;
    let completed = store
        .resume(&old, &new, &actions(), &input, &full)
        .expect("final batch");
    assert_eq!(completed.status, MigrationBatchStatus::Completed);
    assert_eq!(completed.resumed_from_batch, 2);
    assert_eq!(completed.batches_executed, 1);
    let outcome = completed.outcome.expect("completed outcome");
    assert_eq!(outcome, baseline);
    assert_eq!(store.target_records().unwrap().unwrap(), baseline.records);
    assert_eq!(
        read_target(&root.join(MIGRATION_TARGET_FILE)).unwrap(),
        baseline.records
    );
    let checkpoint = store.checkpoint().unwrap().unwrap();
    assert_eq!(checkpoint.status, MigrationBatchStatus::Completed);
    assert_eq!(checkpoint.completed_batches, 3);
    assert_eq!(checkpoint.staged_digest, baseline.receipt.output_digest);

    // Idempotent replay of a completed checkpoint: no new batches, same result.
    let replay = store
        .resume(&old, &new, &actions(), &input, &full)
        .expect("idempotent resume");
    assert_eq!(replay.status, MigrationBatchStatus::Completed);
    assert_eq!(replay.batches_executed, 0);
    assert_eq!(replay.resumed_from_batch, 3);
    assert_eq!(replay.outcome.as_ref().unwrap(), &baseline);
    let replay_run = store
        .run(&old, &new, &actions(), &input, &full)
        .expect("idempotent run");
    assert_eq!(replay_run.batches_executed, 0);
    assert_eq!(replay_run.outcome.as_ref().unwrap(), &baseline);

    let audit = store.audit_log().unwrap();
    let actions_seen: Vec<&str> = audit.iter().map(|event| event.action.as_str()).collect();
    for expected in [
        "started",
        "batch_completed",
        "paused",
        "completed",
        "replayed",
    ] {
        assert!(
            actions_seen.contains(&expected),
            "missing audit action {expected}: {actions_seen:?}"
        );
    }
    let err = store
        .rollback()
        .expect_err("completed migration cannot rollback");
    assert_eq!(err.code, "semantic_migration_checkpoint");
    let _ = (old_dir, new_dir);
}

#[test]
fn checkpoint_identity_conflicts_explicit_rollback_and_lock_fail_closed() {
    let (old_dir, new_dir, old, new) = snapshots();
    let root = temp_dir("conflict");
    let input = records();
    let seed = vec![record("seed", 99, "7")];
    fs::write(
        root.join(MIGRATION_TARGET_FILE),
        serde_json::to_vec(&seed).unwrap(),
    )
    .unwrap();

    // Live lock fails closed without altering state.
    fs::write(root.join(MIGRATION_LOCK_FILE), "1").unwrap();
    let mut store = FileMigrationBatchStore::open(&root).expect("open");
    let err = store
        .resume(
            &old,
            &new,
            &actions(),
            &input,
            &MigrationBatchOptions::new(2),
        )
        .expect_err("live lock");
    assert_eq!(err.code, "semantic_migration_locked");
    fs::remove_file(root.join(MIGRATION_LOCK_FILE)).unwrap();

    let mut options = MigrationBatchOptions::new(2);
    options.max_batches = Some(1);
    let paused = store
        .run(&old, &new, &actions(), &input, &options)
        .expect("pause");
    assert_eq!(paused.status, MigrationBatchStatus::Paused);
    let checkpoint_before = store.checkpoint().unwrap().unwrap();

    // Batch size, input and actions identity mismatches fail closed and leave
    // the paused checkpoint intact.
    let err = store
        .resume(
            &old,
            &new,
            &actions(),
            &input,
            &MigrationBatchOptions::new(3),
        )
        .expect_err("batch size mismatch");
    assert_eq!(err.code, "semantic_migration_checkpoint");
    let mut changed_input = input.clone();
    changed_input[0]
        .fields
        .insert("amount".to_string(), json!("99"));
    let err = store
        .resume(&old, &new, &actions(), &changed_input, &options)
        .expect_err("input mismatch");
    assert_eq!(err.code, "semantic_migration_checkpoint");
    let mut changed_actions = actions();
    changed_actions[2].expression = Some(expression(json!({ "op": "literal", "value": 7 })));
    let err = store
        .resume(&old, &new, &changed_actions, &input, &options)
        .expect_err("actions mismatch");
    assert_eq!(err.code, "semantic_migration_checkpoint");
    assert_eq!(store.checkpoint().unwrap().unwrap(), checkpoint_before);

    // Explicit rollback discards staged progress and leaves the target intact.
    let rolled = store
        .rollback()
        .expect("rollback")
        .expect("checkpoint present");
    assert_eq!(rolled.status, MigrationBatchStatus::RolledBack);
    assert_eq!(rolled.completed_batches, 1);
    assert!(store.checkpoint().unwrap().is_none());
    assert!(!root.join(MIGRATION_CHECKPOINT_FILE).exists());
    assert_eq!(store.target_records().unwrap().unwrap(), seed);
    assert_eq!(store.rollback().unwrap(), None);
    let err = store
        .resume(&old, &new, &actions(), &input, &options)
        .expect_err("no checkpoint");
    assert_eq!(err.code, "semantic_migration_checkpoint");
    let audit = store.audit_log().unwrap();
    assert_eq!(audit.last().unwrap().action, "rollback");
    assert!(audit.iter().any(|event| event.action == "rollback"));

    // Fresh run after rollback replaces the target atomically on completion.
    let mut full = MigrationBatchOptions::new(2);
    full.max_batches = None;
    let completed = store
        .run(&old, &new, &actions(), &input, &full)
        .expect("fresh run after rollback");
    assert_eq!(completed.status, MigrationBatchStatus::Completed);
    assert_eq!(
        store.target_records().unwrap().unwrap(),
        completed.outcome.unwrap().records
    );
    let _ = (old_dir, new_dir);
}

#[test]
fn failure_pause_and_failure_rollback_orchestration() {
    let (old_dir, new_dir, old, new) = snapshots();
    let bad_input = vec![record("o1", 1, "12"), record("o2", 2, "not-a-number")];

    // Failure policy Pause keeps completed batch 1 and marks checkpoint Failed.
    let pause_root = temp_dir("fail_pause");
    let mut store = FileMigrationBatchStore::open(&pause_root).expect("open pause");
    let mut pause_options = MigrationBatchOptions::new(1);
    pause_options.failure_policy = MigrationFailurePolicy::Pause;
    pause_options.max_batches = None;
    let err = store
        .run(&old, &new, &actions(), &bad_input, &pause_options)
        .expect_err("cast failure in batch 2");
    assert_eq!(err.code, "semantic_migration_expr");
    let checkpoint = store
        .checkpoint()
        .unwrap()
        .expect("failed checkpoint retained");
    assert_eq!(checkpoint.status, MigrationBatchStatus::Failed);
    assert_eq!(checkpoint.completed_batches, 1);
    assert_eq!(checkpoint.processed_records, 1);
    assert_eq!(checkpoint.staged_record_count, 1);
    assert!(checkpoint.failure.unwrap().contains("not-a-number"));
    assert!(store.target_records().unwrap().is_none());
    let audit = store.audit_log().unwrap();
    let failed_index = audit
        .iter()
        .position(|event| event.action == "failed")
        .expect("failed audit");
    assert!(audit[..failed_index]
        .iter()
        .any(|event| event.action == "batch_completed" && event.batch_index == Some(0)));

    // Resume retries the failed batch without redoing completed batch 1.
    let err = store
        .resume(&old, &new, &actions(), &bad_input, &pause_options)
        .expect_err("resume still fails batch 2");
    assert_eq!(err.code, "semantic_migration_expr");
    assert_eq!(store.checkpoint().unwrap().unwrap().completed_batches, 1);
    let rolled = store.rollback().unwrap().unwrap();
    assert_eq!(rolled.status, MigrationBatchStatus::RolledBack);
    assert!(store.checkpoint().unwrap().is_none());
    assert!(store.target_records().unwrap().is_none());

    // Failure policy Rollback discards staged progress immediately and leaves
    // any pre-existing committed target untouched.
    let rollback_root = temp_dir("fail_rollback");
    let seed = vec![record("seed", 7, "7")];
    fs::write(
        rollback_root.join(MIGRATION_TARGET_FILE),
        serde_json::to_vec(&seed).unwrap(),
    )
    .unwrap();
    let mut store = FileMigrationBatchStore::open(&rollback_root).expect("open rollback");
    let mut rollback_options = MigrationBatchOptions::new(1);
    rollback_options.failure_policy = MigrationFailurePolicy::Rollback;
    let err = store
        .run(&old, &new, &actions(), &bad_input, &rollback_options)
        .expect_err("rollback policy failure");
    assert_eq!(err.code, "semantic_migration_expr");
    assert!(store.checkpoint().unwrap().is_none());
    assert!(!rollback_root.join(MIGRATION_CHECKPOINT_FILE).exists());
    assert_eq!(store.target_records().unwrap().unwrap(), seed);
    let audit = store.audit_log().unwrap();
    let actions_seen: Vec<&str> = audit.iter().map(|event| event.action.as_str()).collect();
    let failed_pos = actions_seen
        .iter()
        .position(|action| *action == "failed")
        .unwrap();
    let rollback_pos = actions_seen
        .iter()
        .rposition(|action| *action == "rollback")
        .unwrap();
    assert!(failed_pos < rollback_pos);
    assert_eq!(audit[rollback_pos].status, "rolled_back");

    // Corrected input succeeds from scratch after rollback.
    let good_input = vec![record("o1", 1, "12"), record("o2", 2, "3")];
    let completed = store
        .run(&old, &new, &actions(), &good_input, &rollback_options)
        .expect("corrected run");
    assert_eq!(completed.status, MigrationBatchStatus::Completed);
    assert_eq!(completed.outcome.unwrap().receipt.record_count, 2);
    let _ = (old_dir, new_dir);
}
