//! Explicit semantic materialization and export projection.
//!
//! Plans are content-addressed projections of a compiled snapshot target
//! (entity/view/field/extension table), carrying resolved columns, applied
//! policy/mask provenance, refresh policy and snapshot version markers.
//! Building a plan, rendering SQL or writing an artifact never occurs as a
//! side effect of `compile`/`sync`/`activate`; callers must invoke the explicit
//! executor contracts in this module or `dendro-parse`'s SQL renderer.

use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use dendro_ir::channel::Dialect;
use dendro_aef::semantic::*;
use serde::{Deserialize, Serialize};
use serde_json::Value as Json;
use sha2::{Digest, Sha256};

use crate::draft::{evaluate_condition, policy_applies};
use crate::error::{SemanticError, SemanticResult};
use crate::masking::{apply_mask_value, mask_for_policies};
use crate::meta_store::SemanticSqlExecutor;
use crate::transaction::SemanticTransaction;

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

fn mat_err(message: impl Into<String>) -> SemanticError {
    SemanticError::new("semantic_materialization", message)
}

fn display_table_name(table: &dendro_ir::meta::TableName) -> String {
    match &table.schema {
        Some(schema) if !schema.is_empty() => format!("{schema}.{}", table.name),
        _ => table.name.clone(),
    }
}

/// Request describing one explicit materialization/export projection.
#[derive(Debug, Clone)]
pub struct MaterializationRequest {
    pub target: MaterializationTarget,
    pub format: MaterializationFormat,
    pub dialect: Dialect,
    /// Empty selects all target columns; otherwise field ids/names/aliases.
    pub fields: Vec<String>,
    pub physical_relation: Option<String>,
    pub refresh_policy: MaterializationRefreshPolicy,
    pub roles: Vec<String>,
}

impl MaterializationRequest {
    pub fn new(
        target: MaterializationTarget,
        format: MaterializationFormat,
        dialect: Dialect,
    ) -> Self {
        Self {
            target,
            format,
            dialect,
            fields: Vec::new(),
            physical_relation: None,
            refresh_policy: MaterializationRefreshPolicy::Manual,
            roles: Vec::new(),
        }
    }

    pub fn table(
        target: MaterializationTarget,
        physical_relation: impl Into<String>,
        dialect: Dialect,
    ) -> Self {
        let mut request = Self::new(target, MaterializationFormat::Table, dialect);
        request.physical_relation = Some(physical_relation.into());
        request
    }

    pub fn export(
        target: MaterializationTarget,
        format: MaterializationFormat,
        dialect: Dialect,
    ) -> Self {
        Self::new(target, format, dialect)
    }

    pub fn with_fields<I, S>(mut self, fields: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.fields = fields.into_iter().map(Into::into).collect();
        self
    }

    pub fn with_roles<I, S>(mut self, roles: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.roles = roles.into_iter().map(Into::into).collect();
        self
    }

    pub fn with_refresh_policy(mut self, policy: MaterializationRefreshPolicy) -> Self {
        self.refresh_policy = policy;
        self
    }
}

/// Parse a CLI/string target reference into a [`MaterializationTarget`].
pub fn parse_materialization_target(raw: &str) -> SemanticResult<MaterializationTarget> {
    let raw = raw.trim();
    if raw.is_empty() {
        return Err(mat_err("materialization target must be non-empty"));
    }
    if let Some(rest) = raw.strip_prefix("view:") {
        if rest.is_empty() {
            return Err(mat_err("view target id must be non-empty"));
        }
        return Ok(MaterializationTarget::View {
            id: rest.to_string(),
        });
    }
    if let Some(rest) = raw.strip_prefix("extension_table:") {
        if rest.is_empty() {
            return Err(mat_err("extension_table target id must be non-empty"));
        }
        return Ok(MaterializationTarget::ExtensionTable {
            id: rest.to_string(),
        });
    }
    if let Some(rest) = raw.strip_prefix("field:") {
        let (entity, field) = rest
            .split_once('#')
            .ok_or_else(|| mat_err("field target must use field:<entity>#<field> syntax"))?;
        if entity.is_empty() || field.is_empty() {
            return Err(mat_err("field target requires non-empty entity and field"));
        }
        return Ok(MaterializationTarget::Field {
            entity: entity.to_string(),
            field: field.to_string(),
        });
    }
    if let Some(rest) = raw.strip_prefix("entity:") {
        if let Some((entity, field)) = rest.split_once('#') {
            if entity.is_empty() || field.is_empty() {
                return Err(mat_err("field target requires non-empty entity and field"));
            }
            return Ok(MaterializationTarget::Field {
                entity: entity.to_string(),
                field: field.to_string(),
            });
        }
        if rest.is_empty() {
            return Err(mat_err("entity target id must be non-empty"));
        }
        return Ok(MaterializationTarget::Entity {
            id: rest.to_string(),
        });
    }
    Err(mat_err(format!(
        "materialization target `{raw}` must use entity:<id>, view:<id>, extension_table:<id>, or field:<entity>#<field>"
    )))
}

fn field_names(field: &SemanticFieldDef) -> Vec<String> {
    let mut names = vec![field.id.clone(), field.exposed_name().to_string()];
    names.extend(field.aliases.iter().cloned());
    names.sort();
    names.dedup();
    names
}

fn policy_targets_names(policy: &PolicyDef, names: &[String]) -> bool {
    policy.fields.is_empty()
        || policy.fields.iter().any(|reference| {
            let target = reference
                .rsplit_once('#')
                .map(|(_, field)| field)
                .unwrap_or(reference.as_str());
            names.iter().any(|name| name.eq_ignore_ascii_case(target))
        })
}

#[derive(Debug, Clone)]
struct SourceField {
    field_id: String,
    logical_name: String,
    aliases: Vec<String>,
    type_name: String,
    nullable: bool,
    sensitive: bool,
    names: Vec<String>,
}

impl SourceField {
    fn matches_request(&self, reference: &str) -> bool {
        let raw = reference.trim();
        let field_part = raw.rsplit_once('#').map(|(_, field)| field).unwrap_or(raw);
        self.field_id.eq_ignore_ascii_case(field_part)
            || self.logical_name.eq_ignore_ascii_case(field_part)
            || self
                .aliases
                .iter()
                .any(|alias| alias.eq_ignore_ascii_case(field_part))
            || self
                .names
                .iter()
                .any(|name| name.eq_ignore_ascii_case(field_part))
    }
}

struct ResolvedSource {
    object_id: String,
    source_entity_id: Option<String>,
    source_relation: Option<String>,
    fields: Vec<SourceField>,
    policies: Vec<PolicyDef>,
}

fn resolve_source(
    snapshot: &SemanticCatalogSnapshot,
    target: &MaterializationTarget,
    dialect: Dialect,
) -> SemanticResult<ResolvedSource> {
    let scope = SemanticScopeContext::new(dialect);
    match target {
        MaterializationTarget::Entity { id } => {
            let Some(entity) = snapshot.entity(id) else {
                return Err(mat_err(format!("entity `{id}` does not exist in snapshot")));
            };
            let resolved = snapshot
                .resolve_relation_in_scope(&entity.id, &scope)
                .map_err(|error| mat_err(error.message))?
                .ok_or_else(|| {
                    mat_err(format!(
                        "entity `{}` has no binding for dialect {}",
                        entity.id,
                        dialect.name()
                    ))
                })?;
            if resolved.object_kind != SemanticObjectKind::Entity
                || resolved.object_id != entity.entity_ref()
            {
                return Err(mat_err(format!(
                    "entity `{}` resolved to `{}` instead of the requested entity",
                    entity.id, resolved.object_id
                )));
            }
            let fields = resolved
                .columns
                .iter()
                .map(|column| source_field_from_semantic(snapshot, Some(&entity.id), None, column))
                .collect();
            Ok(ResolvedSource {
                object_id: entity.entity_ref(),
                source_entity_id: Some(entity.id.clone()),
                source_relation: Some(display_table_name(&resolved.physical_relation)),
                fields,
                policies: resolved.policies,
            })
        }
        MaterializationTarget::View { id } => {
            let Some(view) = snapshot.view(id) else {
                return Err(mat_err(format!("view `{id}` does not exist in snapshot")));
            };
            let resolved = snapshot
                .resolve_relation_in_scope(&view.id, &scope)
                .map_err(|error| mat_err(error.message))?
                .ok_or_else(|| {
                    mat_err(format!(
                        "view `{}` has no binding for dialect {}",
                        view.id,
                        dialect.name()
                    ))
                })?;
            if resolved.object_kind != SemanticObjectKind::View
                || resolved.object_id != view.view_ref()
            {
                return Err(mat_err(format!(
                    "view `{}` resolved to `{}` instead of the requested view",
                    view.id, resolved.object_id
                )));
            }
            let source_entity_id = if let Some(entity) = snapshot.entity(&view.target) {
                Some(entity.id.clone())
            } else if let Some(aggregate) = snapshot.aggregate(&view.target) {
                Some(
                    aggregate
                        .root
                        .strip_prefix("entity:")
                        .unwrap_or(&aggregate.root)
                        .to_string(),
                )
            } else {
                None
            };
            let fields = resolved
                .columns
                .iter()
                .map(|column| {
                    source_field_from_semantic(
                        snapshot,
                        source_entity_id.as_deref(),
                        Some(view),
                        column,
                    )
                })
                .collect();
            Ok(ResolvedSource {
                object_id: view.view_ref(),
                source_entity_id,
                source_relation: Some(display_table_name(&resolved.physical_relation)),
                fields,
                policies: resolved.policies,
            })
        }
        MaterializationTarget::Field { entity, field } => {
            let Some(entity_def) = snapshot.entity(entity) else {
                return Err(mat_err(format!(
                    "entity `{entity}` for field target does not exist in snapshot"
                )));
            };
            let resolved = snapshot
                .resolve_relation_in_scope(&entity_def.id, &scope)
                .map_err(|error| mat_err(error.message))?
                .ok_or_else(|| {
                    mat_err(format!(
                        "entity `{}` has no binding for dialect {}",
                        entity_def.id,
                        dialect.name()
                    ))
                })?;
            let all_fields: Vec<SourceField> = resolved
                .columns
                .iter()
                .map(|column| {
                    source_field_from_semantic(snapshot, Some(&entity_def.id), None, column)
                })
                .collect();
            let matches: Vec<&SourceField> = all_fields
                .iter()
                .filter(|candidate| candidate.matches_request(field))
                .collect();
            if matches.is_empty() {
                return Err(mat_err(format!(
                    "field `{field}` does not exist on entity `{}`",
                    entity_def.id
                )));
            }
            if matches.len() > 1 {
                return Err(mat_err(format!(
                    "field `{field}` is ambiguous on entity `{}`",
                    entity_def.id
                )));
            }
            let selected = matches[0].clone();
            Ok(ResolvedSource {
                object_id: entity_def.entity_ref(),
                source_entity_id: Some(entity_def.id.clone()),
                source_relation: Some(display_table_name(&resolved.physical_relation)),
                fields: vec![selected],
                policies: resolved.policies,
            })
        }
        MaterializationTarget::ExtensionTable { id } => {
            let Some(table) = snapshot.extension_table(id) else {
                return Err(mat_err(format!(
                    "extension table `{id}` does not exist in snapshot"
                )));
            };
            let resolved = snapshot
                .resolve_extension_table(&table.id, dialect)
                .map_err(|error| mat_err(error.message))?
                .ok_or_else(|| {
                    mat_err(format!("extension table `{}` does not resolve", table.id))
                })?;
            let mut fields = Vec::new();
            for column in &resolved.columns {
                let field_def = table.fields.iter().find(|f| f.id == column.field_id);
                let mut names = vec![column.field_id.clone(), column.logical_name.clone()];
                if let Some(field_def) = field_def {
                    names.extend(field_names(field_def));
                }
                names.sort();
                names.dedup();
                let aliases = field_def
                    .map(|field| field.aliases.clone())
                    .unwrap_or_default();
                fields.push(SourceField {
                    field_id: column.field_id.clone(),
                    logical_name: column.logical_name.clone(),
                    aliases,
                    type_name: column.type_name.clone(),
                    nullable: column.nullable,
                    sensitive: column.sensitive,
                    names,
                });
            }
            Ok(ResolvedSource {
                object_id: format!("extension_table:{}", table.id),
                source_entity_id: None,
                source_relation: resolved.physical_relation.as_ref().map(display_table_name),
                fields,
                policies: Vec::new(),
            })
        }
    }
}

fn source_field_from_semantic(
    snapshot: &SemanticCatalogSnapshot,
    source_entity_id: Option<&str>,
    view: Option<&ViewDef>,
    column: &ResolvedSemanticColumn,
) -> SourceField {
    let field_def = source_entity_id
        .and_then(|entity_id| snapshot.entity_field(entity_id, &column.field_id))
        .or_else(|| {
            view.and_then(|view| view.fields.iter().find(|field| field.id == column.field_id))
        });
    let mut names = vec![column.field_id.clone(), column.logical_name.clone()];
    names.extend(column.aliases.iter().cloned());
    if let Some(field_def) = field_def {
        names.extend(field_names(field_def));
    }
    names.sort();
    names.dedup();
    let type_name = if column.type_name.trim().is_empty() {
        field_def
            .map(|field| field.type_name.clone())
            .unwrap_or_default()
    } else {
        column.type_name.clone()
    };
    SourceField {
        field_id: column.field_id.clone(),
        logical_name: column.logical_name.clone(),
        aliases: column.aliases.clone(),
        type_name,
        nullable: field_def.map(|field| field.nullable).unwrap_or(true),
        sensitive: column.sensitive || field_def.is_some_and(|field| field.sensitive),
        names,
    }
}

fn validate_output_name(name: &str) -> SemanticResult<()> {
    let mut chars = name.chars();
    let Some(first) = chars.next() else {
        return Err(mat_err(
            "materialization output column name must be non-empty",
        ));
    };
    if !(first.is_ascii_alphabetic() || first == '_')
        || !chars.all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
    {
        return Err(mat_err(format!(
            "materialization output column `{name}` must be an ASCII identifier"
        )));
    }
    if name.len() > 128 {
        return Err(mat_err(format!(
            "materialization output column `{name}` exceeds 128 characters"
        )));
    }
    Ok(())
}

fn validate_marker_column(name: &str) -> SemanticResult<()> {
    let mut chars = name.chars();
    let Some(first) = chars.next() else {
        return Err(mat_err(
            "materialization snapshot marker column must be non-empty",
        ));
    };
    if !(first.is_ascii_alphabetic() || first == '_')
        || !chars.all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
    {
        return Err(mat_err(format!(
            "materialization snapshot marker column `{name}` must be an ASCII identifier"
        )));
    }
    Ok(())
}

fn validate_relation_name(relation: &str) -> SemanticResult<()> {
    let relation = relation.trim();
    if relation.is_empty() {
        return Err(mat_err(
            "materialization physical relation must be non-empty",
        ));
    }
    if relation.contains('\0') {
        return Err(mat_err(
            "materialization physical relation must not contain NUL bytes",
        ));
    }
    let parts: Vec<&str> = relation.split('.').collect();
    if parts.is_empty() || parts.len() > 2 || parts.iter().any(|part| part.trim().is_empty()) {
        return Err(mat_err(format!(
            "materialization physical relation `{relation}` must be table or schema.table"
        )));
    }
    for part in parts {
        if part.chars().any(char::is_whitespace) {
            return Err(mat_err(format!(
                "materialization physical relation `{relation}` must not contain whitespace"
            )));
        }
    }
    Ok(())
}

fn authorize_read_field(
    source: &ResolvedSource,
    field: &SourceField,
    access: &SemanticAccessContext,
) -> SemanticResult<()> {
    let applicable: Vec<&PolicyDef> = source
        .policies
        .iter()
        .filter(|policy| policy_applies(policy, DraftAction::Read, access))
        .collect();
    let matching: Vec<&PolicyDef> = applicable
        .into_iter()
        .filter(|policy| !policy.fields.is_empty() || policy.condition.is_none())
        .filter(|policy| policy_targets_names(policy, &field.names))
        .collect();
    if let Some(deny) = matching
        .iter()
        .find(|policy| policy.effect == PolicyEffect::Deny)
    {
        return Err(mat_err(format!(
            "materialization field `{}` on `{}` denied by policy `{}`",
            field.field_id, source.object_id, deny.id
        )));
    }
    if field.sensitive
        && !matching
            .iter()
            .any(|policy| policy.effect == PolicyEffect::Allow)
    {
        return Err(mat_err(format!(
            "materialization sensitive field `{}` on `{}` requires a matching allow policy",
            field.field_id, source.object_id
        )));
    }
    Ok(())
}

/// Deterministic content hash of a materialization plan (excluding its own
/// `plan_id`/`plan_hash` fields).
pub fn materialization_plan_hash(plan: &SemanticMaterializationPlan) -> String {
    let mut canonical = plan.clone();
    canonical.plan_id.clear();
    canonical.plan_hash.clear();
    let json = serde_json::to_vec(&canonical).unwrap_or_default();
    let digest = Sha256::digest(&json);
    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// Validate structural/hash invariants of a materialization plan.
pub fn validate_materialization_plan(plan: &SemanticMaterializationPlan) -> SemanticResult<()> {
    if plan.plan_version != MATERIALIZATION_PLAN_VERSION {
        return Err(mat_err(format!(
            "unsupported materialization plan version `{}`",
            plan.plan_version
        )));
    }
    if plan.snapshot_id.trim().is_empty() || plan.content_hash.trim().is_empty() {
        return Err(mat_err(
            "materialization plan requires non-empty snapshot id and content hash",
        ));
    }
    if plan.columns.is_empty() {
        return Err(mat_err(
            "materialization plan requires at least one projected column",
        ));
    }
    if plan.query.fields.len() != plan.columns.len() {
        return Err(mat_err(
            "materialization query fields must match projected columns",
        ));
    }
    let expected_hash = materialization_plan_hash(plan);
    if plan.plan_hash != expected_hash {
        return Err(mat_err(format!(
            "materialization plan hash `{}` does not match canonical hash `{expected_hash}`",
            plan.plan_hash
        )));
    }
    if plan.plan_id != format!("mat_{}", plan.plan_hash) {
        return Err(mat_err(format!(
            "materialization plan id `{}` does not match plan hash",
            plan.plan_id
        )));
    }
    let mut output_names = BTreeSet::new();
    for column in &plan.columns {
        validate_output_name(&column.output_name)?;
        if !output_names.insert(column.output_name.to_ascii_lowercase()) {
            return Err(mat_err(format!(
                "materialization plan repeats output column `{}`",
                column.output_name
            )));
        }
        if column.masked && (column.mask_policy_id.is_none() || column.mask.is_none()) {
            return Err(mat_err(format!(
                "materialization column `{}` is masked without mask provenance",
                column.output_name
            )));
        }
        if !column.masked && column.mask.is_some() {
            return Err(mat_err(format!(
                "materialization column `{}` carries mask metadata without masked=true",
                column.output_name
            )));
        }
    }
    validate_marker_column(&plan.snapshot_marker.snapshot_id_column)?;
    validate_marker_column(&plan.snapshot_marker.content_hash_column)?;
    if plan.columns.iter().any(|column| {
        column
            .output_name
            .eq_ignore_ascii_case(&plan.snapshot_marker.snapshot_id_column)
            || column
                .output_name
                .eq_ignore_ascii_case(&plan.snapshot_marker.content_hash_column)
    }) {
        return Err(mat_err(
            "materialization output columns collide with snapshot marker columns",
        ));
    }
    match plan.format {
        MaterializationFormat::Table => {
            let relation = plan.physical_relation.as_deref().ok_or_else(|| {
                mat_err("table materialization plan requires a physical relation")
            })?;
            validate_relation_name(relation)?;
        }
        MaterializationFormat::Json | MaterializationFormat::Csv => {
            if plan.physical_relation.is_some() {
                return Err(mat_err(
                    "export materialization plan must not declare a physical relation",
                ));
            }
        }
    }
    Ok(())
}

/// Build an explicit materialization/export plan from a compiled snapshot.
///
/// Field visibility, masking, row policy filters and sensitivity are evaluated
/// with the request roles; denied or ambiguous targets fail closed.
pub fn plan_materialization(
    snapshot: &SemanticCatalogSnapshot,
    request: &MaterializationRequest,
) -> SemanticResult<SemanticMaterializationPlan> {
    let source = resolve_source(snapshot, &request.target, request.dialect)?;
    let mut roles: Vec<String> = Vec::new();
    for role in &request.roles {
        let trimmed = role.trim();
        if trimmed.is_empty() {
            return Err(mat_err("materialization role must be non-empty"));
        }
        if !roles.iter().any(|existing| existing == trimmed) {
            roles.push(trimmed.to_string());
        }
    }
    roles.sort();

    let selected_fields: Vec<SourceField> = if request.fields.is_empty() {
        source.fields.clone()
    } else {
        let mut selected = Vec::new();
        let mut seen = BTreeSet::new();
        for reference in &request.fields {
            let trimmed = reference.trim();
            if trimmed.is_empty() {
                return Err(mat_err("materialization field reference must be non-empty"));
            }
            let matches: Vec<&SourceField> = source
                .fields
                .iter()
                .filter(|field| field.matches_request(trimmed))
                .collect();
            if matches.is_empty() {
                return Err(mat_err(format!(
                    "materialization field `{trimmed}` does not exist on `{}`",
                    source.object_id
                )));
            }
            if matches.len() > 1 {
                return Err(mat_err(format!(
                    "materialization field `{trimmed}` is ambiguous on `{}`",
                    source.object_id
                )));
            }
            if !seen.insert(matches[0].field_id.clone()) {
                return Err(mat_err(format!(
                    "materialization field `{}` is repeated",
                    matches[0].field_id
                )));
            }
            selected.push(matches[0].clone());
        }
        selected
    };
    if selected_fields.is_empty() {
        return Err(mat_err(format!(
            "materialization target `{}` has no selectable fields",
            source.object_id
        )));
    }
    if matches!(request.target, MaterializationTarget::Field { .. }) && selected_fields.len() != 1 {
        return Err(mat_err(
            "field materialization must project exactly one field",
        ));
    }

    let access = SemanticAccessContext::with_roles(roles.iter().cloned());
    let mut output_names = BTreeSet::new();
    let mut columns = Vec::with_capacity(selected_fields.len());
    let mut mask_policy_ids = BTreeSet::new();
    for field in &selected_fields {
        authorize_read_field(&source, field, &access)?;
        validate_output_name(&field.logical_name)?;
        if !output_names.insert(field.logical_name.to_ascii_lowercase()) {
            return Err(mat_err(format!(
                "materialization output column `{}` is duplicated; use a target view alias to disambiguate",
                field.logical_name
            )));
        }
        let mask = mask_for_policies(&source.policies, &access, &field.names, &field.field_id);
        let (mask_policy_id, mask) = match mask {
            Some((policy_id, mask)) => {
                mask_policy_ids.insert(policy_id.clone());
                (Some(policy_id), Some(mask))
            }
            None => (None, None),
        };
        columns.push(MaterializationColumn {
            field_id: field.field_id.clone(),
            output_name: field.logical_name.clone(),
            type_name: field.type_name.clone(),
            nullable: field.nullable,
            sensitive: field.sensitive,
            masked: mask.is_some(),
            mask_policy_id,
            mask,
        });
    }

    let mut audit_policy_ids = BTreeSet::new();
    let mut row_policies = Vec::new();
    for policy in &source.policies {
        if !policy_applies(policy, DraftAction::Read, &access) {
            continue;
        }
        audit_policy_ids.insert(policy.id.clone());
        if let Some(condition) = &policy.condition {
            if policy.lane == Some(RlsLane::NativeRls) {
                return Err(mat_err(format!(
                    "materialization policy `{}` uses native_rls lane without an explicit SQL projection attestation",
                    policy.id
                )));
            }
            row_policies.push(MaterializationRowPolicy {
                policy_id: policy.id.clone(),
                effect: policy.effect,
                condition: condition.clone(),
            });
        }
    }
    row_policies.sort_by(|left, right| left.policy_id.cmp(&right.policy_id));

    let physical_relation = match request.format {
        MaterializationFormat::Table => {
            let relation = request.physical_relation.as_deref().ok_or_else(|| {
                mat_err("table materialization requires an explicit physical relation")
            })?;
            validate_relation_name(relation).map_err(|error| mat_err(error.message))?;
            Some(relation.trim().to_string())
        }
        MaterializationFormat::Json | MaterializationFormat::Csv => {
            if request.physical_relation.is_some() {
                return Err(mat_err(
                    "export format must not declare a target physical relation",
                ));
            }
            None
        }
    };
    let mask_policy_ids: Vec<String> = mask_policy_ids.into_iter().collect();
    let mut audit_policy_ids: Vec<String> = audit_policy_ids.into_iter().collect();
    for policy_id in &mask_policy_ids {
        if !audit_policy_ids.contains(policy_id) {
            audit_policy_ids.push(policy_id.clone());
        }
    }
    audit_policy_ids.sort();
    audit_policy_ids.dedup();

    let mut plan = SemanticMaterializationPlan {
        plan_version: MATERIALIZATION_PLAN_VERSION.to_string(),
        plan_id: String::new(),
        plan_hash: String::new(),
        snapshot_id: snapshot.snapshot_id.clone(),
        content_hash: snapshot.content_hash.clone(),
        dialect: request.dialect,
        target: request.target.clone(),
        physical_relation,
        format: request.format,
        refresh_policy: request.refresh_policy,
        columns,
        query: MaterializationQuery {
            source_object_id: source.object_id.clone(),
            source_entity_id: source.source_entity_id.clone(),
            fields: selected_fields
                .iter()
                .map(|field| field.field_id.clone())
                .collect(),
        },
        row_policies,
        snapshot_marker: MaterializationSnapshotMarker {
            snapshot_id_column: MATERIALIZATION_SNAPSHOT_ID_COLUMN.to_string(),
            content_hash_column: MATERIALIZATION_CONTENT_HASH_COLUMN.to_string(),
        },
        audit: MaterializationAudit {
            roles,
            policy_ids: audit_policy_ids,
            mask_policy_ids,
            source_relation: source.source_relation.clone(),
        },
    };
    let hash = materialization_plan_hash(&plan);
    plan.plan_hash = hash.clone();
    plan.plan_id = format!("mat_{hash}");
    validate_materialization_plan(&plan)?;
    Ok(plan)
}

/// Receipt returned by an explicit materialization/export execution.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MaterializationReceipt {
    pub plan_id: String,
    pub plan_hash: String,
    pub snapshot_id: String,
    pub content_hash: String,
    pub target_object_id: String,
    pub format: MaterializationFormat,
    pub refresh_policy: MaterializationRefreshPolicy,
    pub replayed: bool,
    pub statements_executed: usize,
    pub rows_exported: usize,
    #[serde(default)]
    pub output_digest: Option<String>,
    pub audit_recorded: bool,
}

/// Receipt returned by an explicit export rollback.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MaterializationRollbackReceipt {
    pub plan_id: String,
    pub plan_hash: String,
    pub snapshot_id: String,
    pub content_hash: String,
    pub target_object_id: String,
    pub format: MaterializationFormat,
    #[serde(default)]
    pub restored_plan_id: Option<String>,
    #[serde(default)]
    pub restored_plan_hash: Option<String>,
    #[serde(default)]
    pub restored_snapshot_id: Option<String>,
    #[serde(default)]
    pub restored_content_hash: Option<String>,
    pub removed: bool,
    pub audit_recorded: bool,
}

fn sql_row_export_receipt(
    plan: &SemanticMaterializationPlan,
    statements_executed: usize,
) -> MaterializationReceipt {
    MaterializationReceipt {
        plan_id: plan.plan_id.clone(),
        plan_hash: plan.plan_hash.clone(),
        snapshot_id: plan.snapshot_id.clone(),
        content_hash: plan.content_hash.clone(),
        target_object_id: plan.target.object_id(),
        format: plan.format,
        refresh_policy: plan.refresh_policy,
        replayed: false,
        statements_executed,
        rows_exported: 0,
        output_digest: None,
        audit_recorded: false,
    }
}

/// Execute explicitly rendered SQL materialization statements inside a
/// caller-provided transaction-capable [`SemanticSqlExecutor`].
///
/// This is never called by snapshot sync/activation; the transaction is begun
/// and committed only here and rolls back on any statement failure.
pub fn execute_materialization_sql<E: SemanticSqlExecutor>(
    executor: &mut E,
    plan: &SemanticMaterializationPlan,
    statements: &[String],
) -> SemanticResult<MaterializationReceipt> {
    validate_materialization_plan(plan)?;
    if plan.format != MaterializationFormat::Table {
        return Err(mat_err(
            "execute_materialization_sql requires a table-format materialization plan",
        ));
    }
    if statements.is_empty() {
        return Err(mat_err(
            "materialization SQL execution requires at least one statement",
        ));
    }
    if statements
        .iter()
        .any(|statement| statement.trim().is_empty())
    {
        return Err(mat_err("materialization SQL statements must be non-empty"));
    }
    let mut transaction = SemanticTransaction::begin(executor).map_err(|error| {
        mat_err(format!(
            "begin materialization transaction: {}",
            error.message
        ))
    })?;
    for (index, statement) in statements.iter().enumerate() {
        transaction.execute(statement, &[]).map_err(|error| {
            mat_err(format!(
                "materialization statement {} failed: {}",
                index + 1,
                error.message
            ))
        })?;
    }
    transaction.commit().map_err(|error| {
        mat_err(format!(
            "commit materialization transaction: {}",
            error.message
        ))
    })?;
    Ok(sql_row_export_receipt(plan, statements.len()))
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ExportMeta {
    format_version: String,
    plan_id: String,
    plan_hash: String,
    snapshot_id: String,
    content_hash: String,
    target: MaterializationTarget,
    format: MaterializationFormat,
    refresh_policy: MaterializationRefreshPolicy,
    columns: Vec<MaterializationColumn>,
    rows_exported: usize,
    output_digest: String,
}

fn sidecar_path(output: &Path, suffix: &str) -> PathBuf {
    let mut name = output.as_os_str().to_os_string();
    name.push(suffix);
    PathBuf::from(name)
}

fn meta_path(output: &Path) -> PathBuf {
    sidecar_path(output, ".meta.json")
}

fn backup_path(output: &Path) -> PathBuf {
    sidecar_path(output, ".bak")
}

fn backup_meta_path(output: &Path) -> PathBuf {
    sidecar_path(output, ".meta.json.bak")
}

fn audit_path(output: &Path) -> PathBuf {
    sidecar_path(output, ".audit.jsonl")
}

fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn temp_path_for(path: &Path) -> PathBuf {
    let counter = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let mut name = path.as_os_str().to_os_string();
    name.push(format!(".tmp.{}.{counter}", std::process::id()));
    PathBuf::from(name)
}

fn write_temp_bytes(path: &Path, bytes: &[u8]) -> SemanticResult<PathBuf> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|error| {
            mat_err(format!(
                "create materialization output directory `{}`: {error}",
                parent.display()
            ))
        })?;
    }
    let temp = temp_path_for(path);
    let mut file = OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&temp)
        .map_err(|error| mat_err(format!("create materialization temp file: {error}")))?;
    file.write_all(bytes)
        .map_err(|error| mat_err(format!("write materialization temp file: {error}")))?;
    file.sync_all()
        .map_err(|error| mat_err(format!("sync materialization temp file: {error}")))?;
    Ok(temp)
}

fn read_export_meta(output: &Path) -> SemanticResult<ExportMeta> {
    let path = meta_path(output);
    let text = fs::read_to_string(&path).map_err(|error| {
        mat_err(format!(
            "read materialization metadata `{}`: {error}",
            path.display()
        ))
    })?;
    let meta: ExportMeta = serde_json::from_str(&text).map_err(|error| {
        mat_err(format!(
            "parse materialization metadata `{}`: {error}",
            path.display()
        ))
    })?;
    if meta.format_version != MATERIALIZATION_EXPORT_FORMAT_VERSION {
        return Err(mat_err(format!(
            "unsupported materialization export format `{}`",
            meta.format_version
        )));
    }
    Ok(meta)
}

fn verify_artifact_digest(output: &Path, meta: &ExportMeta) -> SemanticResult<()> {
    let bytes = fs::read(output).map_err(|error| {
        mat_err(format!(
            "read materialization artifact `{}`: {error}",
            output.display()
        ))
    })?;
    let digest = sha256_hex(&bytes);
    if digest != meta.output_digest {
        return Err(mat_err(format!(
            "materialization artifact `{}` digest `{digest}` does not match metadata `{}`",
            output.display(),
            meta.output_digest
        )));
    }
    Ok(())
}

fn append_audit(output: &Path, entry: &serde_json::Value) -> SemanticResult<()> {
    let path = audit_path(output);
    let mut line = serde_json::to_string(entry)
        .map_err(|error| mat_err(format!("serialize materialization audit: {error}")))?;
    line.push('\n');
    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
        .map_err(|error| {
            mat_err(format!(
                "open materialization audit `{}`: {error}",
                path.display()
            ))
        })?;
    file.write_all(line.as_bytes())
        .map_err(|error| mat_err(format!("write materialization audit: {error}")))?;
    file.sync_all()
        .map_err(|error| mat_err(format!("sync materialization audit: {error}")))?;
    Ok(())
}

fn audit_entry(
    action: &str,
    plan: &SemanticMaterializationPlan,
    rows_exported: usize,
    output_digest: Option<&str>,
    removed: bool,
    restored_plan_hash: Option<&str>,
) -> serde_json::Value {
    serde_json::json!({
        "action": action,
        "plan_id": plan.plan_id,
        "plan_hash": plan.plan_hash,
        "snapshot_id": plan.snapshot_id,
        "content_hash": plan.content_hash,
        "target_object_id": plan.target.object_id(),
        "format": plan.format,
        "refresh_policy": plan.refresh_policy,
        "rows_exported": rows_exported,
        "output_digest": output_digest,
        "removed": removed,
        "restored_plan_hash": restored_plan_hash,
    })
}

fn csv_escape(value: &str) -> String {
    if value.contains(',') || value.contains('"') || value.contains('\n') || value.contains('\r') {
        format!("\"{}\"", value.replace('"', "\"\""))
    } else {
        value.to_string()
    }
}

fn csv_cell(value: &Json, column: &str) -> SemanticResult<String> {
    match value {
        Json::Null => Ok(String::new()),
        Json::Bool(value) => Ok(value.to_string()),
        Json::Number(value) => Ok(value.to_string()),
        Json::String(value) => Ok(value.clone()),
        Json::Array(_) | Json::Object(_) => Err(mat_err(format!(
            "CSV materialization export does not support nested JSON value for column `{column}`"
        ))),
    }
}

fn row_allowed_by_policies(
    snapshot: &SemanticCatalogSnapshot,
    plan: &SemanticMaterializationPlan,
    row: &BTreeMap<String, Json>,
) -> SemanticResult<bool> {
    for policy in &plan.row_policies {
        let Some(entity_id) = &plan.query.source_entity_id else {
            return Err(mat_err(format!(
                "materialization row policy `{}` requires a source entity",
                policy.policy_id
            )));
        };
        let visible =
            evaluate_condition(snapshot, entity_id, row, &policy.condition).map_err(|error| {
                mat_err(format!(
                    "materialization row policy `{}` evaluation failed: {}",
                    policy.policy_id, error.message
                ))
            })?;
        match policy.effect {
            PolicyEffect::Allow if !visible => return Ok(false),
            PolicyEffect::Deny if visible => return Ok(false),
            _ => {}
        }
    }
    Ok(true)
}

fn project_export_rows(
    snapshot: &SemanticCatalogSnapshot,
    plan: &SemanticMaterializationPlan,
    rows: &[BTreeMap<String, Json>],
) -> SemanticResult<Vec<BTreeMap<String, Json>>> {
    let mut projected = Vec::new();
    for row in rows {
        if !row_allowed_by_policies(snapshot, plan, row)? {
            continue;
        }
        let mut out = BTreeMap::new();
        for column in &plan.columns {
            let mut value = row
                .get(&column.field_id)
                .or_else(|| row.get(&column.output_name))
                .cloned()
                .unwrap_or(Json::Null);
            if let Some(mask) = &column.mask {
                value = apply_mask_value(&value, mask);
            }
            out.insert(column.output_name.clone(), value);
        }
        projected.push(out);
    }
    Ok(projected)
}

fn encode_export_json(
    plan: &SemanticMaterializationPlan,
    rows: &[BTreeMap<String, Json>],
) -> SemanticResult<Vec<u8>> {
    let payload = serde_json::json!({
        "format_version": MATERIALIZATION_EXPORT_FORMAT_VERSION,
        "plan_id": plan.plan_id,
        "plan_hash": plan.plan_hash,
        "snapshot_id": plan.snapshot_id,
        "content_hash": plan.content_hash,
        "target": plan.target,
        "refresh_policy": plan.refresh_policy,
        "columns": plan.columns,
        "rows": rows,
    });
    let text = serde_json::to_string_pretty(&payload)
        .map_err(|error| mat_err(format!("serialize materialization JSON export: {error}")))?;
    Ok(format!("{text}\n").into_bytes())
}

fn encode_export_csv(
    plan: &SemanticMaterializationPlan,
    rows: &[BTreeMap<String, Json>],
) -> SemanticResult<Vec<u8>> {
    let mut output = String::new();
    let mut headers: Vec<String> = plan
        .columns
        .iter()
        .map(|column| column.output_name.clone())
        .collect();
    headers.push(plan.snapshot_marker.snapshot_id_column.clone());
    headers.push(plan.snapshot_marker.content_hash_column.clone());
    output.push_str(
        &headers
            .iter()
            .map(|header| csv_escape(header))
            .collect::<Vec<_>>()
            .join(","),
    );
    output.push('\n');
    for row in rows {
        let mut cells = Vec::with_capacity(headers.len());
        for column in &plan.columns {
            let value = row.get(&column.output_name).unwrap_or(&Json::Null);
            let text = csv_cell(value, &column.output_name)?;
            cells.push(csv_escape(&text));
        }
        cells.push(csv_escape(&plan.snapshot_id));
        cells.push(csv_escape(&plan.content_hash));
        output.push_str(&cells.join(","));
        output.push('\n');
    }
    Ok(output.into_bytes())
}

fn verify_snapshot_for_plan(
    snapshot: &SemanticCatalogSnapshot,
    plan: &SemanticMaterializationPlan,
) -> SemanticResult<()> {
    if snapshot.snapshot_id != plan.snapshot_id || snapshot.content_hash != plan.content_hash {
        return Err(mat_err(format!(
            "materialization plan snapshot `{}`/`{}` does not match provided snapshot `{}`/`{}`",
            plan.snapshot_id, plan.content_hash, snapshot.snapshot_id, snapshot.content_hash
        )));
    }
    Ok(())
}

fn backup_existing_export(output: &Path) -> SemanticResult<bool> {
    let out_backup = backup_path(output);
    let meta_backup = backup_meta_path(output);
    for path in [&out_backup, &meta_backup] {
        if path.exists() {
            fs::remove_file(path).map_err(|error| {
                mat_err(format!(
                    "remove previous materialization backup `{}`: {error}",
                    path.display()
                ))
            })?;
        }
    }
    let meta = meta_path(output);
    if !output.exists() || !meta.exists() {
        return Err(mat_err(format!(
            "materialization export state for `{}` is incomplete",
            output.display()
        )));
    }
    fs::rename(output, &out_backup).map_err(|error| {
        mat_err(format!(
            "backup materialization artifact `{}`: {error}",
            output.display()
        ))
    })?;
    if let Err(error) = fs::rename(&meta, &meta_backup) {
        let _ = fs::rename(&out_backup, output);
        return Err(mat_err(format!(
            "backup materialization metadata `{}`: {error}",
            meta.display()
        )));
    }
    Ok(true)
}

/// Execute a JSON/CSV export plan to a file atomically with a `.meta.json`
/// sidecar, `.audit.jsonl` audit trail, snapshot version marker and rerun
/// idempotency.  Prior artifacts are backed up for `rollback_file_export`.
pub fn execute_file_export(
    plan: &SemanticMaterializationPlan,
    snapshot: &SemanticCatalogSnapshot,
    rows: &[BTreeMap<String, Json>],
    output_path: impl AsRef<Path>,
) -> SemanticResult<MaterializationReceipt> {
    validate_materialization_plan(plan)?;
    if !matches!(
        plan.format,
        MaterializationFormat::Json | MaterializationFormat::Csv
    ) {
        return Err(mat_err(
            "execute_file_export requires a JSON or CSV export plan",
        ));
    }
    verify_snapshot_for_plan(snapshot, plan)?;
    let output = output_path.as_ref();
    if output.exists() && output.is_dir() {
        return Err(mat_err(format!(
            "materialization output path `{}` is a directory",
            output.display()
        )));
    }
    let meta_file = meta_path(output);
    if meta_file.exists() {
        let existing = read_export_meta(output)?;
        verify_artifact_digest(output, &existing)?;
        if existing.plan_hash == plan.plan_hash
            && existing.snapshot_id == plan.snapshot_id
            && existing.content_hash == plan.content_hash
            && existing.format == plan.format
        {
            append_audit(
                output,
                &audit_entry(
                    "replayed",
                    plan,
                    existing.rows_exported,
                    Some(&existing.output_digest),
                    false,
                    None,
                ),
            )?;
            return Ok(MaterializationReceipt {
                plan_id: plan.plan_id.clone(),
                plan_hash: plan.plan_hash.clone(),
                snapshot_id: plan.snapshot_id.clone(),
                content_hash: plan.content_hash.clone(),
                target_object_id: plan.target.object_id(),
                format: plan.format,
                refresh_policy: plan.refresh_policy,
                replayed: true,
                statements_executed: 0,
                rows_exported: existing.rows_exported,
                output_digest: Some(existing.output_digest),
                audit_recorded: true,
            });
        }
    } else if output.exists() {
        return Err(mat_err(format!(
            "refusing to overwrite untracked materialization artifact `{}`",
            output.display()
        )));
    }

    let projected = project_export_rows(snapshot, plan, rows)?;
    let bytes = match plan.format {
        MaterializationFormat::Json => encode_export_json(plan, &projected)?,
        MaterializationFormat::Csv => encode_export_csv(plan, &projected)?,
        MaterializationFormat::Table => unreachable!(),
    };
    let digest = sha256_hex(&bytes);
    let meta = ExportMeta {
        format_version: MATERIALIZATION_EXPORT_FORMAT_VERSION.to_string(),
        plan_id: plan.plan_id.clone(),
        plan_hash: plan.plan_hash.clone(),
        snapshot_id: plan.snapshot_id.clone(),
        content_hash: plan.content_hash.clone(),
        target: plan.target.clone(),
        format: plan.format,
        refresh_policy: plan.refresh_policy,
        columns: plan.columns.clone(),
        rows_exported: projected.len(),
        output_digest: digest.clone(),
    };
    let meta_bytes = format!(
        "{}\n",
        serde_json::to_string_pretty(&meta)
            .map_err(|error| mat_err(format!("serialize export metadata: {error}")))?
    )
    .into_bytes();
    let temp_artifact = write_temp_bytes(output, &bytes)?;
    let temp_meta = write_temp_bytes(&meta_file, &meta_bytes).map_err(|error| {
        let _ = fs::remove_file(&temp_artifact);
        error
    })?;
    if meta_file.exists() {
        if let Err(error) = backup_existing_export(output) {
            let _ = fs::remove_file(&temp_artifact);
            let _ = fs::remove_file(&temp_meta);
            return Err(error);
        }
    }
    if let Err(error) = fs::rename(&temp_artifact, output) {
        let _ = fs::remove_file(&temp_artifact);
        let _ = fs::remove_file(&temp_meta);
        return Err(mat_err(format!(
            "commit materialization artifact `{}`: {error}",
            output.display()
        )));
    }
    if let Err(error) = fs::rename(&temp_meta, &meta_file) {
        let _ = fs::remove_file(&temp_meta);
        return Err(mat_err(format!(
            "commit materialization metadata `{}`: {error}",
            meta_file.display()
        )));
    }
    append_audit(
        output,
        &audit_entry("applied", plan, projected.len(), Some(&digest), false, None),
    )?;
    Ok(MaterializationReceipt {
        plan_id: plan.plan_id.clone(),
        plan_hash: plan.plan_hash.clone(),
        snapshot_id: plan.snapshot_id.clone(),
        content_hash: plan.content_hash.clone(),
        target_object_id: plan.target.object_id(),
        format: plan.format,
        refresh_policy: plan.refresh_policy,
        replayed: false,
        statements_executed: 0,
        rows_exported: projected.len(),
        output_digest: Some(digest),
        audit_recorded: true,
    })
}

/// Roll back the most recent explicit file export at `output_path`.
///
/// The current artifact metadata must match `expected_plan_hash`; if a backup
/// exists it is restored atomically, otherwise the initial export artifact and
/// metadata are removed.  Rollback never runs implicitly.
pub fn rollback_file_export(
    output_path: impl AsRef<Path>,
    expected_plan_hash: &str,
) -> SemanticResult<MaterializationRollbackReceipt> {
    if expected_plan_hash.trim().is_empty() {
        return Err(mat_err("rollback requires an expected plan hash"));
    }
    let output = output_path.as_ref();
    let current_meta = read_export_meta(output)?;
    verify_artifact_digest(output, &current_meta)?;
    if current_meta.plan_hash != expected_plan_hash {
        return Err(mat_err(format!(
            "materialization artifact plan hash `{}` does not match rollback expectation `{expected_plan_hash}`",
            current_meta.plan_hash
        )));
    }
    let out_backup = backup_path(output);
    let meta_backup = backup_meta_path(output);
    let has_artifact_backup = out_backup.exists();
    let has_meta_backup = meta_backup.exists();
    if has_artifact_backup != has_meta_backup {
        return Err(mat_err(format!(
            "materialization backup state for `{}` is incomplete",
            output.display()
        )));
    }
    let mut restored: Option<ExportMeta> = None;
    if has_artifact_backup {
        let backup_text = fs::read_to_string(&meta_backup).map_err(|error| {
            mat_err(format!(
                "read materialization backup metadata `{}`: {error}",
                meta_backup.display()
            ))
        })?;
        let backup_meta: ExportMeta = serde_json::from_str(&backup_text).map_err(|error| {
            mat_err(format!(
                "parse materialization backup metadata `{}`: {error}",
                meta_backup.display()
            ))
        })?;
        if backup_meta.format_version != MATERIALIZATION_EXPORT_FORMAT_VERSION {
            return Err(mat_err(format!(
                "unsupported materialization backup format `{}`",
                backup_meta.format_version
            )));
        }
        verify_artifact_digest(&out_backup, &backup_meta)?;
        let meta_file = meta_path(output);
        fs::remove_file(output).map_err(|error| {
            mat_err(format!(
                "replace materialization artifact `{}` during rollback: {error}",
                output.display()
            ))
        })?;
        fs::remove_file(&meta_file).map_err(|error| {
            mat_err(format!(
                "replace materialization metadata `{}` during rollback: {error}",
                meta_file.display()
            ))
        })?;
        fs::rename(&out_backup, output).map_err(|error| {
            mat_err(format!(
                "restore materialization artifact `{}`: {error}",
                output.display()
            ))
        })?;
        fs::rename(&meta_backup, &meta_file).map_err(|error| {
            mat_err(format!(
                "restore materialization metadata `{}`: {error}",
                meta_file.display()
            ))
        })?;
        restored = Some(backup_meta);
    } else {
        let meta_file = meta_path(output);
        if output.exists() {
            fs::remove_file(output).map_err(|error| {
                mat_err(format!(
                    "remove materialization artifact `{}`: {error}",
                    output.display()
                ))
            })?;
        }
        if meta_file.exists() {
            fs::remove_file(&meta_file).map_err(|error| {
                mat_err(format!(
                    "remove materialization metadata `{}`: {error}",
                    meta_file.display()
                ))
            })?;
        }
    }
    let audit = serde_json::json!({
        "action": "rolled_back",
        "plan_id": current_meta.plan_id,
        "plan_hash": current_meta.plan_hash,
        "snapshot_id": current_meta.snapshot_id,
        "content_hash": current_meta.content_hash,
        "target_object_id": current_meta.target.object_id(),
        "format": current_meta.format,
        "refresh_policy": current_meta.refresh_policy,
        "rows_exported": 0,
        "output_digest": current_meta.output_digest,
        "removed": restored.is_none(),
        "restored_plan_hash": restored.as_ref().map(|meta| meta.plan_hash.as_str()),
    });
    append_audit(output, &audit)?;
    Ok(MaterializationRollbackReceipt {
        plan_id: current_meta.plan_id,
        plan_hash: current_meta.plan_hash,
        snapshot_id: current_meta.snapshot_id,
        content_hash: current_meta.content_hash,
        target_object_id: current_meta.target.object_id(),
        format: current_meta.format,
        restored_plan_id: restored.as_ref().map(|meta| meta.plan_id.clone()),
        restored_plan_hash: restored.as_ref().map(|meta| meta.plan_hash.clone()),
        restored_snapshot_id: restored.as_ref().map(|meta| meta.snapshot_id.clone()),
        restored_content_hash: restored.as_ref().map(|meta| meta.content_hash.clone()),
        removed: restored.is_none(),
        audit_recorded: true,
    })
}
