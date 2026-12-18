//! Explicit database-native RLS deployment plan projection and executor contract.

use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use dendro_ir::channel::Dialect;
use dendro_aef::semantic::{RlsDeploymentCommand, RlsDeploymentMode, SemanticCatalogSnapshot};
use dendro_semantic::{
    build_publish_plan, compile_directory, execute_rls_deployment, plan_rls_deployment,
    RlsDeploymentOptions, SemanticResult, SemanticSqlExecutor, SqlParam, SqlRows,
};

fn temp_dir(name: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "dendro_semantic_rls_deployment_{name}_{}_{nanos}",
        std::process::id()
    ));
    fs::create_dir_all(&dir).expect("temp dir");
    dir
}

fn fixture() -> (PathBuf, SemanticCatalogSnapshot) {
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
  - { id: state, type: string(16), nullable: false, writable: true }
  - { id: order_no, type: string(16), nullable: false, writable: true }
---
apiVersion: dendro.semantic/v1
kind: Binding
id: b.order
target: entity:sales.order
relation: sales.orders
fields: { id: id, tenant_id: tenant_id, state: state, order_no: order_number }
write: { op: update, relation: sales.orders, keys: [id] }
---
apiVersion: dendro.semantic/v1
kind: Policy
id: row.native_tenant_read
resource: entity:sales.order
actions: [read]
effect: allow
roles: [clerk, manager]
lane: native_rls
condition:
  op: eq
  args:
    - { op: field, ref: "entity:sales.order#tenant_id" }
    - { op: literal, value: 42 }
---
apiVersion: dendro.semantic/v1
kind: Policy
id: row.native_write
resource: entity:sales.order
actions: [write]
effect: allow
roles: [clerk]
lane: native_rls
condition:
  op: eq
  args:
    - { op: field, ref: "entity:sales.order#state" }
    - { op: literal, value: "open" }
---
apiVersion: dendro.semantic/v1
kind: Policy
id: row.native_deny_blocked
resource: entity:sales.order
actions: [read]
effect: deny
lane: native_rls
condition:
  op: eq
  args:
    - { op: field, ref: "entity:sales.order#state" }
    - { op: literal, value: "blocked" }
---
apiVersion: dendro.semantic/v1
kind: Policy
id: row.semantic_only
resource: entity:sales.order
actions: [read]
effect: allow
roles: [auditor]
condition:
  op: eq
  args:
    - { op: field, ref: "entity:sales.order#state" }
    - { op: literal, value: "open" }
"#,
    )
    .expect("write fixture");
    let snapshot = compile_directory(&dir, "default").expect("compile fixture");
    (dir, snapshot)
}

fn fixture_with_view_policy() -> (PathBuf, SemanticCatalogSnapshot) {
    let dir = temp_dir("view");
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
---
apiVersion: dendro.semantic/v1
kind: Binding
id: b.order
target: entity:sales.order
relation: orders
fields: { id: id, tenant_id: tenant_id }
write: { op: update, relation: orders, keys: [id] }
---
apiVersion: dendro.semantic/v1
kind: View
id: sales.order_view
target: entity:sales.order
select: ["*"]
---
apiVersion: dendro.semantic/v1
kind: Policy
id: row.view_native
resource: view:sales.order_view
actions: [read, write]
effect: allow
lane: native_rls
condition:
  op: literal
  value: true
"#,
    )
    .expect("write view fixture");
    let snapshot = compile_directory(&dir, "default").expect("compile view fixture");
    (dir, snapshot)
}

#[test]
fn planner_projects_native_rls_policies_into_structured_statements() {
    let (dir, snapshot) = fixture();
    let plan = plan_rls_deployment(&snapshot, Dialect::Pg, RlsDeploymentOptions::default())
        .expect("plan native rls deployment");
    assert_eq!(plan.dialect, Dialect::Pg);
    assert_eq!(plan.snapshot_id, snapshot.snapshot_id);
    assert_eq!(
        plan.source_policy_ids,
        vec![
            "row.native_deny_blocked".to_string(),
            "row.native_tenant_read".to_string(),
            "row.native_write".to_string()
        ]
    );
    // Default semantic-filter lane policy is not projected.
    assert!(!plan
        .source_policy_ids
        .iter()
        .any(|id| id == "row.semantic_only"));

    assert_eq!(plan.tables.len(), 1);
    let table = &plan.tables[0];
    assert_eq!(table.relation, "sales.orders");
    assert!(table.enable_row_security);
    assert!(table.force_row_security);
    assert_eq!(
        table.policy_ids,
        vec![
            "row.native_deny_blocked".to_string(),
            "row.native_tenant_read".to_string(),
            "row.native_write".to_string()
        ]
    );

    // One permissive baseline per relation plus one restrictive statement per
    // projected command.
    assert_eq!(plan.statements.len(), 6);
    let baseline = &plan.statements[0];
    assert_eq!(baseline.relation, "sales.orders");
    assert_eq!(baseline.entity_id, "sales.order");
    assert_eq!(baseline.command, RlsDeploymentCommand::All);
    assert_eq!(baseline.mode, RlsDeploymentMode::Permissive);
    assert!(baseline.roles.is_empty());
    assert!(baseline.using_predicate.is_some());
    assert!(baseline.check_predicate.is_some());
    assert!(baseline.source_policy_id.is_none());
    assert_eq!(
        baseline.using_predicate.as_ref().unwrap().value()["value"],
        true
    );

    let deny = plan
        .statements
        .iter()
        .find(|statement| statement.source_policy_id.as_deref() == Some("row.native_deny_blocked"))
        .expect("deny statement");
    assert_eq!(deny.command, RlsDeploymentCommand::Select);
    assert_eq!(deny.mode, RlsDeploymentMode::Restrictive);
    assert!(deny.roles.is_empty());
    assert!(deny.using_predicate.is_some());
    assert!(deny.check_predicate.is_none());
    let deny_predicate = deny.using_predicate.as_ref().unwrap().value();
    assert_eq!(deny_predicate["op"], "not");
    assert_eq!(deny_predicate["args"][0]["op"], "eq");

    let read = plan
        .statements
        .iter()
        .find(|statement| statement.source_policy_id.as_deref() == Some("row.native_tenant_read"))
        .expect("read statement");
    assert_eq!(read.command, RlsDeploymentCommand::Select);
    assert_eq!(read.mode, RlsDeploymentMode::Restrictive);
    assert_eq!(read.roles, vec!["clerk".to_string(), "manager".to_string()]);
    assert!(read.using_predicate.is_some());
    assert!(read.check_predicate.is_none());

    let write_statements: Vec<_> = plan
        .statements
        .iter()
        .filter(|statement| statement.source_policy_id.as_deref() == Some("row.native_write"))
        .collect();
    assert_eq!(write_statements.len(), 3);
    for (statement, command) in write_statements.iter().zip([
        RlsDeploymentCommand::Insert,
        RlsDeploymentCommand::Update,
        RlsDeploymentCommand::Delete,
    ]) {
        assert_eq!(statement.command, command);
        assert_eq!(statement.mode, RlsDeploymentMode::Restrictive);
        assert_eq!(statement.roles, vec!["clerk".to_string()]);
        match command {
            RlsDeploymentCommand::Insert => {
                assert!(statement.using_predicate.is_none());
                assert!(statement.check_predicate.is_some());
            }
            RlsDeploymentCommand::Update => {
                assert!(statement.using_predicate.is_some());
                assert!(statement.check_predicate.is_some());
            }
            RlsDeploymentCommand::Delete => {
                assert!(statement.using_predicate.is_some());
                assert!(statement.check_predicate.is_none());
            }
            _ => unreachable!(),
        }
    }

    let mut names: Vec<&str> = plan
        .statements
        .iter()
        .map(|statement| statement.policy_name.as_str())
        .collect();
    let unique: std::collections::BTreeSet<_> = names.iter().copied().collect();
    assert_eq!(names.len(), unique.len());
    names.sort();
    for name in names {
        assert!(!name.is_empty());
        assert!(name.len() <= 63, "policy name too long: {name}");
    }
    assert!(pathless_prefix(&plan.statements[0].policy_name));

    let plan_again = plan_rls_deployment(&snapshot, Dialect::Pg, RlsDeploymentOptions::default())
        .expect("plan again");
    assert_eq!(plan, plan_again);

    let no_force = plan_rls_deployment(
        &snapshot,
        Dialect::Pg,
        RlsDeploymentOptions {
            force_row_security: false,
        },
    )
    .expect("plan without force");
    assert!(!no_force.tables[0].force_row_security);
    assert!(no_force.tables[0].enable_row_security);

    let _ = fs::remove_dir_all(dir);
}

fn pathless_prefix(name: &str) -> bool {
    name.starts_with("dendro_rls_")
}

#[test]
fn planner_fails_closed_for_non_postgres_dialects_and_view_targets() {
    let (dir, snapshot) = fixture();
    for dialect in [Dialect::Mysql, Dialect::Sqlite, Dialect::Duckdb] {
        let err = plan_rls_deployment(&snapshot, dialect, RlsDeploymentOptions::default())
            .expect_err("non-PG dialect must fail closed");
        assert_eq!(err.code, "semantic_rls_deployment");
        assert!(
            err.message.contains("supported only for PostgreSQL"),
            "{}",
            err.message
        );
    }
    let _ = fs::remove_dir_all(dir);

    let (view_dir, view_snapshot) = fixture_with_view_policy();
    let err = plan_rls_deployment(&view_snapshot, Dialect::Pg, RlsDeploymentOptions::default())
        .expect_err("view target must fail closed");
    assert_eq!(err.code, "semantic_rls_deployment");
    assert!(err.message.contains("targets view"), "{}", err.message);
    let _ = fs::remove_dir_all(view_dir);
}

struct RecordingExecutor {
    statements: Vec<String>,
}

impl SemanticSqlExecutor for RecordingExecutor {
    fn execute(&mut self, sql: &str, params: &[SqlParam]) -> SemanticResult<u64> {
        assert!(
            params.is_empty(),
            "RLS deployment statements take no parameters"
        );
        self.statements.push(sql.to_string());
        Ok(0)
    }

    fn query(&mut self, _sql: &str, _params: &[SqlParam]) -> SemanticResult<SqlRows> {
        Err(dendro_semantic::SemanticError::new(
            "test",
            "query not used",
        ))
    }
}

#[test]
fn explicit_executor_contract_executes_all_statements_and_rejects_empty() {
    let mut executor = RecordingExecutor {
        statements: Vec::new(),
    };
    let statements = vec![
        "ALTER TABLE \"orders\" ENABLE ROW LEVEL SECURITY;".to_string(),
        "CREATE POLICY \"p\" ON \"orders\" FOR SELECT TO PUBLIC USING (TRUE);".to_string(),
    ];
    execute_rls_deployment(&mut executor, &statements).expect("execute statements");
    assert_eq!(executor.statements, statements);

    let err = execute_rls_deployment(&mut executor, &["   ".to_string()])
        .expect_err("empty statement must fail closed");
    assert_eq!(err.code, "semantic_rls_deployment");
    assert_eq!(executor.statements.len(), 2);
}

#[test]
fn snapshot_publish_plan_never_emits_native_rls_ddl_implicitly() {
    let (dir, snapshot) = fixture();
    let publish = build_publish_plan(&snapshot, Dialect::Pg, true, 1, "test")
        .expect("publish plan for snapshot with native RLS policies");
    for statement in &publish.statements {
        let sql = statement.sql.to_ascii_uppercase();
        assert!(!sql.contains("ROW LEVEL SECURITY"), "{}", statement.sql);
        assert!(!sql.contains("CREATE POLICY"), "{}", statement.sql);
        assert!(!sql.contains("DROP POLICY"), "{}", statement.sql);
    }
    // Projection is an explicit pure step; planning yields the same plan
    // without mutating the compiled snapshot.
    let first = plan_rls_deployment(&snapshot, Dialect::Pg, RlsDeploymentOptions::default())
        .expect("first plan");
    let second = plan_rls_deployment(&snapshot, Dialect::Pg, RlsDeploymentOptions::default())
        .expect("second plan");
    assert_eq!(first, second);
    let _ = fs::remove_dir_all(dir);
}
