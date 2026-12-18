//! Reference aggregate-instance write runtime with atomic commit/rollback,
//! optimistic concurrency, idempotency and transactional outbox.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use dendro_aef::semantic::{
    AggregateDeletePolicy, AggregateMutationKind, AggregateWriteReceipt, AggregateWriteRequest,
    DraftAction, OutboxEvent, PolicyDef, SemanticAccessContext, SemanticCatalogSnapshot,
};
use serde_json::Value as Json;
use sha2::{Digest, Sha256};

use crate::draft::CommittedAggregateRecord;
use crate::draft::{field_policy_decision, policies_for_entities, row_policy_allows};
use crate::error::{SemanticError, SemanticResult};

fn write_err(code: &'static str, message: impl Into<String>) -> SemanticError {
    SemanticError::new(code, message)
}

fn bare_reference(reference: &str) -> &str {
    reference
        .strip_prefix("entity:")
        .or_else(|| reference.strip_prefix("aggregate:"))
        .unwrap_or(reference)
}

fn entity_ref(reference: &str) -> String {
    format!("entity:{}", bare_reference(reference))
}

fn request_digest(request: &AggregateWriteRequest) -> SemanticResult<String> {
    let bytes = serde_json::to_vec(request).map_err(|error| {
        write_err(
            "semantic_write",
            format!("encode aggregate write request digest: {error}"),
        )
    })?;
    let digest = Sha256::digest(&bytes);
    Ok(digest.iter().map(|byte| format!("{byte:02x}")).collect())
}

#[derive(Debug, Clone)]
struct IdempotencyEntry {
    digest: String,
    receipt: AggregateWriteReceipt,
}

/// One committed or idempotently replayed aggregate write result.
#[derive(Debug, Clone, PartialEq)]
pub struct AggregateWriteOutcome {
    pub receipt: AggregateWriteReceipt,
    /// Current aggregate record after an upsert/replay or aggregate
    /// soft-delete; `None` for a physical delete.
    pub record: Option<CommittedAggregateRecord>,
}

/// Reference in-memory aggregate write runtime.
///
/// Every `execute` validates the complete aggregate instance (root + owned
/// members, join consistency, field/row write policies) before staging the
/// mutation: any failure leaves records, revisions, idempotency entries and
/// outbox events untouched.  Committed writes bump the aggregate revision,
/// persist an outbox event atomically with the record, and are replay-safe by
/// idempotency key.
#[derive(Debug)]
pub struct AggregateWriteRuntime {
    snapshot: Arc<SemanticCatalogSnapshot>,
    records: BTreeMap<(String, String), CommittedAggregateRecord>,
    revisions: BTreeMap<(String, String), u64>,
    idempotency: BTreeMap<String, IdempotencyEntry>,
    outbox: Vec<OutboxEvent>,
}

impl AggregateWriteRuntime {
    pub fn new(snapshot: SemanticCatalogSnapshot) -> Self {
        Self {
            snapshot: Arc::new(snapshot),
            records: BTreeMap::new(),
            revisions: BTreeMap::new(),
            idempotency: BTreeMap::new(),
            outbox: Vec::new(),
        }
    }

    pub fn snapshot(&self) -> &SemanticCatalogSnapshot {
        &self.snapshot
    }

    pub fn record(
        &self,
        aggregate_id: &str,
        root_record_key: &str,
    ) -> Option<&CommittedAggregateRecord> {
        let aggregate_id = bare_reference(aggregate_id).to_string();
        self.records
            .get(&(aggregate_id, root_record_key.to_string()))
    }

    pub fn revision(&self, aggregate_id: &str, root_record_key: &str) -> Option<u64> {
        let aggregate_id = bare_reference(aggregate_id).to_string();
        self.revisions
            .get(&(aggregate_id, root_record_key.to_string()))
            .copied()
    }

    pub fn outbox_events(&self) -> &[OutboxEvent] {
        &self.outbox
    }

    fn record_policies(&self, aggregate_id: &str, entity_id: &str) -> Vec<PolicyDef> {
        policies_for_entities(&self.snapshot, aggregate_id, entity_id)
    }

    fn normalize_fields(
        &self,
        aggregate_id: &str,
        entity_id: &str,
        raw: &BTreeMap<String, Json>,
        access: &SemanticAccessContext,
    ) -> SemanticResult<BTreeMap<String, Json>> {
        let policies = self.record_policies(aggregate_id, entity_id);
        let mut out = BTreeMap::new();
        for (name, value) in raw {
            let field = self.snapshot.entity_field(entity_id, name).ok_or_else(|| {
                write_err(
                    "semantic_write_field",
                    format!("field `{name}` does not exist on entity `{entity_id}`"),
                )
            })?;
            if field.derived.is_some() || !field.writable {
                return Err(write_err(
                    "semantic_write_field",
                    format!(
                        "field `{}` on `entity:{entity_id}` is not writable",
                        field.id
                    ),
                ));
            }
            let decision = field_policy_decision(field, &policies, access, DraftAction::Write);
            if !decision.allowed {
                return Err(write_err(
                    "semantic_write_denied",
                    format!(
                        "write to field `{}` on `entity:{entity_id}` denied: {}",
                        field.id,
                        decision.reasons.join("; ")
                    ),
                ));
            }
            if out.insert(field.id.clone(), value.clone()).is_some() {
                return Err(write_err(
                    "semantic_write_field",
                    format!("field `{}` assigned more than once", field.id),
                ));
            }
        }
        Ok(out)
    }

    fn validate_record_shape(
        &self,
        entity_id: &str,
        row: &BTreeMap<String, Json>,
    ) -> SemanticResult<()> {
        for (field, kind) in self.snapshot.entity_fields(entity_id) {
            if field.derived.is_some() || kind == dendro_aef::semantic::ResolvedColumnKind::Derived {
                continue;
            }
            match row.get(&field.id) {
                Some(Json::Null) if !field.nullable => {
                    return Err(write_err(
                        "semantic_write_validation",
                        format!(
                            "field `{}` on `entity:{entity_id}` is non-nullable",
                            field.id
                        ),
                    ));
                }
                Some(_) => {}
                None if !field.nullable && field.default.is_none() => {
                    return Err(write_err(
                        "semantic_write_validation",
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

    fn validate_row_policy(
        &self,
        aggregate_id: &str,
        entity_id: &str,
        row: &BTreeMap<String, Json>,
        access: &SemanticAccessContext,
    ) -> SemanticResult<()> {
        let policies = self.record_policies(aggregate_id, entity_id);
        if !row_policy_allows(
            &self.snapshot,
            entity_id,
            &policies,
            row,
            access,
            DraftAction::Write,
        )? {
            return Err(write_err(
                "semantic_write_denied",
                format!("write to `entity:{entity_id}` denied by row policy"),
            ));
        }
        Ok(())
    }

    fn apply_soft_delete_marker(
        &self,
        aggregate_id: &str,
        entity_id: &str,
        row: &BTreeMap<String, Json>,
        field_name: Option<&str>,
        marker_value: Option<&Json>,
        access: &SemanticAccessContext,
        label: &str,
    ) -> SemanticResult<BTreeMap<String, Json>> {
        let field_name = field_name.ok_or_else(|| {
            write_err(
                "semantic_write_delete_policy",
                format!("{label}: soft_delete requires a configured softDeleteField"),
            )
        })?;
        let field = self
            .snapshot
            .entity_field(entity_id, field_name)
            .cloned()
            .ok_or_else(|| {
                write_err(
                    "semantic_write_delete_policy",
                    format!(
                        "{label}: softDeleteField `{field_name}` does not exist on entity `{entity_id}`"
                    ),
                )
            })?;
        if field.derived.is_some() || !field.writable {
            return Err(write_err(
                "semantic_write_delete_policy",
                format!(
                    "{label}: softDeleteField `{}` on entity `{entity_id}` must be writable and non-derived",
                    field.id
                ),
            ));
        }
        let policies = self.record_policies(aggregate_id, entity_id);
        let decision = field_policy_decision(&field, &policies, access, DraftAction::Write);
        if !decision.allowed {
            return Err(write_err(
                "semantic_write_denied",
                format!(
                    "write to soft-delete marker field `{}` on `entity:{entity_id}` denied: {}",
                    field.id,
                    decision.reasons.join("; ")
                ),
            ));
        }
        let mut candidate = row.clone();
        candidate.insert(
            field.id.clone(),
            marker_value.cloned().unwrap_or(Json::Bool(true)),
        );
        self.validate_row_policy(aggregate_id, entity_id, &candidate, access)?;
        Ok(candidate)
    }

    fn validate_member_joins(
        &self,
        aggregate_id: &str,
        root_entity_id: &str,
        root_row: &BTreeMap<String, Json>,
        members: &BTreeMap<String, BTreeMap<String, BTreeMap<String, Json>>>,
    ) -> SemanticResult<()> {
        for member_def in self.snapshot.aggregate_member_defs(aggregate_id) {
            let member_entity_ref = entity_ref(&member_def.entity);
            let member_entity_id = bare_reference(&member_def.entity).to_string();
            let Some(records) = members.get(&member_entity_ref) else {
                continue;
            };
            let default_parent_ref = format!("entity:{root_entity_id}");
            let parent_ref = member_def
                .parent
                .as_deref()
                .unwrap_or(default_parent_ref.as_str());
            let parent_entity_id = bare_reference(parent_ref).to_string();
            for (record_key, member_row) in records {
                let mut pairs = Vec::new();
                for (member_field_ref, parent_field_ref) in member_def
                    .join
                    .member_fields
                    .iter()
                    .zip(&member_def.join.parent_fields)
                {
                    let member_field_name = member_field_ref
                        .rsplit_once('#')
                        .map(|(_, field)| field)
                        .unwrap_or(member_field_ref.as_str());
                    let parent_field_name = parent_field_ref
                        .rsplit_once('#')
                        .map(|(_, field)| field)
                        .unwrap_or(parent_field_ref.as_str());
                    let member_field = self
                        .snapshot
                        .entity_field(&member_entity_id, member_field_name)
                        .ok_or_else(|| {
                            write_err(
                                "semantic_write_boundary",
                                format!(
                                    "aggregate member join field `{member_field_ref}` does not resolve"
                                ),
                            )
                        })?;
                    let parent_field = self
                        .snapshot
                        .entity_field(&parent_entity_id, parent_field_name)
                        .ok_or_else(|| {
                            write_err(
                                "semantic_write_boundary",
                                format!(
                                    "aggregate parent join field `{parent_field_ref}` does not resolve"
                                ),
                            )
                        })?;
                    pairs.push((member_field.id.as_str(), parent_field.id.as_str()));
                }
                let matches_parent = |parent_row: &BTreeMap<String, Json>| -> bool {
                    pairs.iter().all(|(member_field, parent_field)| {
                        let member_value = member_row.get(*member_field);
                        let parent_value = parent_row.get(*parent_field);
                        member_value.is_some()
                            && parent_value.is_some()
                            && member_value != Some(&Json::Null)
                            && parent_value != Some(&Json::Null)
                            && member_value == parent_value
                    })
                };
                let matched = if parent_entity_id == root_entity_id {
                    matches_parent(root_row)
                } else if let Some(parent_records) = members.get(&entity_ref(&parent_entity_id)) {
                    parent_records.values().any(matches_parent)
                } else {
                    false
                };
                if !matched {
                    return Err(write_err(
                        "semantic_write_boundary",
                        format!(
                            "member `{member_entity_ref}` key `{record_key}` join fields do not match parent `entity:{parent_entity_id}`"
                        ),
                    ));
                }
            }
        }
        Ok(())
    }

    pub fn execute(
        &mut self,
        request: &AggregateWriteRequest,
        access: &SemanticAccessContext,
    ) -> SemanticResult<AggregateWriteOutcome> {
        let aggregate_id = bare_reference(request.aggregate_id.trim()).to_string();
        if aggregate_id.is_empty() {
            return Err(write_err(
                "semantic_write",
                "aggregate write request requires a non-empty aggregate_id",
            ));
        }
        if request.root_record_key.trim().is_empty() {
            return Err(write_err(
                "semantic_write",
                "aggregate write request requires a non-empty root_record_key",
            ));
        }
        if request
            .idempotency_key
            .as_deref()
            .is_some_and(|key| key.trim().is_empty())
        {
            return Err(write_err(
                "semantic_write",
                "idempotency_key must be non-empty when present",
            ));
        }
        let digest = request_digest(request)?;
        let key = (aggregate_id.clone(), request.root_record_key.clone());

        // Idempotent replay is checked before optimistic concurrency so a
        // retried request returns its original receipt even after the revision
        // has advanced.
        if let Some(idempotency_key) = &request.idempotency_key {
            if let Some(entry) = self.idempotency.get(idempotency_key) {
                if entry.digest != digest {
                    return Err(write_err(
                        "semantic_write_idempotency",
                        format!(
                            "idempotency key `{idempotency_key}` was already used for a different aggregate write request"
                        ),
                    ));
                }
                let mut receipt = entry.receipt.clone();
                receipt.replayed = true;
                let record = if entry.receipt.kind == AggregateMutationKind::Delete {
                    None
                } else {
                    self.records.get(&key).cloned()
                };
                return Ok(AggregateWriteOutcome { receipt, record });
            }
        }

        let Some(aggregate) = self.snapshot.aggregate(&aggregate_id).cloned() else {
            return Err(write_err(
                "semantic_write_boundary",
                format!("aggregate `{aggregate_id}` does not exist in snapshot"),
            ));
        };
        let root_entity_id = bare_reference(&aggregate.root).to_string();
        let current_revision = self.revisions.get(&key).copied().unwrap_or(0);
        let existing = self.records.get(&key).cloned();
        match request.expected_revision {
            Some(expected) => {
                if expected != current_revision {
                    return Err(write_err(
                        "semantic_write_concurrency",
                        format!(
                            "aggregate `{aggregate_id}` key `{}` expected revision {expected}, current revision is {current_revision}",
                            request.root_record_key
                        ),
                    ));
                }
            }
            None => {
                if request.kind == AggregateMutationKind::Delete {
                    return Err(write_err(
                        "semantic_write_concurrency",
                        "aggregate delete requires an explicit expected_revision",
                    ));
                }
                if current_revision != 0 {
                    return Err(write_err(
                        "semantic_write_concurrency",
                        format!(
                            "aggregate `{aggregate_id}` key `{}` already exists at revision {current_revision}; use expected_revision",
                            request.root_record_key
                        ),
                    ));
                }
            }
        }

        let new_revision = current_revision.saturating_add(1);
        let mut next_records = self.records.clone();
        let mut next_revisions = self.revisions.clone();
        let mut next_idempotency = self.idempotency.clone();
        let mut next_outbox = self.outbox.clone();
        let (record, event_type, delete_mode) = match request.kind {
            AggregateMutationKind::Upsert => {
                let root =
                    self.normalize_fields(&aggregate_id, &root_entity_id, &request.root, access)?;
                self.validate_record_shape(&root_entity_id, &root)?;
                self.validate_row_policy(&aggregate_id, &root_entity_id, &root, access)?;

                let allowed_members: BTreeSet<String> = self
                    .snapshot
                    .aggregate_member_defs(&aggregate_id)
                    .into_iter()
                    .map(|member| entity_ref(&member.entity))
                    .collect();
                let mut normalized_members: BTreeMap<
                    String,
                    BTreeMap<String, BTreeMap<String, Json>>,
                > = BTreeMap::new();
                for (member_ref, records) in &request.members {
                    let canonical_ref = entity_ref(member_ref);
                    if !allowed_members.contains(&canonical_ref) {
                        return Err(write_err(
                            "semantic_write_boundary",
                            format!(
                                "member `{member_ref}` is not an owned member of aggregate `{aggregate_id}`"
                            ),
                        ));
                    }
                    let member_entity_id = bare_reference(&canonical_ref).to_string();
                    let mut normalized_records = BTreeMap::new();
                    for (record_key, raw_fields) in records {
                        if record_key.trim().is_empty() {
                            return Err(write_err(
                                "semantic_write_boundary",
                                format!("member `{canonical_ref}` record key must be non-empty"),
                            ));
                        }
                        let fields = self.normalize_fields(
                            &aggregate_id,
                            &member_entity_id,
                            raw_fields,
                            access,
                        )?;
                        self.validate_record_shape(&member_entity_id, &fields)?;
                        self.validate_row_policy(
                            &aggregate_id,
                            &member_entity_id,
                            &fields,
                            access,
                        )?;
                        normalized_records.insert(record_key.clone(), fields);
                    }
                    normalized_members.insert(canonical_ref, normalized_records);
                }
                self.validate_member_joins(
                    &aggregate_id,
                    &root_entity_id,
                    &root,
                    &normalized_members,
                )?;
                let record = CommittedAggregateRecord {
                    aggregate_id: aggregate_id.clone(),
                    root_record_key: request.root_record_key.clone(),
                    snapshot_id: self.snapshot.snapshot_id.clone(),
                    revision: new_revision,
                    root,
                    members: normalized_members,
                };
                next_records.insert(key.clone(), record.clone());
                next_revisions.insert(key.clone(), new_revision);
                (Some(record), "aggregate.upserted", None)
            }
            AggregateMutationKind::Delete => {
                if !request.root.is_empty() || !request.members.is_empty() {
                    return Err(write_err(
                        "semantic_write_validation",
                        "aggregate delete request must not carry root/member field payloads",
                    ));
                }
                let Some(existing_record) = existing.clone() else {
                    return Err(write_err(
                        "semantic_write_missing",
                        format!(
                            "aggregate `{aggregate_id}` key `{}` does not exist",
                            request.root_record_key
                        ),
                    ));
                };
                self.validate_row_policy(
                    &aggregate_id,
                    &root_entity_id,
                    &existing_record.root,
                    access,
                )?;
                for (member_ref, records) in &existing_record.members {
                    let member_entity_id = bare_reference(member_ref).to_string();
                    for row in records.values() {
                        self.validate_row_policy(&aggregate_id, &member_entity_id, row, access)?;
                    }
                }
                if aggregate.delete_policy == AggregateDeletePolicy::Restrict
                    && existing_record
                        .members
                        .values()
                        .any(|records| !records.is_empty())
                {
                    return Err(write_err(
                        "semantic_write_delete_restricted",
                        format!(
                            "delete of aggregate `{aggregate_id}` key `{}` is restricted: owned member rows exist",
                            request.root_record_key
                        ),
                    ));
                }
                let member_defs = self.snapshot.aggregate_member_defs(&aggregate_id);
                let mut next_members = existing_record.members.clone();
                for (member_ref, rows) in &existing_record.members {
                    let Some(member_def) = member_defs
                        .iter()
                        .find(|member| entity_ref(&member.entity) == *member_ref)
                    else {
                        // Defensive fallback for extension-added members: cascade.
                        next_members.remove(member_ref);
                        continue;
                    };
                    let member_entity_id = bare_reference(member_ref).to_string();
                    match member_def.delete_policy {
                        AggregateDeletePolicy::Cascade => {
                            next_members.remove(member_ref);
                        }
                        AggregateDeletePolicy::Restrict => {
                            if !rows.is_empty() {
                                return Err(write_err(
                                    "semantic_write_delete_restricted",
                                    format!(
                                        "delete of aggregate `{aggregate_id}` key `{}` is restricted by member `{member_ref}`",
                                        request.root_record_key
                                    ),
                                ));
                            }
                            next_members.remove(member_ref);
                        }
                        AggregateDeletePolicy::SoftDelete => {
                            if aggregate.delete_policy != AggregateDeletePolicy::SoftDelete {
                                return Err(write_err(
                                    "semantic_write_delete_policy",
                                    format!(
                                        "member `{member_ref}` uses soft_delete but aggregate `{aggregate_id}` deletePolicy is not soft_delete"
                                    ),
                                ));
                            }
                            let mut updated_rows = BTreeMap::new();
                            for (member_key, row) in rows {
                                let candidate = self.apply_soft_delete_marker(
                                    &aggregate_id,
                                    &member_entity_id,
                                    row,
                                    member_def.soft_delete_field.as_deref(),
                                    member_def.soft_delete_value.as_ref(),
                                    access,
                                    &format!("member `{member_ref}` key `{member_key}`"),
                                )?;
                                updated_rows.insert(member_key.clone(), candidate);
                            }
                            next_members.insert(member_ref.clone(), updated_rows);
                        }
                    }
                }
                if aggregate.delete_policy == AggregateDeletePolicy::SoftDelete {
                    let root = self.apply_soft_delete_marker(
                        &aggregate_id,
                        &root_entity_id,
                        &existing_record.root,
                        aggregate.soft_delete_field.as_deref(),
                        aggregate.soft_delete_value.as_ref(),
                        access,
                        "aggregate root",
                    )?;
                    let soft_record = CommittedAggregateRecord {
                        aggregate_id: aggregate_id.clone(),
                        root_record_key: request.root_record_key.clone(),
                        snapshot_id: self.snapshot.snapshot_id.clone(),
                        revision: new_revision,
                        root,
                        members: next_members,
                    };
                    next_records.insert(key.clone(), soft_record.clone());
                    next_revisions.insert(key.clone(), new_revision);
                    (Some(soft_record), "aggregate.deleted", Some("soft"))
                } else {
                    next_records.remove(&key);
                    next_revisions.insert(key.clone(), new_revision);
                    (None, "aggregate.deleted", Some("physical"))
                }
            }
        };

        let event_id = format!(
            "outbox:{aggregate_id}:{}:{new_revision}:{}",
            request.root_record_key,
            request.kind.as_str()
        );
        let mut payload = BTreeMap::new();
        payload.insert(
            "aggregate_id".to_string(),
            Json::String(aggregate_id.clone()),
        );
        payload.insert(
            "root_record_key".to_string(),
            Json::String(request.root_record_key.clone()),
        );
        payload.insert(
            "kind".to_string(),
            Json::String(request.kind.as_str().to_string()),
        );
        payload.insert("revision".to_string(), Json::from(new_revision));
        payload.insert(
            "snapshot_id".to_string(),
            Json::String(self.snapshot.snapshot_id.clone()),
        );
        if let Some(delete_mode) = delete_mode {
            payload.insert(
                "delete_mode".to_string(),
                Json::String(delete_mode.to_string()),
            );
        }
        next_outbox.push(OutboxEvent {
            id: event_id.clone(),
            aggregate_id: aggregate_id.clone(),
            root_record_key: request.root_record_key.clone(),
            event_type: event_type.to_string(),
            revision: new_revision,
            snapshot_id: self.snapshot.snapshot_id.clone(),
            payload,
        });
        let receipt = AggregateWriteReceipt {
            aggregate_id: aggregate_id.clone(),
            root_record_key: request.root_record_key.clone(),
            kind: request.kind,
            snapshot_id: self.snapshot.snapshot_id.clone(),
            revision: new_revision,
            previous_revision: if current_revision == 0 {
                None
            } else {
                Some(current_revision)
            },
            replayed: false,
            idempotency_key: request.idempotency_key.clone(),
            outbox_event_ids: vec![event_id],
            request_digest: digest.clone(),
        };
        if let Some(idempotency_key) = &request.idempotency_key {
            next_idempotency.insert(
                idempotency_key.clone(),
                IdempotencyEntry {
                    digest,
                    receipt: receipt.clone(),
                },
            );
        }
        // Atomic commit point: all validation succeeded before any mutation.
        self.records = next_records;
        self.revisions = next_revisions;
        self.idempotency = next_idempotency;
        self.outbox = next_outbox;
        Ok(AggregateWriteOutcome { receipt, record })
    }
}
