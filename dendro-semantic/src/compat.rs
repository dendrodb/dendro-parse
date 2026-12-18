//! Semantic snapshot compatibility analysis.
//!
//! Comparisons are conservative and deterministic: they describe contract
//! differences between two compiled snapshots and classify changes that
//! require an explicit migration/upcast or would break existing data/readers
//! as `Breaking`.  Activation of a different snapshot through
//! `SqlMetaStore::sync_snapshot` refuses breaking changes.

use std::collections::{BTreeMap, BTreeSet};

use dendro_aef::semantic::{
    SemanticCatalogSnapshot, SemanticExpr, SemanticFieldDef, SemanticKeyDef, SemanticTypeField,
};
use serde::{Deserialize, Serialize};

/// Severity of one snapshot contract change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChangeSeverity {
    Compatible,
    Breaking,
}

/// One diagnosed difference between two compiled semantic snapshots.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SemanticChange {
    pub severity: ChangeSeverity,
    pub code: String,
    pub object: String,
    pub message: String,
}

impl SemanticChange {
    pub fn is_breaking(&self) -> bool {
        self.severity == ChangeSeverity::Breaking
    }
}

/// Result of comparing a previous active snapshot with a candidate snapshot.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompatibilityReport {
    #[serde(default)]
    pub previous_snapshot_id: String,
    #[serde(default)]
    pub next_snapshot_id: String,
    #[serde(default)]
    pub changes: Vec<SemanticChange>,
}

impl CompatibilityReport {
    /// True when activation does not require an explicit migration/upcast.
    pub fn compatible(&self) -> bool {
        !self.changes.iter().any(SemanticChange::is_breaking)
    }

    /// All breaking changes in deterministic order.
    pub fn breaking_changes(&self) -> Vec<&SemanticChange> {
        self.changes
            .iter()
            .filter(|change| change.is_breaking())
            .collect()
    }

    /// Compact diagnostic summary suitable for errors/logs.
    pub fn summary(&self) -> String {
        let breaking: Vec<&SemanticChange> = self.breaking_changes();
        if breaking.is_empty() {
            return "no breaking changes".to_string();
        }
        let details = breaking
            .iter()
            .take(8)
            .map(|change| format!("{} ({})", change.code, change.object))
            .collect::<Vec<_>>()
            .join(", ");
        if breaking.len() > 8 {
            format!("{} breaking change(s): {details}, ...", breaking.len())
        } else {
            format!("{} breaking change(s): {details}", breaking.len())
        }
    }
}

fn record(
    changes: &mut Vec<SemanticChange>,
    severity: ChangeSeverity,
    code: &str,
    object: impl Into<String>,
    message: impl Into<String>,
) {
    changes.push(SemanticChange {
        severity,
        code: code.to_string(),
        object: object.into(),
        message: message.into(),
    });
}

fn compare_expr(
    changes: &mut Vec<SemanticChange>,
    code: &str,
    object: &str,
    previous: &Option<SemanticExpr>,
    next: &Option<SemanticExpr>,
    what: &str,
) {
    if previous != next {
        record(
            changes,
            ChangeSeverity::Breaking,
            code,
            object,
            format!("{what} changed on `{object}`"),
        );
    }
}

fn compare_field(
    changes: &mut Vec<SemanticChange>,
    owner_object: &str,
    previous: &SemanticFieldDef,
    next: &SemanticFieldDef,
) {
    let object = format!("{owner_object}#{}", previous.id);
    if previous.type_name != next.type_name {
        record(
            changes,
            ChangeSeverity::Breaking,
            "field_type_changed",
            &object,
            format!(
                "field `{}` type changed from `{}` to `{}`",
                previous.id, previous.type_name, next.type_name
            ),
        );
    }
    if previous.exposed_name() != next.exposed_name() {
        record(
            changes,
            ChangeSeverity::Breaking,
            "field_name_changed",
            &object,
            format!(
                "field `{}` exposed name changed from `{}` to `{}`",
                previous.id,
                previous.exposed_name(),
                next.exposed_name()
            ),
        );
    }
    if previous.labels != next.labels {
        record(
            changes,
            ChangeSeverity::Compatible,
            "field_label_changed",
            &object,
            format!("field `{}` localized labels changed", previous.id),
        );
    }
    let prev_aliases: BTreeSet<&str> = previous.aliases.iter().map(String::as_str).collect();
    let next_aliases: BTreeSet<&str> = next.aliases.iter().map(String::as_str).collect();
    for removed in prev_aliases.difference(&next_aliases) {
        record(
            changes,
            ChangeSeverity::Breaking,
            "field_alias_removed",
            &object,
            format!("field `{}` removed alias `{removed}`", previous.id),
        );
    }
    for added in next_aliases.difference(&prev_aliases) {
        record(
            changes,
            ChangeSeverity::Compatible,
            "field_alias_added",
            &object,
            format!("field `{}` added alias `{added}`", previous.id),
        );
    }
    if previous.nullable != next.nullable {
        if previous.nullable && !next.nullable {
            record(
                changes,
                ChangeSeverity::Breaking,
                "field_nullability_tightened",
                &object,
                format!("field `{}` changed from nullable to non-null", previous.id),
            );
        } else {
            record(
                changes,
                ChangeSeverity::Compatible,
                "field_nullability_relaxed",
                &object,
                format!("field `{}` changed from non-null to nullable", previous.id),
            );
        }
    }
    if previous.writable != next.writable {
        if previous.writable {
            record(
                changes,
                ChangeSeverity::Breaking,
                "field_writable_removed",
                &object,
                format!("field `{}` is no longer writable", previous.id),
            );
        } else {
            record(
                changes,
                ChangeSeverity::Compatible,
                "field_writable_added",
                &object,
                format!("field `{}` became writable", previous.id),
            );
        }
    }
    if previous.sensitive != next.sensitive {
        if previous.sensitive {
            record(
                changes,
                ChangeSeverity::Breaking,
                "field_sensitive_removed",
                &object,
                format!("field `{}` is no longer sensitive", previous.id),
            );
        } else {
            record(
                changes,
                ChangeSeverity::Compatible,
                "field_sensitive_added",
                &object,
                format!("field `{}` became sensitive", previous.id),
            );
        }
    }
    if previous.unique != next.unique {
        if next.unique {
            record(
                changes,
                ChangeSeverity::Breaking,
                "field_unique_added",
                &object,
                format!("field `{}` became logically unique", previous.id),
            );
        } else {
            record(
                changes,
                ChangeSeverity::Compatible,
                "field_unique_removed",
                &object,
                format!("field `{}` is no longer logically unique", previous.id),
            );
        }
    }
    compare_expr(
        changes,
        "field_default_changed",
        &object,
        &previous.default,
        &next.default,
        "default expression",
    );
    compare_expr(
        changes,
        "field_derived_changed",
        &object,
        &previous.derived,
        &next.derived,
        "derived expression",
    );
    if previous.binding != next.binding {
        record(
            changes,
            ChangeSeverity::Breaking,
            "field_binding_ref_changed",
            &object,
            format!("field `{}` binding reference changed", previous.id),
        );
    }
    if previous.constraints != next.constraints {
        record(
            changes,
            ChangeSeverity::Breaking,
            "field_constraints_changed",
            &object,
            format!("field `{}` value constraints changed", previous.id),
        );
    }
}

fn compare_cross_field_constraints(
    changes: &mut Vec<SemanticChange>,
    owner_object: &str,
    previous: &[dendro_aef::semantic::CrossFieldConstraint],
    next: &[dendro_aef::semantic::CrossFieldConstraint],
) {
    let previous_by_id: BTreeMap<&str, &dendro_aef::semantic::CrossFieldConstraint> = previous
        .iter()
        .map(|constraint| (constraint.id.as_str(), constraint))
        .collect();
    let next_by_id: BTreeMap<&str, &dendro_aef::semantic::CrossFieldConstraint> = next
        .iter()
        .map(|constraint| (constraint.id.as_str(), constraint))
        .collect();
    for (id, prev) in &previous_by_id {
        let object = format!("{owner_object}#constraint:{id}");
        match next_by_id.get(id) {
            None => record(
                changes,
                ChangeSeverity::Breaking,
                "cross_field_constraint_removed",
                &object,
                format!("cross-field constraint `{id}` was removed from `{owner_object}`"),
            ),
            Some(next) if next != prev => record(
                changes,
                ChangeSeverity::Breaking,
                "cross_field_constraint_changed",
                &object,
                format!("cross-field constraint `{id}` changed on `{owner_object}`"),
            ),
            Some(_) => {}
        }
    }
    for (id, _) in &next_by_id {
        if !previous_by_id.contains_key(id) {
            record(
                changes,
                ChangeSeverity::Breaking,
                "cross_field_constraint_added",
                format!("{owner_object}#constraint:{id}"),
                format!(
                    "cross-field constraint `{id}` was added to `{owner_object}` (validation tightening)"
                ),
            );
        }
    }
}

fn compare_fields(
    changes: &mut Vec<SemanticChange>,
    owner_object: &str,
    previous: &[SemanticFieldDef],
    next: &[SemanticFieldDef],
) {
    let previous_by_id: BTreeMap<&str, &SemanticFieldDef> = previous
        .iter()
        .map(|field| (field.id.as_str(), field))
        .collect();
    let next_by_id: BTreeMap<&str, &SemanticFieldDef> = next
        .iter()
        .map(|field| (field.id.as_str(), field))
        .collect();
    for (field_id, prev_field) in &previous_by_id {
        let object = format!("{owner_object}#{field_id}");
        match next_by_id.get(field_id) {
            None => record(
                changes,
                ChangeSeverity::Breaking,
                "field_removed",
                &object,
                format!("field `{field_id}` was removed from `{owner_object}`"),
            ),
            Some(next_field) => compare_field(changes, owner_object, prev_field, next_field),
        }
    }
    for (field_id, next_field) in &next_by_id {
        if previous_by_id.contains_key(field_id) {
            continue;
        }
        let object = format!("{owner_object}#{field_id}");
        let required = !next_field.nullable
            && next_field.default.is_none()
            && next_field.derived.is_none();
        if required {
            record(
                changes,
                ChangeSeverity::Breaking,
                "required_field_added",
                &object,
                format!(
                    "required field `{field_id}` was added to `{owner_object}` without nullable/default/derived"
                ),
            );
        } else {
            record(
                changes,
                ChangeSeverity::Compatible,
                "field_added",
                &object,
                format!("nullable/defaulted field `{field_id}` was added to `{owner_object}`"),
            );
        }
    }
}

fn compare_keys(
    changes: &mut Vec<SemanticChange>,
    object: &str,
    previous: &[SemanticKeyDef],
    next: &[SemanticKeyDef],
) {
    if previous != next {
        record(
            changes,
            ChangeSeverity::Breaking,
            "entity_keys_changed",
            object,
            format!("logical keys changed on `{object}`"),
        );
    }
}

fn member_signature(member: &dendro_aef::semantic::AggregateMemberDef) -> String {
    format!(
        "role={:?};parent={:?};ownership={:?};collection={:?};cardinality={:?};versioning={:?};join={:?}",
        member.role,
        member.parent,
        member.ownership,
        member.collection,
        member.cardinality,
        member.versioning,
        member.join
    )
}

fn compare_members(
    changes: &mut Vec<SemanticChange>,
    owner_object: &str,
    previous: &[dendro_aef::semantic::AggregateMemberDef],
    next: &[dendro_aef::semantic::AggregateMemberDef],
) {
    let previous_by_entity: BTreeMap<&str, &dendro_aef::semantic::AggregateMemberDef> = previous
        .iter()
        .map(|member| (member.entity.as_str(), member))
        .collect();
    let next_by_entity: BTreeMap<&str, &dendro_aef::semantic::AggregateMemberDef> = next
        .iter()
        .map(|member| (member.entity.as_str(), member))
        .collect();
    for (entity, prev_member) in &previous_by_entity {
        let object = format!("{owner_object}->{entity}");
        match next_by_entity.get(entity) {
            None => record(
                changes,
                ChangeSeverity::Breaking,
                "aggregate_member_removed",
                &object,
                format!("owned member `{entity}` was removed from `{owner_object}`"),
            ),
            Some(next_member) => {
                if member_signature(prev_member) != member_signature(next_member) {
                    record(
                        changes,
                        ChangeSeverity::Breaking,
                        "aggregate_member_changed",
                        &object,
                        format!("owned member `{entity}` semantics changed in `{owner_object}`"),
                    );
                }
            }
        }
    }
    for (entity, _) in &next_by_entity {
        if !previous_by_entity.contains_key(entity) {
            record(
                changes,
                ChangeSeverity::Compatible,
                "aggregate_member_added",
                format!("{owner_object}->{entity}"),
                format!("owned member `{entity}` was added to `{owner_object}`"),
            );
        }
    }
}

fn compare_expose(
    changes: &mut Vec<SemanticChange>,
    owner_object: &str,
    previous: &[dendro_aef::semantic::ViewExposeDef],
    next: &[dendro_aef::semantic::ViewExposeDef],
) {
    let previous_set: BTreeSet<(String, String)> = previous
        .iter()
        .map(|item| (item.field.clone(), item.alias.clone().unwrap_or_default()))
        .collect();
    let next_set: BTreeSet<(String, String)> = next
        .iter()
        .map(|item| (item.field.clone(), item.alias.clone().unwrap_or_default()))
        .collect();
    for (field, alias) in previous_set.difference(&next_set) {
        record(
            changes,
            ChangeSeverity::Breaking,
            "extension_expose_removed",
            owner_object,
            format!("view expose `{field}` as `{alias}` was removed"),
        );
    }
    for (field, alias) in next_set.difference(&previous_set) {
        record(
            changes,
            ChangeSeverity::Compatible,
            "extension_expose_added",
            owner_object,
            format!("view expose `{field}` as `{alias}` was added"),
        );
    }
}

fn compare_extensions(
    changes: &mut Vec<SemanticChange>,
    previous: &SemanticCatalogSnapshot,
    next: &SemanticCatalogSnapshot,
) {
    for (extension_id, prev) in &previous.extensions {
        let object = format!("extension:{extension_id}");
        let Some(next_ext) = next.extensions.get(extension_id) else {
            record(
                changes,
                ChangeSeverity::Breaking,
                "extension_removed",
                &object,
                format!("extension `{extension_id}` was removed"),
            );
            continue;
        };
        if prev.target != next_ext.target {
            record(
                changes,
                ChangeSeverity::Breaking,
                "extension_target_changed",
                &object,
                format!(
                    "extension `{extension_id}` target changed from `{}` to `{}`",
                    prev.target, next_ext.target
                ),
            );
        }
        if prev.lifecycle != next_ext.lifecycle {
            use dendro_aef::semantic::ExtensionLifecycle;
            match (prev.lifecycle, next_ext.lifecycle) {
                (ExtensionLifecycle::Active, ExtensionLifecycle::Deprecated) => {
                    record(
                        changes,
                        ChangeSeverity::Compatible,
                        "extension_deprecated",
                        &object,
                        format!("extension `{extension_id}` was marked deprecated"),
                    );
                }
                (ExtensionLifecycle::Deprecated, ExtensionLifecycle::Active) => {
                    record(
                        changes,
                        ChangeSeverity::Compatible,
                        "extension_reactivated",
                        &object,
                        format!("extension `{extension_id}` was reactivated"),
                    );
                }
                (_, ExtensionLifecycle::Tombstoned) => {
                    record(
                        changes,
                        ChangeSeverity::Breaking,
                        "extension_tombstoned",
                        &object,
                        format!(
                            "extension `{extension_id}` was tombstoned; historical snapshots still interpret old data"
                        ),
                    );
                }
                (ExtensionLifecycle::Tombstoned, _) => {
                    record(
                        changes,
                        ChangeSeverity::Breaking,
                        "extension_lifecycle_changed",
                        &object,
                        format!(
                            "tombstoned extension `{extension_id}` cannot be reactivated without explicit migration"
                        ),
                    );
                }
                _ => {}
            }
        }
        let prev_lifecycle: BTreeMap<&str, &dendro_aef::semantic::ExtensionFieldLifecycle> = prev
            .field_lifecycle
            .iter()
            .map(|entry| (entry.field_id.as_str(), entry))
            .collect();
        let next_lifecycle: BTreeMap<&str, &dendro_aef::semantic::ExtensionFieldLifecycle> =
            next_ext
                .field_lifecycle
                .iter()
                .map(|entry| (entry.field_id.as_str(), entry))
                .collect();
        for (field_id, next_entry) in &next_lifecycle {
            let field_object = format!("{object}#{field_id}");
            match prev_lifecycle.get(field_id).map(|entry| entry.lifecycle) {
                Some(previous_lifecycle) if previous_lifecycle == next_entry.lifecycle => {}
                _ => match next_entry.lifecycle {
                    dendro_aef::semantic::ExtensionLifecycle::Tombstoned => record(
                        changes,
                        ChangeSeverity::Breaking,
                        "extension_field_tombstoned",
                        &field_object,
                        format!(
                            "extension field `{field_id}` was tombstoned on `{extension_id}`"
                        ),
                    ),
                    dendro_aef::semantic::ExtensionLifecycle::Deprecated => record(
                        changes,
                        ChangeSeverity::Compatible,
                        "extension_field_deprecated",
                        &field_object,
                        format!(
                            "extension field `{field_id}` was deprecated on `{extension_id}`"
                        ),
                    ),
                    dendro_aef::semantic::ExtensionLifecycle::Active => {
                        if prev_lifecycle.get(field_id).is_some_and(|entry| {
                            entry.lifecycle == dendro_aef::semantic::ExtensionLifecycle::Deprecated
                        }) {
                            record(
                                changes,
                                ChangeSeverity::Compatible,
                                "extension_field_reactivated",
                                &field_object,
                                format!(
                                    "extension field `{field_id}` was reactivated on `{extension_id}`"
                                ),
                            );
                        }
                    }
                },
            }
        }
        let prev_groups: BTreeMap<&str, &dendro_aef::semantic::ExtensionFieldGroup> = prev
            .field_groups
            .iter()
            .map(|group| (group.id.as_str(), group))
            .collect();
        let next_groups: BTreeMap<&str, &dendro_aef::semantic::ExtensionFieldGroup> =
            next_ext
                .field_groups
                .iter()
                .map(|group| (group.id.as_str(), group))
                .collect();
        for (group_id, prev_group) in &prev_groups {
            let group_object = format!("{object}#group:{group_id}");
            match next_groups.get(group_id) {
                None => record(
                    changes,
                    ChangeSeverity::Breaking,
                    "extension_field_group_removed",
                    &group_object,
                    format!("extension `{extension_id}` removed field group `{group_id}`"),
                ),
                Some(next_group) if prev_group.fields != next_group.fields => record(
                    changes,
                    ChangeSeverity::Breaking,
                    "extension_field_group_changed",
                    &group_object,
                    format!("extension `{extension_id}` changed field group `{group_id}`"),
                ),
                Some(_) => {}
            }
        }
        for group_id in next_groups.keys() {
            if !prev_groups.contains_key(group_id) {
                record(
                    changes,
                    ChangeSeverity::Compatible,
                    "extension_field_group_added",
                    format!("{object}#group:{group_id}"),
                    format!("extension `{extension_id}` added field group `{group_id}`"),
                );
            }
        }
        compare_fields(changes, &object, &prev.fields, &next_ext.fields);
        compare_expose(changes, &object, &prev.expose, &next_ext.expose);
        compare_members(changes, &object, &prev.members, &next_ext.members);
    }
    for (extension_id, next_ext) in &next.extensions {
        if previous.extensions.contains_key(extension_id) {
            continue;
        }
        let object = format!("extension:{extension_id}");
        record(
            changes,
            ChangeSeverity::Compatible,
            "extension_added",
            &object,
            format!("extension `{extension_id}` was added"),
        );
        compare_fields(changes, &object, &[], &next_ext.fields);
        compare_members(changes, &object, &[], &next_ext.members);
        for entry in &next_ext.field_lifecycle {
            if entry.lifecycle == dendro_aef::semantic::ExtensionLifecycle::Tombstoned {
                record(
                    changes,
                    ChangeSeverity::Compatible,
                    "extension_field_tombstoned_record",
                    format!("{object}#{}", entry.field_id),
                    format!(
                        "extension `{extension_id}` records tombstone `{}`",
                        entry.field_id
                    ),
                );
            }
        }
    }
}

fn compare_views(
    changes: &mut Vec<SemanticChange>,
    previous: &SemanticCatalogSnapshot,
    next: &SemanticCatalogSnapshot,
) {
    for (view_id, prev) in &previous.views {
        let object = format!("view:{view_id}");
        let Some(next_view) = next.views.get(view_id) else {
            record(
                changes,
                ChangeSeverity::Breaking,
                "view_removed",
                &object,
                format!("view `{view_id}` was removed"),
            );
            continue;
        };
        if prev.target != next_view.target {
            record(
                changes,
                ChangeSeverity::Breaking,
                "view_target_changed",
                &object,
                format!(
                    "view `{view_id}` target changed from `{}` to `{}`",
                    prev.target, next_view.target
                ),
            );
        }
        if prev.select != next_view.select || prev.exclude != next_view.exclude {
            record(
                changes,
                ChangeSeverity::Breaking,
                "view_selection_changed",
                &object,
                format!("view `{view_id}` select/exclude changed"),
            );
        }
        if prev.persistence != next_view.persistence {
            record(
                changes,
                ChangeSeverity::Compatible,
                "view_persistence_changed",
                &object,
                format!("view `{view_id}` persistence strategy changed"),
            );
        }
        compare_fields(changes, &object, &prev.fields, &next_view.fields);
    }
    for (view_id, _) in &next.views {
        if !previous.views.contains_key(view_id) {
            record(
                changes,
                ChangeSeverity::Compatible,
                "view_added",
                format!("view:{view_id}"),
                format!("view `{view_id}` was added"),
            );
        }
    }
}

fn compare_bindings(
    changes: &mut Vec<SemanticChange>,
    previous: &SemanticCatalogSnapshot,
    next: &SemanticCatalogSnapshot,
) {
    for (binding_id, prev) in &previous.bindings {
        let object = format!("binding:{binding_id}");
        let Some(next_binding) = next.bindings.get(binding_id) else {
            record(
                changes,
                ChangeSeverity::Breaking,
                "binding_removed",
                &object,
                format!("binding `{binding_id}` was removed"),
            );
            continue;
        };
        if prev.target != next_binding.target
            || prev.scope != next_binding.scope
            || prev.relation != next_binding.relation
        {
            record(
                changes,
                ChangeSeverity::Breaking,
                "binding_changed",
                &object,
                format!("binding `{binding_id}` target/scope/relation changed"),
            );
        }
        for (join_id, previous_join) in &prev.joins {
            let join_object = format!("{object}#join:{join_id}");
            match next_binding.joins.get(join_id) {
                None => record(
                    changes,
                    ChangeSeverity::Breaking,
                    "binding_join_removed",
                    &join_object,
                    format!("binding `{binding_id}` removed join `{join_id}`"),
                ),
                Some(next_join) if previous_join != next_join => record(
                    changes,
                    ChangeSeverity::Breaking,
                    "binding_join_changed",
                    &join_object,
                    format!("binding `{binding_id}` changed join `{join_id}`"),
                ),
                Some(_) => {}
            }
        }
        for join_id in next_binding.joins.keys() {
            if !prev.joins.contains_key(join_id) {
                record(
                    changes,
                    ChangeSeverity::Compatible,
                    "binding_join_added",
                    format!("{object}#join:{join_id}"),
                    format!("binding `{binding_id}` added join `{join_id}`"),
                );
            }
        }
        let prev_groups: BTreeMap<(&str, &str), &dendro_aef::semantic::BindingFieldGroupDef> =
            prev.field_groups
                .iter()
                .map(|group| {
                    (
                        (group.extension_id.as_str(), group.group_id.as_str()),
                        group,
                    )
                })
                .collect();
        let next_groups: BTreeMap<(&str, &str), &dendro_aef::semantic::BindingFieldGroupDef> =
            next_binding
                .field_groups
                .iter()
                .map(|group| {
                    (
                        (group.extension_id.as_str(), group.group_id.as_str()),
                        group,
                    )
                })
                .collect();
        for ((extension_id, group_id), previous_group) in &prev_groups {
            let group_object = format!(
                "{object}#field_group:{extension_id}#{group_id}"
            );
            match next_groups.get(&(*extension_id, *group_id)) {
                None => record(
                    changes,
                    ChangeSeverity::Breaking,
                    "binding_field_group_removed",
                    &group_object,
                    format!(
                        "binding `{binding_id}` removed field group mapping `{extension_id}#{group_id}`"
                    ),
                ),
                Some(next_group) if previous_group != next_group => record(
                    changes,
                    ChangeSeverity::Breaking,
                    "binding_field_group_changed",
                    &group_object,
                    format!(
                        "binding `{binding_id}` changed field group mapping `{extension_id}#{group_id}`"
                    ),
                ),
                Some(_) => {}
            }
        }
        for (extension_id, group_id) in next_groups.keys() {
            if !prev_groups.contains_key(&(*extension_id, *group_id)) {
                record(
                    changes,
                    ChangeSeverity::Compatible,
                    "binding_field_group_added",
                    format!("{object}#field_group:{extension_id}#{group_id}"),
                    format!(
                        "binding `{binding_id}` added field group mapping `{extension_id}#{group_id}`"
                    ),
                );
            }
        }
        for (field_id, previous_field) in &prev.fields {
            let field_object = format!("{object}#{field_id}");
            match next_binding.fields.get(field_id) {
                None => record(
                    changes,
                    ChangeSeverity::Breaking,
                    "binding_field_removed",
                    &field_object,
                    format!(
                        "binding `{binding_id}` no longer maps field `{field_id}`"
                    ),
                ),
                Some(next_field) => {
                    if previous_field != next_field {
                        record(
                            changes,
                            ChangeSeverity::Breaking,
                            "binding_field_changed",
                            &field_object,
                            format!(
                                "binding `{binding_id}` changed mapping for field `{field_id}`"
                            ),
                        );
                    }
                }
            }
        }
        for field_id in next_binding.fields.keys() {
            if !prev.fields.contains_key(field_id) {
                record(
                    changes,
                    ChangeSeverity::Compatible,
                    "binding_field_added",
                    format!("{object}#{field_id}"),
                    format!("binding `{binding_id}` added mapping for field `{field_id}`"),
                );
            }
        }
        if prev.write != next_binding.write {
            record(
                changes,
                ChangeSeverity::Breaking,
                "binding_write_changed",
                &object,
                format!("binding `{binding_id}` write plan changed"),
            );
        }
    }
    for (binding_id, _) in &next.bindings {
        if !previous.bindings.contains_key(binding_id) {
            record(
                changes,
                ChangeSeverity::Compatible,
                "binding_added",
                format!("binding:{binding_id}"),
                format!("binding `{binding_id}` was added"),
            );
        }
    }
}

fn compare_policies(
    changes: &mut Vec<SemanticChange>,
    previous: &SemanticCatalogSnapshot,
    next: &SemanticCatalogSnapshot,
) {
    for (policy_id, prev) in &previous.policies {
        let object = format!("policy:{policy_id}");
        let Some(next_policy) = next.policies.get(policy_id) else {
            record(
                changes,
                ChangeSeverity::Breaking,
                "policy_removed",
                &object,
                format!("policy `{policy_id}` was removed"),
            );
            continue;
        };
        if prev.resource != next_policy.resource
            || prev.fields != next_policy.fields
            || prev.actions != next_policy.actions
            || prev.effect != next_policy.effect
            || prev.roles != next_policy.roles
            || prev.condition != next_policy.condition
            || prev.extension_id != next_policy.extension_id
        {
            record(
                changes,
                ChangeSeverity::Breaking,
                "policy_changed",
                &object,
                format!("policy `{policy_id}` changed"),
            );
        }
    }
    for (policy_id, next_policy) in &next.policies {
        if previous.policies.contains_key(policy_id) {
            continue;
        }
        let object = format!("policy:{policy_id}");
        if next_policy.effect == dendro_aef::semantic::PolicyEffect::Allow {
            record(
                changes,
                ChangeSeverity::Breaking,
                "policy_allow_added",
                &object,
                format!("policy `{policy_id}` adds a new allow policy"),
            );
        } else {
            record(
                changes,
                ChangeSeverity::Compatible,
                "policy_deny_added",
                &object,
                format!("policy `{policy_id}` adds a deny policy"),
            );
        }
    }
}

fn compare_type_fields(
    changes: &mut Vec<SemanticChange>,
    owner_object: &str,
    previous: &[SemanticTypeField],
    next: &[SemanticTypeField],
) {
    let previous_by_id: BTreeMap<&str, &SemanticTypeField> = previous
        .iter()
        .map(|field| (field.id.as_str(), field))
        .collect();
    let next_by_id: BTreeMap<&str, &SemanticTypeField> = next
        .iter()
        .map(|field| (field.id.as_str(), field))
        .collect();
    for (field_id, prev_field) in &previous_by_id {
        let object = format!("{owner_object}#{field_id}");
        match next_by_id.get(field_id) {
            None => record(
                changes,
                ChangeSeverity::Breaking,
                "type_field_removed",
                &object,
                format!("type field `{field_id}` was removed"),
            ),
            Some(next_field) => {
                if prev_field.type_name != next_field.type_name {
                    record(
                        changes,
                        ChangeSeverity::Breaking,
                        "type_field_type_changed",
                        &object,
                        format!("type field `{field_id}` type changed"),
                    );
                }
                if prev_field.nullable != next_field.nullable {
                    if prev_field.nullable && !next_field.nullable {
                        record(
                            changes,
                            ChangeSeverity::Breaking,
                            "type_field_nullability_tightened",
                            &object,
                            format!("type field `{field_id}` became non-null"),
                        );
                    } else {
                        record(
                            changes,
                            ChangeSeverity::Compatible,
                            "type_field_nullability_relaxed",
                            &object,
                            format!("type field `{field_id}` became nullable"),
                        );
                    }
                }
            }
        }
    }
    for (field_id, next_field) in &next_by_id {
        if previous_by_id.contains_key(field_id) {
            continue;
        }
        let object = format!("{owner_object}#{field_id}");
        if !next_field.nullable {
            record(
                changes,
                ChangeSeverity::Breaking,
                "required_type_field_added",
                &object,
                format!("required type field `{field_id}` was added"),
            );
        } else {
            record(
                changes,
                ChangeSeverity::Compatible,
                "type_field_added",
                &object,
                format!("nullable type field `{field_id}` was added"),
            );
        }
    }
}

fn compare_types(
    changes: &mut Vec<SemanticChange>,
    previous: &SemanticCatalogSnapshot,
    next: &SemanticCatalogSnapshot,
) {
    for (type_id, prev) in &previous.types {
        let object = format!("type:{type_id}");
        let Some(next_type) = next.types.get(type_id) else {
            record(
                changes,
                ChangeSeverity::Breaking,
                "type_removed",
                &object,
                format!("type `{type_id}` was removed"),
            );
            continue;
        };
        if prev.form != next_type.form {
            record(
                changes,
                ChangeSeverity::Breaking,
                "type_form_changed",
                &object,
                format!("type `{type_id}` form changed"),
            );
        }
        compare_type_fields(changes, &object, &prev.fields, &next_type.fields);
        let prev_variants: BTreeSet<&str> = prev.variants.iter().map(String::as_str).collect();
        let next_variants: BTreeSet<&str> = next_type.variants.iter().map(String::as_str).collect();
        for removed in prev_variants.difference(&next_variants) {
            record(
                changes,
                ChangeSeverity::Breaking,
                "type_variant_removed",
                &object,
                format!("type `{type_id}` removed variant `{removed}`"),
            );
        }
        for added in next_variants.difference(&prev_variants) {
            record(
                changes,
                ChangeSeverity::Compatible,
                "type_variant_added",
                &object,
                format!("type `{type_id}` added variant `{added}`"),
            );
        }
    }
    for (type_id, _) in &next.types {
        if !previous.types.contains_key(type_id) {
            record(
                changes,
                ChangeSeverity::Compatible,
                "type_added",
                format!("type:{type_id}"),
                format!("type `{type_id}` was added"),
            );
        }
    }
}

/// Compare two compiled snapshots and classify every semantic change.
///
/// This is a pure, deterministic diagnostic: it never mutates snapshots and
/// never performs DDL.  Breaking changes require an explicit migration or
/// upcast plan before the candidate snapshot may be activated.
fn compare_package_layer(
    changes: &mut Vec<SemanticChange>,
    previous: &SemanticCatalogSnapshot,
    next: &SemanticCatalogSnapshot,
) {
    for (package_id, prev) in &previous.packages {
        let object = format!("package:{package_id}");
        let Some(next_package) = next.packages.get(package_id) else {
            record(
                changes,
                ChangeSeverity::Breaking,
                "package_removed",
                &object,
                format!("package `{package_id}` was removed"),
            );
            continue;
        };
        if prev.version != next_package.version {
            record(
                changes,
                ChangeSeverity::Breaking,
                "package_version_changed",
                &object,
                format!(
                    "package `{package_id}` version changed from `{}` to `{}`",
                    prev.version.as_deref().unwrap_or("<none>"),
                    next_package.version.as_deref().unwrap_or("<none>")
                ),
            );
        }
        if prev != next_package {
            record(
                changes,
                ChangeSeverity::Breaking,
                "package_changed",
                &object,
                format!("package `{package_id}` contract changed"),
            );
        }
    }
    for package_id in next.packages.keys() {
        if !previous.packages.contains_key(package_id) {
            record(
                changes,
                ChangeSeverity::Compatible,
                "package_added",
                format!("package:{package_id}"),
                format!("package `{package_id}` was added"),
            );
        }
    }
    for (table_id, prev) in &previous.extension_tables {
        let object = format!("extension_table:{table_id}");
        let Some(next_table) = next.extension_tables.get(table_id) else {
            record(
                changes,
                ChangeSeverity::Breaking,
                "extension_table_removed",
                &object,
                format!("extension table `{table_id}` was removed"),
            );
            continue;
        };
        if prev != next_table {
            record(
                changes,
                ChangeSeverity::Breaking,
                "extension_table_changed",
                &object,
                format!("extension table `{table_id}` contract changed"),
            );
        }
    }
    for table_id in next.extension_tables.keys() {
        if !previous.extension_tables.contains_key(table_id) {
            record(
                changes,
                ChangeSeverity::Compatible,
                "extension_table_added",
                format!("extension_table:{table_id}"),
                format!("extension table `{table_id}` was added"),
            );
        }
    }
    for (rule_id, prev) in &previous.rules {
        let object = format!("rule:{rule_id}");
        let Some(next_rule) = next.rules.get(rule_id) else {
            record(
                changes,
                ChangeSeverity::Breaking,
                "rule_removed",
                &object,
                format!("rule `{rule_id}` was removed"),
            );
            continue;
        };
        if prev != next_rule {
            record(
                changes,
                ChangeSeverity::Breaking,
                "rule_changed",
                &object,
                format!("rule `{rule_id}` contract changed"),
            );
        }
    }
    for rule_id in next.rules.keys() {
        if !previous.rules.contains_key(rule_id) {
            record(
                changes,
                ChangeSeverity::Compatible,
                "rule_added",
                format!("rule:{rule_id}"),
                format!("rule `{rule_id}` was added"),
            );
        }
    }
    for (action_id, prev) in &previous.actions {
        let object = format!("action:{action_id}");
        let Some(next_action) = next.actions.get(action_id) else {
            record(
                changes,
                ChangeSeverity::Breaking,
                "action_removed",
                &object,
                format!("action `{action_id}` was removed"),
            );
            continue;
        };
        if prev != next_action {
            record(
                changes,
                ChangeSeverity::Breaking,
                "action_changed",
                &object,
                format!("action `{action_id}` contract changed"),
            );
        }
    }
    for action_id in next.actions.keys() {
        if !previous.actions.contains_key(action_id) {
            record(
                changes,
                ChangeSeverity::Compatible,
                "action_added",
                format!("action:{action_id}"),
                format!("action `{action_id}` was added"),
            );
        }
    }
    for (machine_id, prev) in &previous.state_machines {
        let object = format!("state_machine:{machine_id}");
        let Some(next_machine) = next.state_machines.get(machine_id) else {
            record(
                changes,
                ChangeSeverity::Breaking,
                "state_machine_removed",
                &object,
                format!("state machine `{machine_id}` was removed"),
            );
            continue;
        };
        if prev.target != next_machine.target
            || prev.field != next_machine.field
            || prev.initial != next_machine.initial
        {
            record(
                changes,
                ChangeSeverity::Breaking,
                "state_machine_changed",
                &object,
                format!("state machine `{machine_id}` target/field/initial changed"),
            );
        }
        let prev_states: BTreeSet<&str> = prev.states.iter().map(|state| state.name.as_str()).collect();
        let next_states: BTreeSet<&str> = next_machine.states.iter().map(|state| state.name.as_str()).collect();
        for state in prev.states.iter() {
            match next_machine.states.iter().find(|candidate| candidate.name == state.name) {
                None => record(
                    changes,
                    ChangeSeverity::Breaking,
                    "state_machine_state_removed",
                    format!("{object}#state:{}", state.name),
                    format!("state machine `{machine_id}` state `{}` was removed", state.name),
                ),
                Some(next_state) if next_state != state => record(
                    changes,
                    ChangeSeverity::Breaking,
                    "state_machine_state_changed",
                    format!("{object}#state:{}", state.name),
                    format!("state machine `{machine_id}` state `{}` changed", state.name),
                ),
                Some(_) => {}
            }
        }
        for state in next_machine.states.iter() {
            if !prev_states.contains(state.name.as_str()) {
                record(
                    changes,
                    ChangeSeverity::Compatible,
                    "state_machine_state_added",
                    format!("{object}#state:{}", state.name),
                    format!("state machine `{machine_id}` added state `{}`", state.name),
                );
            }
        }
        for transition in &prev.transitions {
            match next_machine
                .transitions
                .iter()
                .find(|candidate| candidate.id == transition.id)
            {
                None => record(
                    changes,
                    ChangeSeverity::Breaking,
                    "state_machine_transition_removed",
                    format!("{object}#transition:{}", transition.id),
                    format!(
                        "state machine `{machine_id}` transition `{}` was removed",
                        transition.id
                    ),
                ),
                Some(next_transition) if next_transition != transition => record(
                    changes,
                    ChangeSeverity::Breaking,
                    "state_machine_transition_changed",
                    format!("{object}#transition:{}", transition.id),
                    format!(
                        "state machine `{machine_id}` transition `{}` changed",
                        transition.id
                    ),
                ),
                Some(_) => {}
            }
        }
        for transition in &next_machine.transitions {
            if !prev
                .transitions
                .iter()
                .any(|candidate| candidate.id == transition.id)
            {
                record(
                    changes,
                    ChangeSeverity::Compatible,
                    "state_machine_transition_added",
                    format!("{object}#transition:{}", transition.id),
                    format!(
                        "state machine `{machine_id}` added transition `{}`",
                        transition.id
                    ),
                );
            }
        }
        let _ = next_states;
    }
    for machine_id in next.state_machines.keys() {
        if !previous.state_machines.contains_key(machine_id) {
            record(
                changes,
                ChangeSeverity::Compatible,
                "state_machine_added",
                format!("state_machine:{machine_id}"),
                format!("state machine `{machine_id}` was added"),
            );
        }
    }
    for (dictionary_id, prev) in &previous.dictionaries {
        let object = format!("dictionary:{dictionary_id}");
        let Some(next_dictionary) = next.dictionaries.get(dictionary_id) else {
            record(
                changes,
                ChangeSeverity::Breaking,
                "dictionary_removed",
                &object,
                format!("dictionary `{dictionary_id}` was removed"),
            );
            continue;
        };
        if prev.label != next_dictionary.label || prev.labels != next_dictionary.labels {
            record(
                changes,
                ChangeSeverity::Compatible,
                "dictionary_label_changed",
                &object,
                format!("dictionary `{dictionary_id}` label metadata changed"),
            );
        }
        let prev_items: BTreeMap<&str, &dendro_aef::semantic::DictionaryItemDef> = prev
            .items
            .iter()
            .map(|item| (item.code.as_str(), item))
            .collect();
        let next_items: BTreeMap<&str, &dendro_aef::semantic::DictionaryItemDef> =
            next_dictionary
                .items
                .iter()
                .map(|item| (item.code.as_str(), item))
                .collect();
        for (code, prev_item) in &prev_items {
            let item_object = format!("{object}#item:{code}");
            match next_items.get(code) {
                None => record(
                    changes,
                    ChangeSeverity::Breaking,
                    "dictionary_item_removed",
                    &item_object,
                    format!("dictionary `{dictionary_id}` item `{code}` was removed"),
                ),
                Some(next_item) => {
                    if prev_item.enabled != next_item.enabled {
                        if prev_item.enabled {
                            record(
                                changes,
                                ChangeSeverity::Breaking,
                                "dictionary_item_disabled",
                                &item_object,
                                format!("dictionary `{dictionary_id}` item `{code}` was disabled"),
                            );
                        } else {
                            record(
                                changes,
                                ChangeSeverity::Compatible,
                                "dictionary_item_enabled",
                                &item_object,
                                format!("dictionary `{dictionary_id}` item `{code}` was enabled"),
                            );
                        }
                    }
                    if prev_item.parent != next_item.parent {
                        record(
                            changes,
                            ChangeSeverity::Breaking,
                            "dictionary_item_parent_changed",
                            &item_object,
                            format!("dictionary `{dictionary_id}` item `{code}` hierarchy changed"),
                        );
                    }
                    if prev_item.attributes != next_item.attributes {
                        record(
                            changes,
                            ChangeSeverity::Breaking,
                            "dictionary_item_attributes_changed",
                            &item_object,
                            format!("dictionary `{dictionary_id}` item `{code}` attributes changed"),
                        );
                    }
                    if prev_item.label != next_item.label
                        || prev_item.labels != next_item.labels
                        || prev_item.sort_order != next_item.sort_order
                    {
                        record(
                            changes,
                            ChangeSeverity::Compatible,
                            "dictionary_item_label_changed",
                            &item_object,
                            format!(
                                "dictionary `{dictionary_id}` item `{code}` label/order changed"
                            ),
                        );
                    }
                }
            }
        }
        for (code, _) in &next_items {
            if !prev_items.contains_key(code) {
                record(
                    changes,
                    ChangeSeverity::Compatible,
                    "dictionary_item_added",
                    format!("{object}#item:{code}"),
                    format!("dictionary `{dictionary_id}` added item `{code}`"),
                );
            }
        }
    }
    for dictionary_id in next.dictionaries.keys() {
        if !previous.dictionaries.contains_key(dictionary_id) {
            record(
                changes,
                ChangeSeverity::Compatible,
                "dictionary_added",
                format!("dictionary:{dictionary_id}"),
                format!("dictionary `{dictionary_id}` was added"),
            );
        }
    }
    for (index_id, prev) in &previous.search_indexes {
        let object = format!("search_index:{index_id}");
        let Some(next_index) = next.search_indexes.get(index_id) else {
            record(
                changes,
                ChangeSeverity::Breaking,
                "search_index_removed",
                &object,
                format!("search index `{index_id}` was removed"),
            );
            continue;
        };
        if prev.target != next_index.target
            || prev.fields != next_index.fields
            || prev.lane != next_index.lane
            || prev.provider != next_index.provider
            || prev.language != next_index.language
        {
            record(
                changes,
                ChangeSeverity::Breaking,
                "search_index_changed",
                &object,
                format!("search index `{index_id}` contract changed"),
            );
        }
    }
    for index_id in next.search_indexes.keys() {
        if !previous.search_indexes.contains_key(index_id) {
            record(
                changes,
                ChangeSeverity::Compatible,
                "search_index_added",
                format!("search_index:{index_id}"),
                format!("search index `{index_id}` was added"),
            );
        }
    }
}

pub fn check_snapshot_compatibility(
    previous: &SemanticCatalogSnapshot,
    next: &SemanticCatalogSnapshot,
) -> CompatibilityReport {
    let mut changes = Vec::new();
    if previous.api_version != next.api_version {
        record(
            &mut changes,
            ChangeSeverity::Breaking,
            "api_version_changed",
            "snapshot",
            format!(
                "apiVersion changed from `{}` to `{}`",
                previous.api_version, next.api_version
            ),
        );
    }
    if previous.scope != next.scope {
        record(
            &mut changes,
            ChangeSeverity::Breaking,
            "scope_changed",
            "snapshot",
            format!(
                "scope changed from `{}` to `{}`",
                previous.scope, next.scope
            ),
        );
    }

    for (entity_id, prev) in &previous.entities {
        let object = format!("entity:{entity_id}");
        let Some(next_entity) = next.entities.get(entity_id) else {
            record(
                &mut changes,
                ChangeSeverity::Breaking,
                "entity_removed",
                &object,
                format!("entity `{entity_id}` was removed"),
            );
            continue;
        };
        if prev.versioning != next_entity.versioning {
            record(
                &mut changes,
                ChangeSeverity::Breaking,
                "entity_versioning_changed",
                &object,
                format!(
                    "entity `{entity_id}` versioning changed from `{:?}` to `{:?}`; explicit migration/baseline required",
                    prev.versioning, next_entity.versioning
                ),
            );
        }
        if prev.label != next_entity.label || prev.labels != next_entity.labels {
            record(
                &mut changes,
                ChangeSeverity::Compatible,
                "entity_label_changed",
                &object,
                format!("entity `{entity_id}` label metadata changed"),
            );
        }
        compare_keys(&mut changes, &object, &prev.keys, &next_entity.keys);
        compare_fields(&mut changes, &object, &prev.fields, &next_entity.fields);
        compare_cross_field_constraints(
            &mut changes,
            &object,
            &prev.constraints,
            &next_entity.constraints,
        );
    }
    for (entity_id, _) in &next.entities {
        if !previous.entities.contains_key(entity_id) {
            record(
                &mut changes,
                ChangeSeverity::Compatible,
                "entity_added",
                format!("entity:{entity_id}"),
                format!("entity `{entity_id}` was added"),
            );
        }
    }

    for (aggregate_id, prev) in &previous.aggregates {
        let object = format!("aggregate:{aggregate_id}");
        let Some(next_aggregate) = next.aggregates.get(aggregate_id) else {
            record(
                &mut changes,
                ChangeSeverity::Breaking,
                "aggregate_removed",
                &object,
                format!("aggregate `{aggregate_id}` was removed"),
            );
            continue;
        };
        if prev.root != next_aggregate.root {
            record(
                &mut changes,
                ChangeSeverity::Breaking,
                "aggregate_root_changed",
                &object,
                format!("aggregate `{aggregate_id}` root changed"),
            );
        }
        compare_members(&mut changes, &object, &prev.members, &next_aggregate.members);
    }
    for (aggregate_id, _) in &next.aggregates {
        if !previous.aggregates.contains_key(aggregate_id) {
            record(
                &mut changes,
                ChangeSeverity::Compatible,
                "aggregate_added",
                format!("aggregate:{aggregate_id}"),
                format!("aggregate `{aggregate_id}` was added"),
            );
        }
    }

    compare_extensions(&mut changes, previous, next);
    compare_views(&mut changes, previous, next);
    compare_bindings(&mut changes, previous, next);
    compare_policies(&mut changes, previous, next);
    compare_types(&mut changes, previous, next);
    compare_package_layer(&mut changes, previous, next);

    changes.sort_by(|a, b| {
        let rank = |severity: ChangeSeverity| match severity {
            ChangeSeverity::Breaking => 0u8,
            ChangeSeverity::Compatible => 1u8,
        };
        (
            rank(a.severity),
            a.object.as_str(),
            a.code.as_str(),
            a.message.as_str(),
        )
            .cmp(&(
                rank(b.severity),
                b.object.as_str(),
                b.code.as_str(),
                b.message.as_str(),
            ))
    });
    changes.dedup();
    CompatibilityReport {
        previous_snapshot_id: previous.snapshot_id.clone(),
        next_snapshot_id: next.snapshot_id.clone(),
        changes,
    }
}

/// One explicit migration/upcast action required before activating a snapshot.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MigrationStep {
    /// Stable action category, e.g. `upcast_field`, `backfill_field`.
    pub kind: String,
    pub object: String,
    pub code: String,
    /// True when a value/type upcast expression must be authored explicitly.
    pub requires_upcast: bool,
    pub description: String,
}

/// Structured migration/upcast plan derived from a compatibility report.
///
/// Plans are pure diagnostics: they never execute DDL/DML and never replay raw
/// SQL.  Compatible changes produce an empty plan; breaking changes require an
/// explicit migration/upcaster run before activation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MigrationPlan {
    pub previous_snapshot_id: String,
    pub next_snapshot_id: String,
    pub compatible: bool,
    pub report: CompatibilityReport,
    pub steps: Vec<MigrationStep>,
}

impl MigrationPlan {
    pub fn requires_migration(&self) -> bool {
        !self.steps.is_empty()
    }

    pub fn requires_upcast(&self) -> bool {
        self.steps.iter().any(|step| step.requires_upcast)
    }
}

fn migration_step_for(change: &SemanticChange) -> MigrationStep {
    let (kind, requires_upcast) = match change.code.as_str() {
        "field_type_changed" => ("upcast_field", true),
        "field_default_changed" | "field_derived_changed" => ("recompute_field", true),
        "required_field_added" | "required_type_field_added" => ("backfill_field", true),
        "field_nullability_tightened" | "type_field_nullability_tightened" => {
            ("backfill_null_values", true)
        }
        "entity_versioning_changed" => ("establish_version_baseline", false),
        "field_removed" | "field_name_changed" | "field_alias_removed" => {
            ("retire_or_alias_field", false)
        }
        "entity_removed"
        | "aggregate_removed"
        | "view_removed"
        | "extension_removed"
        | "type_removed"
        | "package_removed"
        | "extension_table_removed"
        | "rule_removed"
        | "action_removed"
        | "state_machine_removed"
        | "dictionary_removed"
        | "search_index_removed" => ("retire_semantic_object", false),
        code if code.starts_with("binding_") => ("rebind_physical_plan", false),
        code if code.starts_with("policy_") => ("review_policy_migration", false),
        "field_unique_added"
        | "field_sensitive_removed"
        | "field_writable_removed"
        | "field_constraints_changed"
        | "cross_field_constraint_added"
        | "cross_field_constraint_changed"
        | "cross_field_constraint_removed" => ("review_constraint_or_security", false),
        "type_form_changed"
        | "type_field_removed"
        | "type_field_type_changed"
        | "type_variant_removed" => ("upcast_type", true),
        code if code.starts_with("aggregate_")
            || code.starts_with("view_")
            || code.starts_with("extension_")
            || code.starts_with("package_")
            || code.starts_with("rule_")
            || code.starts_with("action_")
            || code.starts_with("state_machine_")
            || code.starts_with("dictionary_")
            || code.starts_with("search_index_") =>
        {
            ("migrate_semantic_object", false)
        }
        _ => ("manual_migration", false),
    };
    MigrationStep {
        kind: kind.to_string(),
        object: change.object.clone(),
        code: change.code.clone(),
        requires_upcast,
        description: format!(
            "{}; explicit migration/upcast required before activating `{}`",
            change.message, change.code
        ),
    }
}

/// Build a deterministic migration/upcast plan from two compiled snapshots.
pub fn build_migration_plan(
    previous: &SemanticCatalogSnapshot,
    next: &SemanticCatalogSnapshot,
) -> MigrationPlan {
    let report = check_snapshot_compatibility(previous, next);
    let steps = report
        .breaking_changes()
        .into_iter()
        .map(migration_step_for)
        .collect();
    MigrationPlan {
        previous_snapshot_id: report.previous_snapshot_id.clone(),
        next_snapshot_id: report.next_snapshot_id.clone(),
        compatible: report.compatible(),
        report,
        steps,
    }
}
