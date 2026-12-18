//! Field masking / redaction execution for semantic read paths.

use std::collections::BTreeMap;

use dendro_aef::semantic::{
    FieldMaskApplication, FieldMaskDef, PolicyDef, PolicyEffect, SemanticAccessContext,
    SemanticCatalogSnapshot, SemanticFieldDef,
};
use serde_json::Value as Json;

use crate::error::SemanticResult;

fn read_policy_applies(policy: &PolicyDef, access: &SemanticAccessContext) -> bool {
    let action_ok = policy.actions.is_empty()
        || policy
            .actions
            .iter()
            .any(|action| action.eq_ignore_ascii_case("read"));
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
    names
}

fn policy_matches_field(policy: &PolicyDef, names: &[String], field_id: &str) -> bool {
    if policy.fields.is_empty() {
        return false;
    }
    policy.fields.iter().any(|reference| {
        let target = reference
            .rsplit_once('#')
            .map(|(_, field)| field)
            .unwrap_or(reference.as_str());
        target.eq_ignore_ascii_case(field_id)
            || names.iter().any(|name| name.eq_ignore_ascii_case(target))
    })
}

/// Deterministically resolve the first (lowest policy id) applicable read
/// mask for a field.
pub fn mask_for_policies(
    policies: &[PolicyDef],
    access: &SemanticAccessContext,
    names: &[String],
    field_id: &str,
) -> Option<(String, FieldMaskDef)> {
    let mut ordered: Vec<&PolicyDef> = policies.iter().collect();
    ordered.sort_by(|a, b| a.id.cmp(&b.id));
    for policy in ordered {
        if policy.effect != PolicyEffect::Allow || !read_policy_applies(policy, access) {
            continue;
        }
        let Some(mask) = &policy.mask else {
            continue;
        };
        if !policy_matches_field(policy, names, field_id) {
            continue;
        }
        return Some((policy.id.clone(), mask.clone()));
    }
    None
}

/// Apply one mask rule to a JSON value (`NULL` stays `NULL`).
pub fn apply_mask_value(value: &Json, mask: &FieldMaskDef) -> Json {
    if value.is_null() {
        return Json::Null;
    }
    match mask {
        FieldMaskDef::Redact { replacement } => {
            Json::String(replacement.clone().unwrap_or_else(|| "***".to_string()))
        }
        FieldMaskDef::Partial {
            keep_prefix,
            keep_suffix,
            replacement,
        } => {
            let replacement = replacement.clone().unwrap_or_else(|| "*".to_string());
            let text = match value {
                Json::String(text) => text.clone(),
                other => other.to_string(),
            };
            let chars: Vec<char> = text.chars().collect();
            if chars.len() <= keep_prefix.saturating_add(*keep_suffix) {
                return Json::String(replacement);
            }
            let prefix: String = chars.iter().copied().take(*keep_prefix).collect();
            let suffix: String = if *keep_suffix == 0 {
                String::new()
            } else {
                chars[chars.len() - *keep_suffix..].iter().copied().collect()
            };
            Json::String(format!("{prefix}{replacement}{suffix}"))
        }
    }
}

fn entity_policies(snapshot: &SemanticCatalogSnapshot, entity_id: &str) -> Vec<PolicyDef> {
    let entity_ref = format!("entity:{entity_id}");
    let mut resources = vec![entity_ref.clone()];
    for aggregate in snapshot.aggregates.values() {
        if aggregate.root == entity_ref {
            resources.push(aggregate.aggregate_ref());
        }
    }
    let mut policies: Vec<PolicyDef> = snapshot
        .policies
        .values()
        .filter(|policy| resources.iter().any(|resource| resource == &policy.resource))
        .cloned()
        .collect();
    policies.sort_by(|a, b| a.id.cmp(&b.id));
    policies
}

/// Apply applicable read masks to a row keyed by field id/name and return the
/// masked values with provenance for every applied mask.
pub fn apply_read_masks(
    snapshot: &SemanticCatalogSnapshot,
    entity_id: &str,
    values: &BTreeMap<String, Json>,
    access: &SemanticAccessContext,
) -> SemanticResult<(BTreeMap<String, Json>, Vec<FieldMaskApplication>)> {
    let entity_id = entity_id.strip_prefix("entity:").unwrap_or(entity_id);
    let policies = entity_policies(snapshot, entity_id);
    let mut masked = BTreeMap::new();
    let mut applications = Vec::new();
    for (key, value) in values {
        let field = snapshot.entity_field(entity_id, key);
        let names = field
            .map(field_names)
            .unwrap_or_else(|| vec![key.clone()]);
        let field_id = field.map(|field| field.id.as_str()).unwrap_or(key.as_str());
        if let Some((policy_id, mask)) = mask_for_policies(&policies, access, &names, field_id) {
            masked.insert(key.clone(), apply_mask_value(value, &mask));
            applications.push(FieldMaskApplication {
                field_id: field_id.to_string(),
                policy_id,
                kind: mask.kind().to_string(),
            });
        } else {
            masked.insert(key.clone(), value.clone());
        }
    }
    Ok((masked, applications))
}
