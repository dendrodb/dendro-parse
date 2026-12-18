//! Structured multi-relation/upsert/merge Binding write-plan lowering and
//! explicit transaction execution/rollback tests.

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use dendro_ir::channel::Dialect;
use dendro_ir::meta::InMemoryCatalog;
use dendro_ir::observe::RewriteContext;
use dendro_ir::semantic::{
    BindingWriteRequest, SemanticAccessContext, SemanticCatalogSnapshot, SemanticProvider,
};
use dendro_ir::{Attr, Operation};
use dendro_parse::{lower_binding_write_plan, IrDialect, ParsedWritePlan};
use dendro_semantic::meta_store::{SemanticSqlExecutor, SqlParam, SqlRows};
use dendro_semantic::{
    compile_directory, InMemorySemanticProvider, SemanticError, SemanticTransaction,
};
use serde_json::{json, Value as Json};

fn temp_dir(name: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "dendro_parse_write_plan_{name}_{}_{nanos}",
        std::process::id()
    ));
    fs::create_dir_all(&dir).expect("temp dir");
    dir
}

fn compile_model(name: &str, policies: &str) -> (PathBuf, SemanticCatalogSnapshot) {
    let dir = temp_dir(name);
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
  - {{ id: status, type: string(16), nullable: true, writable: true }}
  - {{ id: currency, type: string(8), nullable: false, writable: true, default: {{ op: literal, value: "CNY" }} }}
  - {{ id: credit, type: integer, nullable: true, writable: true, sensitive: true }}
  - {{ id: audit_note, type: string(32), nullable: true, writable: true }}
  - {{ id: audit_order_id, type: integer, nullable: true, writable: true }}
---
apiVersion: dendro.semantic/v1
kind: Binding
id: b.order
target: entity:sales.order
relation: orders
joins:
  - id: audit
    relation: order_audit
    kind: left
    on:
      - {{ left: id, right: order_id }}
fields:
  id: id
  tenant_id: tenant_id
  order_no: order_number
  status: status
  currency: currency
  credit: credit
  audit_note: {{ join: audit, column: audit_note }}
  audit_order_id: {{ join: audit, column: order_id }}
write:
  steps:
    - op: upsert
      keys: [id]
      assignments: [tenant_id, order_no, status, currency]
    - op: merge
      relation: order_audit
      keys: [audit_order_id]
      conflict: [audit_order_id]
      assignments: [audit_note]
    - op: update
      keys: [id]
      assignments: [status, currency]
    - op: delete
      keys: [id]
{policies}
"#
        ),
    )
    .expect("write write-plan fixture");
    let snapshot = compile_directory(&dir, "default").expect("compile write-plan fixture");
    (dir, snapshot)
}

fn compile_policy_model(name: &str, policies: &str) -> (PathBuf, SemanticCatalogSnapshot) {
    let dir = temp_dir(name);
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
  - {{ id: status, type: string(16), nullable: true, writable: true }}
  - {{ id: currency, type: string(8), nullable: false, writable: true, default: {{ op: literal, value: "CNY" }} }}
  - {{ id: credit, type: integer, nullable: true, writable: true, sensitive: true }}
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
  currency: currency
  credit: credit
write:
  steps:
    - op: upsert
      keys: [id]
      assignments: [tenant_id, order_no, status, currency]
    - op: update
      keys: [id]
      assignments: [status, currency]
    - op: delete
      keys: [id]
{policies}
"#
        ),
    )
    .expect("write policy write-plan fixture");
    let snapshot = compile_directory(&dir, "default").expect("compile policy fixture");
    (dir, snapshot)
}

fn value_map(pairs: &[(&str, Json)]) -> BTreeMap<String, Json> {
    pairs
        .iter()
        .map(|(key, value)| ((*key).to_string(), value.clone()))
        .collect()
}

fn request(values: &[(&str, Json)], key: &[(&str, Json)]) -> BindingWriteRequest {
    BindingWriteRequest {
        target: "sales.order".to_string(),
        binding_id: None,
        key: value_map(key),
        values: value_map(values),
    }
}

fn lower<'a>(
    snapshot: &'a SemanticCatalogSnapshot,
    provider: &'a InMemorySemanticProvider,
    request: &BindingWriteRequest,
    output: Dialect,
    roles: &[&str],
) -> Result<ParsedWritePlan, String> {
    let meta = InMemoryCatalog::new(true);
    let access = SemanticAccessContext::with_roles(roles.iter().copied());
    let ctx = RewriteContext::with_semantic(&meta, provider).with_access_context(&access);
    lower_binding_write_plan(request, output, Some(&ctx))
        // Keep the snapshot argument meaningful for callers that assert provider
        // and snapshot stay aligned.
        .map(|plan| {
            assert_eq!(
                provider.active_snapshot().unwrap().unwrap().snapshot_id,
                snapshot.snapshot_id
            );
            plan
        })
}

fn attr_str<'a>(op: &'a Operation, key: &str) -> Option<&'a str> {
    match op.attrs.get(key) {
        Some(Attr::Str(value)) => Some(value.as_str()),
        _ => None,
    }
}

fn step_op<'a>(plan: &'a ParsedWritePlan, index: usize, name: &str) -> &'a Operation {
    plan.steps[index]
        .module
        .ops
        .iter()
        .find(|op| op.name == name)
        .unwrap_or_else(|| panic!("missing {name} in step {index}"))
}

#[test]
fn multi_relation_upsert_merge_lowers_to_verified_ir_and_dialect_sql() {
    let (dir, snapshot) = compile_model("multi", "");
    let provider = InMemorySemanticProvider::new(snapshot.clone());
    let req = request(
        &[
            ("id", json!(1)),
            ("tenant_id", json!(42)),
            ("order_no", json!("SO-1")),
            ("status", json!("open")),
            ("currency", json!("USD")),
            ("audit_order_id", json!(1)),
            ("audit_note", json!("created")),
        ],
        &[],
    );
    let plan = lower(&snapshot, &provider, &req, IrDialect::Sqlite, &["clerk"])
        .expect("multi-relation plan lowers");
    assert_eq!(plan.target, "entity:sales.order");
    assert_eq!(plan.binding_id, "b.order");
    assert_eq!(plan.steps.len(), 4);
    assert_eq!(plan.steps[0].ir_op, "std.upsert");
    assert_eq!(plan.steps[0].relation, "orders");
    assert_eq!(plan.steps[1].ir_op, "std.upsert");
    assert_eq!(plan.steps[1].relation, "order_audit");
    assert_eq!(plan.steps[2].ir_op, "std.update");
    assert_eq!(plan.steps[3].ir_op, "std.delete");
    plan.verify().expect("all step modules verify");

    let upsert = step_op(&plan, 0, "std.upsert");
    assert_eq!(attr_str(upsert, "table"), Some("orders"));
    assert_eq!(attr_str(upsert, "conflict.0"), Some("id"));
    assert_eq!(attr_str(upsert, "update_columns.0"), Some("currency"));
    assert_eq!(attr_str(upsert, "semantic.write.plan.op"), Some("upsert"));
    assert_eq!(
        attr_str(upsert, "semantic.object_id"),
        Some("entity:sales.order")
    );
    assert_eq!(attr_str(upsert, "semantic.binding_id"), Some("b.order"));
    let merge = step_op(&plan, 1, "std.upsert");
    assert_eq!(attr_str(merge, "semantic.write.plan.op"), Some("merge"));
    assert_eq!(attr_str(merge, "table"), Some("order_audit"));
    assert_eq!(attr_str(merge, "conflict.0"), Some("order_id"));
    let update = step_op(&plan, 2, "std.update");
    assert_eq!(attr_str(update, "alias"), Some("orders"));
    let delete = step_op(&plan, 3, "std.delete");
    assert_eq!(attr_str(delete, "semantic.write.plan.op"), Some("delete"));

    let sqls = plan.emit_sqls().expect("emit all dialects");
    assert_eq!(sqls.len(), 4);
    assert!(
        sqls[0].starts_with("INSERT INTO orders (currency, id, order_number, status, tenant_id) VALUES ('USD', 1, 'SO-1', 'open', 42) ON CONFLICT (id) DO UPDATE SET"),
        "{}",
        sqls[0]
    );
    assert!(
        sqls[0].contains("currency = excluded.currency"),
        "{}",
        sqls[0]
    );
    assert!(sqls[1].starts_with("INSERT INTO order_audit (audit_note, order_id) VALUES ('created', 1) ON CONFLICT (order_id) DO UPDATE SET audit_note = excluded.audit_note"), "{}", sqls[1]);
    assert!(
        sqls[2].contains("UPDATE orders AS orders SET"),
        "{}",
        sqls[2]
    );
    assert!(sqls[2].contains("status = 'open'"), "{}", sqls[2]);
    assert!(sqls[2].contains("WHERE (id = 1)"), "{}", sqls[2]);
    assert!(
        sqls[3].starts_with("DELETE FROM orders AS orders WHERE (id = 1)"),
        "{}",
        sqls[3]
    );

    // Multi-dialect emit for the same IR modules.
    let pg_plan =
        lower(&snapshot, &provider, &req, IrDialect::Pg, &["clerk"]).expect("pg plan lowers");
    let pg_sql = pg_plan.emit_sqls().expect("pg emit");
    assert!(
        pg_sql[0].contains("ON CONFLICT (id) DO UPDATE SET"),
        "{}",
        pg_sql[0]
    );
    assert!(pg_sql[0].contains("EXCLUDED.currency"), "{}", pg_sql[0]);
    let mysql_plan =
        lower(&snapshot, &provider, &req, IrDialect::Mysql, &["clerk"]).expect("mysql plan lowers");
    let mysql_sql = mysql_plan.emit_sqls().expect("mysql emit");
    assert!(
        mysql_sql[0].contains("ON DUPLICATE KEY UPDATE"),
        "{}",
        mysql_sql[0]
    );
    assert!(
        mysql_sql[0].contains("currency = VALUES(currency)"),
        "{}",
        mysql_sql[0]
    );
    let duck_plan = lower(&snapshot, &provider, &req, IrDialect::Duckdb, &["clerk"])
        .expect("duckdb plan lowers");
    let duck_sql = duck_plan.emit_sqls().expect("duckdb emit");
    assert!(
        duck_sql[0].contains("ON CONFLICT (id) DO UPDATE SET"),
        "{}",
        duck_sql[0]
    );
    let _ = dir;
}

#[test]
fn defaults_validation_and_policy_fail_closed_before_returning_plan() {
    let policies = r#"---
apiVersion: dendro.semantic/v1
kind: Policy
id: row.write_tenant
resource: entity:sales.order
actions: [write]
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
"#;
    let (dir, snapshot) = compile_policy_model("policy", policies);
    let provider = InMemorySemanticProvider::new(snapshot.clone());

    // Insert/upsert step: literal default `currency = CNY` is applied and the
    // shared request values are filtered per step relation.
    let req = request(
        &[
            ("id", json!(1)),
            ("tenant_id", json!(42)),
            ("order_no", json!("SO-1")),
            ("status", json!("open")),
        ],
        &[],
    );
    let plan = lower(&snapshot, &provider, &req, IrDialect::Sqlite, &["clerk"])
        .expect("defaults and row policy lower");
    let sqls = plan.emit_sqls().expect("emit");
    assert!(sqls[0].contains("currency"), "{}", sqls[0]);
    assert!(sqls[0].contains("'CNY'"), "{}", sqls[0]);
    assert!(sqls[0].contains("tenant_id = 42"), "{}", sqls[0]);
    // Update step carries row-policy predicate plus match key predicate.
    assert!(sqls[1].contains("status = 'open'"), "{}", sqls[1]);
    assert!(sqls[1].contains("orders.tenant_id = 42"), "{}", sqls[1]);
    assert!(sqls[2].starts_with("DELETE FROM orders"), "{}", sqls[2]);

    // Missing required field fails before returning any steps.
    let incomplete = request(
        &[
            ("id", json!(1)),
            ("tenant_id", json!(42)),
            ("status", json!("open")),
        ],
        &[],
    );
    let err = lower(
        &snapshot,
        &provider,
        &incomplete,
        IrDialect::Sqlite,
        &["clerk"],
    )
    .expect_err("missing required field");
    assert!(
        err.contains("required field `order_no` is missing"),
        "{err}"
    );

    // Field write policy denial fails closed.
    let mut with_credit = req.clone();
    with_credit.values.insert("credit".to_string(), json!(100));
    // credit is not accepted by any step assignment allowlist, so it fails as
    // an unused value before policy evaluation; use an update-only request
    // through a plan that assigns credit to test field policy.
    let err = lower(
        &snapshot,
        &provider,
        &with_credit,
        IrDialect::Sqlite,
        &["clerk"],
    )
    .expect_err("credit not accepted");
    assert!(err.contains("not accepted by any write-plan step"), "{err}");

    let mut bad_type = req.clone();
    bad_type
        .values
        .insert("id".to_string(), json!("not-an-int"));
    let err = lower(
        &snapshot,
        &provider,
        &bad_type,
        IrDialect::Sqlite,
        &["clerk"],
    )
    .expect_err("type validation");
    assert!(err.contains("does not match declared type"), "{err}");

    // Update/delete key values are required.
    let missing_key = request(
        &[
            ("id", json!(1)),
            ("tenant_id", json!(42)),
            ("order_no", json!("SO-1")),
            ("status", json!("open")),
        ],
        &[("id", json!(1))],
    );
    lower(
        &snapshot,
        &provider,
        &missing_key,
        IrDialect::Sqlite,
        &["clerk"],
    )
    .expect("key supplied in key map lowers");
    let no_keys = request(
        &[
            ("tenant_id", json!(42)),
            ("order_no", json!("SO-1")),
            ("status", json!("open")),
        ],
        &[],
    );
    let err = lower(
        &snapshot,
        &provider,
        &no_keys,
        IrDialect::Sqlite,
        &["clerk"],
    )
    .expect_err("upsert key missing");
    assert!(
        err.contains("requires a value in `key` or `values`"),
        "{err}"
    );
    let _ = dir;
}

fn field_denied_fixture() -> (PathBuf, SemanticCatalogSnapshot) {
    let dir = temp_dir("field_denied");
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
  - { id: status, type: string(16), nullable: true, writable: true }
  - { id: credit, type: integer, nullable: true, writable: true, sensitive: true }
---
apiVersion: dendro.semantic/v1
kind: Binding
id: b.order
target: entity:sales.order
relation: orders
fields: { id: id, status: status, credit: credit }
write: { op: update, keys: [id], assignments: [status, credit] }
---
apiVersion: dendro.semantic/v1
kind: Policy
id: deny.credit.write
resource: entity:sales.order
fields: [entity:sales.order#credit]
actions: [write]
effect: deny
roles: []
"#,
    )
    .expect("write denied fixture");
    let snapshot = compile_directory(&dir, "default").expect("compile denied fixture");
    (dir, snapshot)
}

#[test]
fn field_policy_and_request_relevance_fail_closed() {
    let (dir, snapshot) = field_denied_fixture();
    let provider = InMemorySemanticProvider::new(snapshot.clone());
    let req = request(
        &[("status", json!("done")), ("credit", json!(10))],
        &[("id", json!(1))],
    );
    let err = lower(
        &snapshot,
        &provider,
        &req,
        IrDialect::Sqlite,
        &["clerk", "finance"],
    )
    .expect_err("credit denied");
    assert!(err.contains("denied write field `credit`"), "{err}");

    let ok = request(&[("status", json!("done"))], &[("id", json!(1))]);
    let plan =
        lower(&snapshot, &provider, &ok, IrDialect::Sqlite, &["clerk"]).expect("update lowers");
    let sql = plan.emit_sqls().expect("emit");
    assert!(
        sql[0].contains("UPDATE orders AS orders SET status = 'done' WHERE (id = 1)"),
        "{}",
        sql[0]
    );

    let extra = request(
        &[("status", json!("done")), ("unknown_field", json!(1))],
        &[("id", json!(1))],
    );
    let err = lower(&snapshot, &provider, &extra, IrDialect::Sqlite, &["clerk"])
        .expect_err("unknown field");
    assert!(err.contains("unknown field `unknown_field`"), "{err}");

    let wrong_key = request(
        &[("status", json!("done"))],
        &[("id", json!(1)), ("status", json!("x"))],
    );
    let err = lower(
        &snapshot,
        &provider,
        &wrong_key,
        IrDialect::Sqlite,
        &["clerk"],
    )
    .expect_err("key not used");
    assert!(err.contains("not used as a key"), "{err}");
    let _ = dir;
}

#[test]
fn joined_step_row_policy_fails_closed_when_condition_field_is_not_on_target_relation() {
    let policies = r#"---
apiVersion: dendro.semantic/v1
kind: Policy
id: row.write_tenant
resource: entity:sales.order
actions: [write]
effect: allow
roles: [clerk]
condition:
  op: eq
  args:
    - { op: field, ref: "entity:sales.order#tenant_id" }
    - { op: literal, value: 42 }
"#;
    let (dir, snapshot) = compile_model("joined_row_policy", policies);
    let provider = InMemorySemanticProvider::new(snapshot.clone());
    let req = request(
        &[
            ("id", json!(1)),
            ("tenant_id", json!(42)),
            ("order_no", json!("SO-1")),
            ("audit_order_id", json!(1)),
            ("audit_note", json!("created")),
        ],
        &[],
    );
    let err = lower(&snapshot, &provider, &req, IrDialect::Sqlite, &["clerk"])
        .expect_err("row policy cannot be evaluated on joined relation");
    assert!(err.contains("tenant_id"), "{err}");
    assert!(err.contains("not available on the resolved scan"), "{err}");
    let _ = dir;
}

// --- Explicit transaction execution over lowered statements ----------------

#[derive(Debug, Default)]
struct TxMockExecutor {
    log: Mutex<Vec<String>>,
    committed: Mutex<Vec<String>>,
    pending: Mutex<Vec<String>>,
    active: Mutex<bool>,
    fail_on: Option<usize>,
    executes: usize,
}

impl TxMockExecutor {
    fn with_failure(step: usize) -> Self {
        Self {
            fail_on: Some(step),
            ..Self::default()
        }
    }
    fn log(&self) -> Vec<String> {
        self.log.lock().unwrap().clone()
    }
    fn committed(&self) -> Vec<String> {
        self.committed.lock().unwrap().clone()
    }
    fn pending(&self) -> Vec<String> {
        self.pending.lock().unwrap().clone()
    }
}

impl SemanticSqlExecutor for TxMockExecutor {
    fn execute(&mut self, sql: &str, _params: &[SqlParam]) -> Result<u64, SemanticError> {
        self.executes += 1;
        self.log.lock().unwrap().push(format!("execute:{sql}"));
        if self.fail_on == Some(self.executes) {
            return Err(SemanticError::new(
                "mock_execute_failure",
                format!("simulated executor failure on statement {}", self.executes),
            ));
        }
        self.pending.lock().unwrap().push(sql.to_string());
        Ok(1)
    }

    fn query(&mut self, _sql: &str, _params: &[SqlParam]) -> Result<SqlRows, SemanticError> {
        Ok(SqlRows::default())
    }

    fn begin_transaction(&mut self) -> Result<(), SemanticError> {
        let mut active = self.active.lock().unwrap();
        if *active {
            return Err(SemanticError::new("semantic_tx", "already active"));
        }
        *active = true;
        self.pending.lock().unwrap().clear();
        self.log.lock().unwrap().push("begin".to_string());
        Ok(())
    }

    fn commit_transaction(&mut self) -> Result<(), SemanticError> {
        let mut active = self.active.lock().unwrap();
        if !*active {
            return Err(SemanticError::new("semantic_tx", "not active"));
        }
        *active = false;
        let pending: Vec<String> = self.pending.lock().unwrap().drain(..).collect();
        self.committed.lock().unwrap().extend(pending);
        self.log.lock().unwrap().push("commit".to_string());
        Ok(())
    }

    fn rollback_transaction(&mut self) -> Result<(), SemanticError> {
        let mut active = self.active.lock().unwrap();
        if !*active {
            return Err(SemanticError::new("semantic_tx", "not active"));
        }
        *active = false;
        self.pending.lock().unwrap().clear();
        self.log.lock().unwrap().push("rollback".to_string());
        Ok(())
    }
}

fn execute_write_plan_transaction(
    executor: &mut TxMockExecutor,
    sqls: &[String],
) -> Result<(), SemanticError> {
    let mut tx = SemanticTransaction::begin(executor)?;
    for sql in sqls {
        if let Err(error) = tx.execute(sql, &[]) {
            tx.rollback()?;
            return Err(error);
        }
    }
    tx.commit()
}

#[test]
fn explicit_transaction_executes_multi_step_plan_atomically_and_rolls_back() {
    let (dir, snapshot) = compile_model("tx", "");
    let provider = InMemorySemanticProvider::new(snapshot.clone());
    let req = request(
        &[
            ("id", json!(1)),
            ("tenant_id", json!(42)),
            ("order_no", json!("SO-1")),
            ("status", json!("open")),
            ("audit_order_id", json!(1)),
            ("audit_note", json!("created")),
        ],
        &[],
    );
    let plan =
        lower(&snapshot, &provider, &req, IrDialect::Sqlite, &["clerk"]).expect("plan lowers");
    let sqls = plan.emit_sqls().expect("emit");
    assert_eq!(sqls.len(), 4);

    // Commit path: statements become visible only at commit.
    let mut executor = TxMockExecutor::default();
    execute_write_plan_transaction(&mut executor, &sqls).expect("commit plan");
    assert_eq!(executor.committed(), sqls);
    assert!(executor.pending().is_empty());
    let log = executor.log();
    assert_eq!(log.first().map(String::as_str), Some("begin"));
    assert_eq!(log.last().map(String::as_str), Some("commit"));
    assert!(!log.iter().any(|entry| entry == "rollback"), "{log:?}");

    // Failure on statement 2 rolls back statement 1 and commits nothing.
    let mut failing = TxMockExecutor::with_failure(2);
    let err = execute_write_plan_transaction(&mut failing, &sqls).expect_err("second step fails");
    assert_eq!(err.code, "mock_execute_failure");
    assert!(failing.committed().is_empty());
    assert!(failing.pending().is_empty());
    let log = failing.log();
    assert_eq!(
        log,
        vec![
            "begin".to_string(),
            format!("execute:{}", sqls[0]),
            format!("execute:{}", sqls[1]),
            "rollback".to_string(),
        ]
    );
    assert!(!log.iter().any(|entry| entry == "commit"));

    // Validation/policy failure happens before any transaction/sql exists.
    let mut bad = req.clone();
    bad.values.insert("order_no".to_string(), json!("X"));
    bad.values.insert("id".to_string(), json!("bad"));
    let err = lower(&snapshot, &provider, &bad, IrDialect::Sqlite, &["clerk"])
        .expect_err("invalid value fails before execution");
    assert!(err.contains("does not match declared type"), "{err}");
    let _ = dir;
}
