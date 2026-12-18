//! Explicit PostgreSQL native RLS deployment DDL projection renderer.
//!
//! `dendro-semantic::plan_rls_deployment` produces a structured
//! [`RlsDeploymentPlan`]; this module lowers that plan and its compiled
//! semantic row predicates into deterministic PostgreSQL DDL statements.
//! Rendering is a pure transformation and never touches a database; callers
//! execute the returned statements explicitly through
//! `dendro_semantic::execute_rls_deployment`.

use std::collections::{BTreeMap, BTreeSet};

use dendro_ir::channel::Dialect;
use dendro_aef::semantic::{
    RlsDeploymentCommand, RlsDeploymentMode, RlsDeploymentPlan, RlsDeploymentStatement,
    RlsDeploymentTable, RlsLane, SemanticCatalogSnapshot,
};

use crate::lowering::semantic::render_semantic_condition_sql;

/// Rendered, executable PostgreSQL DDL for one native RLS deployment plan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RlsDeploymentSql {
    pub snapshot_id: String,
    pub dialect: Dialect,
    pub statements: Vec<String>,
}

fn max_identifier_bytes() -> usize {
    63
}

fn quote_pg_identifier(value: &str, kind: &str) -> Result<String, String> {
    if value.is_empty() {
        return Err(format!("RLS deployment {kind} must not be empty"));
    }
    if value.contains('\0') {
        return Err(format!("RLS deployment {kind} must not contain NUL bytes"));
    }
    if value.len() > max_identifier_bytes() {
        return Err(format!(
            "RLS deployment {kind} `{value}` exceeds PostgreSQL's {}-byte identifier limit",
            max_identifier_bytes()
        ));
    }
    Ok(format!("\"{}\"", value.replace('"', "\"\"")))
}

fn quote_pg_relation(relation: &str) -> Result<String, String> {
    if relation.trim().is_empty() {
        return Err("RLS deployment relation must not be empty".to_string());
    }
    let parts: Vec<&str> = relation.split('.').collect();
    if parts.is_empty() || parts.len() > 2 {
        return Err(format!(
            "RLS deployment relation `{relation}` must be table or schema.table"
        ));
    }
    let mut quoted = Vec::with_capacity(parts.len());
    for part in parts {
        quoted.push(quote_pg_identifier(part, "relation identifier")?);
    }
    Ok(quoted.join("."))
}

fn command_sql(command: RlsDeploymentCommand) -> &'static str {
    match command {
        RlsDeploymentCommand::All => "ALL",
        RlsDeploymentCommand::Select => "SELECT",
        RlsDeploymentCommand::Insert => "INSERT",
        RlsDeploymentCommand::Update => "UPDATE",
        RlsDeploymentCommand::Delete => "DELETE",
    }
}

fn mode_sql(mode: RlsDeploymentMode) -> &'static str {
    match mode {
        RlsDeploymentMode::Permissive => "PERMISSIVE",
        RlsDeploymentMode::Restrictive => "RESTRICTIVE",
    }
}

fn validate_clause_shape(statement: &RlsDeploymentStatement) -> Result<(), String> {
    let using = statement.using_predicate.is_some();
    let check = statement.check_predicate.is_some();
    let valid = match statement.command {
        RlsDeploymentCommand::All => using && check,
        RlsDeploymentCommand::Select | RlsDeploymentCommand::Delete => using && !check,
        RlsDeploymentCommand::Insert => !using && check,
        RlsDeploymentCommand::Update => using && check,
    };
    if !valid {
        return Err(format!(
            "RLS deployment policy `{}` has invalid USING/WITH CHECK clauses for command {}: using={using}, check={check}",
            statement.policy_name,
            command_sql(statement.command)
        ));
    }
    Ok(())
}

fn render_roles(roles: &[String]) -> Result<String, String> {
    if roles.is_empty() {
        return Ok("PUBLIC".to_string());
    }
    let mut seen = BTreeSet::new();
    let mut rendered = Vec::with_capacity(roles.len());
    for role in roles {
        if !seen.insert(role.clone()) {
            return Err(format!(
                "RLS deployment policy contains duplicate role `{role}`"
            ));
        }
        rendered.push(quote_pg_identifier(role, "role")?);
    }
    Ok(rendered.join(", "))
}

fn render_statement_clauses(
    snapshot: &SemanticCatalogSnapshot,
    statement: &RlsDeploymentStatement,
    relation_sql: &str,
    policy_name_sql: &str,
) -> Result<(String, String), String> {
    let using = match &statement.using_predicate {
        Some(predicate) => Some(render_semantic_condition_sql(
            snapshot,
            &statement.entity_id,
            Dialect::Pg,
            predicate,
        )?),
        None => None,
    };
    let check = match &statement.check_predicate {
        Some(predicate) => Some(render_semantic_condition_sql(
            snapshot,
            &statement.entity_id,
            Dialect::Pg,
            predicate,
        )?),
        None => None,
    };
    let mut clauses = String::new();
    if let Some(using) = using {
        clauses.push_str(&format!(" USING ({using})"));
    }
    if let Some(check) = check {
        clauses.push_str(&format!(" WITH CHECK ({check})"));
    }
    let drop = format!("DROP POLICY IF EXISTS {policy_name_sql} ON {relation_sql};");
    let create = format!(
        "CREATE POLICY {policy_name_sql} ON {relation_sql} AS {} FOR {} TO {}{};",
        mode_sql(statement.mode),
        command_sql(statement.command),
        render_roles(&statement.roles)?,
        clauses
    );
    Ok((drop, create))
}

fn validate_table_policy_ids(
    plan: &RlsDeploymentPlan,
    table: &RlsDeploymentTable,
) -> Result<(), String> {
    let mut declared = BTreeSet::new();
    for policy_id in &table.policy_ids {
        if policy_id.is_empty() {
            return Err(format!(
                "RLS deployment table `{}` contains an empty policy id",
                table.relation
            ));
        }
        if !declared.insert(policy_id.clone()) {
            return Err(format!(
                "RLS deployment table `{}` lists duplicate policy id `{policy_id}`",
                table.relation
            ));
        }
    }
    let actual: BTreeSet<String> = plan
        .statements
        .iter()
        .filter(|statement| statement.relation == table.relation)
        .filter_map(|statement| statement.source_policy_id.clone())
        .collect();
    if declared != actual {
        return Err(format!(
            "RLS deployment table `{}` policy_ids do not match statement source policies",
            table.relation
        ));
    }
    Ok(())
}

/// Render a structured PostgreSQL native RLS deployment plan into executable
/// DDL statements.
///
/// The plan must target PostgreSQL, belong to `snapshot`, carry valid
/// identifier/clause shapes, and only project `lane: native_rls` semantic
/// policies.  All validation fails closed with a diagnostic instead of
/// silently dropping or rewriting unsafe statements.
pub fn render_rls_deployment_sql(
    plan: &RlsDeploymentPlan,
    snapshot: &SemanticCatalogSnapshot,
) -> Result<RlsDeploymentSql, String> {
    if plan.dialect != Dialect::Pg {
        return Err(format!(
            "RLS deployment DDL projection is supported only for PostgreSQL, got {}",
            plan.dialect.name()
        ));
    }
    if plan.snapshot_id.is_empty() || plan.snapshot_id != snapshot.snapshot_id {
        return Err(format!(
            "RLS deployment plan snapshot `{}` does not match compiled snapshot `{}`",
            plan.snapshot_id, snapshot.snapshot_id
        ));
    }

    let mut tables_by_relation: BTreeMap<&str, &RlsDeploymentTable> = BTreeMap::new();
    for table in &plan.tables {
        let _ = quote_pg_relation(&table.relation)?;
        if table.force_row_security && !table.enable_row_security {
            return Err(format!(
                "RLS deployment table `{}` forces row security without enabling it",
                table.relation
            ));
        }
        if tables_by_relation
            .insert(table.relation.as_str(), table)
            .is_some()
        {
            return Err(format!(
                "RLS deployment plan lists duplicate table `{}`",
                table.relation
            ));
        }
        validate_table_policy_ids(plan, table)?;
    }

    let mut policy_names = BTreeSet::new();
    let mut relation_statements: BTreeMap<&str, Vec<&RlsDeploymentStatement>> = BTreeMap::new();
    let mut actual_source_policy_ids = BTreeSet::new();
    for statement in &plan.statements {
        let table = tables_by_relation
            .get(statement.relation.as_str())
            .ok_or_else(|| {
                format!(
                    "RLS deployment policy `{}` targets relation `{}` missing from plan tables",
                    statement.policy_name, statement.relation
                )
            })?;
        let _table = table;
        if statement.entity_id.trim().is_empty()
            || !snapshot.entities.contains_key(&statement.entity_id)
        {
            return Err(format!(
                "RLS deployment policy `{}` references unknown entity `{}`",
                statement.policy_name, statement.entity_id
            ));
        }
        if !policy_names.insert(statement.policy_name.clone()) {
            return Err(format!(
                "RLS deployment plan contains duplicate policy name `{}`",
                statement.policy_name
            ));
        }
        let _ = quote_pg_identifier(&statement.policy_name, "policy name")?;
        validate_clause_shape(statement)?;
        if let Some(source_policy_id) = &statement.source_policy_id {
            if source_policy_id.is_empty() {
                return Err(format!(
                    "RLS deployment policy `{}` has an empty source policy id",
                    statement.policy_name
                ));
            }
            let policy = snapshot
                .policies
                .get(source_policy_id)
                .ok_or_else(|| {
                    format!(
                        "RLS deployment policy `{}` references unknown source policy `{source_policy_id}`",
                        statement.policy_name
                    )
                })?;
            if policy.lane != Some(RlsLane::NativeRls) {
                return Err(format!(
                    "RLS deployment policy `{}` references non-native_rls policy `{source_policy_id}`",
                    statement.policy_name
                ));
            }
            actual_source_policy_ids.insert(source_policy_id.clone());
        }
        relation_statements
            .entry(statement.relation.as_str())
            .or_default()
            .push(statement);
    }

    let declared_source_policy_ids: BTreeSet<String> = {
        let mut seen = BTreeSet::new();
        for policy_id in &plan.source_policy_ids {
            if policy_id.is_empty() || !seen.insert(policy_id.clone()) {
                return Err(format!(
                    "RLS deployment plan contains invalid or duplicate source policy id `{policy_id}`"
                ));
            }
        }
        seen
    };
    if declared_source_policy_ids != actual_source_policy_ids {
        return Err("RLS deployment plan source_policy_ids do not match statements".to_string());
    }

    let mut rendered = Vec::new();
    for table in &plan.tables {
        let relation_sql = quote_pg_relation(&table.relation)?;
        if table.enable_row_security {
            rendered.push(format!(
                "ALTER TABLE {relation_sql} ENABLE ROW LEVEL SECURITY;"
            ));
        }
        if table.force_row_security {
            rendered.push(format!(
                "ALTER TABLE {relation_sql} FORCE ROW LEVEL SECURITY;"
            ));
        }
        let statements = relation_statements
            .get(table.relation.as_str())
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        if statements.is_empty() {
            return Err(format!(
                "RLS deployment table `{}` has no policy statements",
                table.relation
            ));
        }
        for statement in statements {
            let policy_name_sql = quote_pg_identifier(&statement.policy_name, "policy name")?;
            let (drop, create) =
                render_statement_clauses(snapshot, statement, &relation_sql, &policy_name_sql)?;
            rendered.push(drop);
            rendered.push(create);
        }
    }

    Ok(RlsDeploymentSql {
        snapshot_id: plan.snapshot_id.clone(),
        dialect: plan.dialect,
        statements: rendered,
    })
}
