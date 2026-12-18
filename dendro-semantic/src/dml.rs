//! Minimal INSERT / UPDATE / DELETE execution with semantic field and row
//! policy enforcement over a reference in-memory row store.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use dendro_ir::channel::Dialect;
use dendro_ir::meta::TableName;
use dendro_aef::semantic::{
    resolve_policy_rls_lane, DmlPolicyDecision, DraftAction, NativeRlsAttestation, PolicyDef,
    RlsLane, SemanticAccessContext, SemanticCatalogSnapshot, SemanticDmlKind, SemanticExpr,
};
use serde_json::Value as Json;

use crate::draft::{
    evaluate_condition, field_policy_decision, policy_applies, row_policy_allows,
};
use crate::error::{SemanticError, SemanticResult};

#[derive(Debug, Clone, PartialEq)]
pub struct DmlExecutionResult {
    pub kind: SemanticDmlKind,
    pub entity_id: String,
    pub binding_id: Option<String>,
    pub physical_relation: Option<TableName>,
    pub matched_rows: usize,
    pub affected_rows: usize,
    pub skipped_rows: usize,
    pub decision: DmlPolicyDecision,
}

/// Reference in-memory DML executor enforcing semantic write field policies
/// and write row policies (including predicate read-field authorization).
#[derive(Debug)]
pub struct SemanticDmlExecutor {
    snapshot: Arc<SemanticCatalogSnapshot>,
    dialect: Dialect,
    rows: BTreeMap<String, Vec<BTreeMap<String, Json>>>,
    native_rls_attestation: Option<NativeRlsAttestation>,
}

impl SemanticDmlExecutor {
    pub fn new(snapshot: SemanticCatalogSnapshot, dialect: Dialect) -> Self {
        Self {
            snapshot: Arc::new(snapshot),
            dialect,
            rows: BTreeMap::new(),
            native_rls_attestation: None,
        }
    }

    /// Supply an explicit database-native RLS attestation.  Policies using the
    /// `native_rls` lane require a matching PG attestation covering both the
    /// policy id and the bound physical relation; other dialects fail closed.
    /// The reference executor still evaluates the semantic condition in
    /// memory as defense-in-depth while validating the native lane contract.
    pub fn with_native_rls_attestation(mut self, attestation: NativeRlsAttestation) -> Self {
        self.native_rls_attestation = Some(attestation);
        self
    }

    pub fn snapshot(&self) -> &SemanticCatalogSnapshot {
        &self.snapshot
    }

    pub fn rows(&self, entity_id: &str) -> Option<&[BTreeMap<String, Json>]> {
        let entity_id = bare_entity_id(entity_id);
        self.rows.get(entity_id).map(Vec::as_slice)
    }

    /// Seed/replace stored rows (test/reference bootstrap; values are
    /// normalized to canonical field ids).  No policy enforcement is applied
    /// to seeded committed state.
    pub fn seed_rows(
        &mut self,
        entity_id: &str,
        rows: Vec<BTreeMap<String, Json>>,
    ) -> SemanticResult<()> {
        let entity_id = bare_entity_id(entity_id);
        if self.snapshot.entity(entity_id).is_none() {
            return Err(dml_err(
                "semantic_dml",
                format!("entity `{entity_id}` does not exist in snapshot"),
            ));
        }
        let mut normalized = Vec::with_capacity(rows.len());
        for row in rows {
            normalized.push(normalize_row(&self.snapshot, entity_id, &row)?);
        }
        self.rows.insert(entity_id.to_string(), normalized);
        Ok(())
    }

    pub fn execute_insert(
        &mut self,
        entity_id: &str,
        values: &BTreeMap<String, Json>,
        access: &SemanticAccessContext,
    ) -> SemanticResult<DmlExecutionResult> {
        let entity_id = bare_entity_id(entity_id);
        let entity = self.require_entity(entity_id)?;
        let policies = entity_policies(&self.snapshot, entity_id);
        self.validate_native_rls_policies(
            entity_id,
            &policies,
            access,
            &[DraftAction::Write],
        )?;
        let binding = self.binding_info(entity_id)?;
        let assignments = normalize_writable_assignments(
            &self.snapshot,
            entity_id,
            values,
            &policies,
            access,
        )?;
        validate_row_fields(&self.snapshot, entity_id, &assignments)?;
        if !row_policy_allows(
            &self.snapshot,
            entity_id,
            &policies,
            &assignments,
            access,
            DraftAction::Write,
        )? {
            return Err(dml_err(
                "semantic_dml_denied",
                format!(
                    "insert into `entity:{entity_id}` denied by write row policy"
                ),
            ));
        }
        let _ = entity;
        self.rows
            .entry(entity_id.to_string())
            .or_default()
            .push(assignments);
        Ok(DmlExecutionResult {
            kind: SemanticDmlKind::Insert,
            entity_id: entity_id.to_string(),
            binding_id: binding.0,
            physical_relation: binding.1,
            matched_rows: 1,
            affected_rows: 1,
            skipped_rows: 0,
            decision: DmlPolicyDecision {
                kind: SemanticDmlKind::Insert,
                target: format!("entity:{entity_id}"),
                allowed: true,
                denied_fields: Vec::new(),
                matched_rows: 1,
                affected_rows: 1,
                skipped_rows: 0,
                reasons: Vec::new(),
            },
        })
    }

    pub fn execute_update(
        &mut self,
        entity_id: &str,
        assignments: &BTreeMap<String, Json>,
        predicate: Option<&SemanticExpr>,
        access: &SemanticAccessContext,
    ) -> SemanticResult<DmlExecutionResult> {
        let entity_id = bare_entity_id(entity_id);
        let _ = self.require_entity(entity_id)?;
        let policies = entity_policies(&self.snapshot, entity_id);
        self.validate_native_rls_policies(
            entity_id,
            &policies,
            access,
            &[DraftAction::Read, DraftAction::Write],
        )?;
        let binding = self.binding_info(entity_id)?;
        let canonical =
            normalize_writable_assignments(&self.snapshot, entity_id, assignments, &policies, access)?;
        if let Some(predicate) = predicate {
            authorize_predicate_reads(&self.snapshot, entity_id, &policies, access, predicate)?;
        }
        let existing = self.rows.get(entity_id).cloned().unwrap_or_default();
        let mut next_rows = Vec::with_capacity(existing.len());
        let mut matched = 0usize;
        let mut affected = 0usize;
        let mut skipped = 0usize;
        for row in existing {
            let predicate_matches = match predicate {
                Some(predicate) => evaluate_condition(&self.snapshot, entity_id, &row, predicate)?,
                None => true,
            };
            if !predicate_matches {
                next_rows.push(row);
                continue;
            }
            matched += 1;
            if !row_policy_allows(
                &self.snapshot,
                entity_id,
                &policies,
                &row,
                access,
                DraftAction::Write,
            )? {
                skipped += 1;
                next_rows.push(row);
                continue;
            }
            let mut candidate = row.clone();
            for (field_id, value) in &canonical {
                candidate.insert(field_id.clone(), value.clone());
            }
            validate_row_fields(&self.snapshot, entity_id, &candidate)?;
            if !row_policy_allows(
                &self.snapshot,
                entity_id,
                &policies,
                &candidate,
                access,
                DraftAction::Write,
            )? {
                return Err(dml_err(
                    "semantic_dml_denied",
                    format!(
                        "updated row for `entity:{entity_id}` violates write row policy"
                    ),
                ));
            }
            next_rows.push(candidate);
            affected += 1;
        }
        self.rows.insert(entity_id.to_string(), next_rows);
        Ok(DmlExecutionResult {
            kind: SemanticDmlKind::Update,
            entity_id: entity_id.to_string(),
            binding_id: binding.0,
            physical_relation: binding.1,
            matched_rows: matched,
            affected_rows: affected,
            skipped_rows: skipped,
            decision: DmlPolicyDecision {
                kind: SemanticDmlKind::Update,
                target: format!("entity:{entity_id}"),
                allowed: true,
                denied_fields: Vec::new(),
                matched_rows: matched,
                affected_rows: affected,
                skipped_rows: skipped,
                reasons: if skipped > 0 {
                    vec![format!("{skipped} row(s) filtered by write row policy")]
                } else {
                    Vec::new()
                },
            },
        })
    }

    pub fn execute_delete(
        &mut self,
        entity_id: &str,
        predicate: Option<&SemanticExpr>,
        access: &SemanticAccessContext,
    ) -> SemanticResult<DmlExecutionResult> {
        let entity_id = bare_entity_id(entity_id);
        let _ = self.require_entity(entity_id)?;
        let policies = entity_policies(&self.snapshot, entity_id);
        self.validate_native_rls_policies(
            entity_id,
            &policies,
            access,
            &[DraftAction::Read, DraftAction::Write],
        )?;
        let binding = self.binding_info(entity_id)?;
        if let Some(predicate) = predicate {
            authorize_predicate_reads(&self.snapshot, entity_id, &policies, access, predicate)?;
        }
        let existing = self.rows.get(entity_id).cloned().unwrap_or_default();
        let mut next_rows = Vec::with_capacity(existing.len());
        let mut matched = 0usize;
        let mut affected = 0usize;
        let mut skipped = 0usize;
        for row in existing {
            let predicate_matches = match predicate {
                Some(predicate) => evaluate_condition(&self.snapshot, entity_id, &row, predicate)?,
                None => true,
            };
            if !predicate_matches {
                next_rows.push(row);
                continue;
            }
            matched += 1;
            if !row_policy_allows(
                &self.snapshot,
                entity_id,
                &policies,
                &row,
                access,
                DraftAction::Write,
            )? {
                skipped += 1;
                next_rows.push(row);
                continue;
            }
            affected += 1;
        }
        self.rows.insert(entity_id.to_string(), next_rows);
        Ok(DmlExecutionResult {
            kind: SemanticDmlKind::Delete,
            entity_id: entity_id.to_string(),
            binding_id: binding.0,
            physical_relation: binding.1,
            matched_rows: matched,
            affected_rows: affected,
            skipped_rows: skipped,
            decision: DmlPolicyDecision {
                kind: SemanticDmlKind::Delete,
                target: format!("entity:{entity_id}"),
                allowed: true,
                denied_fields: Vec::new(),
                matched_rows: matched,
                affected_rows: affected,
                skipped_rows: skipped,
                reasons: if skipped > 0 {
                    vec![format!("{skipped} row(s) filtered by write row policy")]
                } else {
                    Vec::new()
                },
            },
        })
    }

    fn validate_native_rls_policies(
        &self,
        entity_id: &str,
        policies: &[PolicyDef],
        access: &SemanticAccessContext,
        actions: &[DraftAction],
    ) -> SemanticResult<()> {
        if !policies
            .iter()
            .any(|policy| policy.lane == Some(RlsLane::NativeRls))
        {
            return Ok(());
        }
        let binding = self
            .snapshot
            .binding_for_entity(entity_id, self.dialect)
            .map_err(|error| dml_err("semantic_dml", error.message))?;
        let physical_relation = binding.as_ref().map(|binding| {
            let table = binding.relation_table_name();
            match &table.schema {
                Some(schema) if !schema.is_empty() => format!("{schema}.{}", table.name),
                _ => table.name.clone(),
            }
        });
        for policy in policies {
            if policy.lane != Some(RlsLane::NativeRls) {
                continue;
            }
            if !actions
                .iter()
                .any(|action| policy_applies(policy, *action, access))
            {
                continue;
            }
            let relation = physical_relation.as_deref().ok_or_else(|| {
                dml_err(
                    "semantic_dml_rls",
                    format!(
                        "native_rls policy `{}` on `entity:{entity_id}` requires a physical binding for attestation",
                        policy.id
                    ),
                )
            })?;
            resolve_policy_rls_lane(
                self.dialect,
                policy,
                relation,
                self.native_rls_attestation.as_ref(),
            )
            .map_err(|error| dml_err("semantic_dml_rls", error.message))?;
        }
        Ok(())
    }

    fn require_entity(&self, entity_id: &str) -> SemanticResult<()> {
        if self.snapshot.entity(entity_id).is_none() {
            return Err(dml_err(
                "semantic_dml",
                format!("entity `{entity_id}` does not exist in snapshot"),
            ));
        }
        Ok(())
    }

    fn binding_info(&self, entity_id: &str) -> SemanticResult<(Option<String>, Option<TableName>)> {
        let binding = self
            .snapshot
            .binding_for_entity(entity_id, self.dialect)
            .map_err(|error| dml_err("semantic_dml", error.message))?;
        Ok(match binding {
            Some(binding) => (
                Some(binding.id.clone()),
                Some(binding.relation_table_name()),
            ),
            None => (None, None),
        })
    }
}

fn dml_err(code: &'static str, message: impl Into<String>) -> SemanticError {
    SemanticError::new(code, message)
}

fn bare_entity_id(reference: &str) -> &str {
    reference.strip_prefix("entity:").unwrap_or(reference)
}

fn entity_policies(snapshot: &SemanticCatalogSnapshot, entity_id: &str) -> Vec<PolicyDef> {
    let entity_ref = format!("entity:{entity_id}");
    let mut resources: BTreeSet<String> = BTreeSet::new();
    resources.insert(entity_ref.clone());
    for aggregate in snapshot.aggregates.values() {
        if aggregate.root == entity_ref {
            resources.insert(aggregate.aggregate_ref());
        }
    }
    let mut policies: Vec<PolicyDef> = snapshot
        .policies
        .values()
        .filter(|policy| resources.contains(&policy.resource))
        .cloned()
        .collect();
    policies.sort_by(|a, b| a.id.cmp(&b.id));
    policies
}

fn normalize_row(
    snapshot: &SemanticCatalogSnapshot,
    entity_id: &str,
    values: &BTreeMap<String, Json>,
) -> SemanticResult<BTreeMap<String, Json>> {
    let mut out = BTreeMap::new();
    for (name, value) in values {
        let field = snapshot.entity_field(entity_id, name).ok_or_else(|| {
            dml_err(
                "semantic_dml_field",
                format!("field `{name}` does not exist on entity `{entity_id}`"),
            )
        })?;
        out.insert(field.id.clone(), value.clone());
    }
    Ok(out)
}

fn normalize_writable_assignments(
    snapshot: &SemanticCatalogSnapshot,
    entity_id: &str,
    values: &BTreeMap<String, Json>,
    policies: &[PolicyDef],
    access: &SemanticAccessContext,
) -> SemanticResult<BTreeMap<String, Json>> {
    let mut out = BTreeMap::new();
    for (name, value) in values {
        let field = snapshot.entity_field(entity_id, name).ok_or_else(|| {
            dml_err(
                "semantic_dml_field",
                format!("field `{name}` does not exist on entity `{entity_id}`"),
            )
        })?;
        if field.derived.is_some() || !field.writable {
            return Err(dml_err(
                "semantic_dml_field",
                format!("field `{}` on `entity:{entity_id}` is not writable", field.id),
            ));
        }
        let decision = field_policy_decision(field, policies, access, DraftAction::Write);
        if !decision.allowed {
            return Err(dml_err(
                "semantic_dml_denied",
                format!(
                    "write to field `{}` on `entity:{entity_id}` denied: {}",
                    field.id,
                    decision.reasons.join("; ")
                ),
            ));
        }
        if out.insert(field.id.clone(), value.clone()).is_some() {
            return Err(dml_err(
                "semantic_dml_field",
                format!("field `{}` assigned more than once", field.id),
            ));
        }
    }
    Ok(out)
}

fn validate_row_fields(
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
                return Err(dml_err(
                    "semantic_dml_validation",
                    format!("field `{}` on `entity:{entity_id}` is non-nullable", field.id),
                ));
            }
            Some(_) => {}
            None if !field.nullable && field.default.is_none() => {
                return Err(dml_err(
                    "semantic_dml_validation",
                    format!("required field `{}` on `entity:{entity_id}` is missing", field.id),
                ));
            }
            None => {}
        }
    }
    Ok(())
}

fn collect_predicate_fields(
    snapshot: &SemanticCatalogSnapshot,
    entity_id: &str,
    value: &Json,
    out: &mut BTreeSet<String>,
) -> SemanticResult<()> {
    let Some(obj) = value.as_object() else {
        return Ok(());
    };
    if obj.get("op").and_then(Json::as_str) == Some("field") {
        let reference = obj.get("ref").and_then(Json::as_str).ok_or_else(|| {
            dml_err(
                "semantic_dml_predicate",
                "predicate field expression requires a string `ref`",
            )
        })?;
        let field_name = reference
            .rsplit_once('#')
            .map(|(_, field)| field)
            .unwrap_or(reference);
        let field = snapshot.entity_field(entity_id, field_name).ok_or_else(|| {
            dml_err(
                "semantic_dml_predicate",
                format!(
                    "predicate field ref `{reference}` does not resolve on `entity:{entity_id}`"
                ),
            )
        })?;
        out.insert(field.id.clone());
    }
    for key in ["args", "input"] {
        if let Some(child) = obj.get(key) {
            match child {
                Json::Array(items) => {
                    for item in items {
                        collect_predicate_fields(snapshot, entity_id, item, out)?;
                    }
                }
                Json::Object(_) => collect_predicate_fields(snapshot, entity_id, child, out)?,
                _ => {}
            }
        }
    }
    Ok(())
}

fn authorize_predicate_reads(
    snapshot: &SemanticCatalogSnapshot,
    entity_id: &str,
    policies: &[PolicyDef],
    access: &SemanticAccessContext,
    predicate: &SemanticExpr,
) -> SemanticResult<()> {
    let mut fields = BTreeSet::new();
    collect_predicate_fields(snapshot, entity_id, predicate.value(), &mut fields)?;
    for field_id in fields {
        let field = snapshot
            .entity_field(entity_id, &field_id)
            .ok_or_else(|| {
                dml_err(
                    "semantic_dml_predicate",
                    format!("predicate field `{field_id}` resolved away"),
                )
            })?;
        let decision = field_policy_decision(field, policies, access, DraftAction::Read);
        if !decision.allowed {
            return Err(dml_err(
                "semantic_dml_denied",
                format!(
                    "read of predicate field `{}` on `entity:{entity_id}` denied: {}",
                    field.id,
                    decision.reasons.join("; ")
                ),
            ));
        }
    }
    Ok(())
}
