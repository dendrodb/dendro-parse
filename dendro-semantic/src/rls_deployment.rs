//! Explicit database-side native RLS deployment DDL projection.
//!
//! `plan_rls_deployment` projects compiled `lane: native_rls` row policies into
//! a structured PostgreSQL plan.  It is never invoked by snapshot sync or
//! activation; callers must explicitly request projection, render SQL through
//! `dendro-parse`, and execute it through an explicit executor contract.

use std::collections::{BTreeMap, BTreeSet};

use dendro_ir::channel::Dialect;
use dendro_aef::semantic::{
    PolicyDef, PolicyEffect, RlsDeploymentCommand, RlsDeploymentMode, RlsDeploymentPlan,
    RlsDeploymentStatement, RlsDeploymentTable, RlsLane, SemanticCatalogSnapshot, SemanticExpr,
};
use sha2::{Digest, Sha256};

use crate::error::{SemanticError, SemanticResult};
use crate::meta_store::SemanticSqlExecutor;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RlsDeploymentOptions {
    /// Emit `ALTER TABLE ... FORCE ROW LEVEL SECURITY` in addition to ENABLE.
    /// Defaults to true so table owners do not bypass semantic policies.
    pub force_row_security: bool,
}

impl Default for RlsDeploymentOptions {
    fn default() -> Self {
        Self {
            force_row_security: true,
        }
    }
}

fn err(message: impl Into<String>) -> SemanticError {
    SemanticError::new("semantic_rls_deployment", message)
}

fn short_hash(value: &str) -> String {
    let digest = Sha256::digest(value.as_bytes());
    digest[..4]
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn sanitize_policy_id(policy_id: &str) -> String {
    let mut out: String = policy_id
        .chars()
        .map(|ch| {
            if ch.is_ascii_alphanumeric() {
                ch.to_ascii_lowercase()
            } else {
                '_'
            }
        })
        .collect();
    while out.starts_with('_') {
        out.remove(0);
    }
    while out.ends_with('_') {
        out.pop();
    }
    out.truncate(32);
    if out.is_empty() {
        "policy".to_string()
    } else {
        out
    }
}

fn baseline_policy_name(relation: &str) -> String {
    format!("dendro_rls_base_{}", short_hash(relation))
}

fn policy_statement_name(
    policy_id: &str,
    command: RlsDeploymentCommand,
    mode: RlsDeploymentMode,
) -> String {
    let hash = short_hash(&format!(
        "{policy_id}:{}:{}",
        command.as_str(),
        mode.as_str()
    ));
    format!(
        "dendro_rls_{}_{}_{}",
        sanitize_policy_id(policy_id),
        hash,
        command.as_str()
    )
}

fn policy_entity_id(
    snapshot: &SemanticCatalogSnapshot,
    policy: &PolicyDef,
) -> SemanticResult<String> {
    let Some((kind, id)) = policy.resource.split_once(':') else {
        return Err(err(format!(
            "native RLS policy `{}` resource `{}` must use <kind>:<id>",
            policy.id, policy.resource
        )));
    };
    let entity_id = match kind {
        "entity" => {
            if !snapshot.entities.contains_key(id) {
                return Err(err(format!(
                    "native RLS policy `{}` references unknown entity `{id}`",
                    policy.id
                )));
            }
            id.to_string()
        }
        "aggregate" => {
            let Some(aggregate) = snapshot.aggregate(id) else {
                return Err(err(format!(
                    "native RLS policy `{}` references unknown aggregate `{id}`",
                    policy.id
                )));
            };
            let root = aggregate
                .root
                .strip_prefix("entity:")
                .unwrap_or(&aggregate.root)
                .to_string();
            if !snapshot.entities.contains_key(&root) {
                return Err(err(format!(
                    "native RLS policy `{}` aggregate root `{root}` does not resolve",
                    policy.id
                )));
            }
            root
        }
        "view" => {
            return Err(err(format!(
                "native RLS policy `{}` targets view `{id}`; deployment projection requires an entity or aggregate row resource",
                policy.id
            )))
        }
        other => {
            return Err(err(format!(
                "native RLS policy `{}` resource `{}` has unsupported kind `{other}`",
                policy.id, policy.resource
            )))
        }
    };
    Ok(entity_id)
}

fn policy_relation(
    snapshot: &SemanticCatalogSnapshot,
    policy: &PolicyDef,
    dialect: Dialect,
) -> SemanticResult<(String, String)> {
    let entity_id = policy_entity_id(snapshot, policy)?;
    let binding = snapshot
        .binding_for_entity(&entity_id, dialect)
        .map_err(|error| err(error.message))?
        .ok_or_else(|| {
            err(format!(
                "native RLS policy `{}` target entity `{entity_id}` has no binding for dialect {}",
                policy.id,
                dialect.name()
            ))
        })?;
    let table = binding.relation_table_name();
    let relation = match &table.schema {
        Some(schema) if !schema.is_empty() => format!("{schema}.{}", table.name),
        _ => table.name,
    };
    Ok((entity_id, relation))
}

fn policy_commands(policy: &PolicyDef) -> SemanticResult<Vec<RlsDeploymentCommand>> {
    if policy.actions.is_empty() {
        return Ok(vec![RlsDeploymentCommand::All]);
    }
    let mut read = false;
    let mut write = false;
    for action in &policy.actions {
        match action.trim().to_ascii_lowercase().as_str() {
            "read" => read = true,
            "write" => write = true,
            other => {
                return Err(err(format!(
                    "native RLS policy `{}` has unsupported action `{other}` for PostgreSQL deployment projection",
                    policy.id
                )))
            }
        }
    }
    if read && write {
        Ok(vec![RlsDeploymentCommand::All])
    } else if read {
        Ok(vec![RlsDeploymentCommand::Select])
    } else if write {
        Ok(vec![
            RlsDeploymentCommand::Insert,
            RlsDeploymentCommand::Update,
            RlsDeploymentCommand::Delete,
        ])
    } else {
        Err(err(format!(
            "native RLS policy `{}` has no effective actions",
            policy.id
        )))
    }
}

fn effective_predicate(policy: &PolicyDef) -> SemanticResult<SemanticExpr> {
    let Some(condition) = &policy.condition else {
        return Err(err(format!(
            "native RLS policy `{}` requires a row condition",
            policy.id
        )));
    };
    Ok(match policy.effect {
        PolicyEffect::Allow => condition.clone(),
        PolicyEffect::Deny => SemanticExpr(serde_json::json!({
            "op": "not",
            "args": [condition.value().clone()]
        })),
    })
}

fn clauses_for_command(
    command: RlsDeploymentCommand,
    predicate: &SemanticExpr,
) -> (Option<SemanticExpr>, Option<SemanticExpr>) {
    match command {
        RlsDeploymentCommand::All | RlsDeploymentCommand::Update => {
            (Some(predicate.clone()), Some(predicate.clone()))
        }
        RlsDeploymentCommand::Select | RlsDeploymentCommand::Delete => {
            (Some(predicate.clone()), None)
        }
        RlsDeploymentCommand::Insert => (None, Some(predicate.clone())),
    }
}

struct TableGroup<'a> {
    entity_id: String,
    policy_ids: BTreeSet<String>,
    policies: Vec<&'a PolicyDef>,
}

/// Build the explicit PostgreSQL native RLS deployment DDL projection plan.
///
/// Only `lane: native_rls` policies are included; semantic filter policies and
/// field masks are untouched.  Non-PostgreSQL dialects fail closed because the
/// capability matrix has no native row security for them.
pub fn plan_rls_deployment(
    snapshot: &SemanticCatalogSnapshot,
    dialect: Dialect,
    options: RlsDeploymentOptions,
) -> SemanticResult<RlsDeploymentPlan> {
    if dialect != Dialect::Pg {
        return Err(err(format!(
            "native RLS deployment DDL projection is supported only for PostgreSQL, got {}",
            dialect.name()
        )));
    }
    let mut groups: BTreeMap<String, TableGroup<'_>> = BTreeMap::new();
    let mut source_policy_ids = BTreeSet::new();
    let mut policies: Vec<&PolicyDef> = snapshot.policies.values().collect();
    policies.sort_by(|a, b| a.id.cmp(&b.id));
    for policy in policies {
        if policy.lane != Some(RlsLane::NativeRls) {
            continue;
        }
        let (entity_id, relation) = policy_relation(snapshot, policy, dialect)?;
        let command_count = policy_commands(policy)?.len();
        if command_count == 0 {
            return Err(err(format!(
                "native RLS policy `{}` has no commands to project",
                policy.id
            )));
        }
        // Validate predicate construction eagerly so projection fails closed.
        let _ = effective_predicate(policy)?;
        source_policy_ids.insert(policy.id.clone());
        let group = groups
            .entry(relation.clone())
            .or_insert_with(|| TableGroup {
                entity_id: entity_id.clone(),
                policy_ids: BTreeSet::new(),
                policies: Vec::new(),
            });
        if entity_id < group.entity_id {
            group.entity_id = entity_id;
        }
        group.policy_ids.insert(policy.id.clone());
        group.policies.push(policy);
    }

    let mut tables = Vec::with_capacity(groups.len());
    let mut statements = Vec::new();
    for (relation, group) in &groups {
        tables.push(RlsDeploymentTable {
            relation: relation.clone(),
            enable_row_security: true,
            force_row_security: options.force_row_security,
            policy_ids: group.policy_ids.iter().cloned().collect(),
        });
        let true_predicate = SemanticExpr(serde_json::json!({
            "op": "literal",
            "value": true
        }));
        statements.push(RlsDeploymentStatement {
            policy_name: baseline_policy_name(relation),
            entity_id: group.entity_id.clone(),
            relation: relation.clone(),
            command: RlsDeploymentCommand::All,
            mode: RlsDeploymentMode::Permissive,
            roles: Vec::new(),
            using_predicate: Some(true_predicate.clone()),
            check_predicate: Some(true_predicate),
            source_policy_id: None,
        });
        let mut policies = group.policies.clone();
        policies.sort_by(|a, b| a.id.cmp(&b.id));
        for policy in policies {
            let predicate = effective_predicate(policy)?;
            let commands = policy_commands(policy)?;
            let mut roles = policy.roles.clone();
            roles.sort();
            roles.dedup();
            for command in commands {
                let (using_predicate, check_predicate) = clauses_for_command(command, &predicate);
                let mode = RlsDeploymentMode::Restrictive;
                statements.push(RlsDeploymentStatement {
                    policy_name: policy_statement_name(&policy.id, command, mode),
                    entity_id: policy_entity_id(snapshot, policy)?,
                    relation: relation.clone(),
                    command,
                    mode,
                    roles: roles.clone(),
                    using_predicate,
                    check_predicate,
                    source_policy_id: Some(policy.id.clone()),
                });
            }
        }
    }
    Ok(RlsDeploymentPlan {
        snapshot_id: snapshot.snapshot_id.clone(),
        dialect,
        tables,
        statements,
        source_policy_ids: source_policy_ids.into_iter().collect(),
    })
}

/// Execute explicitly rendered RLS deployment DDL statements through an
/// application-provided `SemanticSqlExecutor` contract.
pub fn execute_rls_deployment<E: SemanticSqlExecutor>(
    executor: &mut E,
    statements: &[String],
) -> SemanticResult<()> {
    for statement in statements {
        if statement.trim().is_empty() {
            return Err(err("RLS deployment DDL statement must be non-empty"));
        }
        executor.execute(statement, &[])?;
    }
    Ok(())
}
