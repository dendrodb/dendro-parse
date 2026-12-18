//! BO View draft lifecycle and aggregate-instance transaction semantics.
//!
//! Drafts are reference in-memory overlays over an aggregate instance
//! (root + owned members).  Every draft mutation and BO View read evaluates
//! the active semantic snapshot's field/row policies; commits apply the whole
//! aggregate instance atomically after explicit validation.

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use dendro_ir::channel::Dialect;
use dendro_aef::semantic::{
    AggregateMemberDef, DraftAction, DraftPolicyDecision, DraftStatus, DraftTransactionBoundary,
    DraftViewRow, FieldMaskApplication, PolicyDef, PolicyEffect, SemanticAccessContext,
    SemanticCatalogSnapshot, SemanticExpr, SemanticFieldDef, SemanticObjectKind,
};
use serde::{Deserialize, Serialize};
use serde_json::Value as Json;

use crate::error::{SemanticError, SemanticResult};

fn draft_err(code: &'static str, message: impl Into<String>) -> SemanticError {
    SemanticError::new(code, message)
}

fn bare_entity_id(reference: &str) -> &str {
    reference.strip_prefix("entity:").unwrap_or(reference)
}

fn bare_aggregate_id(reference: &str) -> &str {
    reference.strip_prefix("aggregate:").unwrap_or(reference)
}

fn entity_ref(entity_id: &str) -> String {
    format!("entity:{entity_id}")
}

fn aggregate_ref(aggregate_id: &str) -> String {
    format!("aggregate:{aggregate_id}")
}

/// Committed aggregate instance stored by the reference draft runtime.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CommittedAggregateRecord {
    pub aggregate_id: String,
    pub root_record_key: String,
    pub snapshot_id: String,
    pub revision: u64,
    pub root: BTreeMap<String, Json>,
    /// entity ref -> member record key -> field id -> value.
    #[serde(default)]
    pub members: BTreeMap<String, BTreeMap<String, BTreeMap<String, Json>>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct AggregateDraft {
    pub(crate) boundary: DraftTransactionBoundary,
    pub(crate) root: BTreeMap<String, Json>,
    pub(crate) members: BTreeMap<String, BTreeMap<String, BTreeMap<String, Json>>>,
    /// `(entity ref, record key, field id)` written through draft mutations.
    pub(crate) dirty_fields: BTreeSet<(String, String, String)>,
}

/// Serializable state of a `DraftManager` used by persistent `DraftStore`
/// implementations.  Contains only draft/committed overlays, never DDL.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct DraftManagerState {
    pub(crate) snapshot_id: String,
    pub(crate) committed: Vec<CommittedAggregateRecord>,
    pub(crate) drafts: BTreeMap<String, AggregateDraft>,
    pub(crate) next_id: u64,
}

/// In-memory BO View draft / aggregate transaction coordinator.
#[derive(Debug)]
pub struct DraftManager {
    snapshot: Arc<SemanticCatalogSnapshot>,
    committed: BTreeMap<(String, String), CommittedAggregateRecord>,
    drafts: BTreeMap<String, AggregateDraft>,
    next_id: u64,
}

impl DraftManager {
    pub fn new(snapshot: SemanticCatalogSnapshot) -> Self {
        Self {
            snapshot: Arc::new(snapshot),
            committed: BTreeMap::new(),
            drafts: BTreeMap::new(),
            next_id: 1,
        }
    }

    pub(crate) fn export_state(&self) -> DraftManagerState {
        DraftManagerState {
            snapshot_id: self.snapshot.snapshot_id.clone(),
            committed: self.committed.values().cloned().collect(),
            drafts: self.drafts.clone(),
            next_id: self.next_id,
        }
    }

    pub(crate) fn restore_state(
        snapshot: SemanticCatalogSnapshot,
        state: DraftManagerState,
    ) -> SemanticResult<Self> {
        if state.snapshot_id != snapshot.snapshot_id {
            return Err(draft_err(
                "semantic_draft_store",
                format!(
                    "persisted draft state snapshot `{}` does not match snapshot `{}`",
                    state.snapshot_id, snapshot.snapshot_id
                ),
            ));
        }
        let mut committed = BTreeMap::new();
        for record in state.committed {
            let aggregate_id = bare_aggregate_id(&record.aggregate_id).to_string();
            if snapshot.aggregate(&aggregate_id).is_none() {
                return Err(draft_err(
                    "semantic_draft_store",
                    format!(
                        "persisted committed aggregate `{aggregate_id}` does not exist in snapshot"
                    ),
                ));
            }
            if record.root_record_key.trim().is_empty() {
                return Err(draft_err(
                    "semantic_draft_store",
                    "persisted committed aggregate record key must be non-empty",
                ));
            }
            let key = (aggregate_id.clone(), record.root_record_key.clone());
            if committed.contains_key(&key) {
                return Err(draft_err(
                    "semantic_draft_store",
                    format!(
                        "persisted committed aggregate `{aggregate_id}` has duplicate record key `{}`",
                        record.root_record_key
                    ),
                ));
            }
            let mut normalized = record;
            normalized.aggregate_id = aggregate_id;
            if normalized.snapshot_id.is_empty() {
                normalized.snapshot_id = snapshot.snapshot_id.clone();
            }
            committed.insert(key, normalized);
        }
        let mut drafts = BTreeMap::new();
        let mut max_draft_id = 0u64;
        for (draft_id, draft) in state.drafts {
            if draft_id.trim().is_empty() || draft.boundary.draft_id != draft_id {
                return Err(draft_err(
                    "semantic_draft_store",
                    format!("persisted draft `{draft_id}` has inconsistent draft_id"),
                ));
            }
            if snapshot
                .aggregate(&draft.boundary.aggregate_id)
                .is_none()
            {
                return Err(draft_err(
                    "semantic_draft_store",
                    format!(
                        "persisted draft `{draft_id}` references unknown aggregate `{}`",
                        draft.boundary.aggregate_id
                    ),
                ));
            }
            if !draft.boundary.status.is_terminal()
                && draft.boundary.snapshot_id != snapshot.snapshot_id
            {
                return Err(draft_err(
                    "semantic_draft_store",
                    format!(
                        "persisted active draft `{draft_id}` targets snapshot `{}` instead of `{}`",
                        draft.boundary.snapshot_id, snapshot.snapshot_id
                    ),
                ));
            }
            if let Some(number) = draft_id
                .strip_prefix("draft-")
                .and_then(|rest| rest.parse::<u64>().ok())
            {
                max_draft_id = max_draft_id.max(number);
            }
            drafts.insert(draft_id, draft);
        }
        let next_id = state
            .next_id
            .max(1)
            .max(max_draft_id.saturating_add(1));
        Ok(Self {
            snapshot: Arc::new(snapshot),
            committed,
            drafts,
            next_id,
        })
    }

    pub fn snapshot(&self) -> &SemanticCatalogSnapshot {
        &self.snapshot
    }

    /// Seed/replace a committed aggregate record (reference store helper).
    pub fn put_committed(&mut self, record: CommittedAggregateRecord) -> SemanticResult<()> {
        let aggregate_id = bare_aggregate_id(&record.aggregate_id).to_string();
        if self.snapshot.aggregate(&aggregate_id).is_none() {
            return Err(draft_err(
                "semantic_draft",
                format!("aggregate `{aggregate_id}` does not exist in snapshot"),
            ));
        }
        if record.root_record_key.trim().is_empty() {
            return Err(draft_err(
                "semantic_draft",
                "committed aggregate record key must be non-empty",
            ));
        }
        let mut normalized = record;
        normalized.aggregate_id = aggregate_id.clone();
        if normalized.snapshot_id.is_empty() {
            normalized.snapshot_id = self.snapshot.snapshot_id.clone();
        }
        self.committed
            .insert((aggregate_id, normalized.root_record_key.clone()), normalized);
        Ok(())
    }

    pub fn committed_record(
        &self,
        aggregate_id: &str,
        root_record_key: &str,
    ) -> Option<&CommittedAggregateRecord> {
        let aggregate_id = bare_aggregate_id(aggregate_id);
        self.committed
            .get(&(aggregate_id.to_string(), root_record_key.to_string()))
    }

    /// Begin a new draft bound to exactly one aggregate instance.
    pub fn begin_aggregate_draft(
        &mut self,
        aggregate_id: &str,
        root_record_key: &str,
    ) -> SemanticResult<DraftTransactionBoundary> {
        let aggregate_id = bare_aggregate_id(aggregate_id).trim();
        if aggregate_id.is_empty() {
            return Err(draft_err(
                "semantic_draft",
                "aggregate id must be non-empty",
            ));
        }
        if root_record_key.trim().is_empty() {
            return Err(draft_err(
                "semantic_draft",
                "aggregate root record key must be non-empty",
            ));
        }
        let aggregate = self
            .snapshot
            .aggregate(aggregate_id)
            .ok_or_else(|| {
                draft_err(
                    "semantic_draft",
                    format!("aggregate `{aggregate_id}` does not exist in snapshot"),
                )
            })?
            .clone();
        if self.snapshot.entity(&aggregate.root).is_none() {
            return Err(draft_err(
                "semantic_draft",
                format!(
                    "aggregate `{aggregate_id}` root `{}` does not resolve to an entity",
                    aggregate.root
                ),
            ));
        }
        if self.drafts.values().any(|draft| {
            draft.boundary.aggregate_id == aggregate_id
                && draft.boundary.root_record_key == root_record_key
                && !draft.boundary.status.is_terminal()
        }) {
            return Err(draft_err(
                "semantic_draft_conflict",
                format!(
                    "aggregate `{aggregate_id}` record `{root_record_key}` already has an active draft"
                ),
            ));
        }
        let member_entities = self
            .snapshot
            .draft_boundary_entities(aggregate_id)
            .unwrap_or_else(|| vec![aggregate.root.clone()]);
        let existing = self
            .committed
            .get(&(aggregate_id.to_string(), root_record_key.to_string()))
            .cloned();
        let base_revision = existing.as_ref().map(|record| record.revision).unwrap_or(0);
        let (root, members) = existing
            .map(|record| (record.root, record.members))
            .unwrap_or_default();
        let draft_id = format!("draft-{}", self.next_id);
        self.next_id += 1;
        let boundary = DraftTransactionBoundary {
            draft_id: draft_id.clone(),
            aggregate_id: aggregate_id.to_string(),
            root_entity: aggregate.root.clone(),
            root_record_key: root_record_key.to_string(),
            snapshot_id: self.snapshot.snapshot_id.clone(),
            base_revision,
            member_entities,
            status: DraftStatus::Open,
        };
        self.drafts.insert(
            draft_id,
            AggregateDraft {
                boundary: boundary.clone(),
                root,
                members,
                dirty_fields: BTreeSet::new(),
            },
        );
        Ok(boundary)
    }

    pub fn draft_boundary(&self, draft_id: &str) -> SemanticResult<&DraftTransactionBoundary> {
        self.drafts
            .get(draft_id)
            .map(|draft| &draft.boundary)
            .ok_or_else(|| {
                draft_err(
                    "semantic_draft",
                    format!("draft `{draft_id}` does not exist"),
                )
            })
    }

    pub fn draft_status(&self, draft_id: &str) -> Option<DraftStatus> {
        self.drafts.get(draft_id).map(|draft| draft.boundary.status)
    }

    /// Update one root aggregate field under open-draft and write-policy gates.
    pub fn set_root_field(
        &mut self,
        draft_id: &str,
        field_id: &str,
        value: Json,
        access: &SemanticAccessContext,
    ) -> SemanticResult<()> {
        let root_entity = self.draft_boundary(draft_id)?.root_entity.clone();
        self.set_field(draft_id, &root_entity, None, field_id, value, access)
    }

    /// Update one owned-member field within the draft's aggregate boundary.
    pub fn set_member_field(
        &mut self,
        draft_id: &str,
        entity_id: &str,
        member_key: &str,
        field_id: &str,
        value: Json,
        access: &SemanticAccessContext,
    ) -> SemanticResult<()> {
        if member_key.trim().is_empty() {
            return Err(draft_err(
                "semantic_draft_boundary",
                "member record key must be non-empty",
            ));
        }
        let entity = if entity_id.starts_with("entity:") {
            entity_id.to_string()
        } else {
            entity_ref(entity_id)
        };
        self.set_field(draft_id, &entity, Some(member_key), field_id, value, access)
    }

    fn set_field(
        &mut self,
        draft_id: &str,
        entity: &str,
        member_key: Option<&str>,
        field_id: &str,
        value: Json,
        access: &SemanticAccessContext,
    ) -> SemanticResult<()> {
        let snapshot = self.snapshot.clone();
        let draft = self.drafts.get(draft_id).ok_or_else(|| {
            draft_err(
                "semantic_draft",
                format!("draft `{draft_id}` does not exist"),
            )
        })?;
        if !draft.boundary.status.is_mutable() {
            return Err(draft_err(
                "semantic_draft_state",
                format!(
                    "draft `{draft_id}` is {:?}; mutations require an open draft",
                    draft.boundary.status
                ),
            ));
        }
        let boundary = draft.boundary.clone();
        if !boundary.member_entities.iter().any(|candidate| candidate == entity) {
            return Err(draft_err(
                "semantic_draft_boundary",
                format!(
                    "entity `{entity}` is outside aggregate `{}` transaction boundary",
                    boundary.aggregate_id
                ),
            ));
        }
        let entity_id = bare_entity_id(entity);
        let field = snapshot
            .entity_field(entity_id, field_id)
            .ok_or_else(|| {
                draft_err(
                    "semantic_draft_field",
                    format!("field `{field_id}` does not exist on entity `{entity_id}`"),
                )
            })?
            .clone();
        if field.derived.is_some() {
            return Err(draft_err(
                "semantic_draft_field",
                format!("derived field `{}` is read-only in drafts", field.id),
            ));
        }
        if !field.writable {
            return Err(draft_err(
                "semantic_draft_field",
                format!("field `{}` is not writable", field.id),
            ));
        }
        let is_root = entity == boundary.root_entity;
        let record_key = if is_root {
            boundary.root_record_key.clone()
        } else {
            let key = member_key.ok_or_else(|| {
                draft_err(
                    "semantic_draft_boundary",
                    format!("member entity `{entity}` requires a member record key"),
                )
            })?;
            if let Some(member) = snapshot
                .aggregate_member_defs(&boundary.aggregate_id)
                .into_iter()
                .find(|member| member.entity == entity)
            {
                let _ = member; // member resolved in this aggregate boundary
            } else {
                return Err(draft_err(
                    "semantic_draft_boundary",
                    format!(
                        "entity `{entity}` is not an owned member of aggregate `{}`",
                        boundary.aggregate_id
                    ),
                ));
            }
            key.to_string()
        };
        let mut candidate = if is_root {
            draft.root.clone()
        } else {
            draft
                .members
                .get(entity)
                .and_then(|records| records.get(&record_key))
                .cloned()
                .unwrap_or_default()
        };
        candidate.insert(field.id.clone(), value);

        let policies = policies_for_entities(&snapshot, &boundary.aggregate_id, entity_id);
        let decision = field_policy_decision(&field, &policies, access, DraftAction::Write);
        if !decision.allowed {
            return Err(draft_err(
                "semantic_draft_denied",
                format!(
                    "write to field `{}` on `{entity}` denied: {}",
                    field.id,
                    decision.reasons.join("; ")
                ),
            ));
        }
        if !row_policy_allows(
            &snapshot,
            entity_id,
            &policies,
            &candidate,
            access,
            DraftAction::Write,
        )? {
            return Err(draft_err(
                "semantic_draft_denied",
                format!(
                    "write to `{entity}` key `{record_key}` denied by row policy"
                ),
            ));
        }
        let draft = self
            .drafts
            .get_mut(draft_id)
            .expect("draft checked above");
        if is_root {
            draft.root = candidate;
        } else {
            draft
                .members
                .entry(entity.to_string())
                .or_default()
                .insert(record_key.clone(), candidate);
        }
        draft
            .dirty_fields
            .insert((entity.to_string(), record_key, field.id.clone()));
        Ok(())
    }

    /// Remove one owned member row under the draft's write-policy closure.
    pub fn remove_member(
        &mut self,
        draft_id: &str,
        entity_id: &str,
        member_key: &str,
        access: &SemanticAccessContext,
    ) -> SemanticResult<bool> {
        let entity = if entity_id.starts_with("entity:") {
            entity_id.to_string()
        } else {
            entity_ref(entity_id)
        };
        let snapshot = self.snapshot.clone();
        let draft = self.drafts.get(draft_id).ok_or_else(|| {
            draft_err(
                "semantic_draft",
                format!("draft `{draft_id}` does not exist"),
            )
        })?;
        if !draft.boundary.status.is_mutable() {
            return Err(draft_err(
                "semantic_draft_state",
                format!(
                    "draft `{draft_id}` is {:?}; mutations require an open draft",
                    draft.boundary.status
                ),
            ));
        }
        if entity == draft.boundary.root_entity {
            return Err(draft_err(
                "semantic_draft_boundary",
                "aggregate root cannot be removed as a member",
            ));
        }
        if !draft.boundary.member_entities.iter().any(|candidate| candidate == &entity) {
            return Err(draft_err(
                "semantic_draft_boundary",
                format!(
                    "entity `{entity}` is outside aggregate `{}` transaction boundary",
                    draft.boundary.aggregate_id
                ),
            ));
        }
        let existing = draft
            .members
            .get(&entity)
            .and_then(|records| records.get(member_key))
            .cloned();
        if let Some(row) = existing {
            let policies = policies_for_entities(
                &snapshot,
                &draft.boundary.aggregate_id,
                bare_entity_id(&entity),
            );
            if !row_policy_allows(
                &snapshot,
                bare_entity_id(&entity),
                &policies,
                &row,
                access,
                DraftAction::Write,
            )? {
                return Err(draft_err(
                    "semantic_draft_denied",
                    format!(
                        "removal of `{entity}` key `{member_key}` denied by row policy"
                    ),
                ));
            }
        }
        let removed = self
            .drafts
            .get_mut(draft_id)
            .expect("draft checked above")
            .members
            .get_mut(&entity)
            .and_then(|records| records.remove(member_key))
            .is_some();
        Ok(removed)
    }

    /// Validate an open draft: required fields, member join boundary, and
    /// write field/row policies on every dirty field.
    pub fn validate_draft(
        &mut self,
        draft_id: &str,
        access: &SemanticAccessContext,
    ) -> SemanticResult<()> {
        let snapshot = self.snapshot.clone();
        let draft = self.drafts.get(draft_id).ok_or_else(|| {
            draft_err(
                "semantic_draft",
                format!("draft `{draft_id}` does not exist"),
            )
        })?;
        if !matches!(draft.boundary.status, DraftStatus::Open | DraftStatus::Validated) {
            return Err(draft_err(
                "semantic_draft_state",
                format!(
                    "draft `{draft_id}` is {:?}; only open drafts can be validated",
                    draft.boundary.status
                ),
            ));
        }
        validate_draft_content(&snapshot, draft, access)?;
        let draft = self
            .drafts
            .get_mut(draft_id)
            .expect("draft checked above");
        draft.boundary.status = DraftStatus::Validated;
        Ok(())
    }

    /// Atomically commit a validated draft to the committed aggregate store.
    pub fn commit_draft(
        &mut self,
        draft_id: &str,
        access: &SemanticAccessContext,
    ) -> SemanticResult<CommittedAggregateRecord> {
        let snapshot = self.snapshot.clone();
        let draft = self.drafts.get(draft_id).ok_or_else(|| {
            draft_err(
                "semantic_draft",
                format!("draft `{draft_id}` does not exist"),
            )
        })?;
        if draft.boundary.status != DraftStatus::Validated {
            return Err(draft_err(
                "semantic_draft_state",
                format!(
                    "draft `{draft_id}` is {:?}; commit requires validated status",
                    draft.boundary.status
                ),
            ));
        }
        validate_draft_content(&snapshot, draft, access)?;
        let current_revision = self
            .committed
            .get(&(
                draft.boundary.aggregate_id.clone(),
                draft.boundary.root_record_key.clone(),
            ))
            .map(|record| record.revision)
            .unwrap_or(0);
        if current_revision != draft.boundary.base_revision {
            return Err(draft_err(
                "semantic_draft_revision_conflict",
                format!(
                    "aggregate `{}` record `{}` base revision {} does not match current committed revision {current_revision}",
                    draft.boundary.aggregate_id,
                    draft.boundary.root_record_key,
                    draft.boundary.base_revision
                ),
            ));
        }
        let record = CommittedAggregateRecord {
            aggregate_id: draft.boundary.aggregate_id.clone(),
            root_record_key: draft.boundary.root_record_key.clone(),
            snapshot_id: draft.boundary.snapshot_id.clone(),
            revision: draft.boundary.base_revision.saturating_add(1),
            root: draft.root.clone(),
            members: draft.members.clone(),
        };
        let draft = self
            .drafts
            .get_mut(draft_id)
            .expect("draft checked above");
        self.committed.insert(
            (
                record.aggregate_id.clone(),
                record.root_record_key.clone(),
            ),
            record.clone(),
        );
        draft.boundary.status = DraftStatus::Committed;
        Ok(record)
    }

    /// Discard an open or validated draft without changing committed state.
    pub fn discard_draft(&mut self, draft_id: &str) -> SemanticResult<()> {
        let draft = self.drafts.get_mut(draft_id).ok_or_else(|| {
            draft_err(
                "semantic_draft",
                format!("draft `{draft_id}` does not exist"),
            )
        })?;
        if !matches!(draft.boundary.status, DraftStatus::Open | DraftStatus::Validated) {
            return Err(draft_err(
                "semantic_draft_state",
                format!(
                    "draft `{draft_id}` is {:?}; only open or validated drafts can be discarded",
                    draft.boundary.status
                ),
            ));
        }
        draft.boundary.status = DraftStatus::Discarded;
        Ok(())
    }

    /// Remove terminal (committed/discarded) drafts from the manager while
    /// preserving committed aggregate records.  Returns the number removed.
    pub fn prune_terminal_drafts(&mut self) -> usize {
        let terminal: Vec<String> = self
            .drafts
            .iter()
            .filter(|(_, draft)| draft.boundary.status.is_terminal())
            .map(|(id, _)| id.clone())
            .collect();
        let count = terminal.len();
        for draft_id in terminal {
            self.drafts.remove(&draft_id);
        }
        count
    }

    /// Read a BO View over a draft overlay, enforcing field and row policies.
    pub fn read_draft_bo_view(
        &self,
        draft_id: &str,
        view_id: &str,
        dialect: Dialect,
        access: &SemanticAccessContext,
    ) -> SemanticResult<Option<DraftViewRow>> {
        let draft = self.drafts.get(draft_id).ok_or_else(|| {
            draft_err(
                "semantic_draft",
                format!("draft `{draft_id}` does not exist"),
            )
        })?;
        if draft.boundary.status.is_terminal() {
            return Err(draft_err(
                "semantic_draft_state",
                format!(
                    "draft `{draft_id}` is {:?}; draft view reads require open/validated draft",
                    draft.boundary.status
                ),
            ));
        }
        read_view_row(
            &self.snapshot,
            view_id,
            &draft.boundary.aggregate_id,
            &draft.boundary.root_record_key,
            &draft.boundary.root_entity,
            &draft.root,
            dialect,
            access,
        )
    }

    /// Read a BO View over committed aggregate state, enforcing field and row
    /// policies against the same active snapshot.
    pub fn read_committed_bo_view(
        &self,
        aggregate_id: &str,
        root_record_key: &str,
        view_id: &str,
        dialect: Dialect,
        access: &SemanticAccessContext,
    ) -> SemanticResult<Option<DraftViewRow>> {
        let aggregate_id = bare_aggregate_id(aggregate_id);
        let aggregate = self.snapshot.aggregate(aggregate_id).ok_or_else(|| {
            draft_err(
                "semantic_draft",
                format!("aggregate `{aggregate_id}` does not exist in snapshot"),
            )
        })?;
        let root_entity = aggregate.root.clone();
        let Some(record) = self
            .committed
            .get(&(aggregate_id.to_string(), root_record_key.to_string()))
        else {
            return Ok(None);
        };
        read_view_row(
            &self.snapshot,
            view_id,
            aggregate_id,
            &record.root_record_key,
            &root_entity,
            &record.root,
            dialect,
            access,
        )
    }
}

pub(crate) fn policies_for_entities(
    snapshot: &SemanticCatalogSnapshot,
    aggregate_id: &str,
    entity_id: &str,
) -> Vec<PolicyDef> {
    let resources: BTreeSet<String> = [
        entity_ref(entity_id),
        aggregate_ref(bare_aggregate_id(aggregate_id)),
    ]
    .into_iter()
    .collect();
    let mut policies: Vec<PolicyDef> = snapshot
        .policies
        .values()
        .filter(|policy| resources.contains(&policy.resource))
        .cloned()
        .collect();
    policies.sort_by(|a, b| a.id.cmp(&b.id));
    policies
}

pub(crate) fn policy_applies(
    policy: &PolicyDef,
    action: DraftAction,
    access: &SemanticAccessContext,
) -> bool {
    let action_name = match action {
        DraftAction::Read => "read",
        DraftAction::Write => "write",
    };
    let action_ok = policy.actions.is_empty()
        || policy
            .actions
            .iter()
            .any(|candidate| candidate.eq_ignore_ascii_case(action_name));
    let role_ok = policy.roles.is_empty()
        || policy
            .roles
            .iter()
            .any(|role| access.has_role(role));
    action_ok && role_ok
}

fn field_names(field: &SemanticFieldDef) -> Vec<String> {
    let mut names = vec![field.id.clone(), field.exposed_name().to_string()];
    names.extend(field.aliases.iter().cloned());
    names.sort();
    names.dedup();
    names
}

fn policy_targets_field(policy: &PolicyDef, names: &[String]) -> bool {
    policy.fields.is_empty()
        || policy.fields.iter().any(|reference| {
            let target = reference
                .rsplit_once('#')
                .map(|(_, field)| field)
                .unwrap_or(reference.as_str());
            names
                .iter()
                .any(|name| name.eq_ignore_ascii_case(target))
        })
}

fn field_policy_decision_names(
    names: &[String],
    sensitive: bool,
    policy_fields: &[PolicyDef],
    access: &SemanticAccessContext,
    action: DraftAction,
    field_label: &str,
) -> DraftPolicyDecision {
    let applicable: Vec<&PolicyDef> = policy_fields
        .iter()
        .filter(|policy| policy_applies(policy, action, access))
        .collect();
    let matching: Vec<&PolicyDef> = applicable
        .into_iter()
        .filter(|policy| !policy.fields.is_empty() || policy.condition.is_none())
        .filter(|policy| policy_targets_field(policy, names))
        .collect();
    let mut reasons = Vec::new();
    if let Some(deny) = matching
        .iter()
        .find(|policy| policy.effect == PolicyEffect::Deny)
    {
        reasons.push(format!(
            "field `{field_label}` denied by policy `{}`",
            deny.id
        ));
    } else if sensitive && !matching.iter().any(|policy| policy.effect == PolicyEffect::Allow) {
        reasons.push(format!(
            "sensitive field `{field_label}` requires a matching allow policy"
        ));
    }
    let allowed = reasons.is_empty();
    DraftPolicyDecision {
        action,
        allowed,
        denied_fields: if allowed {
            Vec::new()
        } else {
            vec![field_label.to_string()]
        },
        row_allowed: true,
        reasons,
    }
}

pub(crate) fn field_policy_decision(
    field: &SemanticFieldDef,
    policies: &[PolicyDef],
    access: &SemanticAccessContext,
    action: DraftAction,
) -> DraftPolicyDecision {
    field_policy_decision_names(
        &field_names(field),
        field.sensitive,
        policies,
        access,
        action,
        &field.id,
    )
}

pub(crate) fn row_policy_allows(
    snapshot: &SemanticCatalogSnapshot,
    entity_id: &str,
    policies: &[PolicyDef],
    row: &BTreeMap<String, Json>,
    access: &SemanticAccessContext,
    action: DraftAction,
) -> SemanticResult<bool> {
    for policy in policies
        .iter()
        .filter(|policy| policy_applies(policy, action, access))
    {
        let Some(condition) = &policy.condition else {
            continue;
        };
        let visible = evaluate_condition(snapshot, entity_id, row, condition)?;
        match policy.effect {
            PolicyEffect::Allow if !visible => return Ok(false),
            PolicyEffect::Deny if visible => return Ok(false),
            _ => {}
        }
    }
    Ok(true)
}

pub(crate) fn evaluate_condition(
    snapshot: &SemanticCatalogSnapshot,
    entity_id: &str,
    row: &BTreeMap<String, Json>,
    expr: &SemanticExpr,
) -> SemanticResult<bool> {
    match evaluate_json_expr(snapshot, entity_id, row, expr.value(), 0)? {
        Json::Bool(value) => Ok(value),
        Json::Null => Ok(false),
        other => Err(draft_err(
            "semantic_draft_expr",
            format!("policy condition must evaluate to boolean, got {other}"),
        )),
    }
}

pub(crate) fn evaluate_json_expr(
    snapshot: &SemanticCatalogSnapshot,
    entity_id: &str,
    row: &BTreeMap<String, Json>,
    value: &Json,
    depth: usize,
) -> SemanticResult<Json> {
    if depth > 32 {
        return Err(draft_err(
            "semantic_draft_expr",
            "policy condition exceeds maximum nesting depth",
        ));
    }
    let Some(obj) = value.as_object() else {
        return Err(draft_err(
            "semantic_draft_expr",
            "policy condition node must be a structured expression object",
        ));
    };
    let op = obj
        .get("op")
        .and_then(Json::as_str)
        .filter(|op| !op.trim().is_empty())
        .ok_or_else(|| {
            draft_err(
                "semantic_draft_expr",
                "policy condition node requires a non-empty `op`",
            )
        })?;
    match op {
        "literal" => Ok(obj.get("value").cloned().unwrap_or(Json::Null)),
        "field" => {
            let reference = obj
                .get("ref")
                .and_then(Json::as_str)
                .filter(|text| !text.trim().is_empty())
                .ok_or_else(|| {
                    draft_err(
                        "semantic_draft_expr",
                        "field expression requires non-empty `ref`",
                    )
                })?;
            let (owner, field_name) = match reference.split_once('#') {
                Some((prefix, field)) => (Some(prefix), field),
                None => (None, reference),
            };
            if let Some(owner) = owner {
                let owner = owner
                    .strip_prefix("entity:")
                    .or_else(|| owner.strip_prefix("extension:"))
                    .unwrap_or(owner);
                if owner == entity_id {
                    // direct owner match
                } else if owner != entity_id {
                    // Some policies reference a different owner explicitly;
                    // resolve only when it matches the target entity.
                    return Err(draft_err(
                        "semantic_draft_expr",
                        format!(
                            "policy field ref `{reference}` does not target `{entity_id}`"
                        ),
                    ));
                }
            }
            let field = snapshot.entity_field(entity_id, field_name).ok_or_else(|| {
                draft_err(
                    "semantic_draft_expr",
                    format!(
                        "policy field ref `{reference}` does not resolve on `{entity_id}`"
                    ),
                )
            })?;
            Ok(row.get(&field.id).cloned().unwrap_or(Json::Null))
        }
        "eq" | "ne" | "lt" | "le" | "gt" | "ge" => {
            let args = expr_args(obj, op)?;
            if args.len() != 2 {
                return Err(draft_err(
                    "semantic_draft_expr",
                    format!("expression op `{op}` expects exactly 2 args"),
                ));
            }
            let left = evaluate_json_expr(snapshot, entity_id, row, &args[0], depth + 1)?;
            let right = evaluate_json_expr(snapshot, entity_id, row, &args[1], depth + 1)?;
            let result = match op {
                "eq" => json_equal(&left, &right),
                "ne" => !json_equal(&left, &right),
                _ => {
                    let ordering = json_compare(&left, &right).ok_or_else(|| {
                        draft_err(
                            "semantic_draft_expr",
                            format!(
                                "expression op `{op}` cannot compare {left} and {right}"
                            ),
                        )
                    })?;
                    match op {
                        "lt" => ordering == Ordering::Less,
                        "le" => ordering != Ordering::Greater,
                        "gt" => ordering == Ordering::Greater,
                        "ge" => ordering != Ordering::Less,
                        _ => unreachable!(),
                    }
                }
            };
            Ok(Json::Bool(result))
        }
        "and" | "or" => {
            let args = expr_args(obj, op)?;
            if args.is_empty() {
                return Err(draft_err(
                    "semantic_draft_expr",
                    format!("expression op `{op}` requires at least one arg"),
                ));
            }
            let mut result = op == "and";
            for arg in args {
                let value = evaluate_json_expr(snapshot, entity_id, row, arg, depth + 1)?;
                let boolean = match value {
                    Json::Bool(value) => value,
                    other => {
                        return Err(draft_err(
                            "semantic_draft_expr",
                            format!("expression op `{op}` expects boolean operands, got {other}"),
                        ))
                    }
                };
                if op == "and" {
                    result &= boolean;
                } else {
                    result |= boolean;
                }
            }
            Ok(Json::Bool(result))
        }
        "not" => {
            let args = expr_args(obj, op)?;
            if args.len() != 1 {
                return Err(draft_err(
                    "semantic_draft_expr",
                    "expression op `not` expects exactly 1 arg",
                ));
            }
            let value = evaluate_json_expr(snapshot, entity_id, row, &args[0], depth + 1)?;
            match value {
                Json::Bool(value) => Ok(Json::Bool(!value)),
                other => Err(draft_err(
                    "semantic_draft_expr",
                    format!("expression op `not` expects boolean operand, got {other}"),
                )),
            }
        }
        "upper" | "lower" => {
            let args = expr_args(obj, op)?;
            if args.len() != 1 {
                return Err(draft_err(
                    "semantic_draft_expr",
                    format!("expression op `{op}` expects exactly 1 arg"),
                ));
            }
            let value = evaluate_json_expr(snapshot, entity_id, row, &args[0], depth + 1)?;
            match value {
                Json::String(text) => Ok(Json::String(if op == "upper" {
                    text.to_uppercase()
                } else {
                    text.to_lowercase()
                })),
                Json::Null => Ok(Json::Null),
                other => Err(draft_err(
                    "semantic_draft_expr",
                    format!("expression op `{op}` expects string value, got {other}"),
                )),
            }
        }
        other => Err(draft_err(
            "semantic_draft_expr",
            format!("unsupported policy condition op `{other}` in draft evaluation"),
        )),
    }
}

fn expr_args<'a>(
    obj: &'a serde_json::Map<String, Json>,
    op: &str,
) -> SemanticResult<&'a [Json]> {
    obj.get("args")
        .and_then(Json::as_array)
        .map(Vec::as_slice)
        .ok_or_else(|| {
            draft_err(
                "semantic_draft_expr",
                format!("expression op `{op}` requires `args` array"),
            )
        })
}

fn json_equal(left: &Json, right: &Json) -> bool {
    match (left, right) {
        (Json::Number(a), Json::Number(b)) => a.as_f64() == b.as_f64(),
        _ => left == right,
    }
}

fn json_compare(left: &Json, right: &Json) -> Option<Ordering> {
    match (left, right) {
        (Json::Number(a), Json::Number(b)) => a.as_f64()?.partial_cmp(&b.as_f64()?),
        (Json::String(a), Json::String(b)) => Some(a.cmp(b)),
        (Json::Bool(a), Json::Bool(b)) => Some(a.cmp(b)),
        _ => None,
    }
}

fn validate_draft_content(
    snapshot: &SemanticCatalogSnapshot,
    draft: &AggregateDraft,
    access: &SemanticAccessContext,
) -> SemanticResult<()> {
    let aggregate_id = &draft.boundary.aggregate_id;
    let root_entity = bare_entity_id(&draft.boundary.root_entity);
    validate_record_fields(snapshot, root_entity, &draft.root)?;
    validate_member_joins(snapshot, draft)?;

    // Re-check write policies on every dirty field/row using final values.
    for (entity, record_key, field_id) in &draft.dirty_fields {
        let entity_id = bare_entity_id(entity);
        let Some(row) = draft_row(draft, entity, record_key) else {
            continue; // removed member rows
        };
        let Some(field) = snapshot.entity_field(entity_id, field_id) else {
            return Err(draft_err(
                "semantic_draft_validation",
                format!("dirty field `{field_id}` disappeared on `{entity_id}`"),
            ));
        };
        let policies = policies_for_entities(snapshot, aggregate_id, entity_id);
        let decision = field_policy_decision(field, &policies, access, DraftAction::Write);
        if !decision.allowed {
            return Err(draft_err(
                "semantic_draft_denied",
                format!(
                    "write to field `{}` on `{entity}` denied: {}",
                    field.id,
                    decision.reasons.join("; ")
                ),
            ));
        }
        if !row_policy_allows(
            snapshot,
            entity_id,
            &policies,
            row,
            access,
            DraftAction::Write,
        )? {
            return Err(draft_err(
                "semantic_draft_denied",
                format!("write to `{entity}` key `{record_key}` denied by row policy"),
            ));
        }
    }
    for (entity, records) in &draft.members {
        let entity_id = bare_entity_id(entity);
        for (key, row) in records {
            validate_record_fields(snapshot, entity_id, row)?;
            let policies = policies_for_entities(snapshot, aggregate_id, entity_id);
            if !row_policy_allows(
                snapshot,
                entity_id,
                &policies,
                row,
                access,
                DraftAction::Write,
            )? {
                return Err(draft_err(
                    "semantic_draft_denied",
                    format!("write to `{entity}` key `{key}` denied by row policy"),
                ));
            }
        }
    }
    Ok(())
}

fn draft_row<'a>(
    draft: &'a AggregateDraft,
    entity: &str,
    record_key: &str,
) -> Option<&'a BTreeMap<String, Json>> {
    if entity == draft.boundary.root_entity {
        if record_key == draft.boundary.root_record_key {
            Some(&draft.root)
        } else {
            None
        }
    } else {
        draft
            .members
            .get(entity)
            .and_then(|records| records.get(record_key))
    }
}

fn validate_record_fields(
    snapshot: &SemanticCatalogSnapshot,
    entity_id: &str,
    row: &BTreeMap<String, Json>,
) -> SemanticResult<()> {
    for (field, kind) in snapshot.entity_fields(entity_id) {
        if field.derived.is_some()
            || kind == dendro_aef::semantic::ResolvedColumnKind::Derived
        {
            continue;
        }
        match row.get(&field.id) {
            Some(Json::Null) if !field.nullable => {
                return Err(draft_err(
                    "semantic_draft_validation",
                    format!(
                        "field `{}` on `entity:{entity_id}` is non-nullable",
                        field.id
                    ),
                ));
            }
            Some(_) => {}
            None if !field.nullable && field.default.is_none() => {
                return Err(draft_err(
                    "semantic_draft_validation",
                    format!(
                        "required field `{}` on `entity:{entity_id}` is missing",
                        field.id
                    ),
                ));
            }
            None => {}
        }
    }
    Ok(())
}

fn validate_member_joins(
    snapshot: &SemanticCatalogSnapshot,
    draft: &AggregateDraft,
) -> SemanticResult<()> {
    let aggregate_id = &draft.boundary.aggregate_id;
    let root_entity = bare_entity_id(&draft.boundary.root_entity);
    let members: Vec<AggregateMemberDef> = snapshot.aggregate_member_defs(aggregate_id);
    for member_def in members {
        let Some(records) = draft.members.get(&member_def.entity) else {
            continue;
        };
        let member_entity = bare_entity_id(&member_def.entity);
        for (member_key, member_row) in records {
            for (member_ref, parent_ref) in member_def
                .join
                .member_fields
                .iter()
                .zip(&member_def.join.parent_fields)
            {
                let member_field_name = member_ref
                    .rsplit_once('#')
                    .map(|(_, field)| field)
                    .unwrap_or(member_ref.as_str());
                let parent_field_name = parent_ref
                    .rsplit_once('#')
                    .map(|(_, field)| field)
                    .unwrap_or(parent_ref.as_str());
                let member_field = snapshot
                    .entity_field(member_entity, member_field_name)
                    .ok_or_else(|| {
                        draft_err(
                            "semantic_draft_boundary",
                            format!(
                                "aggregate member join field `{member_ref}` does not resolve"
                            ),
                        )
                    })?;
                let parent_field = snapshot
                    .entity_field(root_entity, parent_field_name)
                    .ok_or_else(|| {
                        draft_err(
                            "semantic_draft_boundary",
                            format!(
                                "aggregate root join field `{parent_ref}` does not resolve"
                            ),
                        )
                    })?;
                let member_value = member_row.get(&member_field.id);
                let parent_value = draft.root.get(&parent_field.id);
                if member_value.is_none()
                    || parent_value.is_none()
                    || member_value == Some(&Json::Null)
                    || parent_value == Some(&Json::Null)
                    || member_value != parent_value
                {
                    return Err(draft_err(
                        "semantic_draft_boundary",
                        format!(
                            "member `{}` key `{member_key}` field `{}` does not match aggregate root `{}` field `{}`",
                            member_def.entity,
                            member_field.id,
                            draft.boundary.root_entity,
                            parent_field.id
                        ),
                    ));
                }
            }
        }
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn read_view_row(
    snapshot: &SemanticCatalogSnapshot,
    view_id: &str,
    aggregate_id: &str,
    record_key: &str,
    root_entity_ref: &str,
    root: &BTreeMap<String, Json>,
    dialect: Dialect,
    access: &SemanticAccessContext,
) -> SemanticResult<Option<DraftViewRow>> {
    let view = snapshot.view(view_id).ok_or_else(|| {
        draft_err(
            "semantic_draft_view",
            format!("view `{view_id}` does not exist in snapshot"),
        )
    })?;
    let root_entity = bare_entity_id(root_entity_ref);
    let target_ok = match view.target.split_once(':') {
        Some(("aggregate", target)) => target == bare_aggregate_id(aggregate_id),
        Some(("entity", target)) => target == root_entity,
        _ => false,
    };
    if !target_ok {
        return Err(draft_err(
            "semantic_draft_boundary",
            format!(
                "view `{}` target `{}` does not match aggregate `{}` instance",
                view.id, view.target, aggregate_id
            ),
        ));
    }
    let resolved = snapshot
        .resolve_relation(&view.id, dialect)
        .map_err(|error| {
            draft_err(
                "semantic_draft_view",
                format!("resolve view `{}`: {}", view.id, error.message),
            )
        })?
        .ok_or_else(|| {
            draft_err(
                "semantic_draft_view",
                format!("view `{}` has no binding for dialect {}", view.id, dialect.name()),
            )
        })?;
    if resolved.object_kind != SemanticObjectKind::View {
        return Err(draft_err(
            "semantic_draft_view",
            format!("`{}` did not resolve as a semantic view", view.id),
        ));
    }
    if !row_policy_allows(
        snapshot,
        root_entity,
        &resolved.policies,
        root,
        access,
        DraftAction::Read,
    )? {
        return Ok(None);
    }
    let include_all = view.select.is_empty()
        || view
            .select
            .iter()
            .any(|item| item.path.trim() == "*");
    let mut values = BTreeMap::new();
    let mut mask_applications = Vec::new();
    for column in &resolved.columns {
        if !include_all {
            let selected = view.select.iter().any(|item| {
                column.matches_name(&item.path)
                    || item.path == column.field_id
                    || item.path.ends_with(&format!("#{}", column.field_id))
            });
            if !selected {
                continue;
            }
        }
        let excluded = view.exclude.iter().any(|excluded| {
            excluded == "*"
                || excluded == &column.field_id
                || column.matches_name(excluded)
        });
        if excluded {
            continue;
        }
        if column.expr.is_some() || column.json_path.is_some() || column.join.is_some() {
            return Err(draft_err(
                "semantic_draft_view",
                format!(
                    "view field `{}` uses expression/json/join mapping not materialized in draft BO view reads",
                    column.field_id
                ),
            ));
        }
        let field_def = snapshot.entity_field(root_entity, &column.field_id);
        let mut names = vec![column.field_id.clone(), column.logical_name.clone()];
        names.extend(column.aliases.iter().cloned());
        if let Some(field_def) = field_def {
            names.extend(field_names(field_def));
        }
        names.sort();
        names.dedup();
        let sensitive = column.sensitive || field_def.is_some_and(|field| field.sensitive);
        let decision = field_policy_decision_names(
            &names,
            sensitive,
            &resolved.policies,
            access,
            DraftAction::Read,
            &column.field_id,
        );
        if !decision.allowed {
            return Err(draft_err(
                "semantic_draft_denied",
                format!(
                    "read of view field `{}` on `{}` denied: {}",
                    column.field_id,
                    resolved.object_id,
                    decision.reasons.join("; ")
                ),
            ));
        }
        let value = root
            .get(&column.field_id)
            .or_else(|| field_def.and_then(|field| root.get(&field.id)))
            .cloned()
            .unwrap_or(Json::Null);
        let output_name = view
            .select
            .iter()
            .find_map(|item| {
                if item.alias.is_some()
                    && (column.matches_name(&item.path)
                        || item.path == column.field_id
                        || item.path.ends_with(&format!("#{}", column.field_id)))
                {
                    item.alias.clone()
                } else {
                    None
                }
            })
            .unwrap_or_else(|| column.logical_name.clone());
        let value = if let Some((policy_id, mask)) = crate::masking::mask_for_policies(
            &resolved.policies,
            access,
            &names,
            &column.field_id,
        ) {
            mask_applications.push(FieldMaskApplication {
                field_id: column.field_id.clone(),
                policy_id,
                kind: mask.kind().to_string(),
            });
            crate::masking::apply_mask_value(&value, &mask)
        } else {
            value
        };
        values.insert(output_name, value);
    }
    Ok(Some(DraftViewRow {
        view_id: view.id.clone(),
        aggregate_id: bare_aggregate_id(aggregate_id).to_string(),
        record_key: record_key.to_string(),
        values,
        masks: mask_applications,
    }))
}
