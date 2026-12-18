//! Declarative BO state machine and approval-flow runtime.
//!
//! State machines bind a target entity state field to named states and
//! guarded transitions.  Approval-gated transitions create pending approval
//! requests, require authorized roles and threshold approvals, and only mutate
//! the record on final approval (or rejection into `reject_to`).  Every
//! transition/approval decision records a deterministic audit event; no DDL is
//! implied.

use std::collections::BTreeMap;
use std::sync::Arc;

use dendro_aef::semantic::{
    SemanticAccessContext, SemanticCatalogSnapshot, StateDef, StateMachineDef, StateTransitionDef,
};
use serde::{Deserialize, Serialize};
use serde_json::Value as Json;

use crate::draft::evaluate_condition;
use crate::error::{SemanticError, SemanticResult};

fn state_err(code: &'static str, message: impl Into<String>) -> SemanticError {
    SemanticError::new(code, message)
}

fn bare_reference(reference: &str) -> &str {
    reference
        .strip_prefix("state_machine:")
        .or_else(|| reference.strip_prefix("entity:"))
        .or_else(|| reference.strip_prefix("aggregate:"))
        .or_else(|| reference.strip_prefix("view:"))
        .unwrap_or(reference)
}

/// Resolution state of a transition/approval request.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ApprovalRequestStatus {
    Pending,
    Approved,
    Rejected,
}

/// Pending/decided approval request for an approval-gated transition.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ApprovalRequest {
    pub request_id: String,
    pub machine_id: String,
    pub object_id: String,
    pub transition_id: String,
    pub from: String,
    pub to: String,
    #[serde(default)]
    pub required_roles: Vec<String>,
    pub approvals_required: u32,
    #[serde(default)]
    pub approvals: Vec<String>,
    #[serde(default)]
    pub rejected_by: Option<String>,
    #[serde(default)]
    pub reject_reason: Option<String>,
    pub status: ApprovalRequestStatus,
}

/// Outcome status of a transition/approval attempt.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TransitionStatus {
    Completed,
    PendingApproval,
    Rejected,
}

/// Append-only audit event emitted by state machine runtime operations.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StateMachineAuditEvent {
    /// `transition_completed`, `transition_requested`, `approval_recorded` or
    /// `transition_rejected`.
    pub event: String,
    pub machine_id: String,
    pub object_id: String,
    pub transition_id: String,
    pub from: String,
    pub to: String,
    #[serde(default)]
    pub actor: Option<String>,
    #[serde(default)]
    pub approval_request_id: Option<String>,
    #[serde(default)]
    pub action_ids: Vec<String>,
    #[serde(default)]
    pub reason: Option<String>,
}

/// Result of one transition/approve/reject call.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TransitionOutcome {
    pub machine_id: String,
    pub object_id: String,
    pub transition_id: String,
    pub from: String,
    pub to: String,
    pub status: TransitionStatus,
    pub record: BTreeMap<String, Json>,
    #[serde(default)]
    pub approval: Option<ApprovalRequest>,
    #[serde(default)]
    pub audit_events: Vec<StateMachineAuditEvent>,
}

/// In-memory reference state machine / approval flow runtime.
#[derive(Debug)]
pub struct StateMachineRuntime {
    snapshot: Arc<SemanticCatalogSnapshot>,
    approvals: BTreeMap<String, ApprovalRequest>,
    next_approval_id: u64,
    audit: Vec<StateMachineAuditEvent>,
}

impl StateMachineRuntime {
    pub fn new(snapshot: SemanticCatalogSnapshot) -> Self {
        Self {
            snapshot: Arc::new(snapshot),
            approvals: BTreeMap::new(),
            next_approval_id: 1,
            audit: Vec::new(),
        }
    }

    pub fn from_arc(snapshot: Arc<SemanticCatalogSnapshot>) -> Self {
        Self {
            snapshot,
            approvals: BTreeMap::new(),
            next_approval_id: 1,
            audit: Vec::new(),
        }
    }

    pub fn snapshot(&self) -> &SemanticCatalogSnapshot {
        &self.snapshot
    }

    pub fn state_machine(&self, reference: &str) -> Option<&StateMachineDef> {
        self.snapshot.state_machine(reference)
    }

    pub fn state_machines(&self) -> Vec<&StateMachineDef> {
        self.snapshot.state_machines.values().collect()
    }

    pub fn approval_request(&self, request_id: &str) -> Option<&ApprovalRequest> {
        self.approvals.get(request_id)
    }

    pub fn pending_approvals(&self) -> Vec<&ApprovalRequest> {
        self.approvals
            .values()
            .filter(|request| request.status == ApprovalRequestStatus::Pending)
            .collect()
    }

    pub fn audit_log(&self) -> &[StateMachineAuditEvent] {
        &self.audit
    }

    fn machine(&self, machine_id: &str) -> SemanticResult<&StateMachineDef> {
        let id = bare_reference(machine_id);
        self.snapshot.state_machine(id).ok_or_else(|| {
            state_err(
                "semantic_state_machine",
                format!("state machine `{machine_id}` does not exist in snapshot"),
            )
        })
    }

    fn entity_for_target(&self, target: &str) -> SemanticResult<String> {
        if let Some(entity_id) = target.strip_prefix("entity:") {
            if self.snapshot.entities.contains_key(entity_id) {
                return Ok(entity_id.to_string());
            }
        } else if let Some(aggregate_id) = target.strip_prefix("aggregate:") {
            if let Some(aggregate) = self.snapshot.aggregates.get(aggregate_id) {
                let root = aggregate
                    .root
                    .strip_prefix("entity:")
                    .unwrap_or(&aggregate.root);
                if self.snapshot.entities.contains_key(root) {
                    return Ok(root.to_string());
                }
            }
        } else if let Some(view_id) = target.strip_prefix("view:") {
            if let Some(view) = self.snapshot.views.get(view_id) {
                return self.entity_for_target(&view.target);
            }
        }
        Err(state_err(
            "semantic_state_machine",
            format!("target `{target}` does not resolve to an entity/aggregate/view"),
        ))
    }

    fn target_matches(&self, target: &str, object_id: &str) -> bool {
        object_id == target
            || match (
                self.entity_for_target(target),
                self.entity_for_target(object_id),
            ) {
                (Ok(left), Ok(right)) => left == right,
                _ => false,
            }
    }

    fn state_name_and_field(
        &self,
        machine: &StateMachineDef,
        record: &BTreeMap<String, Json>,
    ) -> SemanticResult<(String, String)> {
        let entity = self.entity_for_target(&machine.target)?;
        let field = self
            .snapshot
            .entity_field(&entity, &machine.field)
            .ok_or_else(|| {
                state_err(
                    "semantic_state_machine",
                    format!(
                        "state machine `{}` field `{}` does not resolve on entity `{entity}`",
                        machine.id, machine.field
                    ),
                )
            })?;
        let state = record
            .get(&field.id)
            .and_then(Json::as_str)
            .map(str::to_string)
            .ok_or_else(|| {
                state_err(
                    "semantic_state_field",
                    format!(
                        "record field `{}` must hold a string state for state machine `{}`",
                        field.id, machine.id
                    ),
                )
            })?;
        Ok((state, field.id.clone()))
    }

    fn state_def<'a>(machine: &'a StateMachineDef, state: &str) -> SemanticResult<&'a StateDef> {
        machine
            .states
            .iter()
            .find(|candidate| candidate.name == state)
            .ok_or_else(|| {
                state_err(
                    "semantic_state_invalid",
                    format!(
                        "state `{state}` is not declared on state machine `{}`",
                        machine.id
                    ),
                )
            })
    }

    fn transition_def<'a>(
        machine: &'a StateMachineDef,
        transition_id: &str,
    ) -> SemanticResult<&'a StateTransitionDef> {
        machine
            .transitions
            .iter()
            .find(|candidate| candidate.id == transition_id)
            .ok_or_else(|| {
                state_err(
                    "semantic_state_transition",
                    format!(
                        "transition `{transition_id}` is not declared on state machine `{}`",
                        machine.id
                    ),
                )
            })
    }

    fn guard_allowed(
        &self,
        machine: &StateMachineDef,
        transition: &StateTransitionDef,
        record: &BTreeMap<String, Json>,
    ) -> SemanticResult<bool> {
        let Some(guard) = &transition.guard else {
            return Ok(true);
        };
        let entity = self.entity_for_target(&machine.target)?;
        evaluate_condition(&self.snapshot, &entity, record, guard).map_err(|error| {
            state_err(
                "semantic_state_guard",
                format!(
                    "state machine `{}` transition `{}` guard failed: {}",
                    machine.id, transition.id, error.message
                ),
            )
        })
    }

    fn set_state(
        &self,
        machine: &StateMachineDef,
        record: &BTreeMap<String, Json>,
        state_field: &str,
        next_state: &str,
    ) -> SemanticResult<BTreeMap<String, Json>> {
        let _ = machine;
        let mut next = record.clone();
        next.insert(
            state_field.to_string(),
            Json::String(next_state.to_string()),
        );
        Ok(next)
    }

    /// Fill the initial state for a new record if the state field is missing
    /// or null; an existing unknown state fails closed.
    pub fn initialize_record(
        &self,
        machine_id: &str,
        object_id: &str,
        record: &BTreeMap<String, Json>,
    ) -> SemanticResult<BTreeMap<String, Json>> {
        let machine = self.machine(machine_id)?;
        if !self.target_matches(&machine.target, object_id) {
            return Err(state_err(
                "semantic_state_machine",
                format!(
                    "state machine `{}` target `{}` does not match object `{object_id}`",
                    machine.id, machine.target
                ),
            ));
        }
        let entity = self.entity_for_target(&machine.target)?;
        let field = self
            .snapshot
            .entity_field(&entity, &machine.field)
            .ok_or_else(|| {
                state_err(
                    "semantic_state_machine",
                    format!(
                        "state machine `{}` field `{}` does not resolve on entity `{entity}`",
                        machine.id, machine.field
                    ),
                )
            })?;
        let mut next = record.clone();
        match next.get(&field.id) {
            None | Some(Json::Null) => {
                next.insert(field.id.clone(), Json::String(machine.initial.clone()));
                Ok(next)
            }
            Some(Json::String(state)) => {
                Self::state_def(machine, state)?;
                Ok(next)
            }
            Some(_) => Err(state_err(
                "semantic_state_field",
                format!(
                    "record field `{}` must hold a string state for state machine `{}`",
                    field.id, machine.id
                ),
            )),
        }
    }

    /// Validate and execute a transition (or open a pending approval request
    /// when the transition declares an approval gate).
    pub fn transition(
        &mut self,
        machine_id: &str,
        object_id: &str,
        transition_id: &str,
        record: &BTreeMap<String, Json>,
        access: &SemanticAccessContext,
    ) -> SemanticResult<TransitionOutcome> {
        let machine = self.machine(machine_id)?.clone();
        if !self.target_matches(&machine.target, object_id) {
            return Err(state_err(
                "semantic_state_machine",
                format!(
                    "state machine `{}` target `{}` does not match object `{object_id}`",
                    machine.id, machine.target
                ),
            ));
        }
        let (current_state, state_field) = self.state_name_and_field(&machine, record)?;
        let current_def = Self::state_def(&machine, &current_state)?;
        if current_def.terminal {
            return Err(state_err(
                "semantic_state_terminal",
                format!(
                    "state `{current_state}` is terminal on state machine `{}` and cannot transition",
                    machine.id
                ),
            ));
        }
        let transition = Self::transition_def(&machine, transition_id)?.clone();
        if transition.from != current_state {
            return Err(state_err(
                "semantic_state_transition",
                format!(
                    "transition `{transition_id}` requires state `{}`, current state is `{current_state}`",
                    transition.from
                ),
            ));
        }
        Self::state_def(&machine, &transition.to)?;
        if !self.guard_allowed(&machine, &transition, record)? {
            return Err(state_err(
                "semantic_state_guard",
                format!(
                    "transition `{transition_id}` guard rejected transition from `{}` to `{}`",
                    transition.from, transition.to
                ),
            ));
        }
        let actor = actor_label(access);
        if let Some(approval) = &transition.approval {
            let request_id = format!("approval-{}", self.next_approval_id);
            self.next_approval_id = self.next_approval_id.saturating_add(1);
            let request = ApprovalRequest {
                request_id: request_id.clone(),
                machine_id: machine.id.clone(),
                object_id: object_id.to_string(),
                transition_id: transition.id.clone(),
                from: transition.from.clone(),
                to: transition.to.clone(),
                required_roles: approval.roles.clone(),
                approvals_required: approval.approvals_required,
                approvals: Vec::new(),
                rejected_by: None,
                reject_reason: None,
                status: ApprovalRequestStatus::Pending,
            };
            self.approvals.insert(request_id.clone(), request.clone());
            let event = StateMachineAuditEvent {
                event: "transition_requested".to_string(),
                machine_id: machine.id.clone(),
                object_id: object_id.to_string(),
                transition_id: transition.id.clone(),
                from: transition.from.clone(),
                to: transition.to.clone(),
                actor: Some(actor),
                approval_request_id: Some(request_id),
                action_ids: transition.actions.clone(),
                reason: None,
            };
            self.audit.push(event.clone());
            return Ok(TransitionOutcome {
                machine_id: machine.id.clone(),
                object_id: object_id.to_string(),
                transition_id: transition.id.clone(),
                from: transition.from.clone(),
                to: transition.to.clone(),
                status: TransitionStatus::PendingApproval,
                record: record.clone(),
                approval: Some(request),
                audit_events: vec![event],
            });
        }
        let next_record = self.set_state(&machine, record, &state_field, &transition.to)?;
        let event = StateMachineAuditEvent {
            event: "transition_completed".to_string(),
            machine_id: machine.id.clone(),
            object_id: object_id.to_string(),
            transition_id: transition.id.clone(),
            from: transition.from.clone(),
            to: transition.to.clone(),
            actor: Some(actor),
            approval_request_id: None,
            action_ids: transition.actions.clone(),
            reason: None,
        };
        self.audit.push(event.clone());
        Ok(TransitionOutcome {
            machine_id: machine.id.clone(),
            object_id: object_id.to_string(),
            transition_id: transition.id.clone(),
            from: transition.from.clone(),
            to: transition.to.clone(),
            status: TransitionStatus::Completed,
            record: next_record,
            approval: None,
            audit_events: vec![event],
        })
    }

    /// Record one approval decision and complete the transition when the
    /// threshold is reached.
    pub fn approve(
        &mut self,
        request_id: &str,
        record: &BTreeMap<String, Json>,
        access: &SemanticAccessContext,
    ) -> SemanticResult<TransitionOutcome> {
        let request = self.approvals.get(request_id).cloned().ok_or_else(|| {
            state_err(
                "semantic_state_approval",
                format!("approval request `{request_id}` does not exist"),
            )
        })?;
        if request.status != ApprovalRequestStatus::Pending {
            return Err(state_err(
                "semantic_state_approval_state",
                format!(
                    "approval request `{request_id}` is no longer pending (status {:?})",
                    request.status
                ),
            ));
        }
        let machine = self.machine(&request.machine_id)?.clone();
        let transition = Self::transition_def(&machine, &request.transition_id)?.clone();
        let (current_state, state_field) = self.state_name_and_field(&machine, record)?;
        if current_state != request.from {
            return Err(state_err(
                "semantic_state_conflict",
                format!(
                    "approval request `{request_id}` expects state `{}`, record is now `{current_state}`",
                    request.from
                ),
            ));
        }
        Self::state_def(&machine, &request.to)?;
        if !self.guard_allowed(&machine, &transition, record)? {
            return Err(state_err(
                "semantic_state_guard",
                format!(
                    "approval request `{request_id}` guard rejected transition `{}`",
                    transition.id
                ),
            ));
        }
        if !approval_role_allowed(&request.required_roles, access) {
            return Err(state_err(
                "semantic_state_approval_denied",
                format!(
                    "approval request `{request_id}` requires one of roles [{}]",
                    request.required_roles.join(", ")
                ),
            ));
        }
        let actor = actor_label(access);
        if request.approvals.iter().any(|approver| approver == &actor) {
            return Err(state_err(
                "semantic_state_approval_duplicate",
                format!("`{actor}` has already approved request `{request_id}`"),
            ));
        }
        let mut updated = request.clone();
        updated.approvals.push(actor.clone());
        let mut events = vec![StateMachineAuditEvent {
            event: "approval_recorded".to_string(),
            machine_id: request.machine_id.clone(),
            object_id: request.object_id.clone(),
            transition_id: request.transition_id.clone(),
            from: request.from.clone(),
            to: request.to.clone(),
            actor: Some(actor.clone()),
            approval_request_id: Some(request_id.to_string()),
            action_ids: Vec::new(),
            reason: None,
        }];
        if updated.approvals.len() < request.approvals_required as usize {
            self.approvals
                .insert(request_id.to_string(), updated.clone());
            self.audit.extend(events.iter().cloned());
            return Ok(TransitionOutcome {
                machine_id: request.machine_id.clone(),
                object_id: request.object_id.clone(),
                transition_id: request.transition_id.clone(),
                from: request.from.clone(),
                to: request.to.clone(),
                status: TransitionStatus::PendingApproval,
                record: record.clone(),
                approval: Some(updated),
                audit_events: events,
            });
        }
        updated.status = ApprovalRequestStatus::Approved;
        let next_record = self.set_state(&machine, record, &state_field, &request.to)?;
        let completed = StateMachineAuditEvent {
            event: "transition_completed".to_string(),
            machine_id: request.machine_id.clone(),
            object_id: request.object_id.clone(),
            transition_id: request.transition_id.clone(),
            from: request.from.clone(),
            to: request.to.clone(),
            actor: Some(actor),
            approval_request_id: Some(request_id.to_string()),
            action_ids: transition.actions.clone(),
            reason: None,
        };
        events.push(completed);
        self.approvals
            .insert(request_id.to_string(), updated.clone());
        self.audit.extend(events.iter().cloned());
        Ok(TransitionOutcome {
            machine_id: request.machine_id.clone(),
            object_id: request.object_id.clone(),
            transition_id: request.transition_id.clone(),
            from: request.from.clone(),
            to: request.to.clone(),
            status: TransitionStatus::Completed,
            record: next_record,
            approval: Some(updated),
            audit_events: events,
        })
    }

    /// Reject a pending approval request.  If the transition declares
    /// `reject_to`, the state field moves to that state; otherwise the record
    /// stays unchanged.
    pub fn reject(
        &mut self,
        request_id: &str,
        record: &BTreeMap<String, Json>,
        access: &SemanticAccessContext,
        reason: Option<&str>,
    ) -> SemanticResult<TransitionOutcome> {
        let request = self.approvals.get(request_id).cloned().ok_or_else(|| {
            state_err(
                "semantic_state_approval",
                format!("approval request `{request_id}` does not exist"),
            )
        })?;
        if request.status != ApprovalRequestStatus::Pending {
            return Err(state_err(
                "semantic_state_approval_state",
                format!(
                    "approval request `{request_id}` is no longer pending (status {:?})",
                    request.status
                ),
            ));
        }
        let machine = self.machine(&request.machine_id)?.clone();
        let transition = Self::transition_def(&machine, &request.transition_id)?.clone();
        let (current_state, state_field) = self.state_name_and_field(&machine, record)?;
        if current_state != request.from {
            return Err(state_err(
                "semantic_state_conflict",
                format!(
                    "approval request `{request_id}` expects state `{}`, record is now `{current_state}`",
                    request.from
                ),
            ));
        }
        if !approval_role_allowed(&request.required_roles, access) {
            return Err(state_err(
                "semantic_state_approval_denied",
                format!(
                    "approval request `{request_id}` requires one of roles [{}]",
                    request.required_roles.join(", ")
                ),
            ));
        }
        let actor = actor_label(access);
        let mut updated = request.clone();
        updated.status = ApprovalRequestStatus::Rejected;
        updated.rejected_by = Some(actor.clone());
        updated.reject_reason = reason.map(str::to_string);
        let reject_to = transition
            .approval
            .as_ref()
            .and_then(|approval| approval.reject_to.clone());
        let (next_record, actual_to) = if let Some(reject_to) = reject_to {
            Self::state_def(&machine, &reject_to)?;
            (
                self.set_state(&machine, record, &state_field, &reject_to)?,
                reject_to,
            )
        } else {
            (record.clone(), request.from.clone())
        };
        let event = StateMachineAuditEvent {
            event: "transition_rejected".to_string(),
            machine_id: request.machine_id.clone(),
            object_id: request.object_id.clone(),
            transition_id: request.transition_id.clone(),
            from: request.from.clone(),
            to: actual_to.clone(),
            actor: Some(actor),
            approval_request_id: Some(request_id.to_string()),
            action_ids: transition.actions.clone(),
            reason: reason.map(str::to_string),
        };
        self.approvals
            .insert(request_id.to_string(), updated.clone());
        self.audit.push(event.clone());
        Ok(TransitionOutcome {
            machine_id: request.machine_id.clone(),
            object_id: request.object_id.clone(),
            transition_id: request.transition_id.clone(),
            from: request.from.clone(),
            to: actual_to,
            status: TransitionStatus::Rejected,
            record: next_record,
            approval: Some(updated),
            audit_events: vec![event],
        })
    }
}

fn approval_role_allowed(roles: &[String], access: &SemanticAccessContext) -> bool {
    roles.iter().any(|role| access.has_role(role))
}

fn actor_label(access: &SemanticAccessContext) -> String {
    if let Some(principal) = access
        .principal
        .as_deref()
        .map(str::trim)
        .filter(|principal| !principal.is_empty())
    {
        return principal.to_string();
    }
    let mut roles: Vec<String> = access.roles.iter().cloned().collect();
    roles.sort();
    if roles.is_empty() {
        "anonymous".to_string()
    } else {
        roles.join("+")
    }
}
