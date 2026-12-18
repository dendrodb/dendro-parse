//! Async import/export jobs: snapshot-bound mapping/validation, sharding and
//! resume, failure pause/rollback policies, cancellation, lock conflict,
//! crash recovery, idempotent replay, audit persistence and export wrapping.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use dendro_ir::channel::Dialect;
use dendro_aef::import_export_job::{
    async_job_spec_hash, AsyncJobFailurePolicy, AsyncJobKind, AsyncJobSpec, AsyncJobStatus,
    ImportFieldMapping, ImportFormat,
};
use dendro_aef::semantic::{MaterializationFormat, MaterializationTarget, SemanticCatalogSnapshot};
use dendro_semantic::{
    compile_directory, plan_materialization, AsyncJobRunOptions, FileAsyncJobStore,
    ImportBatchSink, ImportRecord, MaterializationRequest, MemoryImportSink, SemanticError,
    SemanticResult, ASYNC_JOB_CHECKPOINT_FILE, ASYNC_JOB_LOCK_FILE,
};
use serde_json::{json, Value as Json};

fn temp_dir(name: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "dendro_semantic_import_export_{name}_{}_{nanos}",
        std::process::id()
    ));
    fs::create_dir_all(&dir).expect("temp dir");
    dir
}

const MODEL: &str = r#"
apiVersion: dendro.semantic/v1
kind: Entity
id: sales.order
versioning: latest
keys: [{ fields: [id], primary: true }]
fields:
  - { id: id, type: integer, nullable: false, writable: false }
  - { id: tenant_id, type: integer, nullable: false, writable: false }
  - { id: order_no, type: string(32), nullable: false, writable: false }
  - { id: status, type: string(16), nullable: false, writable: false, constraints: [{ kind: enum, values: [open, closed] }] }
  - { id: amount, type: "decimal(18,2)", nullable: true, writable: false, sensitive: true }
  - { id: qty, type: integer, nullable: true, writable: false, constraints: [{ kind: range, min: 1, max: 100 }] }
---
apiVersion: dendro.semantic/v1
kind: Binding
id: b.order
target: entity:sales.order
relation: orders
fields:
  id: id
  tenant_id: tenant_id
  order_no: order_number
  status: status
  amount: amount
  qty: qty
---
apiVersion: dendro.semantic/v1
kind: Policy
id: allow.amount.read
resource: entity:sales.order
fields: [entity:sales.order#amount]
actions: [read]
effect: allow
roles: [finance]
mask: { kind: redact, replacement: "***" }
---
apiVersion: dendro.semantic/v1
kind: Policy
id: allow.amount.write
resource: entity:sales.order
fields: [entity:sales.order#amount]
actions: [write]
effect: allow
roles: [finance]
---
apiVersion: dendro.semantic/v1
kind: Policy
id: row.tenant.read
resource: entity:sales.order
actions: [read]
effect: allow
roles: [clerk, finance]
condition:
  op: eq
  args:
    - { op: field, ref: "entity:sales.order#tenant_id" }
    - { op: literal, value: 42 }
---
apiVersion: dendro.semantic/v1
kind: Policy
id: row.tenant.write
resource: entity:sales.order
actions: [write]
effect: allow
roles: [clerk, finance]
condition:
  op: eq
  args:
    - { op: field, ref: "entity:sales.order#tenant_id" }
    - { op: literal, value: 42 }
"#;

fn fixture(name: &str) -> (PathBuf, SemanticCatalogSnapshot) {
    let dir = temp_dir(name);
    fs::write(dir.join("model.yaml"), MODEL).expect("write model");
    let snapshot = compile_directory(&dir, "default").expect("compile model");
    (dir, snapshot)
}

fn standard_mappings() -> Vec<ImportFieldMapping> {
    vec![
        ImportFieldMapping::new("id", "id").required(),
        ImportFieldMapping::new("tenant", "tenant_id"),
        ImportFieldMapping::new("order_no", "order_no"),
        ImportFieldMapping::new("status", "status"),
        ImportFieldMapping::new("amount", "amount"),
        ImportFieldMapping::new("qty", "qty"),
    ]
}

fn import_spec(
    snapshot: &SemanticCatalogSnapshot,
    job_id: &str,
    path: &Path,
    format: ImportFormat,
    batch_size: usize,
) -> AsyncJobSpec {
    AsyncJobSpec::new(
        job_id,
        AsyncJobKind::Import,
        snapshot.snapshot_id.clone(),
        snapshot.content_hash.clone(),
        "entity:sales.order",
        batch_size,
    )
    .with_source_path(path.to_string_lossy().into_owned())
    .with_import_format(format)
    .with_mappings(standard_mappings())
    .with_roles(["clerk", "finance"])
}

fn source_rows() -> Json {
    json!([
        { "id": 1, "tenant": 42, "order_no": "SO-1", "status": "open", "amount": 10.5, "qty": 1 },
        { "id": 2, "tenant": 42, "order_no": "SO-2", "status": "closed", "amount": 20.25, "qty": 2 },
        { "id": 3, "tenant": 42, "order_no": "SO-3", "status": "open", "qty": 100 },
        { "id": 4, "tenant": 42, "order_no": "SO-4", "status": "open", "amount": 1.0 },
        { "id": 5, "tenant": 42, "order_no": "SO-5", "status": "closed", "amount": 99.99, "qty": 5 }
    ])
}

struct FailingSink {
    inner: MemoryImportSink,
    fail_batch: Option<usize>,
    rollback_calls: usize,
}

impl FailingSink {
    fn new(fail_batch: Option<usize>) -> Self {
        Self {
            inner: MemoryImportSink::new(),
            fail_batch,
            rollback_calls: 0,
        }
    }

    fn records(&self, job_id: &str) -> &[ImportRecord] {
        self.inner.records(job_id)
    }
}

impl ImportBatchSink for FailingSink {
    fn apply_batch(
        &mut self,
        job_id: &str,
        batch_index: usize,
        records: &[ImportRecord],
    ) -> SemanticResult<()> {
        if self.fail_batch == Some(batch_index) {
            return Err(SemanticError::new(
                "semantic_import_sink",
                format!("injected failure on batch {batch_index}"),
            ));
        }
        self.inner.apply_batch(job_id, batch_index, records)
    }

    fn rollback(&mut self, job_id: &str) -> SemanticResult<()> {
        self.rollback_calls += 1;
        self.inner.rollback(job_id)
    }
}

#[test]
fn import_job_batches_resume_replay_and_explicit_rollback() {
    let (dir, snapshot) = fixture("import_resume");
    let source = dir.join("orders.json");
    fs::write(&source, serde_json::to_vec(&source_rows()).unwrap()).unwrap();
    let spec = import_spec(&snapshot, "job-import-1", &source, ImportFormat::Json, 2);
    let spec_hash = async_job_spec_hash(&spec);
    let store_dir = dir.join("job-store");
    let mut store = FileAsyncJobStore::open(&store_dir).expect("open store");
    let mut sink = MemoryImportSink::new();

    // First invocation executes one shard then pauses.
    let first = store
        .run_import(
            &snapshot,
            &spec,
            &mut sink,
            &AsyncJobRunOptions::new().with_max_batches(1),
        )
        .expect("first import shard");
    assert_eq!(first.status, AsyncJobStatus::Paused);
    assert_eq!(first.batches_executed, 1);
    assert_eq!(first.resumed_from_batch, 0);
    assert_eq!(first.processed_records, 2);
    assert_eq!(first.total_records, 5);
    assert!(!first.replayed);
    assert_eq!(sink.record_count("job-import-1"), 2);
    assert_eq!(sink.records("job-import-1")[0].record_key, "1");
    assert_eq!(
        sink.records("job-import-1")[0].fields.get("tenant_id"),
        Some(&json!(42))
    );
    let progress = store.progress().unwrap().unwrap();
    assert_eq!(progress.status, AsyncJobStatus::Paused);
    assert_eq!(progress.total_batches, 3);
    assert_eq!(progress.completed_batches, 1);
    assert_eq!(progress.processed_records, 2);

    // Reopen the store; paused checkpoint persists and run without resume fails closed.
    drop(store);
    let mut store = FileAsyncJobStore::open(&store_dir).expect("reopen store");
    assert_eq!(
        store.progress().unwrap().unwrap().status,
        AsyncJobStatus::Paused
    );
    let error = store
        .run_import(&snapshot, &spec, &mut sink, &AsyncJobRunOptions::new())
        .expect_err("run on paused checkpoint requires resume");
    assert_eq!(error.code, "semantic_async_job_checkpoint", "{error}");

    // Source mutation between shards must fail closed instead of mixing inputs.
    let original = fs::read(&source).unwrap();
    fs::write(&source, b"[]").unwrap();
    let error = store
        .resume_import(&snapshot, &spec, &mut sink, &AsyncJobRunOptions::new())
        .expect_err("changed source rejected");
    assert_eq!(error.code, "semantic_async_job_checkpoint", "{error}");
    assert!(error.message.contains("source changed"), "{error}");
    fs::write(&source, &original).unwrap();

    let second = store
        .resume_import(
            &snapshot,
            &spec,
            &mut sink,
            &AsyncJobRunOptions::new().with_max_batches(1),
        )
        .expect("second import shard");
    assert_eq!(second.status, AsyncJobStatus::Paused);
    assert_eq!(second.resumed_from_batch, 1);
    assert_eq!(second.processed_records, 4);
    assert_eq!(sink.record_count("job-import-1"), 4);

    let completed = store
        .resume_import(&snapshot, &spec, &mut sink, &AsyncJobRunOptions::new())
        .expect("final import shard");
    assert_eq!(completed.status, AsyncJobStatus::Completed);
    assert_eq!(completed.resumed_from_batch, 2);
    assert_eq!(completed.processed_records, 5);
    assert_eq!(completed.total_records, 5);
    assert!(completed.output_digest.is_some());
    assert_eq!(sink.record_count("job-import-1"), 5);
    assert_eq!(
        sink.records("job-import-1")
            .iter()
            .map(|record| record.record_key.as_str())
            .collect::<Vec<_>>(),
        vec!["1", "2", "3", "4", "5"]
    );

    // Completed job replay is idempotent and does not reapply records.
    let replay = store
        .run_import(&snapshot, &spec, &mut sink, &AsyncJobRunOptions::new())
        .expect("idempotent replay");
    assert_eq!(replay.status, AsyncJobStatus::Completed);
    assert!(replay.replayed);
    assert_eq!(replay.batches_executed, 0);
    assert_eq!(sink.record_count("job-import-1"), 5);
    let audit = store.audit_log().unwrap();
    let actions: Vec<&str> = audit.iter().map(|event| event.action.as_str()).collect();
    assert!(actions.contains(&"queued"), "{actions:?}");
    assert!(actions.contains(&"started"), "{actions:?}");
    assert!(actions.contains(&"batch_completed"), "{actions:?}");
    assert!(actions.contains(&"paused"), "{actions:?}");
    assert!(actions.contains(&"resumed"), "{actions:?}");
    assert!(actions.contains(&"completed"), "{actions:?}");
    assert!(actions.contains(&"replayed"), "{actions:?}");

    // Explicit rollback after completion invokes the sink rollback and keeps
    // the terminal checkpoint/audit; further operations fail closed.
    let rolled = store
        .rollback_import(&mut sink, "job-import-1", &spec_hash)
        .expect("explicit rollback");
    assert_eq!(rolled.status, AsyncJobStatus::RolledBack);
    assert!(rolled.rolled_back);
    assert_eq!(sink.record_count("job-import-1"), 0);
    assert_eq!(
        store.progress().unwrap().unwrap().status,
        AsyncJobStatus::RolledBack
    );
    assert!(store.audit_log().unwrap().iter().any(|event| event.action == "rolled_back"));
    let error = store
        .run_import(&snapshot, &spec, &mut sink, &AsyncJobRunOptions::new())
        .expect_err("rolled back job is terminal");
    assert_eq!(error.code, "semantic_async_job_checkpoint", "{error}");
    let error = store
        .rollback_import(&mut sink, "job-import-1", &spec_hash)
        .expect_err("already rolled back");
    assert_eq!(error.code, "semantic_async_job_checkpoint", "{error}");
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn import_job_csv_ndjson_formats_and_validation_policies() {
    let (dir, snapshot) = fixture("formats");
    let mut store = FileAsyncJobStore::open(dir.join("store")).unwrap();
    let mut sink = MemoryImportSink::new();

    // CSV: RFC 4180 quoting, header mappings, type coercion and enum/range constraints.
    let csv_path = dir.join("orders.csv");
    fs::write(
        &csv_path,
        "id,tenant,order_no,status,amount,qty\n1,42,\"SO,1\",open,10.50,1\n2,42,SO-2,closed,,2\n",
    )
    .unwrap();
    let csv_spec = import_spec(
        &snapshot,
        "job-csv",
        &csv_path,
        ImportFormat::Csv,
        1,
    );
    let receipt = store
        .run_import(&snapshot, &csv_spec, &mut sink, &AsyncJobRunOptions::new())
        .expect("CSV import");
    assert_eq!(receipt.status, AsyncJobStatus::Completed);
    let records = sink.records("job-csv");
    assert_eq!(records.len(), 2);
    assert_eq!(records[0].fields.get("order_no"), Some(&json!("SO,1")));
    assert_eq!(records[0].fields.get("id"), Some(&json!(1)));
    assert_eq!(records[0].fields.get("amount"), Some(&json!(10.5)));
    assert_eq!(records[1].fields.get("amount"), Some(&Json::Null));
    let _ = fs::remove_dir_all(dir.join("store"));

    // NDJSON format in a fresh store.
    let ndjson_path = dir.join("orders.ndjson");
    fs::write(
        &ndjson_path,
        "{\"id\":1,\"tenant\":42,\"order_no\":\"SO-1\",\"status\":\"open\",\"qty\":1}\n\n{\"id\":2,\"tenant\":42,\"order_no\":\"SO-2\",\"status\":\"closed\"}\n",
    )
    .unwrap();
    let mut store2 = FileAsyncJobStore::open(dir.join("store2")).unwrap();
    let ndjson_spec = import_spec(
        &snapshot,
        "job-ndjson",
        &ndjson_path,
        ImportFormat::Ndjson,
        10,
    );
    let receipt = store2
        .run_import(&snapshot, &ndjson_spec, &mut sink, &AsyncJobRunOptions::new())
        .expect("NDJSON import");
    assert_eq!(receipt.status, AsyncJobStatus::Completed);
    assert_eq!(sink.record_count("job-ndjson"), 2);

    // Mapping/validation/policy failures fail closed before any checkpoint is created.
    let bad = dir.join("bad.json");
    let invalid_cases = [
        (
            "unknown source column",
            json!([{ "id": 1, "tenant": 42, "order_no": "SO-1", "status": "open", "bogus": 1 }]),
            "semantic_import_mapping",
            "unmapped source column",
        ),
        (
            "missing required source mapping",
            json!([{ "tenant": 42, "order_no": "SO-1", "status": "open" }]),
            "semantic_import_mapping",
            "required source column `id`",
        ),
        (
            "missing required field",
            json!([{ "id": 1, "tenant": 42, "status": "open" }]),
            "semantic_import_validation",
            "required field `order_no`",
        ),
        (
            "wrong type",
            json!([{ "id": "one", "tenant": 42, "order_no": "SO-1", "status": "open" }]),
            "semantic_import_validation",
            "requires an integer",
        ),
        (
            "enum constraint",
            json!([{ "id": 1, "tenant": 42, "order_no": "SO-1", "status": "bogus" }]),
            "semantic_import_validation",
            "constraint",
        ),
        (
            "range constraint",
            json!([{ "id": 1, "tenant": 42, "order_no": "SO-1", "status": "open", "qty": 1000 }]),
            "semantic_import_validation",
            "constraint",
        ),
        (
            "sensitive field denied by write policy",
            json!([{ "id": 1, "tenant": 42, "order_no": "SO-1", "status": "open", "amount": 1.0 }]),
            "semantic_import_policy",
            "denied by write policy",
        ),
        (
            "row write policy denied",
            json!([{ "id": 1, "tenant": 7, "order_no": "SO-1", "status": "open" }]),
            "semantic_import_policy",
            "row denied by write policy",
        ),
        (
            "duplicate primary key",
            json!([
                { "id": 1, "tenant": 42, "order_no": "SO-1", "status": "open" },
                { "id": 1, "tenant": 42, "order_no": "SO-2", "status": "open" }
            ]),
            "semantic_import_validation",
            "repeats record key",
        ),
    ];
    for (name, rows, code, needle) in invalid_cases {
        fs::write(&bad, serde_json::to_vec(&rows).unwrap()).unwrap();
        let mut spec = import_spec(&snapshot, "job-bad", &bad, ImportFormat::Json, 10);
        if name.starts_with("sensitive") {
            spec.roles = vec!["clerk".into()];
        }
        let store_dir = dir.join(format!("bad-{}", name.replace(' ', "-")));
        let mut bad_store = FileAsyncJobStore::open(&store_dir).unwrap();
        let error = bad_store
            .run_import(&snapshot, &spec, &mut sink, &AsyncJobRunOptions::new())
            .expect_err(name);
        assert_eq!(error.code, code, "{name}: {error}");
        assert!(
            error.message.contains(needle),
            "{name}: expected `{needle}` in `{}`",
            error.message
        );
        assert!(bad_store.progress().unwrap().is_none(), "{name}: no checkpoint");
    }

    // Snapshot binding mismatch fails closed.
    let mut wrong_snapshot = snapshot.clone();
    wrong_snapshot.snapshot_id = "snap_other".into();
    fs::write(&bad, serde_json::to_vec(&source_rows()).unwrap()).unwrap();
    let good_spec = import_spec(&snapshot, "job-snap", &bad, ImportFormat::Json, 10);
    let mut snap_store = FileAsyncJobStore::open(dir.join("store-snap")).unwrap();
    let error = snap_store
        .run_import(
            &wrong_snapshot,
            &good_spec,
            &mut sink,
            &AsyncJobRunOptions::new(),
        )
        .expect_err("snapshot mismatch");
    assert_eq!(error.code, "semantic_import", "{error}");
    // Spec snapshot mismatch against supplied snapshot is also rejected.
    let mut wrong_spec = good_spec.clone();
    wrong_spec.content_hash = "other_hash".into();
    let error = snap_store
        .run_import(&snapshot, &wrong_spec, &mut sink, &AsyncJobRunOptions::new())
        .expect_err("spec snapshot mismatch");
    assert_eq!(error.code, "semantic_import", "{error}");
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn import_job_failure_policies_cancel_lock_and_crash_recovery() {
    let (dir, snapshot) = fixture("failure");
    let source = dir.join("orders.json");
    fs::write(&source, serde_json::to_vec(&source_rows()).unwrap()).unwrap();

    // Pause failure policy preserves failed checkpoint; resume retries the failed shard.
    let spec = import_spec(&snapshot, "job-pause", &source, ImportFormat::Json, 2);
    let spec_hash = async_job_spec_hash(&spec);
    let mut store = FileAsyncJobStore::open(dir.join("pause")).unwrap();
    let mut sink = FailingSink::new(Some(1));
    let error = store
        .run_import(&snapshot, &spec, &mut sink, &AsyncJobRunOptions::new())
        .expect_err("batch 1 fails");
    assert_eq!(error.code, "semantic_import_sink", "{error}");
    assert_eq!(sink.records("job-pause").len(), 2);
    let progress = store.progress().unwrap().unwrap();
    assert_eq!(progress.status, AsyncJobStatus::Failed);
    assert!(progress.failure.as_deref().unwrap().contains("injected failure"));
    sink.fail_batch = None;
    let completed = store
        .resume_import(&snapshot, &spec, &mut sink, &AsyncJobRunOptions::new())
        .expect("resume after failure");
    assert_eq!(completed.status, AsyncJobStatus::Completed);
    assert_eq!(completed.resumed_from_batch, 1);
    assert_eq!(completed.processed_records, 5);
    assert_eq!(sink.records("job-pause").len(), 5);

    // Rollback failure policy calls sink.rollback and discards checkpoint.
    let mut rollback_spec = import_spec(&snapshot, "job-rb", &source, ImportFormat::Json, 2);
    rollback_spec.failure_policy = AsyncJobFailurePolicy::Rollback;
    let mut rollback_store = FileAsyncJobStore::open(dir.join("rollback")).unwrap();
    let mut rollback_sink = FailingSink::new(Some(1));
    let error = rollback_store
        .run_import(
            &snapshot,
            &rollback_spec,
            &mut rollback_sink,
            &AsyncJobRunOptions::new(),
        )
        .expect_err("batch 1 fails with rollback policy");
    assert_eq!(error.code, "semantic_import_sink", "{error}");
    assert!(rollback_store.progress().unwrap().is_none());
    assert_eq!(rollback_sink.records("job-rb").len(), 0);
    assert_eq!(rollback_sink.rollback_calls, 1);
    let events = rollback_store.audit_log().unwrap();
    assert!(events.iter().any(|event| event.action == "failed"));
    assert!(events
        .iter()
        .any(|event| event.action == "rollback" && event.status == AsyncJobStatus::RolledBack));

    // Explicit cancellation of a paused job rolls back applied shards.
    let cancel_store_dir = dir.join("cancel");
    let mut cancel_store = FileAsyncJobStore::open(&cancel_store_dir).unwrap();
    let mut cancel_sink = MemoryImportSink::new();
    let paused = cancel_store
        .run_import(
            &snapshot,
            &spec,
            &mut cancel_sink,
            &AsyncJobRunOptions::new().with_max_batches(1),
        )
        .expect("pause before cancel");
    assert_eq!(paused.status, AsyncJobStatus::Paused);
    assert_eq!(cancel_sink.record_count("job-pause"), 2);
    let cancelled = cancel_store
        .cancel_import(&mut cancel_sink, "job-pause", &spec_hash)
        .expect("cancel import");
    assert_eq!(cancelled.status, AsyncJobStatus::Cancelled);
    assert_eq!(cancel_sink.record_count("job-pause"), 0);
    assert_eq!(
        cancel_store.progress().unwrap().unwrap().status,
        AsyncJobStatus::Cancelled
    );
    let error = cancel_store
        .rollback_import(&mut cancel_sink, "job-pause", &spec_hash)
        .expect_err("cancelled job cannot roll back");
    assert_eq!(error.code, "semantic_async_job_checkpoint", "{error}");

    // Lock conflict fails closed; stale/current lock handling is explicit.
    let lock_store_dir = dir.join("lock");
    let lock_store = FileAsyncJobStore::open(&lock_store_dir).unwrap();
    fs::write(
        lock_store_dir.join(ASYNC_JOB_LOCK_FILE),
        std::process::id().to_string(),
    )
    .unwrap();
    let error = lock_store.progress().expect_err("lock held");
    assert_eq!(error.code, "semantic_async_job_locked", "{error}");
    fs::remove_file(lock_store_dir.join(ASYNC_JOB_LOCK_FILE)).unwrap();
    assert!(lock_store.progress().unwrap().is_none());

    // Crash recovery: simulate a persisted Running checkpoint after one shard
    // and resume from it without re-running completed records.
    let crash_dir = dir.join("crash");
    let crash_store_dir = crash_dir.join("store");
    let mut crash_store = FileAsyncJobStore::open(&crash_store_dir).unwrap();
    let mut crash_sink = MemoryImportSink::new();
    crash_store
        .run_import(
            &snapshot,
            &spec,
            &mut crash_sink,
            &AsyncJobRunOptions::new().with_max_batches(1),
        )
        .expect("pause for crash simulation");
    let checkpoint_path = crash_store_dir.join(ASYNC_JOB_CHECKPOINT_FILE);
    let mut checkpoint: Json =
        serde_json::from_slice(&fs::read(&checkpoint_path).unwrap()).unwrap();
    checkpoint["status"] = json!("running");
    fs::write(
        &checkpoint_path,
        serde_json::to_vec_pretty(&checkpoint).unwrap(),
    )
    .unwrap();
    drop(crash_store);
    let mut recovered = FileAsyncJobStore::open(&crash_store_dir).unwrap();
    let completed = recovered
        .resume_import(
            &snapshot,
            &spec,
            &mut crash_sink,
            &AsyncJobRunOptions::new(),
        )
        .expect("resume persisted running checkpoint");
    assert_eq!(completed.status, AsyncJobStatus::Completed);
    assert_eq!(completed.resumed_from_batch, 1);
    assert_eq!(crash_sink.record_count("job-pause"), 5);
    let _ = fs::remove_dir_all(dir);
}

fn export_plan(
    snapshot: &SemanticCatalogSnapshot,
    format: MaterializationFormat,
) -> dendro_aef::semantic::SemanticMaterializationPlan {
    plan_materialization(
        snapshot,
        &MaterializationRequest::export(
            MaterializationTarget::Entity {
                id: "sales.order".into(),
            },
            format,
            Dialect::Pg,
        )
        .with_roles(["clerk", "finance"]),
    )
    .expect("export plan")
}

fn export_rows() -> Vec<BTreeMap<String, Json>> {
    let values = [
        json!({ "id": 1, "tenant_id": 42, "order_no": "SO-1", "status": "open", "amount": 10.5, "qty": 1 }),
        json!({ "id": 2, "tenant_id": 42, "order_no": "SO-2", "status": "closed", "qty": 2 }),
        json!({ "id": 3, "tenant_id": 7, "order_no": "SO-3", "status": "open" }),
    ];
    values
        .into_iter()
        .map(|value| value.as_object().unwrap().clone().into_iter().collect())
        .collect()
}

#[test]
fn export_job_wraps_materialization_plan_replay_rollback_and_failure() {
    let (dir, snapshot) = fixture("export");
    let plan = export_plan(&snapshot, MaterializationFormat::Json);
    let rows = export_rows();

    // Pause failure policy: an untracked output file fails the first run and
    // leaves a failed checkpoint; removing the obstruction lets resume finish.
    let output = dir.join("orders.json");
    fs::write(&output, b"untracked").unwrap();
    let spec = AsyncJobSpec::new(
        "job-export-1",
        AsyncJobKind::Export,
        snapshot.snapshot_id.clone(),
        snapshot.content_hash.clone(),
        "entity:sales.order",
        2,
    )
    .with_output_path(output.to_string_lossy().into_owned())
    .with_materialization_plan(plan.plan_id.clone(), plan.plan_hash.clone());
    let spec_hash = async_job_spec_hash(&spec);
    let mut store = FileAsyncJobStore::open(dir.join("export-store")).unwrap();
    let error = store
        .run_export(
            &spec,
            &snapshot,
            &plan,
            &rows,
            &AsyncJobRunOptions::new(),
        )
        .expect_err("untracked artifact rejected");
    assert_eq!(error.code, "semantic_materialization", "{error}");
    let progress = store.progress().unwrap().unwrap();
    assert_eq!(progress.status, AsyncJobStatus::Failed);
    assert!(progress.failure.as_deref().unwrap().contains("untracked"));
    assert_eq!(progress.total_records, 3);
    assert_eq!(progress.completed_batches, 0);
    drop(store);

    fs::remove_file(&output).unwrap();
    let mut store = FileAsyncJobStore::open(dir.join("export-store")).unwrap();
    let completed = store
        .resume_export(
            &spec,
            &snapshot,
            &plan,
            &rows,
            &AsyncJobRunOptions::new(),
        )
        .expect("resume export");
    assert_eq!(completed.status, AsyncJobStatus::Completed);
    assert_eq!(completed.processed_records, 2);
    assert_eq!(completed.total_records, 3);
    assert_eq!(completed.plan_id.as_deref(), Some(plan.plan_id.as_str()));
    assert_eq!(completed.plan_hash.as_deref(), Some(plan.plan_hash.as_str()));
    assert!(completed.output_digest.is_some());
    assert!(output.exists());
    let exported: Json = serde_json::from_slice(&fs::read(&output).unwrap()).unwrap();
    assert_eq!(exported["plan_hash"], plan.plan_hash);
    assert_eq!(exported["rows"].as_array().unwrap().len(), 2);
    assert_eq!(exported["rows"][0]["amount"], json!("***"));

    // Idempotent replay + changed input rows fail closed.
    let before = fs::read(&output).unwrap();
    let replay = store
        .run_export(
            &spec,
            &snapshot,
            &plan,
            &rows,
            &AsyncJobRunOptions::new(),
        )
        .expect("replay export");
    assert_eq!(replay.status, AsyncJobStatus::Completed);
    assert!(replay.replayed);
    assert_eq!(fs::read(&output).unwrap(), before);
    let changed_rows = rows[..1].to_vec();
    let error = store
        .resume_export(
            &spec,
            &snapshot,
            &plan,
            &changed_rows,
            &AsyncJobRunOptions::new(),
        )
        .expect_err("changed export rows rejected");
    assert_eq!(error.code, "semantic_async_job_checkpoint", "{error}");
    assert!(error.message.contains("rows changed"), "{error}");

    // Plan/spec/snapshot binding checks fail closed.
    let mut wrong_plan = plan.clone();
    wrong_plan.plan_hash = "forged".into();
    let error = store
        .run_export(
            &spec,
            &snapshot,
            &wrong_plan,
            &rows,
            &AsyncJobRunOptions::new(),
        )
        .expect_err("plan mismatch");
    assert!(matches!(error.code, "semantic_materialization" | "semantic_export_job"), "{error}");
    let table_plan = plan_materialization(
        &snapshot,
        &MaterializationRequest::table(
            MaterializationTarget::Entity {
                id: "sales.order".into(),
            },
            "public.orders_export",
            Dialect::Pg,
        )
        .with_roles(["clerk", "finance"]),
    )
    .expect("table plan");
    let table_spec = AsyncJobSpec::new(
        "job-export-table",
        AsyncJobKind::Export,
        snapshot.snapshot_id.clone(),
        snapshot.content_hash.clone(),
        "entity:sales.order",
        2,
    )
    .with_output_path(dir.join("table-output").to_string_lossy().into_owned())
    .with_materialization_plan(table_plan.plan_id.clone(), table_plan.plan_hash.clone());
    let mut table_store = FileAsyncJobStore::open(dir.join("export-table")).unwrap();
    let error = table_store
        .run_export(
            &table_spec,
            &snapshot,
            &table_plan,
            &rows,
            &AsyncJobRunOptions::new(),
        )
        .expect_err("table plan rejected by async export job");
    assert_eq!(error.code, "semantic_export_job", "{error}");
    assert!(error.message.contains("JSON or CSV"), "{error}");

    // Explicit rollback routes through materialization file rollback and keeps
    // terminal job state/audit.
    let rolled = store
        .rollback_export("job-export-1", &spec_hash)
        .expect("rollback export job");
    assert_eq!(rolled.status, AsyncJobStatus::RolledBack);
    assert!(rolled.rolled_back);
    assert!(!output.exists());
    assert_eq!(
        store.progress().unwrap().unwrap().status,
        AsyncJobStatus::RolledBack
    );
    let actions: Vec<String> = store
        .audit_log()
        .unwrap()
        .into_iter()
        .map(|event| event.action)
        .collect();
    assert!(actions.contains(&"failed".to_string()), "{actions:?}");
    assert!(actions.contains(&"resumed".to_string()), "{actions:?}");
    assert!(actions.contains(&"completed".to_string()), "{actions:?}");
    assert!(actions.contains(&"replayed".to_string()), "{actions:?}");
    assert!(actions.contains(&"rolled_back".to_string()), "{actions:?}");
    let error = store
        .run_export(
            &spec,
            &snapshot,
            &plan,
            &rows,
            &AsyncJobRunOptions::new(),
        )
        .expect_err("rolled back export terminal");
    assert_eq!(error.code, "semantic_async_job_checkpoint", "{error}");

    // Failure policy rollback discards checkpoint and does not leave an artifact.
    let output2 = dir.join("orders2.json");
    fs::write(&output2, b"untracked").unwrap();
    let rollback_spec = AsyncJobSpec::new(
        "job-export-2",
        AsyncJobKind::Export,
        snapshot.snapshot_id.clone(),
        snapshot.content_hash.clone(),
        "entity:sales.order",
        2,
    )
    .with_output_path(output2.to_string_lossy().into_owned())
    .with_materialization_plan(plan.plan_id.clone(), plan.plan_hash.clone())
    .with_failure_policy(AsyncJobFailurePolicy::Rollback);
    let mut rollback_store = FileAsyncJobStore::open(dir.join("export-rollback")).unwrap();
    let error = rollback_store
        .run_export(
            &rollback_spec,
            &snapshot,
            &plan,
            &rows,
            &AsyncJobRunOptions::new(),
        )
        .expect_err("rollback policy export failure");
    assert_eq!(error.code, "semantic_materialization", "{error}");
    assert!(rollback_store.progress().unwrap().is_none());
    assert_eq!(fs::read_to_string(&output2).unwrap(), "untracked");
    fs::remove_file(&output2).unwrap();
    let events = rollback_store.audit_log().unwrap();
    assert!(events
        .iter()
        .any(|event| event.action == "rollback" && event.status == AsyncJobStatus::RolledBack));

    // Cancel export is allowed for failed/paused jobs and rejects completed ones.
    let cancel_output = dir.join("orders-cancel.json");
    fs::write(&cancel_output, b"untracked").unwrap();
    let cancel_spec = AsyncJobSpec::new(
        "job-export-cancel",
        AsyncJobKind::Export,
        snapshot.snapshot_id.clone(),
        snapshot.content_hash.clone(),
        "entity:sales.order",
        2,
    )
    .with_output_path(cancel_output.to_string_lossy().into_owned())
    .with_materialization_plan(plan.plan_id.clone(), plan.plan_hash.clone());
    let cancel_spec_hash = async_job_spec_hash(&cancel_spec);
    let mut cancel_store = FileAsyncJobStore::open(dir.join("export-cancel")).unwrap();
    let _ = cancel_store
        .run_export(
            &cancel_spec,
            &snapshot,
            &plan,
            &rows,
            &AsyncJobRunOptions::new(),
        )
        .expect_err("untracked output fails");
    let cancelled = cancel_store
        .cancel_export("job-export-cancel", &cancel_spec_hash)
        .expect("cancel failed export");
    assert_eq!(cancelled.status, AsyncJobStatus::Cancelled);
    assert_eq!(
        cancel_store.progress().unwrap().unwrap().status,
        AsyncJobStatus::Cancelled
    );
    assert!(cancel_store
        .audit_log()
        .unwrap()
        .iter()
        .any(|event| event.action == "cancelled"));
    fs::remove_file(&cancel_output).unwrap();

    // CSV export job also wraps the materialization file exporter.
    let csv_plan = export_plan(&snapshot, MaterializationFormat::Csv);
    let csv_output = dir.join("orders.csv");
    let csv_spec = AsyncJobSpec::new(
        "job-export-csv",
        AsyncJobKind::Export,
        snapshot.snapshot_id.clone(),
        snapshot.content_hash.clone(),
        "entity:sales.order",
        2,
    )
    .with_output_path(csv_output.to_string_lossy().into_owned())
    .with_materialization_plan(csv_plan.plan_id.clone(), csv_plan.plan_hash.clone());
    let mut csv_store = FileAsyncJobStore::open(dir.join("export-csv")).unwrap();
    let csv_receipt = csv_store
        .run_export(
            &csv_spec,
            &snapshot,
            &csv_plan,
            &rows,
            &AsyncJobRunOptions::new(),
        )
        .expect("CSV export job");
    assert_eq!(csv_receipt.status, AsyncJobStatus::Completed);
    assert_eq!(csv_receipt.processed_records, 2);
    let csv = fs::read_to_string(&csv_output).unwrap();
    assert!(csv.contains("__dendro_snapshot_id"), "{csv}");
    assert!(csv.contains(&snapshot.snapshot_id), "{csv}");
    let _ = fs::remove_dir_all(dir);
}
