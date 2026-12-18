//! Explicit PostgreSQL native RLS deployment DDL projection rendering and
//! execution through `dendro_semantic::execute_rls_deployment`.

use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use dendro_ir::channel::Dialect;
use dendro_aef::semantic::RlsDeploymentPlan;
use dendro_parse::render_rls_deployment_sql;
use dendro_semantic::{
    compile_directory, execute_rls_deployment, plan_rls_deployment, RlsDeploymentOptions,
    SemanticError, SemanticResult, SemanticSqlExecutor, SqlParam, SqlRows,
};

fn temp_dir(name: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "dendro_parse_rls_deployment_{name}_{}_{nanos}",
        std::process::id()
    ));
    fs::create_dir_all(&dir).expect("temp dir");
    dir
}

fn fixture() -> (PathBuf, dendro_semantic::SemanticCatalogSnapshot) {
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
fields: { id: id, tenant_id: tenant, state: state, order_no: order_number }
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

fn build_plan(snapshot: &dendro_semantic::SemanticCatalogSnapshot) -> RlsDeploymentPlan {
    plan_rls_deployment(snapshot, Dialect::Pg, RlsDeploymentOptions::default())
        .expect("plan native rls deployment")
}

#[test]
fn renders_postgres_rls_deployment_ddl_with_mapped_columns_and_roles() {
    let (dir, snapshot) = fixture();
    let plan = build_plan(&snapshot);
    let rendered = render_rls_deployment_sql(&plan, &snapshot).expect("render DDL");
    assert_eq!(rendered.snapshot_id, snapshot.snapshot_id);
    assert_eq!(rendered.dialect, Dialect::Pg);

    // Two table-level ALTERs plus DROP/CREATE for every planned statement.
    assert_eq!(rendered.statements.len(), plan.statements.len() * 2 + 2);
    assert_eq!(
        rendered.statements[0],
        "ALTER TABLE \"sales\".\"orders\" ENABLE ROW LEVEL SECURITY;"
    );
    assert_eq!(
        rendered.statements[1],
        "ALTER TABLE \"sales\".\"orders\" FORCE ROW LEVEL SECURITY;"
    );
    assert!(rendered
        .statements
        .iter()
        .all(|statement| statement.ends_with(';')));
    assert!(rendered
        .statements
        .iter()
        .all(|statement| statement.contains("\"sales\".\"orders\"")));

    let baseline_name = &plan.statements[0].policy_name;
    assert!(rendered.statements.contains(&format!(
        "DROP POLICY IF EXISTS \"{baseline_name}\" ON \"sales\".\"orders\";"
    )));
    assert!(rendered.statements.contains(&format!(
        "CREATE POLICY \"{baseline_name}\" ON \"sales\".\"orders\" AS PERMISSIVE FOR ALL TO PUBLIC USING (TRUE) WITH CHECK (TRUE);"
    )));

    let read_statement = plan
        .statements
        .iter()
        .find(|statement| statement.source_policy_id.as_deref() == Some("row.native_tenant_read"))
        .expect("read statement");
    let read_create = rendered
        .statements
        .iter()
        .find(|sql| sql.starts_with(&format!("CREATE POLICY \"{}\"", read_statement.policy_name)))
        .expect("read CREATE");
    assert!(
        read_create.contains(" AS RESTRICTIVE FOR SELECT TO \"clerk\", \"manager\" USING ("),
        "{read_create}"
    );
    // Semantic `tenant_id` field maps to physical column `tenant`.
    assert!(read_create.contains("(tenant = 42)"), "{read_create}");
    assert!(!read_create.contains("WITH CHECK"), "{read_create}");
    assert!(!read_create.contains("tenant_id"), "{read_create}");

    let write_statements: Vec<_> = plan
        .statements
        .iter()
        .filter(|statement| statement.source_policy_id.as_deref() == Some("row.native_write"))
        .collect();
    assert_eq!(write_statements.len(), 3);
    for statement in write_statements {
        let create = rendered
            .statements
            .iter()
            .find(|sql| sql.starts_with(&format!("CREATE POLICY \"{}\"", statement.policy_name)))
            .expect("write CREATE");
        assert!(create.contains("TO \"clerk\""), "{create}");
        assert!(create.contains("(state = 'open')"), "{create}");
        match statement.command {
            dendro_aef::semantic::RlsDeploymentCommand::Insert => {
                assert!(!create.contains("USING"), "{create}");
                assert!(create.contains("WITH CHECK ("), "{create}");
            }
            dendro_aef::semantic::RlsDeploymentCommand::Update => {
                assert!(create.contains("USING ("), "{create}");
                assert!(create.contains("WITH CHECK ("), "{create}");
            }
            dendro_aef::semantic::RlsDeploymentCommand::Delete => {
                assert!(create.contains("USING ("), "{create}");
                assert!(!create.contains("WITH CHECK"), "{create}");
            }
            _ => unreachable!(),
        }
    }

    let deny_statement = plan
        .statements
        .iter()
        .find(|statement| statement.source_policy_id.as_deref() == Some("row.native_deny_blocked"))
        .expect("deny statement");
    let deny_create = rendered
        .statements
        .iter()
        .find(|sql| sql.starts_with(&format!("CREATE POLICY \"{}\"", deny_statement.policy_name)))
        .expect("deny CREATE");
    assert!(deny_create.contains("TO PUBLIC"), "{deny_create}");
    assert!(deny_create.contains("NOT ("), "{deny_create}");

    // Deterministic rendering.
    let again = render_rls_deployment_sql(&plan, &snapshot).expect("render again");
    assert_eq!(rendered, again);

    // Explicit execution contract records every rendered statement.
    let mut executor = RecordingExecutor::default();
    execute_rls_deployment(&mut executor, &rendered.statements).expect("execute DDL");
    assert_eq!(executor.statements, rendered.statements);

    let _ = fs::remove_dir_all(dir);
}

#[test]
fn render_fails_closed_for_mismatched_or_malformed_plans() {
    let (dir, snapshot) = fixture();
    let plan = build_plan(&snapshot);

    let mut wrong_dialect = plan.clone();
    wrong_dialect.dialect = Dialect::Mysql;
    let err = render_rls_deployment_sql(&wrong_dialect, &snapshot).expect_err("non-PG plan");
    assert!(err.contains("supported only for PostgreSQL"), "{err}");

    let mut wrong_snapshot = plan.clone();
    wrong_snapshot.snapshot_id = "other-snapshot".to_string();
    let err = render_rls_deployment_sql(&wrong_snapshot, &snapshot).expect_err("snapshot mismatch");
    assert!(err.contains("does not match compiled snapshot"), "{err}");

    let mut duplicate_name = plan.clone();
    let baseline_name = duplicate_name.statements[0].policy_name.clone();
    duplicate_name.statements[1].policy_name = baseline_name;
    let err =
        render_rls_deployment_sql(&duplicate_name, &snapshot).expect_err("duplicate policy name");
    assert!(err.contains("duplicate policy name"), "{err}");

    let mut bad_clause = plan.clone();
    bad_clause.statements[1].check_predicate = bad_clause.statements[1].using_predicate.clone();
    let err = render_rls_deployment_sql(&bad_clause, &snapshot).expect_err("select check clause");
    assert!(err.contains("invalid USING/WITH CHECK clauses"), "{err}");

    let mut long_name = plan.clone();
    long_name.statements[1].policy_name = "x".repeat(64);
    let err = render_rls_deployment_sql(&long_name, &snapshot).expect_err("long policy name");
    assert!(err.contains("63-byte identifier limit"), "{err}");

    let mut unknown_entity = plan.clone();
    unknown_entity.statements[1].entity_id = "sales.missing".to_string();
    let err = render_rls_deployment_sql(&unknown_entity, &snapshot).expect_err("unknown entity");
    assert!(err.contains("unknown entity"), "{err}");

    let mut bad_relation = plan.clone();
    bad_relation.tables[0].relation = "a.b.c".to_string();
    for statement in &mut bad_relation.statements {
        statement.relation = "a.b.c".to_string();
    }
    let err = render_rls_deployment_sql(&bad_relation, &snapshot).expect_err("bad relation");
    assert!(err.contains("schema.table"), "{err}");

    let mut non_native = plan.clone();
    let replacement_source = "row.semantic_only".to_string();
    let old_source = non_native
        .statements
        .iter()
        .find(|statement| {
            statement.source_policy_id.is_some()
                && non_native
                    .statements
                    .iter()
                    .filter(|other| other.source_policy_id == statement.source_policy_id)
                    .count()
                    == 1
        })
        .and_then(|statement| statement.source_policy_id.clone())
        .expect("single-command source policy");
    for statement in &mut non_native.statements {
        if statement.source_policy_id.as_deref() == Some(old_source.as_str()) {
            statement.source_policy_id = Some(replacement_source.clone());
        }
    }
    for table in &mut non_native.tables {
        table.policy_ids.retain(|id| id != &old_source);
        table.policy_ids.push(replacement_source.clone());
        table.policy_ids.sort();
    }
    non_native.source_policy_ids.retain(|id| id != &old_source);
    non_native
        .source_policy_ids
        .push(replacement_source.clone());
    non_native.source_policy_ids.sort();
    let err =
        render_rls_deployment_sql(&non_native, &snapshot).expect_err("non-native policy source");
    assert!(err.contains("non-native_rls policy"), "{err}");

    // Embedded double quotes are escaped as PostgreSQL identifiers.
    let mut quoted = plan.clone();
    quoted.statements[1].policy_name = "weird\"name".to_string();
    let rendered = render_rls_deployment_sql(&quoted, &snapshot).expect("quoted identifier");
    assert!(rendered
        .statements
        .iter()
        .any(|sql| sql.contains("\"weird\"\"name\"")));

    let _ = fs::remove_dir_all(dir);
}

#[derive(Default)]
struct RecordingExecutor {
    statements: Vec<String>,
}

impl SemanticSqlExecutor for RecordingExecutor {
    fn execute(&mut self, sql: &str, params: &[SqlParam]) -> SemanticResult<u64> {
        assert!(params.is_empty());
        self.statements.push(sql.to_string());
        Ok(0)
    }

    fn query(&mut self, _sql: &str, _params: &[SqlParam]) -> SemanticResult<SqlRows> {
        Err(SemanticError::new("test", "query not used"))
    }
}
