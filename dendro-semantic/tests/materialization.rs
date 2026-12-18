//! Explicit materialization/export planning, policy/masking, snapshot markers,
//! file executor idempotency/rollback and explicit SQL executor transaction.

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use dendro_ir::channel::Dialect;
use dendro_aef::semantic::{
    MaterializationFormat, MaterializationRefreshPolicy, MaterializationTarget,
    SemanticCatalogSnapshot, MATERIALIZATION_SNAPSHOT_ID_COLUMN,
};
use dendro_semantic::meta_store::{SemanticSqlExecutor, SqlParam, SqlRows};
use dendro_semantic::{
    compile_directory, execute_file_export, execute_materialization_sql, materialization_plan_hash,
    parse_materialization_target, plan_materialization, rollback_file_export,
    validate_materialization_plan, MaterializationRequest, SemanticError,
};
use serde_json::{json, Value};

fn temp_dir(name: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "dendro_semantic_materialization_{name}_{}_{nanos}",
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
  - { id: status, type: string(16), nullable: true, writable: false }
  - { id: amount, type: "decimal(18,2)", nullable: true, writable: false, sensitive: true }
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
---
apiVersion: dendro.semantic/v1
kind: Policy
id: allow.amount.read
resource: entity:sales.order
fields: [entity:sales.order#amount]
actions: [read]
effect: allow
roles: [finance]
mask:
  kind: redact
  replacement: "***"
---
apiVersion: dendro.semantic/v1
kind: Policy
id: row.tenant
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
id: deny.status
resource: entity:sales.order
fields: [entity:sales.order#status]
actions: [read]
effect: deny
roles: [restricted]
---
apiVersion: dendro.semantic/v1
kind: View
id: sales.order.view
target: entity:sales.order
select: ["id", "tenant_id", "order_no", "status", "amount"]
---
apiVersion: dendro.semantic/v1
kind: ExtensionTable
id: acme.esg.audit
label: ESG Audit
fields:
  - { id: id, type: integer, nullable: false, writable: false }
  - { id: note, type: string(64), nullable: true, writable: false }
---
apiVersion: dendro.semantic/v1
kind: Binding
id: b.audit
target: extension_table:acme.esg.audit
relation: order_audit
fields:
  id: audit_id
  note: audit_note
"#;

fn fixture(name: &str) -> (PathBuf, SemanticCatalogSnapshot) {
    let dir = temp_dir(name);
    fs::write(dir.join("model.yaml"), MODEL).expect("write model");
    let snapshot = compile_directory(&dir, "default").expect("compile model");
    (dir, snapshot)
}

fn row(pairs: &[(&str, Value)]) -> BTreeMap<String, Value> {
    pairs
        .iter()
        .map(|(key, value)| ((*key).to_string(), value.clone()))
        .collect()
}

#[test]
fn materialization_plan_resolves_columns_policies_masks_and_hash() {
    let (dir, snapshot) = fixture("plan");
    let request = MaterializationRequest::export(
        MaterializationTarget::Entity {
            id: "sales.order".into(),
        },
        MaterializationFormat::Json,
        Dialect::Pg,
    )
    .with_roles(["clerk", "finance"])
    .with_refresh_policy(MaterializationRefreshPolicy::Snapshot);
    let plan = plan_materialization(&snapshot, &request).expect("plan export");
    validate_materialization_plan(&plan).expect("valid plan");
    assert_eq!(plan.plan_hash, materialization_plan_hash(&plan));
    assert_eq!(plan.plan_id, format!("mat_{}", plan.plan_hash));
    assert_eq!(plan.snapshot_id, snapshot.snapshot_id);
    assert_eq!(plan.content_hash, snapshot.content_hash);
    assert_eq!(plan.format, MaterializationFormat::Json);
    assert_eq!(plan.refresh_policy, MaterializationRefreshPolicy::Snapshot);
    assert_eq!(plan.columns.len(), 5);
    assert_eq!(plan.query.source_object_id, "entity:sales.order");
    assert_eq!(plan.query.source_entity_id.as_deref(), Some("sales.order"));
    assert_eq!(plan.query.fields.len(), plan.columns.len());
    assert_eq!(
        plan.snapshot_marker.snapshot_id_column,
        MATERIALIZATION_SNAPSHOT_ID_COLUMN
    );
    assert_eq!(plan.audit.roles, vec!["clerk", "finance"]);
    assert_eq!(plan.audit.source_relation.as_deref(), Some("orders"));
    assert!(plan.audit.policy_ids.contains(&"row.tenant".to_string()));
    assert!(plan
        .audit
        .policy_ids
        .contains(&"allow.amount.read".to_string()));
    assert_eq!(plan.audit.mask_policy_ids, vec!["allow.amount.read"]);
    assert_eq!(plan.row_policies.len(), 1);
    assert_eq!(plan.row_policies[0].policy_id, "row.tenant");
    let amount = plan
        .columns
        .iter()
        .find(|column| column.field_id == "amount")
        .expect("amount column");
    assert!(amount.sensitive && amount.masked);
    assert_eq!(amount.mask_policy_id.as_deref(), Some("allow.amount.read"));
    assert!(amount.mask.is_some());
    let order_no = plan
        .columns
        .iter()
        .find(|column| column.field_id == "order_no")
        .expect("order_no column");
    assert!(!order_no.masked && order_no.mask.is_none());

    // Sensitive amount requires a matching allow policy.
    let denied_sensitive = MaterializationRequest::export(
        MaterializationTarget::Entity {
            id: "sales.order".into(),
        },
        MaterializationFormat::Json,
        Dialect::Pg,
    )
    .with_roles(["clerk"])
    .with_fields(["id", "amount"]);
    let err = plan_materialization(&snapshot, &denied_sensitive)
        .expect_err("sensitive field denied without finance allow");
    assert_eq!(err.code, "semantic_materialization");
    assert!(err.message.contains("sensitive field `amount`"), "{err}");

    // Explicit deny policy fails closed for matching role.
    let denied_field = MaterializationRequest::export(
        MaterializationTarget::Entity {
            id: "sales.order".into(),
        },
        MaterializationFormat::Json,
        Dialect::Pg,
    )
    .with_roles(["restricted"])
    .with_fields(["status"]);
    let err = plan_materialization(&snapshot, &denied_field).expect_err("deny policy");
    assert!(
        err.message.contains("denied by policy `deny.status`"),
        "{err}"
    );

    // View and field targets.
    let view_plan = plan_materialization(
        &snapshot,
        &MaterializationRequest::table(
            MaterializationTarget::View {
                id: "sales.order.view".into(),
            },
            "public.orders_export",
            Dialect::Pg,
        )
        .with_roles(["clerk", "finance"]),
    )
    .expect("view table plan");
    assert_eq!(view_plan.query.source_object_id, "view:sales.order.view");
    assert_eq!(
        view_plan.physical_relation.as_deref(),
        Some("public.orders_export")
    );
    let field_plan = plan_materialization(
        &snapshot,
        &MaterializationRequest::export(
            MaterializationTarget::Field {
                entity: "sales.order".into(),
                field: "order_no".into(),
            },
            MaterializationFormat::Json,
            Dialect::Pg,
        ),
    )
    .expect("field plan");
    assert_eq!(field_plan.columns.len(), 1);
    assert_eq!(field_plan.columns[0].field_id, "order_no");
    assert_eq!(field_plan.query.source_object_id, "entity:sales.order");
    assert_eq!(field_plan.target.object_id(), "entity:sales.order#order_no");

    // Extension table target uses physical binding and has no semantic policies.
    let table_plan = plan_materialization(
        &snapshot,
        &MaterializationRequest::table(
            MaterializationTarget::ExtensionTable {
                id: "acme.esg.audit".into(),
            },
            "public.audit_export",
            Dialect::Sqlite,
        ),
    )
    .expect("extension table plan");
    assert_eq!(
        table_plan.query.source_object_id,
        "extension_table:acme.esg.audit"
    );
    assert_eq!(table_plan.query.source_entity_id, None);
    assert_eq!(
        table_plan.audit.source_relation.as_deref(),
        Some("order_audit")
    );

    // Target parsing and structural request errors.
    assert_eq!(
        parse_materialization_target("entity:sales.order").unwrap(),
        MaterializationTarget::Entity {
            id: "sales.order".into()
        }
    );
    assert_eq!(
        parse_materialization_target("view:sales.order.view").unwrap(),
        MaterializationTarget::View {
            id: "sales.order.view".into()
        }
    );
    assert_eq!(
        parse_materialization_target("field:sales.order#order_no").unwrap(),
        MaterializationTarget::Field {
            entity: "sales.order".into(),
            field: "order_no".into()
        }
    );
    assert!(parse_materialization_target("entity:sales.order#order_no").is_ok());
    assert!(parse_materialization_target("nonsense").is_err());
    let no_relation = MaterializationRequest::new(
        MaterializationTarget::Entity {
            id: "sales.order".into(),
        },
        MaterializationFormat::Table,
        Dialect::Pg,
    );
    assert!(plan_materialization(&snapshot, &no_relation).is_err());
    let export_with_relation = MaterializationRequest::export(
        MaterializationTarget::Entity {
            id: "sales.order".into(),
        },
        MaterializationFormat::Json,
        Dialect::Pg,
    );
    let mut export_with_relation = export_with_relation;
    export_with_relation.physical_relation = Some("orders_export".into());
    assert!(plan_materialization(&snapshot, &export_with_relation).is_err());
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn file_export_applies_policies_masks_snapshot_markers_idempotency_and_rollback() {
    let (dir, snapshot) = fixture("export");
    let plan = plan_materialization(
        &snapshot,
        &MaterializationRequest::export(
            MaterializationTarget::Entity {
                id: "sales.order".into(),
            },
            MaterializationFormat::Json,
            Dialect::Pg,
        )
        .with_roles(["clerk", "finance"])
        .with_refresh_policy(MaterializationRefreshPolicy::Snapshot),
    )
    .expect("export plan");
    let rows = vec![
        row(&[
            ("id", json!(1)),
            ("tenant_id", json!(42)),
            ("order_no", json!("SO-1")),
            ("status", json!("open")),
            ("amount", json!(123.45)),
        ]),
        row(&[
            ("id", json!(2)),
            ("tenant_id", json!(7)),
            ("order_no", json!("SO-2")),
            ("status", json!("open")),
            ("amount", json!(99.0)),
        ]),
        row(&[
            ("id", json!(3)),
            ("tenant_id", json!(42)),
            ("order_no", json!("SO,3")),
            ("status", json!("closed")),
            ("amount", json!(5.0)),
        ]),
    ];
    let output = dir.join("orders.json");
    let receipt = execute_file_export(&plan, &snapshot, &rows, &output).expect("export");
    assert!(!receipt.replayed);
    assert_eq!(receipt.rows_exported, 2);
    assert_eq!(receipt.plan_hash, plan.plan_hash);
    assert!(receipt.audit_recorded);
    let digest = receipt.output_digest.clone().expect("digest");
    assert_eq!(digest.len(), 64);
    assert!(output.exists());
    assert!(dir.join("orders.json.meta.json").exists());
    let exported: Value = serde_json::from_slice(&fs::read(&output).unwrap()).unwrap();
    assert_eq!(
        exported["format_version"],
        "dendro.materialization.export/v1"
    );
    assert_eq!(exported["snapshot_id"], snapshot.snapshot_id);
    assert_eq!(exported["content_hash"], snapshot.content_hash);
    assert_eq!(exported["plan_hash"], plan.plan_hash);
    let exported_rows = exported["rows"].as_array().unwrap();
    assert_eq!(exported_rows.len(), 2);
    assert_eq!(exported_rows[0]["id"], json!(1));
    assert_eq!(exported_rows[0]["amount"], json!("***"));
    assert_eq!(exported_rows[1]["id"], json!(3));
    assert_eq!(exported_rows[1]["amount"], json!("***"));
    let meta: Value =
        serde_json::from_slice(&fs::read(dir.join("orders.json.meta.json")).unwrap()).unwrap();
    assert_eq!(meta["plan_hash"], plan.plan_hash);
    assert_eq!(meta["rows_exported"], 2);
    assert_eq!(meta["output_digest"], digest);

    // Same plan/snapshot rerun replays without touching the artifact.
    let before = fs::read(&output).unwrap();
    let replay = execute_file_export(&plan, &snapshot, &rows, &output).expect("replay");
    assert!(replay.replayed);
    assert_eq!(replay.rows_exported, 2);
    assert_eq!(fs::read(&output).unwrap(), before);
    let audit = fs::read_to_string(dir.join("orders.json.audit.jsonl")).unwrap();
    assert!(audit.contains("\"action\":\"applied\""), "{audit}");
    assert!(audit.contains("\"action\":\"replayed\""), "{audit}");

    // A different plan backs up the previous export and accepts rollback.
    let second_plan = plan_materialization(
        &snapshot,
        &MaterializationRequest::export(
            MaterializationTarget::Entity {
                id: "sales.order".into(),
            },
            MaterializationFormat::Json,
            Dialect::Pg,
        )
        .with_roles(["clerk"])
        .with_fields(["id", "order_no"]),
    )
    .expect("second plan");
    let second =
        execute_file_export(&second_plan, &snapshot, &rows, &output).expect("second export");
    assert!(!second.replayed);
    assert_eq!(second.rows_exported, 2);
    let second_json: Value = serde_json::from_slice(&fs::read(&output).unwrap()).unwrap();
    assert_eq!(second_json["rows"][0]["order_no"], json!("SO-1"));
    assert!(second_json["rows"][0].get("amount").is_none());

    let rollback = rollback_file_export(&output, &second_plan.plan_hash).expect("rollback");
    assert!(!rollback.removed);
    assert_eq!(
        rollback.restored_plan_hash.as_deref(),
        Some(plan.plan_hash.as_str())
    );
    assert_eq!(
        rollback.restored_snapshot_id.as_deref(),
        Some(snapshot.snapshot_id.as_str())
    );
    let restored: Value = serde_json::from_slice(&fs::read(&output).unwrap()).unwrap();
    assert_eq!(restored["plan_hash"], plan.plan_hash);
    assert_eq!(restored["rows"][0]["amount"], json!("***"));
    let bad_rollback = rollback_file_export(&output, &second_plan.plan_hash)
        .expect_err("stale rollback expectation");
    assert!(
        bad_rollback.message.contains("does not match"),
        "{bad_rollback}"
    );
    let final_rollback =
        rollback_file_export(&output, &plan.plan_hash).expect("rollback initial export");
    assert!(final_rollback.removed);
    assert!(!output.exists());
    assert!(!dir.join("orders.json.meta.json").exists());
    let final_audit = fs::read_to_string(dir.join("orders.json.audit.jsonl")).unwrap();
    assert_eq!(final_audit.matches("\"action\":\"rolled_back\"").count(), 2);

    // CSV export includes snapshot marker columns and RFC 4180 escaping.
    let csv_plan = plan_materialization(
        &snapshot,
        &MaterializationRequest::export(
            MaterializationTarget::Entity {
                id: "sales.order".into(),
            },
            MaterializationFormat::Csv,
            Dialect::Pg,
        )
        .with_roles(["clerk"])
        .with_fields(["id", "order_no"]),
    )
    .expect("csv plan");
    let csv_path = dir.join("orders.csv");
    let csv_receipt =
        execute_file_export(&csv_plan, &snapshot, &rows, &csv_path).expect("csv export");
    assert_eq!(csv_receipt.rows_exported, 2);
    let csv = fs::read_to_string(&csv_path).unwrap();
    let lines: Vec<&str> = csv.lines().collect();
    assert_eq!(lines.len(), 3);
    assert_eq!(
        lines[0],
        "id,order_no,__dendro_snapshot_id,__dendro_content_hash"
    );
    assert!(lines[1].starts_with("1,SO-1,"), "{}", lines[1]);
    assert!(lines[1].ends_with(&format!(
        "{},{}",
        snapshot.snapshot_id, snapshot.content_hash
    )));
    assert!(lines[2].starts_with("3,\"SO,3\","), "{}", lines[2]);

    // Extension table export works without source-entity row policies.
    let table_plan = plan_materialization(
        &snapshot,
        &MaterializationRequest::export(
            MaterializationTarget::ExtensionTable {
                id: "acme.esg.audit".into(),
            },
            MaterializationFormat::Json,
            Dialect::Sqlite,
        ),
    )
    .expect("extension table export plan");
    let table_path = dir.join("audit.json");
    let table_rows = vec![row(&[("id", json!(1)), ("note", json!("ok"))])];
    let table_receipt = execute_file_export(&table_plan, &snapshot, &table_rows, &table_path)
        .expect("extension table export");
    assert_eq!(table_receipt.rows_exported, 1);
    let table_json: Value = serde_json::from_slice(&fs::read(&table_path).unwrap()).unwrap();
    assert_eq!(table_json["rows"][0]["note"], json!("ok"));

    // Snapshot mismatch fails closed.
    let mut other = snapshot.clone();
    other.snapshot_id = "snap_other".into();
    let err = execute_file_export(&plan, &other, &rows, &dir.join("other.json"))
        .expect_err("snapshot mismatch");
    assert!(err.message.contains("does not match"), "{err}");
    let _ = fs::remove_dir_all(dir);
}

#[derive(Default)]
struct RecordingExecutor {
    executed: Vec<String>,
    events: Vec<String>,
    fail_on_execute: Option<usize>,
    transactions_supported: bool,
}

impl SemanticSqlExecutor for RecordingExecutor {
    fn execute(&mut self, sql: &str, _params: &[SqlParam]) -> Result<u64, SemanticError> {
        let index = self.executed.len();
        self.executed.push(sql.to_string());
        self.events.push(format!("execute:{index}"));
        if self.fail_on_execute == Some(index) {
            return Err(SemanticError::new(
                "semantic_materialization",
                "injected statement failure",
            ));
        }
        Ok(1)
    }

    fn query(&mut self, _sql: &str, _params: &[SqlParam]) -> Result<SqlRows, SemanticError> {
        Ok(SqlRows::default())
    }

    fn begin_transaction(&mut self) -> Result<(), SemanticError> {
        if !self.transactions_supported {
            return Err(SemanticError::new(
                "semantic_tx_unsupported",
                "transactions disabled",
            ));
        }
        self.events.push("begin".into());
        Ok(())
    }

    fn commit_transaction(&mut self) -> Result<(), SemanticError> {
        if !self.transactions_supported {
            return Err(SemanticError::new(
                "semantic_tx_unsupported",
                "transactions disabled",
            ));
        }
        self.events.push("commit".into());
        Ok(())
    }

    fn rollback_transaction(&mut self) -> Result<(), SemanticError> {
        if !self.transactions_supported {
            return Err(SemanticError::new(
                "semantic_tx_unsupported",
                "transactions disabled",
            ));
        }
        self.events.push("rollback".into());
        Ok(())
    }
}

#[test]
fn explicit_sql_executor_wraps_statements_in_transaction_and_rolls_back() {
    let (dir, snapshot) = fixture("sql");
    let plan = plan_materialization(
        &snapshot,
        &MaterializationRequest::table(
            MaterializationTarget::Entity {
                id: "sales.order".into(),
            },
            "public.orders_export",
            Dialect::Pg,
        )
        .with_fields(["id", "order_no"]),
    )
    .expect("table plan");
    let statements = vec![
        "DROP TABLE IF EXISTS \"public\".\"orders_export\";".to_string(),
        "CREATE TABLE \"public\".\"orders_export\" AS SELECT 1;".to_string(),
    ];
    let mut executor = RecordingExecutor {
        transactions_supported: true,
        ..Default::default()
    };
    let receipt = execute_materialization_sql(&mut executor, &plan, &statements)
        .expect("execute materialization sql");
    assert_eq!(receipt.statements_executed, 2);
    assert_eq!(receipt.plan_hash, plan.plan_hash);
    assert!(!receipt.replayed);
    assert_eq!(
        executor.events,
        vec!["begin", "execute:0", "execute:1", "commit"]
    );

    let mut failing = RecordingExecutor {
        transactions_supported: true,
        fail_on_execute: Some(1),
        ..Default::default()
    };
    let err = execute_materialization_sql(&mut failing, &plan, &statements)
        .expect_err("statement failure rolls back");
    assert!(err.message.contains("statement 2 failed"), "{err}");
    assert_eq!(
        failing.events,
        vec!["begin", "execute:0", "execute:1", "rollback"]
    );

    let mut no_tx = RecordingExecutor::default();
    assert!(execute_materialization_sql(&mut no_tx, &plan, &statements).is_err());

    let mut tampered = plan.clone();
    tampered.plan_hash = "tampered".into();
    let err = execute_materialization_sql(&mut executor, &tampered, &statements)
        .expect_err("tampered plan hash");
    assert!(
        err.message.contains("does not match canonical hash"),
        "{err}"
    );
    let _ = fs::remove_dir_all(dir);
}
