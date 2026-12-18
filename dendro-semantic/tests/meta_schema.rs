//! Meta-schema version upgrade planning/execution and transactional activation
//! CAS/idempotent retry coverage.

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use dendro_ir::channel::Dialect;
use dendro_aef::semantic::SemanticCatalogSnapshot;
use dendro_semantic::{
    build_publish_plan, check_meta_schema_compatibility, compile_directory, execute_migration,
    plan_meta_schema_upgrade, validate_meta_schema_data, ActivationCasExpectation,
    ActivationRetryOptions, MigrationAction, MigrationActionKind, MigrationRecord, SemanticError,
    SemanticResult, SemanticSqlExecutor, SqlMetaStore, SqlParam, SqlRows, META_SCHEMA_VERSION,
};

fn temp_dir(name: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "dendro_semantic_meta_schema_{name}_{}_{nanos}",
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
  - { id: order_no, type: string(16), nullable: false, writable: false }
---
apiVersion: dendro.semantic/v1
kind: Binding
id: b.order
target: entity:sales.order
relation: orders
fields:
  id: id
  order_no: order_no
"#;

fn compile_model(name: &str, model: &str) -> (PathBuf, SemanticCatalogSnapshot) {
    let dir = temp_dir(name);
    fs::write(dir.join("model.yaml"), model).expect("write model");
    let snapshot = compile_directory(&dir, "default").expect("compile model");
    (dir, snapshot)
}

#[derive(Clone, Default)]
struct SnapshotRow {
    scope: String,
    content_hash: String,
    document: String,
}

#[derive(Clone, Default)]
struct ActiveRow {
    snapshot_id: String,
    epoch: i64,
    activated_at: String,
}

#[derive(Clone, Default)]
struct MockState {
    snapshot_table_exists: bool,
    meta_table_exists: bool,
    snapshots: BTreeMap<String, SnapshotRow>,
    active: BTreeMap<String, ActiveRow>,
    meta_version: Option<u32>,
    meta_updated_at: Option<String>,
}

#[derive(Clone, Default)]
struct MockDb {
    state: MockState,
    tx_stack: Vec<MockState>,
    events: Vec<String>,
    statements: Vec<String>,
    race_on_next_cas: bool,
    race_applied: bool,
    fail_on_sql_contains: Option<String>,
}

impl MockDb {
    fn with_snapshot(snapshot: &SemanticCatalogSnapshot) -> Self {
        let store = SqlMetaStore::new(Dialect::Pg);
        let mut db = Self {
            state: MockState {
                snapshot_table_exists: true,
                meta_table_exists: true,
                meta_version: Some(META_SCHEMA_VERSION),
                ..Default::default()
            },
            ..Default::default()
        };
        let plan =
            build_publish_plan(snapshot, Dialect::Pg, false, 0, "seed").expect("publish plan");
        store.apply_plan(&mut db, &plan).expect("apply publish");
        db
    }

    fn text(params: &[SqlParam], index: usize) -> String {
        match params.get(index) {
            Some(SqlParam::Text(value)) => value.clone(),
            _ => String::new(),
        }
    }

    fn int(params: &[SqlParam], index: usize) -> i64 {
        match params.get(index) {
            Some(SqlParam::Int(value)) => *value,
            _ => 0,
        }
    }
}

impl SemanticSqlExecutor for MockDb {
    fn execute(&mut self, sql: &str, params: &[SqlParam]) -> SemanticResult<u64> {
        self.events.push(format!("execute:{sql}"));
        self.statements.push(sql.to_string());
        if let Some(fragment) = &self.fail_on_sql_contains {
            if sql.contains(fragment) {
                return Err(SemanticError::new(
                    "semantic_store",
                    format!("injected failure for `{fragment}`"),
                ));
            }
        }
        if sql.starts_with("CREATE TABLE") {
            if sql.contains("dendro_semantic_snapshot") {
                self.state.snapshot_table_exists = true;
            }
            if sql.contains("dendro_semantic_meta_schema") {
                self.state.meta_table_exists = true;
            }
            return Ok(0);
        }
        if sql.contains("INSERT INTO dendro_semantic_snapshot") {
            let snapshot_id = Self::text(params, 0);
            self.state.snapshots.insert(
                snapshot_id,
                SnapshotRow {
                    scope: Self::text(params, 1),
                    content_hash: Self::text(params, 2),
                    document: Self::text(params, 5),
                },
            );
            return Ok(1);
        }
        if sql.contains("INSERT INTO dendro_semantic_meta_schema") {
            if !self.state.meta_table_exists {
                return Err(SemanticError::new(
                    "semantic_store",
                    "no such table: dendro_semantic_meta_schema",
                ));
            }
            let version = Self::int(params, 0) as u32;
            self.state.meta_version = Some(version);
            self.state.meta_updated_at = Some(Self::text(params, 1));
            return Ok(1);
        }
        if sql.contains("UPDATE dendro_semantic_active SET snapshot_id") {
            let snapshot_id = Self::text(params, 0);
            let epoch = Self::int(params, 1);
            let activated_at = Self::text(params, 2);
            let scope = Self::text(params, 3);
            let expected = Self::int(params, 4);
            if self.race_on_next_cas && !self.race_applied {
                self.race_applied = true;
                if let Some(active) = self.state.active.get_mut(&scope) {
                    active.snapshot_id = format!("concurrent_{}", active.snapshot_id);
                    active.epoch = expected + 1;
                }
                return Ok(0);
            }
            let Some(active) = self.state.active.get_mut(&scope) else {
                return Ok(0);
            };
            if active.epoch != expected {
                return Ok(0);
            }
            active.snapshot_id = snapshot_id;
            active.epoch = epoch;
            active.activated_at = activated_at;
            return Ok(1);
        }
        if sql.contains("INSERT INTO dendro_semantic_active") {
            let scope = Self::text(params, 0);
            let snapshot_id = Self::text(params, 1);
            let epoch = Self::int(params, 2);
            let activated_at = Self::text(params, 3);
            let upsert = sql.contains("ON CONFLICT") || sql.contains("ON DUPLICATE KEY UPDATE");
            if !upsert && self.state.active.contains_key(&scope) {
                return Err(SemanticError::new(
                    "semantic_store",
                    "UNIQUE constraint failed: dendro_semantic_active.scope",
                ));
            }
            self.state.active.insert(
                scope,
                ActiveRow {
                    snapshot_id,
                    epoch,
                    activated_at,
                },
            );
            return Ok(1);
        }
        Ok(1)
    }

    fn query(&mut self, sql: &str, params: &[SqlParam]) -> SemanticResult<SqlRows> {
        if sql.starts_with("SELECT snapshot_id FROM dendro_semantic_snapshot WHERE 1 = 0") {
            if !self.state.snapshot_table_exists {
                return Err(SemanticError::new(
                    "semantic_store",
                    "no such table: dendro_semantic_snapshot",
                ));
            }
            return Ok(SqlRows::default());
        }
        if sql.contains("SELECT content_hash FROM dendro_semantic_snapshot WHERE snapshot_id") {
            let id = Self::text(params, 0);
            let rows = self
                .state
                .snapshots
                .get(&id)
                .map(|row| vec![vec![Some(row.content_hash.clone())]])
                .unwrap_or_default();
            return Ok(SqlRows {
                columns: vec!["content_hash".into()],
                rows,
            });
        }
        if sql.contains("SELECT snapshot_id, epoch FROM dendro_semantic_active WHERE scope") {
            let scope = Self::text(params, 0);
            let rows = self
                .state
                .active
                .get(&scope)
                .map(|row| {
                    vec![vec![
                        Some(row.snapshot_id.clone()),
                        Some(row.epoch.to_string()),
                    ]]
                })
                .unwrap_or_default();
            return Ok(SqlRows {
                columns: vec!["snapshot_id".into(), "epoch".into()],
                rows,
            });
        }
        if sql.contains("JOIN dendro_semantic_active") && sql.contains("WHERE a.scope") {
            let scope = Self::text(params, 0);
            let rows = self
                .state
                .active
                .get(&scope)
                .and_then(|active| {
                    self.state
                        .snapshots
                        .get(&active.snapshot_id)
                        .map(|snapshot| {
                            vec![vec![
                                Some(active.snapshot_id.clone()),
                                Some(snapshot.content_hash.clone()),
                                Some(snapshot.document.clone()),
                            ]]
                        })
                })
                .unwrap_or_default();
            return Ok(SqlRows {
                columns: vec![
                    "snapshot_id".into(),
                    "content_hash".into(),
                    "document".into(),
                ],
                rows,
            });
        }
        if sql.contains("SELECT snapshot_id, content_hash, document FROM dendro_semantic_snapshot WHERE snapshot_id") {
            let id = Self::text(params, 0);
            let rows = self
                .state
                .snapshots
                .get(&id)
                .map(|row| {
                    vec![vec![
                        Some(id.clone()),
                        Some(row.content_hash.clone()),
                        Some(row.document.clone()),
                    ]]
                })
                .unwrap_or_default();
            return Ok(SqlRows {
                columns: vec!["snapshot_id".into(), "content_hash".into(), "document".into()],
                rows,
            });
        }
        if sql.contains("SELECT schema_version FROM dendro_semantic_meta_schema") {
            if !self.state.meta_table_exists {
                return Err(SemanticError::new(
                    "semantic_store",
                    "no such table: dendro_semantic_meta_schema",
                ));
            }
            let rows = self
                .state
                .meta_version
                .map(|version| vec![vec![Some(version.to_string())]])
                .unwrap_or_default();
            return Ok(SqlRows {
                columns: vec!["schema_version".into()],
                rows,
            });
        }
        if sql.contains(
            "SELECT snapshot_id, scope, content_hash, document FROM dendro_semantic_snapshot",
        ) {
            let mut rows = Vec::new();
            for (id, row) in &self.state.snapshots {
                rows.push(vec![
                    Some(id.clone()),
                    Some(row.scope.clone()),
                    Some(row.content_hash.clone()),
                    Some(row.document.clone()),
                ]);
            }
            return Ok(SqlRows {
                columns: vec![
                    "snapshot_id".into(),
                    "scope".into(),
                    "content_hash".into(),
                    "document".into(),
                ],
                rows,
            });
        }
        if sql.contains("SELECT scope, snapshot_id, epoch FROM dendro_semantic_active") {
            let rows = self
                .state
                .active
                .iter()
                .map(|(scope, row)| {
                    vec![
                        Some(scope.clone()),
                        Some(row.snapshot_id.clone()),
                        Some(row.epoch.to_string()),
                    ]
                })
                .collect();
            return Ok(SqlRows {
                columns: vec!["scope".into(), "snapshot_id".into(), "epoch".into()],
                rows,
            });
        }
        Ok(SqlRows::default())
    }

    fn begin_transaction(&mut self) -> SemanticResult<()> {
        if !self.tx_stack.is_empty() {
            return Err(SemanticError::new(
                "semantic_tx_unsupported",
                "nested transaction unsupported",
            ));
        }
        self.events.push("begin".into());
        self.tx_stack.push(self.state.clone());
        Ok(())
    }

    fn commit_transaction(&mut self) -> SemanticResult<()> {
        self.events.push("commit".into());
        self.tx_stack.clear();
        Ok(())
    }

    fn rollback_transaction(&mut self) -> SemanticResult<()> {
        self.events.push("rollback".into());
        if let Some(state) = self.tx_stack.pop() {
            self.state = state;
        }
        Ok(())
    }
}

#[test]
fn meta_schema_compatibility_and_upgrade_plan_are_deterministic() {
    assert_eq!(META_SCHEMA_VERSION, 2);
    let compatible = check_meta_schema_compatibility(1, 2);
    assert!(compatible.compatible, "{compatible:?}");
    assert!(compatible
        .checks
        .iter()
        .any(|check| check.contains("1 -> 2")));
    let downgrade = check_meta_schema_compatibility(2, 1);
    assert!(!downgrade.compatible);
    assert!(downgrade
        .issues
        .iter()
        .any(|issue| issue.contains("downgrade")));
    let future = check_meta_schema_compatibility(1, 3);
    assert!(!future.compatible);
    assert!(future.issues.iter().any(|issue| issue.contains("newer")));
    let zero = check_meta_schema_compatibility(0, 2);
    assert!(!zero.compatible);

    let plan = plan_meta_schema_upgrade(Dialect::Pg, 1, 2, "2026-12-19T00:00:00Z")
        .expect("plan pg upgrade");
    assert_eq!(plan.from_version, 1);
    assert_eq!(plan.to_version, 2);
    assert_eq!(plan.steps.len(), 1);
    assert_eq!(plan.steps[0].statements.len(), 2);
    assert_eq!(plan.statements.len(), 2);
    assert_eq!(plan.plan_hash.len(), 64);
    assert!(plan.statements[0]
        .sql
        .contains("CREATE TABLE IF NOT EXISTS dendro_semantic_meta_schema"));
    assert!(plan.statements[1]
        .sql
        .contains("INSERT INTO dendro_semantic_meta_schema"));
    assert!(plan.statements[1]
        .sql
        .contains("ON CONFLICT (id) DO UPDATE"));
    assert_eq!(
        plan.statements[1].params,
        vec![
            SqlParam::Int(2),
            SqlParam::Text("2026-12-19T00:00:00Z".into())
        ]
    );
    let same =
        plan_meta_schema_upgrade(Dialect::Pg, 1, 2, "2026-12-19T00:00:00Z").expect("plan again");
    assert_eq!(same, plan);
    let mysql = plan_meta_schema_upgrade(Dialect::Mysql, 1, 2, "t1").expect("mysql plan");
    assert!(mysql.statements[1].sql.contains("ON DUPLICATE KEY UPDATE"));
    let noop = plan_meta_schema_upgrade(Dialect::Pg, 2, 2, "t1").expect("noop plan");
    assert!(noop.steps.is_empty());
    assert!(noop.statements.is_empty());
    assert!(plan_meta_schema_upgrade(Dialect::Pg, 1, 3, "t1").is_err());
    assert!(plan_meta_schema_upgrade(Dialect::Pg, 2, 1, "t1").is_err());
    assert!(plan_meta_schema_upgrade(Dialect::Pg, 1, 2, "").is_err());
}

#[test]
fn meta_schema_upgrade_stamps_fresh_schema_and_is_idempotent_on_retry() {
    let store = SqlMetaStore::new(Dialect::Pg);
    let mut fresh = MockDb::default();
    store
        .ensure_schema(&mut fresh)
        .expect("ensure fresh schema");
    assert_eq!(fresh.state.meta_version, Some(META_SCHEMA_VERSION));
    assert_eq!(store.meta_schema_version(&mut fresh).unwrap(), Some(2));

    // Existing v1 database: ensure_schema creates missing tables but never
    // silently stamps the upgraded version; explicit upgrade is required.
    let mut legacy = MockDb {
        state: MockState {
            snapshot_table_exists: true,
            ..Default::default()
        },
        ..Default::default()
    };
    store
        .ensure_schema(&mut legacy)
        .expect("ensure legacy schema");
    assert_eq!(store.meta_schema_version(&mut legacy).unwrap(), None);
    let receipt = store
        .upgrade_meta_schema_to_current(&mut legacy, "2026-12-19T01:00:00Z")
        .expect("upgrade legacy");
    assert!(receipt.applied && !receipt.replayed);
    assert_eq!(receipt.from_version, 1);
    assert_eq!(receipt.to_version, 2);
    assert_eq!(receipt.statements_executed, 2);
    assert_eq!(legacy.state.meta_version, Some(2));
    assert_eq!(
        legacy.state.meta_updated_at.as_deref(),
        Some("2026-12-19T01:00:00Z")
    );
    assert!(legacy.events.contains(&"begin".to_string()));
    assert!(legacy.events.contains(&"commit".to_string()));

    let replay = store
        .upgrade_meta_schema_to_current(&mut legacy, "2026-12-19T01:05:00Z")
        .expect("replay upgrade");
    assert!(!replay.applied && replay.replayed);
    assert_eq!(replay.statements_executed, 0);
    assert_eq!(replay.from_version, 2);
    assert_eq!(replay.to_version, 2);
    assert_eq!(legacy.state.meta_version, Some(2));
}

#[test]
fn meta_schema_upgrade_validates_data_before_after_and_rolls_back_on_failure() {
    let (_dir, snapshot) = compile_model("upgrade", MODEL);
    let store = SqlMetaStore::new(Dialect::Pg);

    // Valid legacy v1 data upgrades cleanly with pre/post data checks.
    let mut db = MockDb::with_snapshot(&snapshot);
    db.state.meta_version = Some(1);
    db.state.active.insert(
        "default".into(),
        ActiveRow {
            snapshot_id: snapshot.snapshot_id.clone(),
            epoch: 1,
            activated_at: "seed".into(),
        },
    );
    let preflight = validate_meta_schema_data(&mut db).expect("preflight data");
    assert_eq!(preflight.snapshot_count, 1);
    assert_eq!(preflight.active_scope_count, 1);
    let receipt = store
        .upgrade_meta_schema(&mut db, 2, "2026-12-19T02:00:00Z")
        .expect("upgrade valid data");
    assert_eq!(receipt.preflight_snapshots, 1);
    assert_eq!(receipt.postflight_snapshots, 1);
    assert_eq!(receipt.preflight_active_scopes, 1);
    assert_eq!(receipt.postflight_active_scopes, 1);
    assert_eq!(db.state.meta_version, Some(2));

    // Corrupted snapshot document fails preflight before any version change.
    let mut corrupt = MockDb::with_snapshot(&snapshot);
    corrupt.state.meta_version = Some(1);
    corrupt
        .state
        .snapshots
        .get_mut(&snapshot.snapshot_id)
        .expect("snapshot row")
        .document = "{not-json".into();
    let before = corrupt.state.meta_version;
    let err = store
        .upgrade_meta_schema(&mut corrupt, 2, "t-bad")
        .expect_err("corrupt snapshot preflight");
    assert_eq!(err.code, "semantic_meta_schema");
    assert!(err.message.contains("compatible"), "{err}");
    assert_eq!(corrupt.state.meta_version, before);
    assert!(corrupt.events.contains(&"rollback".to_string()));

    // Dangling active pointer also fails preflight.
    let mut dangling = MockDb::with_snapshot(&snapshot);
    dangling.state.meta_version = Some(1);
    dangling.state.active.insert(
        "default".into(),
        ActiveRow {
            snapshot_id: "snap_missing".into(),
            epoch: 1,
            activated_at: "seed".into(),
        },
    );
    let err = store
        .upgrade_meta_schema(&mut dangling, 2, "t-dangling")
        .expect_err("dangling active");
    assert!(err.message.contains("missing snapshot"), "{err}");

    // Executor failure mid-upgrade rolls back the whole transaction.
    let mut failing = MockDb::with_snapshot(&snapshot);
    failing.state.meta_version = Some(1);
    failing.fail_on_sql_contains = Some("INSERT INTO dendro_semantic_meta_schema".into());
    let err = store
        .upgrade_meta_schema(&mut failing, 2, "t-fail")
        .expect_err("injected failure");
    assert!(err.message.contains("injected failure"), "{err}");
    assert_eq!(failing.state.meta_version, Some(1));
    assert!(failing.events.contains(&"rollback".to_string()));

    // Future/unsupported versions reject with semantic_meta_schema.
    let mut future = MockDb::with_snapshot(&snapshot);
    future.state.meta_version = Some(3);
    let err = store
        .upgrade_meta_schema(&mut future, 2, "t-future")
        .expect_err("future schema");
    assert_eq!(err.code, "semantic_meta_schema");
    assert!(err.message.contains("downgrade"), "{err}");
    let _ = fs::remove_dir_all(_dir);
}

#[test]
fn activation_cas_honors_expectation_replay_conflict_and_idempotent_retry() {
    let (dir1, snapshot1) = compile_model("cas1", MODEL);
    let extensible = MODEL
        .replace(
            "versioning: latest",
            "versioning: latest\nextensible: { fields: true }",
        )
        .replace("  order_no: order_no", "  order_no: order_no\n  eco: eco");
    let model2 = format!(
        "{extensible}\n---\napiVersion: dendro.semantic/v1\nkind: Extension\nid: acme.esg\ntarget: entity:sales.order\nfields:\n  - {{ id: eco, type: string(1), nullable: true, writable: false }}\n"
    );
    let (dir2, snapshot2) = compile_model("cas2", &model2);
    let store = SqlMetaStore::new(Dialect::Pg);
    let mut db = MockDb::with_snapshot(&snapshot1);
    // Publish the second snapshot inside a transaction.
    store
        .sync_snapshot(&mut db, &snapshot2, false, "seed2")
        .expect("publish snapshot2");

    let first = store
        .activate_snapshot_cas(
            &mut db,
            "default",
            &snapshot1.snapshot_id,
            ActivationCasExpectation::None,
            "t1",
        )
        .expect("first activation");
    assert!(first.activated && !first.replayed);
    assert_eq!(first.previous_epoch, None);
    assert_eq!(first.epoch, 1);
    assert_eq!(first.attempts, 1);
    assert_eq!(db.state.active["default"].epoch, 1);
    assert_eq!(
        db.state.active["default"].snapshot_id,
        snapshot1.snapshot_id
    );

    // Replaying the active target is idempotent even with a stale expectation.
    let replay = store
        .activate_snapshot_cas(
            &mut db,
            "default",
            &snapshot1.snapshot_id,
            ActivationCasExpectation::Epoch(99),
            "t1-retry",
        )
        .expect("idempotent replay");
    assert!(!replay.activated && replay.replayed);
    assert_eq!(replay.epoch, 1);
    assert_eq!(replay.attempts, 1);
    assert_eq!(db.state.active["default"].epoch, 1);

    // Stale epoch expectation fails closed without mutation.
    let conflict = store
        .activate_snapshot_cas(
            &mut db,
            "default",
            &snapshot2.snapshot_id,
            ActivationCasExpectation::Epoch(99),
            "t2",
        )
        .expect_err("stale epoch");
    assert_eq!(conflict.code, "semantic_activation_conflict");
    assert!(conflict.message.contains("expected 99"), "{conflict}");
    assert_eq!(
        db.state.active["default"].snapshot_id,
        snapshot1.snapshot_id
    );
    assert_eq!(db.state.active["default"].epoch, 1);

    let none_conflict = store
        .activate_snapshot_cas(
            &mut db,
            "default",
            &snapshot2.snapshot_id,
            ActivationCasExpectation::None,
            "t2",
        )
        .expect_err("expect empty scope");
    assert_eq!(none_conflict.code, "semantic_activation_conflict");
    assert_eq!(db.state.active["default"].epoch, 1);

    let second = store
        .activate_snapshot_cas(
            &mut db,
            "default",
            &snapshot2.snapshot_id,
            ActivationCasExpectation::Epoch(1),
            "t2-ok",
        )
        .expect("cas activation");
    assert!(second.activated && !second.replayed);
    assert_eq!(second.previous_epoch, Some(1));
    assert_eq!(second.epoch, 2);
    assert_eq!(
        db.state.active["default"].snapshot_id,
        snapshot2.snapshot_id
    );

    // Concurrent CAS race retries when configured and exhausts when bounded.
    let mut race_db = MockDb::with_snapshot(&snapshot1);
    store
        .activate_snapshot_cas(
            &mut race_db,
            "default",
            &snapshot1.snapshot_id,
            ActivationCasExpectation::None,
            "r1",
        )
        .expect("seed active");
    store
        .sync_snapshot(&mut race_db, &snapshot2, false, "r-seed2")
        .expect("publish snapshot2");

    race_db.race_on_next_cas = true;
    let err = store
        .activate_snapshot_idempotent(
            &mut race_db,
            "default",
            &snapshot2.snapshot_id,
            ActivationCasExpectation::Any,
            "r2",
            ActivationRetryOptions::new(1),
        )
        .expect_err("single attempt conflict");
    assert_eq!(err.code, "semantic_activation_conflict");
    assert_eq!(race_db.state.active["default"].epoch, 1);
    assert_eq!(
        race_db.state.active["default"].snapshot_id,
        snapshot1.snapshot_id
    );

    race_db.race_applied = false;
    race_db.race_on_next_cas = true;
    let retried = store
        .activate_snapshot_idempotent(
            &mut race_db,
            "default",
            &snapshot2.snapshot_id,
            ActivationCasExpectation::Any,
            "r3",
            ActivationRetryOptions::new(3),
        )
        .expect("retry recovers conflict");
    assert!(retried.activated && !retried.replayed);
    assert_eq!(retried.attempts, 2);
    assert_eq!(retried.previous_epoch, Some(1));
    assert_eq!(retried.epoch, 2);
    assert_eq!(
        race_db.state.active["default"].snapshot_id,
        snapshot2.snapshot_id
    );

    // Explicit activation of an already-active target is an idempotent replay.
    let replay_again = store
        .activate_snapshot_idempotent(
            &mut race_db,
            "default",
            &snapshot2.snapshot_id,
            ActivationCasExpectation::Epoch(2),
            "r4",
            ActivationRetryOptions::new(2),
        )
        .expect("idempotent replay");
    assert!(replay_again.replayed && !replay_again.activated);
    assert_eq!(replay_again.attempts, 1);
    assert_eq!(replay_again.epoch, 2);
    let _ = fs::remove_dir_all(dir1);
    let _ = fs::remove_dir_all(dir2);
}

#[test]
fn transactional_sync_and_migration_receipt_enforce_compatibility() {
    let (dir1, old) = compile_model("mig_old", MODEL);
    let breaking_model = r#"
apiVersion: dendro.semantic/v1
kind: Entity
id: sales.order
versioning: pinned
keys: [{ fields: [id], primary: true }]
fields:
  - { id: id, type: integer, nullable: false, writable: false }
  - { id: order_no, type: string(16), nullable: false, writable: false }
---
apiVersion: dendro.semantic/v1
kind: Binding
id: b.order
target: entity:sales.order
relation: orders
fields:
  id: id
  order_no: order_no
"#;
    let (dir2, new) = compile_model("mig_new", breaking_model);
    let store = SqlMetaStore::new(Dialect::Pg);
    let mut db = MockDb::with_snapshot(&old);
    let activated = store
        .activate_snapshot(&mut db, "default", &old.snapshot_id, "t0")
        .expect("activate old");
    assert_eq!(activated.epoch, 1);

    let err = store
        .sync_snapshot(&mut db, &new, true, "t1")
        .expect_err("breaking activation rejected");
    assert_eq!(err.code, "semantic_compat");
    assert_eq!(db.state.active["default"].snapshot_id, old.snapshot_id);
    assert_eq!(db.state.active["default"].epoch, 1);
    assert!(!db.state.snapshots.contains_key(&new.snapshot_id));

    let records = vec![MigrationRecord {
        entity: "entity:sales.order".into(),
        record_key: "r1".into(),
        snapshot_id: None,
        fields: BTreeMap::from([
            ("id".to_string(), serde_json::json!(1)),
            ("order_no".to_string(), serde_json::json!("SO-1")),
        ]),
    }];
    let actions = vec![MigrationAction {
        kind: MigrationActionKind::EstablishVersionBaseline,
        object: "entity:sales.order".into(),
        code: "entity_versioning_changed".into(),
        target_field: None,
        expression: None,
        snapshot_id: None,
        note: None,
    }];
    let migrated = execute_migration(&old, &new, &actions, &records).expect("migration");
    let err = store
        .activate_snapshot_with_migration_cas(
            &mut db,
            "default",
            &new.snapshot_id,
            &migrated.receipt,
            ActivationCasExpectation::Any,
            "t-bad",
        )
        .expect_err("unpublished target");
    assert_eq!(err.code, "semantic_activation");

    store
        .sync_snapshot(&mut db, &new, false, "t2")
        .expect("publish breaking candidate");
    let rejected = store
        .activate_snapshot_cas(
            &mut db,
            "default",
            &new.snapshot_id,
            ActivationCasExpectation::Any,
            "t3",
        )
        .expect_err("without migration receipt");
    assert_eq!(rejected.code, "semantic_compat");
    assert_eq!(db.state.active["default"].snapshot_id, old.snapshot_id);

    let activated_new = store
        .activate_snapshot_with_migration_cas(
            &mut db,
            "default",
            &new.snapshot_id,
            &migrated.receipt,
            ActivationCasExpectation::Epoch(1),
            "t4",
        )
        .expect("activation with receipt");
    assert!(activated_new.activated);
    assert_eq!(activated_new.epoch, 2);
    assert_eq!(db.state.active["default"].snapshot_id, new.snapshot_id);
    let _ = fs::remove_dir_all(dir1);
    let _ = fs::remove_dir_all(dir2);
}
