//! Runtime support for business object / extension packages: declarative
//! rules, actions and logical extension table resolution.

use std::collections::BTreeMap;
use std::fmt;
use std::sync::Arc;

use dendro_ir::channel::Dialect;
use dendro_aef::semantic::{
    ActionEffect, ActionHandlerEvent, ActionHandlerInvocation, ActionHandlerProvider,
    ExtensionTableDef, PackageDef, ResolvedExtensionTable, RulePhase, RuleSeverity,
    SemanticActionDef, SemanticCatalogSnapshot, SemanticRuleDef,
};
use serde::{Deserialize, Serialize};
use serde_json::Value as Json;

use crate::draft::{evaluate_condition, evaluate_json_expr};
use crate::error::{SemanticError, SemanticResult};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RuleEvaluation {
    pub rule_id: String,
    pub target: String,
    pub fired: bool,
    pub passed: bool,
    #[serde(default)]
    pub phase: RulePhase,
    pub severity: RuleSeverity,
    #[serde(default)]
    pub message: Option<String>,
    #[serde(default)]
    pub action_ids: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ActionOutcome {
    pub action_id: String,
    pub target: String,
    pub effect: String,
    pub applied: bool,
    #[serde(default)]
    pub message: Option<String>,
    #[serde(default)]
    pub field: Option<String>,
    #[serde(default)]
    pub value: Option<Json>,
    #[serde(default)]
    pub event: Option<String>,
    #[serde(default)]
    pub payload: BTreeMap<String, Json>,
    #[serde(default)]
    pub handler: Option<String>,
    #[serde(default)]
    pub fields: BTreeMap<String, Json>,
    #[serde(default)]
    pub events: Vec<ActionHandlerEvent>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PackageEvaluation {
    pub package_id: String,
    pub object_id: String,
    pub record: BTreeMap<String, Json>,
    pub rules: Vec<RuleEvaluation>,
    pub violations: Vec<RuleEvaluation>,
    pub outcomes: Vec<ActionOutcome>,
    pub blocked: bool,
}

/// Result of evaluating a BO write across pre-write/post-write rule phases.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PackageWriteEvaluation {
    pub package_id: String,
    pub object_id: String,
    pub record: BTreeMap<String, Json>,
    pub pre_write: PackageEvaluation,
    #[serde(default)]
    pub post_write: Option<PackageEvaluation>,
    pub blocked: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RulePhaseFilter {
    All,
    PreWrite,
    PostWrite,
}

/// Reference runtime for evaluating package rules/actions and exposing
/// package-owned extension table schemas.  An optional injectable
/// [`ActionHandlerProvider`] resolves `invoke_handler` actions; missing
/// provider/handler errors fail closed.
#[derive(Clone)]
pub struct PackageRuntime {
    snapshot: Arc<SemanticCatalogSnapshot>,
    action_handler: Option<Arc<dyn ActionHandlerProvider>>,
}

impl fmt::Debug for PackageRuntime {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PackageRuntime")
            .field("snapshot_id", &self.snapshot.snapshot_id)
            .field("has_action_handler", &self.action_handler.is_some())
            .finish()
    }
}

impl PackageRuntime {
    pub fn new(snapshot: SemanticCatalogSnapshot) -> Self {
        Self {
            snapshot: Arc::new(snapshot),
            action_handler: None,
        }
    }

    pub fn from_arc(snapshot: Arc<SemanticCatalogSnapshot>) -> Self {
        Self {
            snapshot,
            action_handler: None,
        }
    }

    /// Inject an explicit action handler provider used by `invoke_handler`
    /// actions.  Replacing an existing provider is explicit (builder style).
    pub fn with_action_handler(mut self, handler: Arc<dyn ActionHandlerProvider>) -> Self {
        self.action_handler = Some(handler);
        self
    }

    pub fn has_action_handler(&self) -> bool {
        self.action_handler.is_some()
    }

    pub fn snapshot(&self) -> &SemanticCatalogSnapshot {
        &self.snapshot
    }

    pub fn package(&self, package_id: &str) -> Option<&PackageDef> {
        self.snapshot.package(package_id)
    }

    pub fn packages(&self) -> Vec<&PackageDef> {
        self.snapshot.packages.values().collect()
    }

    pub fn package_rules(&self, package_id: &str) -> SemanticResult<Vec<&SemanticRuleDef>> {
        let package = self.package(package_id).ok_or_else(|| package_err(
            "semantic_package",
            format!("package `{package_id}` does not exist in snapshot"),
        ))?;
        package
            .rules
            .iter()
            .map(|rule_id| {
                let id = rule_id.strip_prefix("rule:").unwrap_or(rule_id);
                self.snapshot.rules.get(id).ok_or_else(|| {
                    package_err(
                        "semantic_package",
                        format!("package `{package_id}` references unknown rule `{rule_id}`"),
                    )
                })
            })
            .collect()
    }

    pub fn package_actions(&self, package_id: &str) -> SemanticResult<Vec<&SemanticActionDef>> {
        let package = self.package(package_id).ok_or_else(|| package_err(
            "semantic_package",
            format!("package `{package_id}` does not exist in snapshot"),
        ))?;
        package
            .actions
            .iter()
            .map(|action_id| {
                let id = action_id.strip_prefix("action:").unwrap_or(action_id);
                self.snapshot.actions.get(id).ok_or_else(|| {
                    package_err(
                        "semantic_package",
                        format!("package `{package_id}` references unknown action `{action_id}`"),
                    )
                })
            })
            .collect()
    }

    pub fn package_extension_tables(&self, package_id: &str) -> SemanticResult<Vec<&ExtensionTableDef>> {
        let package = self.package(package_id).ok_or_else(|| package_err(
            "semantic_package",
            format!("package `{package_id}` does not exist in snapshot"),
        ))?;
        package
            .extension_tables
            .iter()
            .map(|table_id| {
                let id = table_id
                    .strip_prefix("extension_table:")
                    .unwrap_or(table_id);
                self.snapshot.extension_tables.get(id).ok_or_else(|| {
                    package_err(
                        "semantic_package",
                        format!(
                            "package `{package_id}` references unknown extension table `{table_id}`"
                        ),
                    )
                })
            })
            .collect()
    }

    pub fn resolve_extension_table(
        &self,
        table_id: &str,
        dialect: Dialect,
    ) -> SemanticResult<Option<ResolvedExtensionTable>> {
        self.snapshot
            .resolve_extension_table(table_id, dialect)
            .map_err(|error| package_err("semantic_package", error.message))
    }

    /// Evaluate all rules belonging to `package_id` that target `object_id`.
    /// Violated rules execute their referenced declarative actions in
    /// deterministic order; the returned record reflects applied `set_field`
    /// and handler actions.
    pub fn evaluate(
        &self,
        package_id: &str,
        object_id: &str,
        record: &BTreeMap<String, Json>,
    ) -> SemanticResult<PackageEvaluation> {
        self.evaluate_with_filter(package_id, object_id, record, RulePhaseFilter::All)
    }

    /// Evaluate a BO write in two explicit phases: pre-write (`pre_write` and
    /// `invariant` rules) and, when pre-write is not blocked, post-write
    /// (`post_write` and `invariant` rules) over the record updated by actions.
    pub fn evaluate_write(
        &self,
        package_id: &str,
        object_id: &str,
        record: &BTreeMap<String, Json>,
    ) -> SemanticResult<PackageWriteEvaluation> {
        let pre_write = self.evaluate_with_filter(
            package_id,
            object_id,
            record,
            RulePhaseFilter::PreWrite,
        )?;
        if pre_write.blocked {
            return Ok(PackageWriteEvaluation {
                package_id: pre_write.package_id.clone(),
                object_id: pre_write.object_id.clone(),
                record: pre_write.record.clone(),
                pre_write,
                post_write: None,
                blocked: true,
            });
        }
        let post_write = self.evaluate_with_filter(
            package_id,
            object_id,
            &pre_write.record,
            RulePhaseFilter::PostWrite,
        )?;
        Ok(PackageWriteEvaluation {
            package_id: post_write.package_id.clone(),
            object_id: post_write.object_id.clone(),
            record: post_write.record.clone(),
            pre_write,
            blocked: post_write.blocked,
            post_write: Some(post_write),
        })
    }

    fn evaluate_with_filter(
        &self,
        package_id: &str,
        object_id: &str,
        record: &BTreeMap<String, Json>,
        filter: RulePhaseFilter,
    ) -> SemanticResult<PackageEvaluation> {
        let package = self.package(package_id).ok_or_else(|| package_err(
            "semantic_package",
            format!("package `{package_id}` does not exist in snapshot"),
        ))?;
        let object_entity = target_entity(&self.snapshot, object_id).ok_or_else(|| {
            package_err(
                "semantic_package_target",
                format!("object `{object_id}` does not resolve to an entity/aggregate/view"),
            )
        })?;
        let mut working = record.clone();
        let mut evaluations = Vec::new();
        let mut violations = Vec::new();
        let mut outcomes = Vec::new();
        let mut blocked = false;

        for rule_id in &package.rules {
            let id = rule_id.strip_prefix("rule:").unwrap_or(rule_id);
            let rule = self.snapshot.rules.get(id).ok_or_else(|| {
                package_err(
                    "semantic_package",
                    format!("package `{package_id}` references unknown rule `{rule_id}`"),
                )
            })?;
            if !target_matches(&self.snapshot, &rule.target, object_id) {
                continue;
            }
            let phase_applies = match filter {
                RulePhaseFilter::All => true,
                RulePhaseFilter::PreWrite => rule.phase.applies_pre_write(),
                RulePhaseFilter::PostWrite => rule.phase.applies_post_write(),
            };
            if !phase_applies {
                continue;
            }
            let rule_entity = target_entity(&self.snapshot, &rule.target).unwrap_or_else(|| object_entity.clone());
            if let Some(when) = &rule.when {
                let applicable = evaluate_condition(&self.snapshot, &rule_entity, &working, when)?;
                if !applicable {
                    evaluations.push(RuleEvaluation {
                        rule_id: rule.id.clone(),
                        target: rule.target.clone(),
                        fired: false,
                        passed: true,
                        phase: rule.phase,
                        severity: rule.severity,
                        message: rule.message.clone(),
                        action_ids: rule.actions.clone(),
                    });
                    continue;
                }
            }
            let passed = evaluate_condition(&self.snapshot, &rule_entity, &working, &rule.condition)?;
            let evaluation = RuleEvaluation {
                rule_id: rule.id.clone(),
                target: rule.target.clone(),
                fired: true,
                passed,
                phase: rule.phase,
                severity: rule.severity,
                message: rule.message.clone(),
                action_ids: rule.actions.clone(),
            };
            evaluations.push(evaluation.clone());
            if !passed {
                if rule.severity == RuleSeverity::Error {
                    blocked = true;
                }
                violations.push(evaluation);
                for action_ref in &rule.actions {
                    let action_id = action_ref.strip_prefix("action:").unwrap_or(action_ref);
                    let (outcome, updated) =
                        self.apply_action_internal(action_id, object_id, &working)?;
                    if outcome.applied && outcome.effect == "reject" {
                        blocked = true;
                    }
                    outcomes.push(outcome);
                    working = updated;
                }
            }
        }
        Ok(PackageEvaluation {
            package_id: package_id.strip_prefix("package:").unwrap_or(package_id).to_string(),
            object_id: object_id.to_string(),
            record: working,
            rules: evaluations,
            violations,
            outcomes,
            blocked,
        })
    }

    /// Execute one named package action directly (still target/policy guarded
    /// by its declarative `when` and target boundary).
    pub fn execute_action(
        &self,
        package_id: &str,
        action_id: &str,
        object_id: &str,
        record: &BTreeMap<String, Json>,
    ) -> SemanticResult<(ActionOutcome, BTreeMap<String, Json>)> {
        let package = self.package(package_id).ok_or_else(|| package_err(
            "semantic_package",
            format!("package `{package_id}` does not exist in snapshot"),
        ))?;
        let id = action_id.strip_prefix("action:").unwrap_or(action_id);
        let declared = package
            .actions
            .iter()
            .any(|candidate| candidate.strip_prefix("action:").unwrap_or(candidate) == id);
        if !declared {
            return Err(package_err(
                "semantic_package",
                format!("package `{package_id}` does not declare action `{action_id}`"),
            ));
        }
        self.apply_action_internal(id, object_id, record)
    }

    fn apply_action_internal(
        &self,
        action_id: &str,
        object_id: &str,
        record: &BTreeMap<String, Json>,
    ) -> SemanticResult<(ActionOutcome, BTreeMap<String, Json>)> {
        let id = action_id.strip_prefix("action:").unwrap_or(action_id);
        let action = self.snapshot.actions.get(id).ok_or_else(|| {
            package_err(
                "semantic_package",
                format!("action `{action_id}` does not exist in snapshot"),
            )
        })?;
        if !target_matches(&self.snapshot, &action.target, object_id) {
            return Err(package_err(
                "semantic_package_boundary",
                format!(
                    "action `{action_id}` target `{}` does not match object `{object_id}`",
                    action.target
                ),
            ));
        }
        let entity = target_entity(&self.snapshot, &action.target).ok_or_else(|| {
            package_err(
                "semantic_package_target",
                format!("action `{action_id}` target `{}` does not resolve", action.target),
            )
        })?;
        let mut working = record.clone();
        let base_outcome = ActionOutcome {
            action_id: action.id.clone(),
            target: action.target.clone(),
            effect: action.effect.kind().to_string(),
            applied: false,
            message: None,
            field: None,
            value: None,
            event: None,
            payload: BTreeMap::new(),
            handler: None,
            fields: BTreeMap::new(),
            events: Vec::new(),
        };
        if let Some(when) = &action.when {
            let available = evaluate_condition(&self.snapshot, &entity, &working, when)?;
            if !available {
                return Ok((base_outcome, working));
            }
        }
        match &action.effect {
            ActionEffect::Reject { message } => Ok((
                ActionOutcome {
                    applied: true,
                    message: message.clone(),
                    ..base_outcome
                },
                working,
            )),
            ActionEffect::SetField { field, value } => {
                let field_def = self
                    .snapshot
                    .entity_field(&entity, field)
                    .ok_or_else(|| {
                        package_err(
                            "semantic_package",
                            format!(
                                "action `{action_id}` set_field `{field}` does not resolve on `{entity}`"
                            ),
                        )
                    })?;
                let evaluated = evaluate_json_expr(&self.snapshot, &entity, &working, value.value(), 0)?;
                working.insert(field_def.id.clone(), evaluated.clone());
                Ok((
                    ActionOutcome {
                        applied: true,
                        field: Some(field_def.id.clone()),
                        value: Some(evaluated),
                        ..base_outcome
                    },
                    working,
                ))
            }
            ActionEffect::EmitEvent { event, payload } => {
                let mut resolved_payload = BTreeMap::new();
                for (key, expr) in payload {
                    resolved_payload.insert(
                        key.clone(),
                        evaluate_json_expr(&self.snapshot, &entity, &working, expr.value(), 0)?,
                    );
                }
                Ok((
                    ActionOutcome {
                        applied: true,
                        event: Some(event.clone()),
                        payload: resolved_payload,
                        ..base_outcome
                    },
                    working,
                ))
            }
            ActionEffect::InvokeHandler { handler, input } => {
                let provider = self.action_handler.as_ref().ok_or_else(|| {
                    package_err(
                        "semantic_action_handler_unavailable",
                        format!(
                            "action `{action_id}` requires handler `{handler}` but no ActionHandlerProvider is injected"
                        ),
                    )
                })?;
                let mut resolved_input = BTreeMap::new();
                for (key, expr) in input {
                    resolved_input.insert(
                        key.clone(),
                        evaluate_json_expr(&self.snapshot, &entity, &working, expr.value(), 0)?,
                    );
                }
                let invocation = ActionHandlerInvocation {
                    action_id: action.id.clone(),
                    handler: handler.clone(),
                    target: action.target.clone(),
                    object_id: object_id.to_string(),
                    input: resolved_input,
                    record: working.clone(),
                };
                let outcome = provider.invoke(&invocation).map_err(|error| {
                    package_err(
                        "semantic_action_handler",
                        format!(
                            "action `{action_id}` handler `{handler}` failed: {}",
                            error.message
                        ),
                    )
                })?;
                let mut applied_fields = BTreeMap::new();
                for (field_name, value) in outcome.fields {
                    let field_def = self
                        .snapshot
                        .entity_field(&entity, &field_name)
                        .ok_or_else(|| {
                            package_err(
                                "semantic_action_handler",
                                format!(
                                    "handler `{handler}` returned unknown field `{field_name}` on `{entity}`"
                                ),
                            )
                        })?;
                    if field_def.derived.is_some() || !field_def.writable {
                        return Err(package_err(
                            "semantic_action_handler",
                            format!(
                                "handler `{handler}` patch field `{}` is non-writable or derived",
                                field_def.id
                            ),
                        ));
                    }
                    if applied_fields
                        .insert(field_def.id.clone(), value.clone())
                        .is_some()
                    {
                        return Err(package_err(
                            "semantic_action_handler",
                            format!(
                                "handler `{handler}` returned field `{}` more than once",
                                field_def.id
                            ),
                        ));
                    }
                    working.insert(field_def.id.clone(), value);
                }
                for event in &outcome.events {
                    if event.event.trim().is_empty() {
                        return Err(package_err(
                            "semantic_action_handler",
                            format!("handler `{handler}` returned an empty event name"),
                        ));
                    }
                }
                Ok((
                    ActionOutcome {
                        applied: true,
                        handler: Some(handler.clone()),
                        fields: applied_fields,
                        events: outcome.events,
                        message: outcome.message,
                        payload: outcome.payload,
                        ..base_outcome
                    },
                    working,
                ))
            }
        }
    }
}

fn package_err(code: &'static str, message: impl Into<String>) -> SemanticError {
    SemanticError::new(code, message)
}

fn target_entity(snapshot: &SemanticCatalogSnapshot, target: &str) -> Option<String> {
    if let Some(entity_id) = target.strip_prefix("entity:") {
        return snapshot
            .entities
            .contains_key(entity_id)
            .then(|| entity_id.to_string());
    }
    if let Some(aggregate_id) = target.strip_prefix("aggregate:") {
        let aggregate = snapshot.aggregates.get(aggregate_id)?;
        let root = aggregate.root.strip_prefix("entity:").unwrap_or(&aggregate.root);
        return snapshot
            .entities
            .contains_key(root)
            .then(|| root.to_string());
    }
    if let Some(view_id) = target.strip_prefix("view:") {
        let view = snapshot.views.get(view_id)?;
        return target_entity(snapshot, &view.target);
    }
    None
}

fn target_matches(snapshot: &SemanticCatalogSnapshot, rule_target: &str, object_id: &str) -> bool {
    if rule_target == object_id {
        return true;
    }
    match (
        target_entity(snapshot, rule_target),
        target_entity(snapshot, object_id),
    ) {
        (Some(left), Some(right)) => left == right,
        _ => false,
    }
}
