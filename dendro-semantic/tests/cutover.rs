//! Dual-write / cut-read / rollback cutover orchestration tests.

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use dendro_aef::semantic::{SemanticCatalogSnapshot, SemanticExpr};
use dendro_semantic::{
    compile_directory, execute_migration, CutoverOrchestrator, CutoverStage, CutoverTarget,
    FileCutoverTarget, MemoryCutoverTarget, MigrationAction, MigrationActionKind, MigrationRecord,
};
use serde_json::json;

fn temp_dir(name: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "dendro_semantic_cutover_{name}_{}_{nanos}",
        std::process::id()
    ));
    fs::create_dir_all(&dir).expect("temp dir");
    dir
}

fn record(key: &str, value: i64) -> MigrationRecord {
    let mut fields = BTreeMap::new();
    fields.insert("id".to_string(), json!(value));
    fields.insert("name".to_string(), json!(format!("n-{value}")));
    MigrationRecord {
        entity: "sales.order".to_string(),
        record_key: key.to_string(),
        snapshot_id: Some("snap_source".to_string()),
        fields,
    }
}

fn keys(records: &[MigrationRecord]) -> Vec<(&str, &str)> {
    records
        .iter()
        .map(|record| (record.entity.as_str(), record.record_key.as_str()))
        .collect()
}

#[test]
fn dual_write_cut_read_consistency_gate_and_rollback_routing() {
    let target = MemoryCutoverTarget::with_records([record("a", 1)]).expect("target");
    let source = MemoryCutoverTarget::with_records([record("a", 1)]).expect("source");
    let mut orchestrator = CutoverOrchestrator::new(source, target);
    assert_eq!(orchestrator.stage(), CutoverStage::SourceOnly);
    assert_eq!(
        orchestrator
            .read("sales.order", "a")
            .unwrap()
            .unwrap()
            .fields["id"],
        json!(1)
    );

    // SourceOnly write touches source only.
    orchestrator.write(record("b", 2)).expect("source write");
    assert!(orchestrator.source().record("sales.order", "b").is_some());
    assert!(orchestrator.target().record("sales.order", "b").is_none());

    orchestrator.start_dual_write().expect("start dual write");
    assert_eq!(orchestrator.stage(), CutoverStage::DualWrite);
    let err = orchestrator
        .cut_read()
        .expect_err("source/target divergence blocks cut-read");
    assert_eq!(err.code, "semantic_cutover_inconsistent");
    assert_eq!(orchestrator.stage(), CutoverStage::DualWrite);

    // Replicating the missing record via dual-write makes both sides equal.
    orchestrator
        .write(record("b", 2))
        .expect("dual-write b to both");
    assert_eq!(
        orchestrator.source().record("sales.order", "b"),
        orchestrator.target().record("sales.order", "b")
    );
    orchestrator.cut_read().expect("cut read after consistency");
    assert_eq!(orchestrator.stage(), CutoverStage::CutRead);
    assert_eq!(
        orchestrator
            .read("sales.order", "b")
            .unwrap()
            .unwrap()
            .fields["name"],
        json!("n-2")
    );

    // CutRead writes remain dual-write so rollback is lossless.
    orchestrator.write(record("c", 3)).expect("cut-read write");
    assert!(orchestrator.source().record("sales.order", "c").is_some());
    assert!(orchestrator.target().record("sales.order", "c").is_some());
    orchestrator.rollback().expect("rollback");
    assert_eq!(orchestrator.stage(), CutoverStage::RolledBack);
    assert_eq!(
        orchestrator
            .read("sales.order", "c")
            .unwrap()
            .unwrap()
            .fields["id"],
        json!(3)
    );
    // RolledBack routes writes/deletes to source only.
    orchestrator
        .write(record("d", 4))
        .expect("rolled-back write");
    assert!(orchestrator.source().record("sales.order", "d").is_some());
    assert!(orchestrator.target().record("sales.order", "d").is_none());
    orchestrator
        .delete("sales.order", "c")
        .expect("rolled-back delete");
    assert!(orchestrator.source().record("sales.order", "c").is_none());
    assert!(
        orchestrator.target().record("sales.order", "c").is_some(),
        "target retained after rollback"
    );
    let transitions: Vec<(CutoverStage, CutoverStage)> = orchestrator
        .transitions()
        .iter()
        .map(|transition| (transition.from, transition.to))
        .collect();
    assert_eq!(
        transitions,
        vec![
            (CutoverStage::SourceOnly, CutoverStage::DualWrite),
            (CutoverStage::DualWrite, CutoverStage::CutRead),
            (CutoverStage::CutRead, CutoverStage::RolledBack),
        ]
    );
    let err = orchestrator.rollback().expect_err("cannot rollback twice");
    assert_eq!(err.code, "semantic_cutover_state");
    let _ = target;
}

#[test]
fn finalize_routes_writes_only_to_target_and_rejects_invalid_transitions() {
    let source = MemoryCutoverTarget::new();
    let target = MemoryCutoverTarget::new();
    let mut orchestrator = CutoverOrchestrator::new(source, target);
    let err = orchestrator
        .cut_read()
        .expect_err("cut-read requires dual-write");
    assert_eq!(err.code, "semantic_cutover_state");
    let err = orchestrator
        .finalize()
        .expect_err("finalize requires cut-read");
    assert_eq!(err.code, "semantic_cutover_state");

    orchestrator.start_dual_write().expect("start dual write");
    let err = orchestrator
        .start_dual_write()
        .expect_err("cannot start dual-write twice");
    assert_eq!(err.code, "semantic_cutover_state");
    orchestrator.write(record("a", 1)).expect("dual write a");
    orchestrator.cut_read().expect("cut read");
    orchestrator.finalize().expect("finalize");
    assert_eq!(orchestrator.stage(), CutoverStage::Completed);

    orchestrator.write(record("b", 2)).expect("target write");
    assert!(orchestrator.target().record("sales.order", "b").is_some());
    assert!(orchestrator.source().record("sales.order", "b").is_none());
    assert!(orchestrator.read("sales.order", "b").unwrap().is_some());
    orchestrator
        .delete("sales.order", "a")
        .expect("target delete");
    assert!(orchestrator.target().record("sales.order", "a").is_none());
    assert!(orchestrator.source().record("sales.order", "a").is_some());
    let err = orchestrator
        .rollback()
        .expect_err("cannot rollback completed cutover");
    assert_eq!(err.code, "semantic_cutover_state");
    assert_eq!(
        orchestrator
            .transitions()
            .iter()
            .map(|transition| transition.to)
            .collect::<Vec<_>>(),
        vec![
            CutoverStage::DualWrite,
            CutoverStage::CutRead,
            CutoverStage::Completed
        ]
    );
}

#[test]
fn dual_write_target_failure_compensates_source_and_preserves_stage() {
    let source = MemoryCutoverTarget::with_records([record("a", 1)]).expect("source");
    let mut target = MemoryCutoverTarget::with_records([record("a", 1)]).expect("target");
    target.fail_next_writes(1);
    let mut orchestrator = CutoverOrchestrator::new(source, target);
    orchestrator.start_dual_write().expect("start dual write");
    let err = orchestrator
        .write(record("a", 9))
        .expect_err("target write fails");
    assert_eq!(err.code, "semantic_cutover_target");
    assert_eq!(orchestrator.stage(), CutoverStage::DualWrite);
    // Source update was compensated back to the old value; target unchanged.
    assert_eq!(
        orchestrator
            .source()
            .record("sales.order", "a")
            .unwrap()
            .fields["id"],
        json!(1)
    );
    assert_eq!(
        orchestrator
            .target()
            .record("sales.order", "a")
            .unwrap()
            .fields["id"],
        json!(1)
    );
    assert_eq!(
        orchestrator
            .read("sales.order", "a")
            .unwrap()
            .unwrap()
            .fields["id"],
        json!(1)
    );
    assert_eq!(orchestrator.transitions().len(), 1);

    // A new record failing on target also leaves source absent.
    let source = MemoryCutoverTarget::new();
    let mut target = MemoryCutoverTarget::new();
    target.fail_next_writes(1);
    let mut orchestrator = CutoverOrchestrator::new(source, target);
    orchestrator.start_dual_write().expect("start dual write");
    let err = orchestrator
        .write(record("new", 5))
        .expect_err("new record target write fails");
    assert_eq!(err.code, "semantic_cutover_target");
    assert!(orchestrator.source().record("sales.order", "new").is_none());
    assert!(orchestrator.target().record("sales.order", "new").is_none());
    orchestrator
        .write(record("new", 5))
        .expect("retry succeeds");
    assert!(orchestrator.source().record("sales.order", "new").is_some());
    assert!(orchestrator.target().record("sales.order", "new").is_some());

    // Delete failure restores the source record and leaves both sides intact.
    let source = MemoryCutoverTarget::with_records([record("d", 4)]).expect("source");
    let mut target = MemoryCutoverTarget::with_records([record("d", 4)]).expect("target");
    target.fail_next_deletes(1);
    let mut orchestrator = CutoverOrchestrator::new(source, target);
    orchestrator.start_dual_write().expect("start dual write");
    let err = orchestrator
        .delete("sales.order", "d")
        .expect_err("target delete fails");
    assert_eq!(err.code, "semantic_cutover_target");
    assert!(orchestrator.source().record("sales.order", "d").is_some());
    assert!(orchestrator.target().record("sales.order", "d").is_some());
    orchestrator
        .delete("sales.order", "d")
        .expect("delete retry succeeds");
    assert!(orchestrator.source().record("sales.order", "d").is_none());
    assert!(orchestrator.target().record("sales.order", "d").is_none());
}

fn migration_fixture() -> (
    PathBuf,
    PathBuf,
    SemanticCatalogSnapshot,
    SemanticCatalogSnapshot,
    Vec<MigrationAction>,
    Vec<MigrationRecord>,
) {
    let old_dir = temp_dir("mig_old");
    let new_dir = temp_dir("mig_new");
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
"#,
    )
    .unwrap();
    fs::write(
        new_dir.join("model.yaml"),
        r#"
apiVersion: dendro.semantic/v1
kind: Entity
id: sales.order
versioning: latest
keys: [{ fields: [id], primary: true }]
fields:
  - { id: id, type: integer, nullable: false, writable: false }
  - { id: amount, type: integer, nullable: true, writable: false }
---
apiVersion: dendro.semantic/v1
kind: Binding
id: b.order
target: entity:sales.order
relation: sales.orders
fields: { id: id, amount: amount }
"#,
    )
    .unwrap();
    let old = compile_directory(&old_dir, "default").expect("compile old");
    let new = compile_directory(&new_dir, "default").expect("compile new");
    let actions = vec![MigrationAction {
        kind: MigrationActionKind::UpcastField,
        object: "entity:sales.order#amount".to_string(),
        code: "field_type_changed".to_string(),
        target_field: None,
        expression: Some(SemanticExpr(json!({
            "op": "cast",
            "type": "integer",
            "args": [{ "op": "field", "ref": "entity:sales.order#amount" }]
        }))),
        snapshot_id: None,
        note: None,
    }];
    let records = vec![
        MigrationRecord {
            entity: "entity:sales.order".to_string(),
            record_key: "o1".to_string(),
            snapshot_id: Some(old.snapshot_id.clone()),
            fields: BTreeMap::from([
                ("id".to_string(), json!(1)),
                ("amount".to_string(), json!("11")),
            ]),
        },
        MigrationRecord {
            entity: "entity:sales.order".to_string(),
            record_key: "o2".to_string(),
            snapshot_id: Some(old.snapshot_id.clone()),
            fields: BTreeMap::from([
                ("id".to_string(), json!(2)),
                ("amount".to_string(), json!("12")),
            ]),
        },
    ];
    (old_dir, new_dir, old, new, actions, records)
}

#[test]
fn cut_read_with_migration_compares_transformed_source_against_target() {
    let (old_dir, new_dir, old, new, actions, records) = migration_fixture();
    let migrated = execute_migration(&old, &new, &actions, &records).expect("migrate");
    let source = MemoryCutoverTarget::with_records(records.clone()).expect("source");
    let target = MemoryCutoverTarget::with_records(migrated.records.clone()).expect("target");
    let mut orchestrator = CutoverOrchestrator::new(source, target);
    orchestrator.start_dual_write().expect("start dual write");
    orchestrator
        .cut_read_with_migration(&old, &new, &actions)
        .expect("migration verification cut-read");
    assert_eq!(orchestrator.stage(), CutoverStage::CutRead);
    assert_eq!(
        orchestrator.transitions().last().unwrap().reason.as_deref(),
        Some("migration_verified")
    );
    let routed = orchestrator
        .read("sales.order", "o1")
        .unwrap()
        .expect("target row");
    assert_eq!(routed.fields.get("amount"), Some(&json!(11)));
    assert_eq!(
        routed.snapshot_id.as_deref(),
        Some(old.snapshot_id.as_str())
    );
    let source_row = orchestrator
        .source()
        .read("sales.order", "o1")
        .unwrap()
        .expect("source row");
    assert_eq!(source_row.fields.get("amount"), Some(&json!("11")));

    // Target divergence fails closed and rollback returns to source reads.
    let mut corrupted_target = migrated.records.clone();
    corrupted_target[0]
        .fields
        .insert("amount".to_string(), json!(999));
    let source = MemoryCutoverTarget::with_records(records).expect("source");
    let target = MemoryCutoverTarget::with_records(corrupted_target).expect("target");
    let mut orchestrator = CutoverOrchestrator::new(source, target);
    orchestrator.start_dual_write().expect("start dual write");
    let err = orchestrator
        .cut_read_with_migration(&old, &new, &actions)
        .expect_err("diverged target fails migration consistency");
    assert_eq!(err.code, "semantic_cutover_inconsistent");
    assert_eq!(orchestrator.stage(), CutoverStage::DualWrite);
    orchestrator.rollback().expect("rollback");
    let routed = orchestrator
        .read("sales.order", "o1")
        .unwrap()
        .expect("source row after rollback");
    assert_eq!(routed.fields.get("amount"), Some(&json!("11")));
    let _ = (old_dir, new_dir);
}

#[test]
fn file_cutover_target_persists_atomically_and_participates_in_cutover() {
    let dir = temp_dir("file_target");
    let path = dir.join("target-records.json");
    let target = FileCutoverTarget::open(&path).expect("open target");
    let source = MemoryCutoverTarget::new();
    let mut orchestrator = CutoverOrchestrator::new(source, target);
    orchestrator.start_dual_write().expect("start dual write");
    orchestrator.write(record("a", 1)).expect("file dual write");
    let reopened = FileCutoverTarget::open(&path).expect("reopen target file");
    assert_eq!(reopened.list().unwrap(), vec![record("a", 1)]);
    orchestrator.cut_read().expect("consistent cut read");
    orchestrator.finalize().expect("finalize");
    orchestrator
        .write(record("b", 2))
        .expect("target-only write");
    let reopened = FileCutoverTarget::open(&path).expect("reopen target file");
    assert_eq!(
        keys(&reopened.list().unwrap()),
        vec![("sales.order", "a"), ("sales.order", "b")]
    );
    assert!(orchestrator.source().record("sales.order", "b").is_none());
}
