//! Table-name resolution layer for lowering: physical metadata first, then
//! optional semantic provider entity/view fallback.
//!
//! The semantic layer is intentionally an extra provider on
//! [`RewriteContext`], because its storage does not have to be the connected
//! database.  When a table name misses the physical catalog, the resolver
//! asks the semantic provider; a resolved entity/view rewrites the scan to
//! its physical relation and attaches semantic metadata to `std.scan`.  A
//! post-lowering pass maps logical field names to the bound physical columns,
//! expands derived/Binding `expr` fields into standard IR expression ops
//! (splicing them before all consumers to preserve SSA dominance), and
//! records semantic field provenance on `std.field` ops.

use std::collections::{BTreeMap, BTreeSet};

use dendro_ir::channel::Dialect;
use dendro_ir::cost::CostModel;
use dendro_ir::meta::{TableName, TableStats};
use dendro_aef::RewriteContext;
use dendro_aef::semantic::{
    decide_inner_join_swap, parse_json_path, resolve_policy_rls_lane, rewrite_safe_indexes,
    FieldMaskApplication, FieldMaskDef,
    PhysicalIndexProvenance, PolicyDef, PolicyEffect, ResolvedCollectionHop,
    ResolvedCompositeMember, ResolvedSemanticRelation, ResolvedSemanticStatistics, RlsLane,
    SemanticObjectKind, SemanticScopeContext,
};
use dendro_ir::{Attr, BlockId, Module, OpId, Operation, Type, ValueDef, ValueId};
use serde_json::Value;

use super::channel::{expr_type, plan_type, put_bool, put_len, put_str};

/// Result of resolving one SQL table reference.
#[derive(Debug, Clone)]
pub(crate) struct ResolvedScan {
    pub table: String,
    pub alias: Option<String>,
    pub logical_table: String,
    pub semantic: Option<ResolvedSemanticRelation>,
    pub statistics: Option<ResolvedSemanticStatistics>,
}

impl ResolvedScan {
    pub(crate) fn write_attrs(&self, attrs: &mut BTreeMap<String, Attr>) {
        attrs.insert("table".to_string(), Attr::Str(self.table.clone()));
        if let Some(alias) = &self.alias {
            attrs.insert("alias".to_string(), Attr::Str(alias.clone()));
        }
        if let Some(semantic) = &self.semantic {
            attrs.insert(
                "semantic.snapshot_id".to_string(),
                Attr::Str(semantic.snapshot_id.clone()),
            );
            attrs.insert(
                "semantic.object_id".to_string(),
                Attr::Str(semantic.object_id.clone()),
            );
            attrs.insert(
                "semantic.object_kind".to_string(),
                Attr::Str(
                    match semantic.object_kind {
                        SemanticObjectKind::Entity => "entity",
                        SemanticObjectKind::View => "view",
                    }
                    .to_string(),
                ),
            );
            attrs.insert(
                "semantic.logical_table".to_string(),
                Attr::Str(self.logical_table.clone()),
            );
            if let Some(binding) = &semantic.binding_id {
                attrs.insert(
                    "semantic.binding_id".to_string(),
                    Attr::Str(binding.clone()),
                );
            }
            attrs.insert(
                "semantic.versioning".to_string(),
                Attr::Str(
                    match semantic.versioning {
                        dendro_aef::semantic::RecordVersioning::Latest => "latest",
                        dendro_aef::semantic::RecordVersioning::Pinned => "pinned",
                        dendro_aef::semantic::RecordVersioning::Inherit => "inherit",
                    }
                    .to_string(),
                ),
            );
            attrs.insert(
                "semantic.field_len".to_string(),
                Attr::Int(semantic.columns.len() as i64),
            );
            for (index, column) in semantic.columns.iter().enumerate() {
                attrs.insert(
                    format!("semantic.field.{index}.logical"),
                    Attr::Str(column.logical_name.clone()),
                );
                attrs.insert(
                    format!("semantic.field.{index}.field_id"),
                    Attr::Str(column.field_id.clone()),
                );
                attrs.insert(
                    format!("semantic.field.{index}.kind"),
                    Attr::Str(
                        match column.kind {
                            dendro_aef::semantic::ResolvedColumnKind::Base => "base",
                            dendro_aef::semantic::ResolvedColumnKind::Extension => "extension",
                            dendro_aef::semantic::ResolvedColumnKind::Derived => "derived",
                            dendro_aef::semantic::ResolvedColumnKind::View => "view",
                            dendro_aef::semantic::ResolvedColumnKind::Collection => "collection",
                        }
                        .to_string(),
                    ),
                );
                if let Some(physical) = &column.physical_column {
                    attrs.insert(
                        format!("semantic.field.{index}.physical"),
                        Attr::Str(physical.clone()),
                    );
                }
                if let Some(expr) = &column.expr {
                    attrs.insert(
                        format!("semantic.field.{index}.expr"),
                        Attr::Str(serde_json::to_string(expr.value()).unwrap_or_default()),
                    );
                }
                if let Some(json_path) = &column.json_path {
                    attrs.insert(
                        format!("semantic.field.{index}.json_path"),
                        Attr::Str(json_path.clone()),
                    );
                }
                if let Some(group_id) = &column.field_group_id {
                    attrs.insert(
                        format!("semantic.field.{index}.field_group_id"),
                        Attr::Str(group_id.clone()),
                    );
                }
                if let Some(extension_id) = &column.field_group_extension_id {
                    attrs.insert(
                        format!("semantic.field.{index}.field_group_extension_id"),
                        Attr::Str(extension_id.clone()),
                    );
                }
                if !column.members.is_empty() {
                    attrs.insert(
                        format!("semantic.field.{index}.members"),
                        Attr::Str(
                            serde_json::to_string(&column.members).unwrap_or_default(),
                        ),
                    );
                }
                if let Some(join) = &column.join {
                    attrs.insert(
                        format!("semantic.field.{index}.join_id"),
                        Attr::Str(join.join_id.clone()),
                    );
                    attrs.insert(
                        format!("semantic.field.{index}.join_relation"),
                        Attr::Str(physical_relation_string(&join.relation)),
                    );
                    attrs.insert(
                        format!("semantic.field.{index}.join_kind"),
                        Attr::Str(join.kind.as_str().to_string()),
                    );
                    if let Some(parent) = &join.parent {
                        attrs.insert(
                            format!("semantic.field.{index}.join_parent"),
                            Attr::Str(parent.clone()),
                        );
                    }
                    attrs.insert(
                        format!("semantic.field.{index}.join_len"),
                        Attr::Int(join.on.len() as i64),
                    );
                    for (pair_index, pair) in join.on.iter().enumerate() {
                        attrs.insert(
                            format!("semantic.field.{index}.join.left.{pair_index}"),
                            Attr::Str(pair.left.clone()),
                        );
                        attrs.insert(
                            format!("semantic.field.{index}.join.right.{pair_index}"),
                            Attr::Str(pair.right.clone()),
                        );
                    }
                }
                if !column.join_chain.is_empty() {
                    attrs.insert(
                        format!("semantic.field.{index}.join_chain"),
                        Attr::Str(
                            serde_json::to_string(&column.join_chain).unwrap_or_default(),
                        ),
                    );
                }
                if !column.type_name.is_empty() {
                    attrs.insert(
                        format!("semantic.field.{index}.type"),
                        Attr::Str(column.type_name.clone()),
                    );
                }
                attrs.insert(
                    format!("semantic.field.{index}.sensitive"),
                    Attr::Bool(column.sensitive),
                );
                attrs.insert(
                    format!("semantic.field.{index}.writable"),
                    Attr::Bool(column.writable),
                );
                attrs.insert(
                    format!("semantic.field.{index}.deprecated"),
                    Attr::Bool(column.deprecated),
                );
                attrs.insert(
                    format!("semantic.field.{index}.alias_len"),
                    Attr::Int(column.aliases.len() as i64),
                );
                for (alias_index, alias) in column.aliases.iter().enumerate() {
                    attrs.insert(
                        format!("semantic.field.{index}.alias.{alias_index}"),
                        Attr::Str(alias.clone()),
                    );
                }
            }
            attrs.insert(
                "semantic.field_group_len".to_string(),
                Attr::Int(semantic.field_groups.len() as i64),
            );
            for (group_index, group) in semantic.field_groups.iter().enumerate() {
                let base = format!("semantic.field_group.{group_index}");
                attrs.insert(
                    format!("{base}.extension_id"),
                    Attr::Str(group.extension_id.clone()),
                );
                attrs.insert(format!("{base}.id"), Attr::Str(group.id.clone()));
                attrs.insert(
                    format!("{base}.field_len"),
                    Attr::Int(group.fields.len() as i64),
                );
                if let Some(binding_id) = &group.binding_id {
                    attrs.insert(
                        format!("{base}.binding_id"),
                        Attr::Str(binding_id.clone()),
                    );
                }
                if let Some(column) = &group.column {
                    attrs.insert(format!("{base}.column"), Attr::Str(column.clone()));
                }
                if let Some(json_path) = &group.json_path {
                    attrs.insert(
                        format!("{base}.json_path"),
                        Attr::Str(json_path.clone()),
                    );
                }
                if let Some(join) = &group.join {
                    attrs.insert(format!("{base}.join_id"), Attr::Str(join.clone()));
                }
                for (field_index, field_id) in group.fields.iter().enumerate() {
                    attrs.insert(
                        format!("{base}.field.{field_index}"),
                        Attr::Str(field_id.clone()),
                    );
                }
            }
            if let Some(binding_scope) = &semantic.binding_scope {
                attrs.insert(
                    "semantic.binding_scope.dialect".to_string(),
                    Attr::Str(binding_scope.dialect.map(|dialect| dialect.name().to_string()).unwrap_or_default()),
                );
                if let Some(deployment) = &binding_scope.deployment {
                    attrs.insert(
                        "semantic.binding_scope.deployment".to_string(),
                        Attr::Str(deployment.clone()),
                    );
                }
                if let Some(tenant) = &binding_scope.tenant {
                    attrs.insert(
                        "semantic.binding_scope.tenant".to_string(),
                        Attr::Str(tenant.clone()),
                    );
                }
            }
            attrs.insert(
                "semantic.collection_len".to_string(),
                Attr::Int(semantic.collections.len() as i64),
            );
            for (index, collection) in semantic.collections.iter().enumerate() {
                attrs.insert(
                    format!("semantic.collection.{index}.name"),
                    Attr::Str(collection.name.clone()),
                );
                attrs.insert(
                    format!("semantic.collection.{index}.member_entity"),
                    Attr::Str(collection.member_entity.clone()),
                );
                if let Some(binding_id) = &collection.binding_id {
                    attrs.insert(
                        format!("semantic.collection.{index}.binding_id"),
                        Attr::Str(binding_id.clone()),
                    );
                }
                attrs.insert(
                    format!("semantic.collection.{index}.relation"),
                    Attr::Str(physical_relation_string(&collection.physical_relation)),
                );
                attrs.insert(
                    format!("semantic.collection.{index}.member_len"),
                    Attr::Int(collection.member_columns.len() as i64),
                );
                for (member_index, column) in collection.member_columns.iter().enumerate() {
                    attrs.insert(
                        format!("semantic.collection.{index}.member.{member_index}"),
                        Attr::Str(column.clone()),
                    );
                }
                attrs.insert(
                    format!("semantic.collection.{index}.parent_len"),
                    Attr::Int(collection.parent_fields.len() as i64),
                );
                for (parent_index, field_ref) in collection.parent_fields.iter().enumerate() {
                    attrs.insert(
                        format!("semantic.collection.{index}.parent.{parent_index}"),
                        Attr::Str(field_ref.clone()),
                    );
                }
                attrs.insert(
                    format!("semantic.collection.{index}.parent_columns_len"),
                    Attr::Int(collection.parent_columns.len() as i64),
                );
                for (parent_index, column) in collection.parent_columns.iter().enumerate() {
                    attrs.insert(
                        format!(
                            "semantic.collection.{index}.parent_column.{parent_index}"
                        ),
                        Attr::Str(column.clone()),
                    );
                }
                attrs.insert(
                    format!("semantic.collection.{index}.column_len"),
                    Attr::Int(collection.columns.len() as i64),
                );
                for (column_index, column) in collection.columns.iter().enumerate() {
                    let column_base =
                        format!("semantic.collection.{index}.column.{column_index}");
                    attrs.insert(
                        format!("{column_base}.field_id"),
                        Attr::Str(column.field_id.clone()),
                    );
                    attrs.insert(
                        format!("{column_base}.logical"),
                        Attr::Str(column.logical_name.clone()),
                    );
                    attrs.insert(
                        format!("{column_base}.physical"),
                        Attr::Str(column.physical_column.clone()),
                    );
                }
                let synthesized_hop;
                let hops: Vec<&ResolvedCollectionHop> = if collection.hops.is_empty() {
                    synthesized_hop = ResolvedCollectionHop {
                        collection: collection.name.clone(),
                        member_entity: collection.member_entity.clone(),
                        binding_id: collection.binding_id.clone(),
                        physical_relation: collection.physical_relation.clone(),
                        member_columns: collection.member_columns.clone(),
                        parent_fields: collection.parent_fields.clone(),
                        parent_columns: collection.parent_columns.clone(),
                    };
                    vec![&synthesized_hop]
                } else {
                    collection.hops.iter().collect()
                };
                attrs.insert(
                    format!("semantic.collection.{index}.hop_len"),
                    Attr::Int(hops.len() as i64),
                );
                for (hop_index, hop) in hops.iter().enumerate() {
                    let base = format!("semantic.collection.{index}.hop.{hop_index}");
                    attrs.insert(
                        format!("{base}.collection"),
                        Attr::Str(hop.collection.clone()),
                    );
                    attrs.insert(
                        format!("{base}.relation"),
                        Attr::Str(physical_relation_string(&hop.physical_relation)),
                    );
                    attrs.insert(
                        format!("{base}.member_len"),
                        Attr::Int(hop.member_columns.len() as i64),
                    );
                    for (member_index, column) in hop.member_columns.iter().enumerate() {
                        attrs.insert(
                            format!("{base}.member.{member_index}"),
                            Attr::Str(column.clone()),
                        );
                    }
                    attrs.insert(
                        format!("{base}.parent_len"),
                        Attr::Int(hop.parent_fields.len() as i64),
                    );
                    for (parent_index, field_ref) in hop.parent_fields.iter().enumerate() {
                        attrs.insert(
                            format!("{base}.parent.{parent_index}"),
                            Attr::Str(field_ref.clone()),
                        );
                    }
                    attrs.insert(
                        format!("{base}.parent_columns_len"),
                        Attr::Int(hop.parent_columns.len() as i64),
                    );
                    for (parent_index, column) in hop.parent_columns.iter().enumerate() {
                        attrs.insert(
                            format!("{base}.parent_column.{parent_index}"),
                            Attr::Str(column.clone()),
                        );
                    }
                }
            }
            attrs.insert(
                "semantic.policy_len".to_string(),
                Attr::Int(semantic.policies.len() as i64),
            );
            for (index, policy) in semantic.policies.iter().enumerate() {
                attrs.insert(
                    format!("semantic.policy.{index}"),
                    Attr::Str(serde_json::to_string(policy).unwrap_or_default()),
                );
            }
        }
        if let Some(stats) = &self.statistics {
            put_str(
                attrs,
                "semantic.stats.snapshot_id",
                stats.snapshot_id.clone(),
            );
            put_str(attrs, "semantic.stats.object_id", stats.object_id.clone());
            put_str(
                attrs,
                "semantic.stats.object_kind",
                match stats.object_kind {
                    SemanticObjectKind::Entity => "entity",
                    SemanticObjectKind::View => "view",
                },
            );
            attrs.insert(
                "semantic.stats.observability_epoch".to_string(),
                Attr::Int(stats.observability_epoch.min(i64::MAX as u64) as i64),
            );
            put_bool(attrs, "semantic.stats.stale", stats.stale);
            put_bool(attrs, "semantic.stats.usable", stats.usable);
            if let Some(source) = &stats.source {
                put_str(attrs, "semantic.stats.source", source.clone());
            }
            if let Some(estimated) = stats.estimated_rows {
                attrs.insert(
                    "semantic.stats.estimated_rows".to_string(),
                    Attr::Int(estimated.min(i64::MAX as u64) as i64),
                );
            }
            if let Some(live) = stats.live_rows {
                attrs.insert(
                    "semantic.stats.live_rows".to_string(),
                    Attr::Int(live.min(i64::MAX as u64) as i64),
                );
            }
            if let Some(rows) = stats.row_estimate() {
                attrs.insert(
                    "semantic.stats.rows".to_string(),
                    Attr::Int(rows.min(i64::MAX as u64) as i64),
                );
            }
        }
    }
}

fn physical_relation_string(relation: &TableName) -> String {
    match &relation.schema {
        Some(schema) if !schema.is_empty() => format!("{schema}.{}", relation.name),
        _ => relation.name.clone(),
    }
}

fn physical_table_exists(context: &RewriteContext<'_>, raw_table: &str) -> bool {
    matches!(
        context.meta.table(&TableName::simple(raw_table.to_string())),
        Ok(Some(_))
    )
}

/// Resolve a SQL table reference.  Physical metadata wins; the semantic
/// provider is consulted only when the physical lookup misses.  A missing
/// lookup from both falls back to the original name (existing frontend
/// behavior for unresolved identifiers).
pub(crate) fn semantic_scope_for_context(
    context: Option<&RewriteContext<'_>>,
    dialect: Dialect,
) -> Result<SemanticScopeContext, String> {
    match context.and_then(|context| context.scope) {
        Some(scope) => {
            if scope.dialect != dialect {
                return Err(format!(
                    "semantic scope dialect {} does not match output dialect {}",
                    scope.dialect.name(),
                    dialect.name()
                ));
            }
            Ok(scope.clone())
        }
        None => Ok(SemanticScopeContext::new(dialect)),
    }
}

pub(crate) fn resolve_scan(
    context: Option<&RewriteContext<'_>>,
    dialect: Dialect,
    raw_table: &str,
    explicit_alias: Option<&str>,
) -> Result<ResolvedScan, String> {
    if let Some(context) = context {
        if !physical_table_exists(context, raw_table) {
            if let Some(semantic_provider) = context.semantic {
                let scope = semantic_scope_for_context(Some(context), dialect)?;
                if let Some(resolved) = semantic_provider
                    .resolve_relation_in_scope(raw_table, &scope)
                    .map_err(|error| format!("semantic resolution for `{raw_table}`: {error}"))?
                {
                    // Owned `inherit` members share the aggregate root's
                    // version carrier; a bare SQL reference has no aggregate
                    // context and must fail closed instead of assuming a
                    // latest/independent snapshot.
                    if resolved.versioning == dendro_aef::semantic::RecordVersioning::Inherit {
                        return Err(format!(
                            "semantic relation `{}` uses versioning inherit and requires an aggregate context",
                            resolved.logical_name
                        ));
                    }
                    let statistics = context.observability.map(|observability| {
                        resolved.statistics(
                            observability,
                            context.stats_staleness_threshold,
                        )
                    });
                    let physical = physical_relation_string(&resolved.physical_relation);
                    let alias = match explicit_alias {
                        Some(alias) => Some(alias.to_string()),
                        None if !physical.eq_ignore_ascii_case(raw_table) => {
                            Some(raw_table.to_ascii_lowercase())
                        }
                        None => None,
                    };
                    return Ok(ResolvedScan {
                        table: physical,
                        alias,
                        logical_table: raw_table.to_string(),
                        semantic: Some(resolved),
                        statistics,
                    });
                }
            }
        }
    }
    Ok(ResolvedScan {
        table: raw_table.to_ascii_lowercase(),
        alias: explicit_alias.map(str::to_string),
        logical_table: raw_table.to_string(),
        semantic: None,
        statistics: None,
    })
}

/// Resolve an OQL target.  OQL is semantic-only: the target must resolve
/// through the context's `SemanticProvider` to an Entity or View; physical
/// metadata is never used as an implicit fallback.
pub(crate) fn resolve_semantic_scan(
    context: Option<&RewriteContext<'_>>,
    dialect: Dialect,
    raw_object: &str,
    explicit_alias: Option<&str>,
) -> Result<ResolvedScan, String> {
    let Some(context) = context else {
        return Err(
            "OQL requires a RewriteContext carrying an independent SemanticProvider".to_string(),
        );
    };
    let Some(provider) = context.semantic else {
        return Err(
            "OQL requires a RewriteContext carrying an independent SemanticProvider".to_string(),
        );
    };
    let scope = semantic_scope_for_context(Some(context), dialect)?;
    let resolved = provider
        .resolve_relation_in_scope(raw_object, &scope)
        .map_err(|error| format!("OQL semantic resolution for `{raw_object}`: {}", error.message))?
        .ok_or_else(|| {
            format!("OQL target `{raw_object}` is not a known semantic entity or view")
        })?;
    if resolved.versioning == dendro_aef::semantic::RecordVersioning::Inherit {
        return Err(format!(
            "semantic relation `{}` uses versioning inherit and requires an aggregate context",
            resolved.logical_name
        ));
    }
    let statistics = context
        .observability
        .map(|observability| resolved.statistics(observability, context.stats_staleness_threshold));
    let physical = physical_relation_string(&resolved.physical_relation);
    let alias = match explicit_alias {
        Some(alias) => alias.to_string(),
        None => {
            let last = raw_object.rsplit('.').next().unwrap_or(raw_object);
            let mut sanitized: String = last
                .chars()
                .map(|ch| {
                    if ch.is_ascii_alphanumeric() || ch == '_' {
                        ch.to_ascii_lowercase()
                    } else {
                        '_'
                    }
                })
                .collect();
            if sanitized.is_empty() || sanitized.chars().next().is_some_and(|c| c.is_ascii_digit())
            {
                sanitized = format!("oql_{sanitized}");
            }
            sanitized
        }
    };
    Ok(ResolvedScan {
        table: physical,
        alias: Some(alias),
        logical_table: raw_object.to_string(),
        semantic: Some(resolved),
        statistics,
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct SemanticJoinPair {
    left: String,
    right: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct SemanticColumnJoin {
    join_id: String,
    parent: Option<String>,
    relation: String,
    kind: String,
    on: Vec<SemanticJoinPair>,
}

fn semantic_join_from_resolved(
    join: &dendro_aef::semantic::ResolvedColumnJoin,
) -> SemanticColumnJoin {
    let relation = match &join.relation.schema {
        Some(schema) if !schema.is_empty() => format!("{schema}.{}", join.relation.name),
        _ => join.relation.name.clone(),
    };
    SemanticColumnJoin {
        join_id: join.join_id.clone(),
        parent: join.parent.clone(),
        relation,
        kind: join.kind.as_str().to_string(),
        on: join
            .on
            .iter()
            .map(|pair| SemanticJoinPair {
                left: pair.left.clone(),
                right: pair.right.clone(),
            })
            .collect(),
    }
}

#[derive(Debug, Clone)]
struct SemanticFieldMap {
    names: Vec<String>,
    field_id: String,
    physical: Option<String>,
    expr: Option<Value>,
    json_path: Option<String>,
    join: Option<SemanticColumnJoin>,
    join_chain: Vec<SemanticColumnJoin>,
    members: BTreeMap<String, ResolvedCompositeMember>,
    type_name: Option<String>,
    sensitive: bool,
    writable: bool,
}

#[derive(Debug, Clone)]
struct SemanticCollectionHopMap {
    collection: String,
    relation: String,
    member_columns: Vec<String>,
    parent_fields: Vec<String>,
    parent_columns: Vec<String>,
}

#[derive(Debug, Clone)]
struct SemanticCollectionColumnMap {
    field_id: String,
    logical_name: String,
    physical_column: String,
}

#[derive(Debug, Clone)]
struct SemanticCollectionMap {
    name: String,
    member_entity: String,
    relation: String,
    member_columns: Vec<String>,
    parent_fields: Vec<String>,
    hops: Vec<SemanticCollectionHopMap>,
    columns: Vec<SemanticCollectionColumnMap>,
}

#[derive(Debug, Clone)]
struct SemanticScanMap {
    scan_op_index: usize,
    object_id: String,
    physical_relation: String,
    qualifiers: Vec<String>,
    field_prefix: Vec<String>,
    fields: Vec<SemanticFieldMap>,
    collections: Vec<SemanticCollectionMap>,
    join_defs: BTreeMap<String, SemanticColumnJoin>,
    resolved_join_aliases: BTreeMap<String, String>,
    policies: Vec<PolicyDef>,
    access_roles: BTreeSet<String>,
    bypass_field_access: bool,
    dml_target: bool,
}

fn attr_str<'a>(op: &'a Operation, key: &str) -> Option<&'a str> {
    match op.attrs.get(key) {
        Some(Attr::Str(value)) => Some(value.as_str()),
        _ => None,
    }
}

fn attr_int(op: &Operation, key: &str) -> Option<i64> {
    match op.attrs.get(key) {
        Some(Attr::Int(value)) => Some(*value),
        _ => None,
    }
}

fn attr_bool(op: &Operation, key: &str) -> Option<bool> {
    match op.attrs.get(key) {
        Some(Attr::Bool(value)) => Some(*value),
        _ => None,
    }
}

fn collect_semantic_scans(module: &Module) -> Result<Vec<SemanticScanMap>, String> {
    let mut scans = Vec::new();
    for (scan_op_index, op) in module.ops.iter().enumerate() {
        if op.name != "std.scan" || attr_str(op, "semantic.object_id").is_none() {
            continue;
        }
        let logical = attr_str(op, "semantic.logical_table").unwrap_or("");
        let object_id = attr_str(op, "semantic.object_id").unwrap_or("");
        let physical_relation = attr_str(op, "table").unwrap_or(logical).to_string();
        let mut qualifiers = vec![logical.to_ascii_lowercase()];
        if let Some(alias) = attr_str(op, "alias") {
            qualifiers.push(alias.to_ascii_lowercase());
        }
        let field_prefix = if let Some(alias) = attr_str(op, "alias") {
            vec![alias.to_string()]
        } else {
            let table = attr_str(op, "table").unwrap_or(logical);
            let parts: Vec<String> = table
                .split('.')
                .filter(|part| !part.is_empty())
                .map(str::to_string)
                .collect();
            if parts.is_empty() {
                vec![logical.to_string()]
            } else {
                parts
            }
        };
        let mut fields = Vec::new();
        let field_len = attr_int(op, "semantic.field_len").unwrap_or(0).max(0) as usize;
        for index in 0..field_len {
            let Some(field_id) = attr_str(op, &format!("semantic.field.{index}.field_id")) else {
                continue;
            };
            let mut names = Vec::new();
            if let Some(logical) = attr_str(op, &format!("semantic.field.{index}.logical")) {
                names.push(logical.to_ascii_lowercase());
            }
            names.push(field_id.to_ascii_lowercase());
            let alias_len = attr_int(op, &format!("semantic.field.{index}.alias_len"))
                .unwrap_or(0)
                .max(0) as usize;
            for alias_index in 0..alias_len {
                if let Some(alias) =
                    attr_str(op, &format!("semantic.field.{index}.alias.{alias_index}"))
                {
                    names.push(alias.to_ascii_lowercase());
                }
            }
            names.sort();
            names.dedup();
            let expr = match attr_str(op, &format!("semantic.field.{index}.expr")) {
                Some(text) => Some(serde_json::from_str::<Value>(text).map_err(|error| {
                    format!("invalid semantic expression metadata for field `{field_id}`: {error}")
                })?),
                None => None,
            };
            let join = match attr_str(op, &format!("semantic.field.{index}.join_id")) {
                Some(join_id) => {
                    let relation =
                        attr_str(op, &format!("semantic.field.{index}.join_relation"))
                            .ok_or_else(|| {
                                format!(
                                    "malformed semantic join metadata for field `{field_id}`: missing relation"
                                )
                            })?
                            .to_string();
                    let kind = attr_str(op, &format!("semantic.field.{index}.join_kind"))
                        .unwrap_or("left")
                        .to_string();
                    if !matches!(kind.as_str(), "left" | "inner") {
                        return Err(format!(
                            "malformed semantic join metadata for field `{field_id}`: unsupported kind `{kind}`"
                        ));
                    }
                    let pair_len = attr_int(op, &format!("semantic.field.{index}.join_len"))
                        .unwrap_or(0)
                        .max(0) as usize;
                    if pair_len == 0 {
                        return Err(format!(
                            "malformed semantic join metadata for field `{field_id}`: empty join condition"
                        ));
                    }
                    let mut on = Vec::with_capacity(pair_len);
                    for pair_index in 0..pair_len {
                        let left = attr_str(
                            op,
                            &format!("semantic.field.{index}.join.left.{pair_index}"),
                        )
                        .ok_or_else(|| {
                            format!(
                                "malformed semantic join metadata for field `{field_id}`: missing left column {pair_index}"
                            )
                        })?
                        .to_string();
                        let right = attr_str(
                            op,
                            &format!("semantic.field.{index}.join.right.{pair_index}"),
                        )
                        .ok_or_else(|| {
                            format!(
                                "malformed semantic join metadata for field `{field_id}`: missing right column {pair_index}"
                            )
                        })?
                        .to_string();
                        on.push(SemanticJoinPair { left, right });
                    }
                    Some(SemanticColumnJoin {
                        join_id: join_id.to_string(),
                        parent: attr_str(
                            op,
                            &format!("semantic.field.{index}.join_parent"),
                        )
                        .map(str::to_string),
                        relation,
                        kind,
                        on,
                    })
                }
                None => None,
            };
            let members: BTreeMap<String, ResolvedCompositeMember> =
                match attr_str(op, &format!("semantic.field.{index}.members")) {
                    Some(text) => serde_json::from_str(text).map_err(|error| {
                        format!(
                            "malformed semantic composite members metadata for field `{field_id}`: {error}"
                        )
                    })?,
                    None => BTreeMap::new(),
                };
            let join_chain: Vec<SemanticColumnJoin> =
                match attr_str(op, &format!("semantic.field.{index}.join_chain")) {
                    Some(text) => {
                        let resolved: Vec<dendro_aef::semantic::ResolvedColumnJoin> =
                            serde_json::from_str(text).map_err(|error| {
                                format!(
                                    "malformed semantic join chain metadata for field `{field_id}`: {error}"
                                )
                            })?;
                        resolved
                            .iter()
                            .map(semantic_join_from_resolved)
                            .collect()
                    }
                    None => Vec::new(),
                };
            fields.push(SemanticFieldMap {
                names,
                field_id: field_id.to_string(),
                physical: attr_str(op, &format!("semantic.field.{index}.physical"))
                    .map(str::to_string),
                expr,
                json_path: attr_str(op, &format!("semantic.field.{index}.json_path"))
                    .map(str::to_string),
                join,
                join_chain,
                members,
                type_name: attr_str(op, &format!("semantic.field.{index}.type"))
                    .map(str::to_string),
                sensitive: matches!(
                    op.attrs.get(&format!("semantic.field.{index}.sensitive")),
                    Some(Attr::Bool(true))
                ),
                writable: matches!(
                    op.attrs.get(&format!("semantic.field.{index}.writable")),
                    Some(Attr::Bool(true))
                ),
            });
        }
        let mut collections = Vec::new();
        let collection_len = attr_int(op, "semantic.collection_len")
            .unwrap_or(0)
            .max(0) as usize;
        for index in 0..collection_len {
            let Some(name) = attr_str(op, &format!("semantic.collection.{index}.name"))
            else {
                return Err(format!(
                    "malformed semantic collection metadata at index {index}: missing name"
                ));
            };
            let Some(relation) = attr_str(op, &format!("semantic.collection.{index}.relation"))
            else {
                return Err(format!(
                    "malformed semantic collection metadata for `{name}`: missing relation"
                ));
            };
            let member_len = attr_int(op, &format!("semantic.collection.{index}.member_len"))
                .unwrap_or(0)
                .max(0) as usize;
            let parent_len = attr_int(op, &format!("semantic.collection.{index}.parent_len"))
                .unwrap_or(0)
                .max(0) as usize;
            if member_len == 0 || member_len != parent_len {
                return Err(format!(
                    "malformed semantic collection `{name}`: member/parent join columns must be non-empty and equal"
                ));
            }
            let mut member_columns = Vec::with_capacity(member_len);
            let mut parent_fields = Vec::with_capacity(parent_len);
            for member_index in 0..member_len {
                let Some(column) =
                    attr_str(op, &format!("semantic.collection.{index}.member.{member_index}"))
                else {
                    return Err(format!(
                        "malformed semantic collection `{name}`: missing member column {member_index}"
                    ));
                };
                member_columns.push(column.to_string());
            }
            for parent_index in 0..parent_len {
                let Some(field_ref) =
                    attr_str(op, &format!("semantic.collection.{index}.parent.{parent_index}"))
                else {
                    return Err(format!(
                        "malformed semantic collection `{name}`: missing parent field {parent_index}"
                    ));
                };
                parent_fields.push(field_ref.to_string());
            }
            let parent_columns_len =
                attr_int(op, &format!("semantic.collection.{index}.parent_columns_len"))
                    .unwrap_or(0)
                    .max(0) as usize;
            let mut legacy_parent_columns = Vec::with_capacity(parent_columns_len);
            for parent_index in 0..parent_columns_len {
                let Some(column) = attr_str(
                    op,
                    &format!("semantic.collection.{index}.parent_column.{parent_index}"),
                ) else {
                    return Err(format!(
                        "malformed semantic collection `{name}`: missing parent column {parent_index}"
                    ));
                };
                legacy_parent_columns.push(column.to_string());
            }
            let hop_len = attr_int(op, &format!("semantic.collection.{index}.hop_len"))
                .unwrap_or(0)
                .max(0) as usize;
            let mut hops = Vec::with_capacity(hop_len);
            if hop_len == 0 {
                hops.push(SemanticCollectionHopMap {
                    collection: name.to_string(),
                    relation: relation.to_string(),
                    member_columns: member_columns.clone(),
                    parent_fields: parent_fields.clone(),
                    parent_columns: legacy_parent_columns,
                });
            } else {
                for hop_index in 0..hop_len {
                    let base = format!("semantic.collection.{index}.hop.{hop_index}");
                    let hop_collection = attr_str(op, &format!("{base}.collection"))
                        .unwrap_or(name)
                        .to_string();
                    let hop_relation = attr_str(op, &format!("{base}.relation"))
                        .ok_or_else(|| {
                            format!(
                                "malformed semantic collection `{name}` hop {hop_index}: missing relation"
                            )
                        })?
                        .to_string();
                    let hop_member_len = attr_int(op, &format!("{base}.member_len"))
                        .unwrap_or(0)
                        .max(0) as usize;
                    let mut hop_member_columns = Vec::with_capacity(hop_member_len);
                    for member_index in 0..hop_member_len {
                        let Some(column) =
                            attr_str(op, &format!("{base}.member.{member_index}"))
                        else {
                            return Err(format!(
                                "malformed semantic collection `{name}` hop {hop_index}: missing member column {member_index}"
                            ));
                        };
                        hop_member_columns.push(column.to_string());
                    }
                    let hop_parent_len = attr_int(op, &format!("{base}.parent_len"))
                        .unwrap_or(0)
                        .max(0) as usize;
                    let mut hop_parent_fields = Vec::with_capacity(hop_parent_len);
                    for parent_index in 0..hop_parent_len {
                        let Some(field_ref) =
                            attr_str(op, &format!("{base}.parent.{parent_index}"))
                        else {
                            return Err(format!(
                                "malformed semantic collection `{name}` hop {hop_index}: missing parent field {parent_index}"
                            ));
                        };
                        hop_parent_fields.push(field_ref.to_string());
                    }
                    let hop_parent_columns_len =
                        attr_int(op, &format!("{base}.parent_columns_len"))
                            .unwrap_or(0)
                            .max(0) as usize;
                    let mut hop_parent_columns = Vec::with_capacity(hop_parent_columns_len);
                    for parent_index in 0..hop_parent_columns_len {
                        let Some(column) =
                            attr_str(op, &format!("{base}.parent_column.{parent_index}"))
                        else {
                            return Err(format!(
                                "malformed semantic collection `{name}` hop {hop_index}: missing parent column {parent_index}"
                            ));
                        };
                        hop_parent_columns.push(column.to_string());
                    }
                    if hop_member_columns.is_empty()
                        || hop_member_columns.len() != hop_parent_fields.len()
                        || hop_member_columns.len() != hop_parent_columns.len()
                    {
                        return Err(format!(
                            "malformed semantic collection `{name}` hop {hop_index}: mismatched join columns"
                        ));
                    }
                    hops.push(SemanticCollectionHopMap {
                        collection: hop_collection,
                        relation: hop_relation,
                        member_columns: hop_member_columns,
                        parent_fields: hop_parent_fields,
                        parent_columns: hop_parent_columns,
                    });
                }
            }
            let member_entity = attr_str(
                op,
                &format!("semantic.collection.{index}.member_entity"),
            )
            .ok_or_else(|| {
                format!("malformed semantic collection `{name}`: missing member_entity")
            })?
            .to_string();
            let column_len =
                attr_int(op, &format!("semantic.collection.{index}.column_len"))
                    .unwrap_or(0)
                    .max(0) as usize;
            let mut columns = Vec::with_capacity(column_len);
            for column_index in 0..column_len {
                let base =
                    format!("semantic.collection.{index}.column.{column_index}");
                let field_id = attr_str(op, &format!("{base}.field_id"))
                    .ok_or_else(|| {
                        format!(
                            "malformed semantic collection `{name}` column {column_index}: missing field_id"
                        )
                    })?
                    .to_string();
                let logical_name = attr_str(op, &format!("{base}.logical"))
                    .unwrap_or(&field_id)
                    .to_string();
                let physical_column = attr_str(op, &format!("{base}.physical"))
                    .ok_or_else(|| {
                        format!(
                            "malformed semantic collection `{name}` column {column_index}: missing physical column"
                        )
                    })?
                    .to_string();
                columns.push(SemanticCollectionColumnMap {
                    field_id,
                    logical_name,
                    physical_column,
                });
            }
            collections.push(SemanticCollectionMap {
                name: name.to_string(),
                member_entity,
                relation: relation.to_string(),
                member_columns,
                parent_fields,
                hops,
                columns,
            });
        }
        let mut policies = Vec::new();
        let policy_len = attr_int(op, "semantic.policy_len").unwrap_or(0).max(0) as usize;
        for index in 0..policy_len {
            let Some(text) = attr_str(op, &format!("semantic.policy.{index}")) else {
                return Err(format!(
                    "malformed semantic policy metadata at index {index}: missing policy"
                ));
            };
            let policy: PolicyDef = serde_json::from_str(text).map_err(|error| {
                format!("invalid semantic policy metadata at index {index}: {error}")
            })?;
            policies.push(policy);
        }
        policies.sort_by(|a, b| a.id.cmp(&b.id));
        let mut join_defs: BTreeMap<String, SemanticColumnJoin> = BTreeMap::new();
        fn register_join_def(
            join_defs: &mut BTreeMap<String, SemanticColumnJoin>,
            join: SemanticColumnJoin,
        ) -> Result<(), String> {
            if let Some(existing) = join_defs.get(&join.join_id) {
                if existing != &join {
                    return Err(format!(
                        "conflicting semantic join metadata for join `{}`",
                        join.join_id
                    ));
                }
            } else {
                join_defs.insert(join.join_id.clone(), join);
            }
            Ok(())
        }
        fn register_member_joins(
            join_defs: &mut BTreeMap<String, SemanticColumnJoin>,
            members: &BTreeMap<String, ResolvedCompositeMember>,
        ) -> Result<(), String> {
            for member in members.values() {
                if let Some(join) = &member.join {
                    register_join_def(join_defs, semantic_join_from_resolved(join))?;
                }
                register_member_joins(join_defs, &member.members)?;
            }
            Ok(())
        }
        for field in &fields {
            if let Some(join) = &field.join {
                register_join_def(&mut join_defs, join.clone())?;
            }
            for join in &field.join_chain {
                register_join_def(&mut join_defs, join.clone())?;
            }
            register_member_joins(&mut join_defs, &field.members)?;
        }
        scans.push(SemanticScanMap {
            scan_op_index,
            object_id: object_id.to_string(),
            physical_relation,
            qualifiers,
            field_prefix,
            fields,
            collections,
            join_defs,
            resolved_join_aliases: BTreeMap::new(),
            policies,
            access_roles: BTreeSet::new(),
            bypass_field_access: false,
            dml_target: matches!(op.attrs.get("semantic.dml_target"), Some(Attr::Bool(true))),
        });
    }
    Ok(scans)
}

pub(crate) struct DmlWriteField {
    pub physical_column: String,
}

fn scan_map_at(
    module: &Module,
    scan_op_index: usize,
    context: Option<&RewriteContext<'_>>,
) -> Result<Option<SemanticScanMap>, String> {
    let scans = collect_semantic_scans(module)?;
    let Some(mut scan) = scans
        .iter()
        .find(|scan| scan.scan_op_index == scan_op_index)
        .cloned()
    else {
        return Ok(None);
    };
    scan.access_roles = access_roles_from_context(context);
    Ok(Some(scan))
}

/// Validate one semantic DML write target field and return its field id and
/// physical column; `Ok(None)` means the scan is physical-only.
pub(crate) fn dml_write_field(
    module: &Module,
    scan_op_index: usize,
    field_name: &str,
    context: Option<&RewriteContext<'_>>,
) -> Result<Option<DmlWriteField>, String> {
    let Some(scan) = scan_map_at(module, scan_op_index, context)? else {
        return Ok(None);
    };
    let lower = field_name.to_ascii_lowercase();
    let field = scan.lookup(field_name).ok_or_else(|| {
        format!(
            "semantic DML target `{}` has no field `{field_name}`",
            scan.object_id
        )
    })?;
    let _ = lower;
    if !field.writable {
        return Err(format!(
            "semantic DML field `{}` on `{}` is not writable",
            field.field_id, scan.object_id
        ));
    }
    if field.expr.is_some() || field.json_path.is_some() || field.join.is_some() {
        return Err(format!(
            "semantic DML field `{}` on `{}` uses expression/json/join mapping and cannot be written by minimal SQL DML",
            field.field_id, scan.object_id
        ));
    }
    authorize_semantic_field_write(&scan, field)?;
    let physical = field.physical.clone().ok_or_else(|| {
        format!(
            "semantic DML field `{}` on `{}` has no physical column",
            field.field_id, scan.object_id
        )
    })?;
    Ok(Some(DmlWriteField {
        physical_column: physical,
    }))
}

/// Resolve one field for a structured Binding write-plan step against the
/// synthetic per-relation semantic scan.  `key_only` validates match/conflict
/// keys (read authorization, no writability requirement); otherwise the field
/// must be writable and pass write field policies.
pub(crate) struct WritePlanField {
    pub physical_column: String,
    pub field_id: String,
}

pub(crate) fn write_plan_field(
    module: &Module,
    scan_op_index: usize,
    field_name: &str,
    key_only: bool,
    context: Option<&RewriteContext<'_>>,
) -> Result<Option<WritePlanField>, String> {
    let Some(scan) = scan_map_at(module, scan_op_index, context)? else {
        return Ok(None);
    };
    let field = scan.lookup(field_name).ok_or_else(|| {
        format!(
            "binding write plan field `{field_name}` is not available on target relation `{}`",
            scan.physical_relation
        )
    })?;
    if field.expr.is_some()
        || field.json_path.is_some()
        || !field.join_chain.is_empty()
        || field.join.is_some()
        || !field.members.is_empty()
    {
        return Err(format!(
            "binding write plan field `{}` on `{}` uses expression/json/join/member mapping and cannot be lowered as a direct column write",
            field.field_id, scan.object_id
        ));
    }
    let physical = field.physical.clone().ok_or_else(|| {
        format!(
            "binding write plan field `{}` on `{}` has no physical column",
            field.field_id, scan.object_id
        )
    })?;
    if key_only {
        authorize_semantic_field(&scan, field)?;
    } else {
        if !field.writable {
            return Err(format!(
                "semantic DML field `{}` on `{}` is not writable",
                field.field_id, scan.object_id
            ));
        }
        authorize_semantic_field_write(&scan, field)?;
    }
    Ok(Some(WritePlanField {
        physical_column: physical,
        field_id: field.field_id.clone(),
    }))
}

/// Build the write-action row-policy predicate for a DML scan.  For INSERT
/// (`unqualified = true`) field references are lowered without a table prefix
/// so they bind to the projected insert columns.
pub(crate) fn dml_row_policy_filter(
    module: &mut Module,
    block: BlockId,
    scan_op_index: usize,
    input: ValueId,
    context: Option<&RewriteContext<'_>>,
    dialect: Dialect,
    unqualified: bool,
) -> Result<Option<ValueId>, String> {
    let Some(mut scan) = scan_map_at(module, scan_op_index, context)? else {
        return Ok(None);
    };
    if unqualified {
        scan.field_prefix.clear();
    }
    build_policy_row_filter_action(module, block, &scan, input, "write", dialect, context)
}

/// Copy the native-RLS provenance attributes attached to a semantic scan onto
/// the outer DML statement op.
pub(crate) fn copy_native_rls_attrs(
    module: &Module,
    scan_op_index: usize,
    attrs: &mut BTreeMap<String, Attr>,
) {
    let Some(scan) = module.ops.get(scan_op_index) else {
        return;
    };
    let mut copied = false;
    for (key, value) in &scan.attrs {
        if key.starts_with("pg.rls.") {
            attrs.insert(key.clone(), value.clone());
            copied = true;
        }
    }
    if copied {
        attrs.insert(
            "semantic.policy.native_rls".to_string(),
            Attr::Bool(true),
        );
    }
}

impl SemanticScanMap {
    fn lookup(&self, name: &str) -> Option<&SemanticFieldMap> {
        let lower = name.to_ascii_lowercase();
        self.fields
            .iter()
            .find(|field| field.names.iter().any(|candidate| candidate == &lower))
    }
}

fn set_str(attrs: &mut BTreeMap<String, Attr>, key: &str, value: impl Into<String>) {
    attrs.insert(key.to_string(), Attr::Str(value.into()));
}

fn field_parts(op: &Operation) -> Vec<String> {
    let len = attr_int(op, "part_len").unwrap_or(0).max(0) as usize;
    let mut parts = Vec::with_capacity(len);
    for index in 0..len {
        if let Some(value) = attr_str(op, &format!("part.{index}.value")) {
            parts.push(value.to_string());
        }
    }
    if parts.is_empty() {
        if let Some(name) = attr_str(op, "name") {
            parts.push(name.to_string());
        }
    }
    parts
}

fn mark_field_attrs(
    attrs: &mut BTreeMap<String, Attr>,
    field: &SemanticFieldMap,
    physical: &str,
) {
    set_str(attrs, "semantic.field_id", field.field_id.clone());
    set_str(attrs, "semantic.physical_column", physical.to_string());
}

fn policy_applies_action(policy: &PolicyDef, roles: &BTreeSet<String>, action: &str) -> bool {
    let action_ok = policy.actions.is_empty()
        || policy
            .actions
            .iter()
            .any(|candidate| candidate.eq_ignore_ascii_case(action));
    let role_ok = policy.roles.is_empty()
        || policy.roles.iter().any(|role| {
            roles
                .iter()
                .any(|candidate| candidate.eq_ignore_ascii_case(role))
        });
    action_ok && role_ok
}

fn policy_applies_read(policy: &PolicyDef, roles: &BTreeSet<String>) -> bool {
    policy_applies_action(policy, roles, "read")
}

fn policy_applies_to_field(policy: &PolicyDef, field: &SemanticFieldMap) -> bool {
    if policy.fields.is_empty() {
        return true;
    }
    policy.fields.iter().any(|reference| {
        let field_name = reference
            .rsplit_once('#')
            .map(|(_, field)| field)
            .unwrap_or(reference);
        field
            .names
            .iter()
            .any(|candidate| candidate.eq_ignore_ascii_case(field_name))
    })
}

fn authorize_semantic_field(
    scan: &SemanticScanMap,
    field: &SemanticFieldMap,
) -> Result<(), String> {
    if scan.bypass_field_access {
        return Ok(());
    }
    let applicable: Vec<&PolicyDef> = scan
        .policies
        .iter()
        .filter(|policy| policy_applies_read(policy, &scan.access_roles))
        .collect();
    let matching: Vec<&PolicyDef> = applicable
        .into_iter()
        .filter(|policy| !policy.fields.is_empty() || policy.condition.is_none())
        .filter(|policy| policy_applies_to_field(policy, field))
        .collect();
    if let Some(deny) = matching
        .iter()
        .find(|policy| policy.effect == PolicyEffect::Deny)
    {
        return Err(format!(
            "semantic policy denied field `{}` on `{}` by policy `{}`",
            field.field_id, scan.object_id, deny.id
        ));
    }
    if field.sensitive
        && !matching
            .iter()
            .any(|policy| policy.effect == PolicyEffect::Allow)
    {
        return Err(format!(
            "semantic policy denied sensitive field `{}` on `{}`: no matching allow policy",
            field.field_id, scan.object_id
        ));
    }
    Ok(())
}

/// Authorize every declared search-index field against the resolved target's
/// current read policies before either native lowering or an external provider
/// is allowed to search it.  Deny policies always win; sensitive fields require
/// a matching allow policy.
pub(crate) fn authorize_search_index_fields(
    resolution: &dendro_aef::semantic::ResolvedSemanticRelation,
    roles: &BTreeSet<String>,
    fields: &[String],
) -> Result<(), String> {
    if fields.is_empty() {
        return Err(format!(
            "search index on `{}` requires at least one searchable field",
            resolution.object_id
        ));
    }
    for field_name in fields {
        let Some(column) = resolution.columns.iter().find(|column| {
            column.field_id.eq_ignore_ascii_case(field_name)
                || column.logical_name.eq_ignore_ascii_case(field_name)
                || column
                    .aliases
                    .iter()
                    .any(|alias| alias.eq_ignore_ascii_case(field_name))
        }) else {
            return Err(format!(
                "search field `{field_name}` does not exist on `{}`",
                resolution.object_id
            ));
        };
        let applicable: Vec<&PolicyDef> = resolution
            .policies
            .iter()
            .filter(|policy| policy_applies_read(policy, roles))
            .collect();
        let matching: Vec<&PolicyDef> = applicable
            .into_iter()
            .filter(|policy| !policy.fields.is_empty() || policy.condition.is_none())
            .filter(|policy| {
                policy.fields.is_empty()
                    || policy.fields.iter().any(|reference| {
                        let policy_field = reference
                            .rsplit_once('#')
                            .map(|(_, field)| field)
                            .unwrap_or(reference);
                        column.field_id.eq_ignore_ascii_case(policy_field)
                            || column.logical_name.eq_ignore_ascii_case(policy_field)
                            || column
                                .aliases
                                .iter()
                                .any(|alias| alias.eq_ignore_ascii_case(policy_field))
                    })
            })
            .collect();
        if let Some(deny) = matching
            .iter()
            .find(|policy| policy.effect == PolicyEffect::Deny)
        {
            return Err(format!(
                "semantic policy denied search field `{}` on `{}` by policy `{}`",
                column.field_id, resolution.object_id, deny.id
            ));
        }
        if column.sensitive
            && !matching
                .iter()
                .any(|policy| policy.effect == PolicyEffect::Allow)
        {
            return Err(format!(
                "semantic policy denied sensitive search field `{}` on `{}`: no matching allow policy",
                column.field_id, resolution.object_id
            ));
        }
    }
    Ok(())
}

fn authorize_semantic_field_write(
    scan: &SemanticScanMap,
    field: &SemanticFieldMap,
) -> Result<(), String> {
    let applicable: Vec<&PolicyDef> = scan
        .policies
        .iter()
        .filter(|policy| policy_applies_action(policy, &scan.access_roles, "write"))
        .collect();
    let matching: Vec<&PolicyDef> = applicable
        .into_iter()
        .filter(|policy| !policy.fields.is_empty() || policy.condition.is_none())
        .filter(|policy| policy_applies_to_field(policy, field))
        .collect();
    if let Some(deny) = matching
        .iter()
        .find(|policy| policy.effect == PolicyEffect::Deny)
    {
        return Err(format!(
            "semantic policy denied write field `{}` on `{}` by policy `{}`",
            field.field_id, scan.object_id, deny.id
        ));
    }
    if field.sensitive
        && !matching
            .iter()
            .any(|policy| policy.effect == PolicyEffect::Allow)
    {
        return Err(format!(
            "semantic policy denied sensitive write field `{}` on `{}`: no matching allow policy",
            field.field_id, scan.object_id
        ));
    }
    Ok(())
}

fn access_roles_from_context(context: Option<&RewriteContext<'_>>) -> BTreeSet<String> {
    context
        .and_then(|context| context.access)
        .map(|access| access.roles.iter().cloned().collect())
        .unwrap_or_default()
}

fn mapping_identity(field: &SemanticFieldMap) -> String {
    if let Some(join) = &field.join {
        let pairs = join
            .on
            .iter()
            .map(|pair| format!("{}={}", pair.left, pair.right))
            .collect::<Vec<_>>()
            .join(",");
        let path = field.json_path.as_deref().unwrap_or("");
        format!(
            "join:{}:{}:{}:{pairs}:{path}",
            join.join_id, join.relation, join.kind
        )
    } else if let Some(physical) = &field.physical {
        if let Some(path) = &field.json_path {
            format!("json:{physical}:{path}")
        } else {
            format!("column:{physical}")
        }
    } else if field.expr.is_some() {
        format!("expr:{}", field.field_id)
    } else {
        format!("missing:{}", field.field_id)
    }
}

fn build_json_path_expr(
    module: &mut Module,
    block: BlockId,
    document: ValueId,
    path: &str,
    result_bool: bool,
) -> Result<ValueId, String> {
    parse_json_path(path).map_err(|error| error.message)?;
    let mut attrs = BTreeMap::new();
    put_str(&mut attrs, "kind", "text");
    put_str(&mut attrs, "value", path);
    let path_value = add_semantic_expr_op(
        module,
        block,
        "std.literal",
        Vec::new(),
        attrs,
        expr_type(false),
    );
    let ty = if result_bool {
        Type::Bool
    } else {
        expr_type(false)
    };
    Ok(add_semantic_expr_op(
        module,
        block,
        "std.json_get",
        vec![document, path_value],
        BTreeMap::new(),
        ty,
    ))
}

fn add_semantic_expr_op(
    module: &mut Module,
    block: BlockId,
    name: &str,
    operands: Vec<ValueId>,
    attrs: BTreeMap<String, Attr>,
    ty: Type,
) -> ValueId {
    let (_op, mut results) = module.add_op(block, name, operands, vec![ty], attrs, Vec::new());
    results.remove(0)
}

fn is_boolean_type(type_name: Option<&str>) -> bool {
    let base = type_name
        .unwrap_or("")
        .trim()
        .split('(')
        .next()
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    matches!(base.as_str(), "bool" | "boolean")
}

fn semantic_expr_args<'a>(
    obj: &'a serde_json::Map<String, Value>,
    op: &str,
) -> Result<&'a [Value], String> {
    obj.get("args")
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .ok_or_else(|| format!("malformed semantic expression `{op}`: args must be an array"))
}

fn build_qualified_field_op(
    module: &mut Module,
    block: BlockId,
    prefix: &[String],
    input: ValueId,
    field: &SemanticFieldMap,
    physical: &str,
) -> ValueId {
    let mut attrs = BTreeMap::new();
    let mut parts = prefix.to_vec();
    parts.push(physical.to_string());
    put_len(&mut attrs, "part_len", parts.len());
    for (index, part) in parts.iter().enumerate() {
        put_str(&mut attrs, &format!("part.{index}.value"), part);
    }
    put_str(&mut attrs, "name", physical);
    put_str(&mut attrs, "col_id", "0");
    mark_field_attrs(&mut attrs, field, physical);
    let ty = if is_boolean_type(field.type_name.as_deref()) {
        Type::Bool
    } else {
        expr_type(false)
    };
    add_semantic_expr_op(module, block, "std.field", vec![input], attrs, ty)
}

fn field_prefix_for_lowering(
    scan: &SemanticScanMap,
    field: &SemanticFieldMap,
) -> Result<Vec<String>, String> {
    if let Some(join) = &field.join {
        let Some(alias) = scan.resolved_join_aliases.get(&join.join_id) else {
            return Err(format!(
                "semantic join `{}` for field `{}` is not resolved on the current scan",
                join.join_id, field.field_id
            ));
        };
        Ok(vec![alias.clone()])
    } else {
        Ok(scan.field_prefix.clone())
    }
}

fn build_semantic_field_op(
    module: &mut Module,
    block: BlockId,
    scan: &SemanticScanMap,
    input: ValueId,
    field: &SemanticFieldMap,
    physical: &str,
) -> Result<ValueId, String> {
    let prefix = field_prefix_for_lowering(scan, field)?;
    Ok(build_qualified_field_op(
        module, block, &prefix, input, field, physical,
    ))
}

fn lower_semantic_field_value(
    module: &mut Module,
    block: BlockId,
    scan: &SemanticScanMap,
    input: ValueId,
    reference: &str,
    visiting: &mut BTreeSet<String>,
) -> Result<ValueId, String> {
    let Some((_kind, rest)) = reference.split_once(':') else {
        return Err(format!("malformed semantic field reference `{reference}`"));
    };
    let Some((_owner, field_name)) = rest.split_once('#') else {
        return Err(format!("malformed semantic field reference `{reference}`"));
    };
    let field = scan.lookup(field_name).ok_or_else(|| {
        format!("semantic field reference `{reference}` is not available on the resolved scan")
    })?;
    authorize_semantic_field(scan, field)?;
    if let Some(expr) = &field.expr {
        if !visiting.insert(field.field_id.clone()) {
            return Err(format!(
                "cyclic semantic expression while lowering field `{}`",
                field.field_id
            ));
        }
        let value = lower_semantic_expr_value(module, block, scan, input, expr, visiting)?;
        visiting.remove(&field.field_id);
        return Ok(value);
    }
    let Some(physical) = &field.physical else {
        return Err(format!(
            "unsupported semantic field `{}`: no physical column or expression",
            field.field_id
        ));
    };
    let raw = build_semantic_field_op(module, block, scan, input, field, physical)?;
    if let Some(path) = &field.json_path {
        return build_json_path_expr(
            module,
            block,
            raw,
            path,
            is_boolean_type(field.type_name.as_deref()),
        );
    }
    Ok(raw)
}

fn extract_member_chain(expr: &Value) -> Result<Option<(String, Vec<String>)>, String> {
    let Some(obj) = expr.as_object() else {
        return Ok(None);
    };
    let op = obj.get("op").and_then(Value::as_str).unwrap_or("");
    if op == "field" {
        let Some(reference) = obj.get("ref").and_then(Value::as_str) else {
            return Ok(None);
        };
        return Ok(Some((reference.to_string(), Vec::new())));
    }
    if op == "member" {
        let Some(args) = obj.get("args").and_then(Value::as_array) else {
            return Ok(None);
        };
        if args.len() != 1 {
            return Ok(None);
        }
        let Some(member) = obj.get("member").and_then(Value::as_str) else {
            return Ok(None);
        };
        if member.is_empty() {
            return Ok(None);
        }
        let segments: Vec<String> = member.split('.').map(str::to_string).collect();
        if segments.iter().any(|segment| segment.is_empty()) {
            return Ok(None);
        }
        if let Some((reference, mut path)) = extract_member_chain(&args[0])? {
            path.extend(segments);
            return Ok(Some((reference, path)));
        }
        return Ok(None);
    }
    Ok(None)
}

fn resolve_composite_member_leaf<'a>(
    field: &'a SemanticFieldMap,
    path: &[String],
) -> Result<&'a ResolvedCompositeMember, String> {
    if path.is_empty() {
        return Err(format!(
            "semantic field `{}` member path is empty",
            field.field_id
        ));
    }
    let mut current_members = &field.members;
    let mut leaf: Option<&ResolvedCompositeMember> = None;
    for (index, segment) in path.iter().enumerate() {
        let Some(next) = current_members
            .values()
            .find(|member| member.field_id.eq_ignore_ascii_case(segment))
            .or_else(|| {
                current_members
                    .iter()
                    .find(|(key, _)| key.eq_ignore_ascii_case(segment))
                    .map(|(_, member)| member)
            })
        else {
            return Err(format!(
                "semantic composite field `{}` has no member `{segment}` in path `{}`",
                field.field_id,
                path.join(".")
            ));
        };
        leaf = Some(next);
        if index + 1 < path.len() {
            if next.members.is_empty() {
                return Err(format!(
                    "semantic composite member `{}` on field `{}` is not a struct and cannot resolve `{segment}`",
                    next.field_id, field.field_id
                ));
            }
            current_members = &next.members;
        }
    }
    let leaf = leaf.ok_or_else(|| {
        format!(
            "semantic composite field `{}` has an empty member path",
            field.field_id
        )
    })?;
    if !leaf.members.is_empty() {
        return Err(format!(
            "semantic composite member `{}` on field `{}` resolves to a struct; select a scalar leaf member",
            leaf.field_id, field.field_id
        ));
    }
    if leaf.physical_column.is_none() {
        return Err(format!(
            "semantic composite member `{}` on field `{}` has no physical column or JSON path source",
            leaf.field_id, field.field_id
        ));
    }
    Ok(leaf)
}

fn build_composite_member_field_op(
    module: &mut Module,
    block: BlockId,
    prefix: &[String],
    input: ValueId,
    field: &SemanticFieldMap,
    leaf: &ResolvedCompositeMember,
    physical: &str,
) -> ValueId {
    let mut attrs = BTreeMap::new();
    let mut parts = prefix.to_vec();
    parts.push(physical.to_string());
    put_len(&mut attrs, "part_len", parts.len());
    for (index, part) in parts.iter().enumerate() {
        put_str(&mut attrs, &format!("part.{index}.value"), part);
    }
    put_str(&mut attrs, "name", physical);
    put_str(&mut attrs, "col_id", "0");
    mark_field_attrs(&mut attrs, field, physical);
    attrs.insert(
        "semantic.member_field_id".to_string(),
        Attr::Str(leaf.field_id.clone()),
    );
    if let Some(path) = &leaf.json_path {
        attrs.insert(
            "semantic.member_json_path".to_string(),
            Attr::Str(path.clone()),
        );
    }
    let ty = if is_boolean_type(Some(&leaf.type_name)) {
        Type::Bool
    } else {
        expr_type(false)
    };
    add_semantic_expr_op(module, block, "std.field", vec![input], attrs, ty)
}

fn combined_member_path(base: Option<&str>, path: &[String]) -> String {
    let suffix = path.join(".");
    match base.filter(|base| !base.is_empty()) {
        Some(prefix) => format!("{prefix}.{suffix}"),
        None => suffix,
    }
}


struct LoweredCollectionRelation {
    keys: Vec<ValueId>,
    attrs: BTreeMap<String, Attr>,
}

fn lower_collection_relation(
    module: &mut Module,
    block: BlockId,
    scan: &SemanticScanMap,
    input: ValueId,
    collection_index: usize,
    visiting: &mut BTreeSet<String>,
) -> Result<LoweredCollectionRelation, String> {
    let collection = &scan.collections[collection_index];
    if collection.member_columns.is_empty()
        || collection.member_columns.len() != collection.parent_fields.len()
    {
        return Err(format!(
            "semantic collection `{}` has malformed join columns",
            collection.name
        ));
    }
    let hops: Vec<SemanticCollectionHopMap> = if collection.hops.is_empty() {
        vec![SemanticCollectionHopMap {
            collection: collection.name.clone(),
            relation: collection.relation.clone(),
            member_columns: collection.member_columns.clone(),
            parent_fields: collection.parent_fields.clone(),
            parent_columns: Vec::new(),
        }]
    } else {
        collection.hops.clone()
    };
    let root_parent_fields = hops[0].parent_fields.clone();
    let mut keys = Vec::with_capacity(root_parent_fields.len());
    let mut key_scan = scan.clone();
    key_scan.bypass_field_access = true;
    for parent_ref in &root_parent_fields {
        keys.push(lower_semantic_field_value(
            module, block, &key_scan, input, parent_ref, visiting,
        )?);
    }
    let mut attrs = BTreeMap::new();
    put_str(&mut attrs, "relation", &collection.relation);
    let mut alias = format!("__dendro_coll_{collection_index}");
    while scan
        .qualifiers
        .iter()
        .any(|qualifier| qualifier.eq_ignore_ascii_case(&alias))
    {
        alias.push('_');
    }
    put_str(&mut attrs, "alias", &alias);
    put_len(&mut attrs, "member_len", collection.member_columns.len());
    for (index, column) in collection.member_columns.iter().enumerate() {
        put_str(&mut attrs, &format!("member.{index}"), column);
    }
    if hops.len() > 1 {
        put_len(&mut attrs, "hop_len", hops.len());
        let mut aliases = Vec::with_capacity(hops.len());
        for (hop_index, hop) in hops.iter().enumerate() {
            let mut hop_alias = format!("__dendro_coll_{collection_index}_{hop_index}");
            while scan
                .qualifiers
                .iter()
                .any(|qualifier| qualifier.eq_ignore_ascii_case(&hop_alias))
                || aliases
                    .iter()
                    .any(|existing: &String| existing.eq_ignore_ascii_case(&hop_alias))
            {
                hop_alias.push('_');
            }
            aliases.push(hop_alias.clone());
            let base = format!("hop.{hop_index}");
            put_str(&mut attrs, &format!("{base}.collection"), &hop.collection);
            put_str(&mut attrs, &format!("{base}.relation"), &hop.relation);
            put_str(&mut attrs, &format!("{base}.alias"), &hop_alias);
            put_len(
                &mut attrs,
                &format!("{base}.member_len"),
                hop.member_columns.len(),
            );
            for (member_index, column) in hop.member_columns.iter().enumerate() {
                put_str(
                    &mut attrs,
                    &format!("{base}.member.{member_index}"),
                    column,
                );
            }
            if hop_index > 0 {
                put_len(
                    &mut attrs,
                    &format!("{base}.parent_len"),
                    hop.parent_columns.len(),
                );
                for (parent_index, column) in hop.parent_columns.iter().enumerate() {
                    put_str(
                        &mut attrs,
                        &format!("{base}.parent.{parent_index}"),
                        column,
                    );
                }
            }
        }
    }
    Ok(LoweredCollectionRelation { keys, attrs })
}

fn lower_semantic_expr_value(
    module: &mut Module,
    block: BlockId,
    scan: &SemanticScanMap,
    input: ValueId,
    expr: &Value,
    visiting: &mut BTreeSet<String>,
) -> Result<ValueId, String> {
    let Some(obj) = expr.as_object() else {
        return Err("malformed semantic expression: expected object".to_string());
    };
    let Some(op) = obj.get("op").and_then(Value::as_str) else {
        return Err("malformed semantic expression: missing op".to_string());
    };
    match op {
        "literal" => {
            let value = obj
                .get("value")
                .ok_or_else(|| "malformed semantic expression `literal`: missing value".to_string())?;
            match value {
                Value::Bool(flag) => {
                    let mut attrs = BTreeMap::new();
                    put_bool(&mut attrs, "value", *flag);
                    Ok(add_semantic_expr_op(
                        module,
                        block,
                        "std.bool_literal",
                        Vec::new(),
                        attrs,
                        Type::Bool,
                    ))
                }
                Value::Number(number) => {
                    let (kind, text) = if let Some(value) = number.as_i64() {
                        ("int", value.to_string())
                    } else if let Some(value) = number.as_u64() {
                        ("int", value.to_string())
                    } else {
                        ("float", number.to_string())
                    };
                    let mut attrs = BTreeMap::new();
                    put_str(&mut attrs, "kind", kind);
                    put_str(&mut attrs, "value", text);
                    Ok(add_semantic_expr_op(
                        module,
                        block,
                        "std.literal",
                        Vec::new(),
                        attrs,
                        expr_type(false),
                    ))
                }
                Value::String(text) => {
                    let mut attrs = BTreeMap::new();
                    put_str(&mut attrs, "kind", "text");
                    put_str(&mut attrs, "value", text);
                    Ok(add_semantic_expr_op(
                        module,
                        block,
                        "std.literal",
                        Vec::new(),
                        attrs,
                        expr_type(false),
                    ))
                }
                Value::Null => {
                    let mut attrs = BTreeMap::new();
                    put_str(&mut attrs, "kind", "null");
                    put_str(&mut attrs, "value", "");
                    Ok(add_semantic_expr_op(
                        module,
                        block,
                        "std.literal",
                        Vec::new(),
                        attrs,
                        expr_type(false),
                    ))
                }
                _ => Err("malformed semantic expression `literal`: value must be scalar".to_string()),
            }
        }
        "field" => {
            let reference = obj
                .get("ref")
                .and_then(Value::as_str)
                .ok_or_else(|| "malformed semantic expression `field`: missing ref".to_string())?;
            lower_semantic_field_value(module, block, scan, input, reference, visiting)
        }
        "add" | "sub" | "mul" | "div" | "mod" => {
            let args = semantic_expr_args(obj, op)?;
            if args.len() != 2 {
                return Err(format!("malformed semantic expression `{op}`: expected 2 args"));
            }
            let lhs = lower_semantic_expr_value(module, block, scan, input, &args[0], visiting)?;
            let rhs = lower_semantic_expr_value(module, block, scan, input, &args[1], visiting)?;
            let operator = match op {
                "add" => "+",
                "sub" => "-",
                "mul" => "*",
                "div" => "/",
                "mod" => "%",
                _ => unreachable!(),
            };
            let mut attrs = BTreeMap::new();
            put_str(&mut attrs, "op", operator);
            Ok(add_semantic_expr_op(
                module,
                block,
                "std.arith",
                vec![lhs, rhs],
                attrs,
                expr_type(false),
            ))
        }
        "concat" => {
            let args = semantic_expr_args(obj, op)?;
            if args.len() != 2 {
                return Err("malformed semantic expression `concat`: expected 2 args".to_string());
            }
            let lhs = lower_semantic_expr_value(module, block, scan, input, &args[0], visiting)?;
            let rhs = lower_semantic_expr_value(module, block, scan, input, &args[1], visiting)?;
            Ok(add_semantic_expr_op(
                module,
                block,
                "std.concat",
                vec![lhs, rhs],
                BTreeMap::new(),
                expr_type(false),
            ))
        }
        "eq" | "ne" | "lt" | "le" | "gt" | "ge" => {
            let args = semantic_expr_args(obj, op)?;
            if args.len() != 2 {
                return Err(format!("malformed semantic expression `{op}`: expected 2 args"));
            }
            let lhs = lower_semantic_expr_value(module, block, scan, input, &args[0], visiting)?;
            let rhs = lower_semantic_expr_value(module, block, scan, input, &args[1], visiting)?;
            let operator = match op {
                "eq" => "=",
                "ne" => "<>",
                "lt" => "<",
                "le" => "<=",
                "gt" => ">",
                "ge" => ">=",
                _ => unreachable!(),
            };
            let mut attrs = BTreeMap::new();
            put_str(&mut attrs, "op", operator);
            Ok(add_semantic_expr_op(
                module,
                block,
                "std.compare",
                vec![lhs, rhs],
                attrs,
                Type::Bool,
            ))
        }
        "and" | "or" => {
            let args = semantic_expr_args(obj, op)?;
            if args.len() < 2 {
                return Err(format!("malformed semantic expression `{op}`: expected at least 2 args"));
            }
            let mut values = Vec::with_capacity(args.len());
            for arg in args {
                values.push(lower_semantic_expr_value(module, block, scan, input, arg, visiting)?);
            }
            let mut iter = values.into_iter();
            let mut current = iter.next().ok_or_else(|| format!("malformed semantic expression `{op}`"))?;
            let operator = if op == "and" { "AND" } else { "OR" };
            for rhs in iter {
                let mut attrs = BTreeMap::new();
                put_str(&mut attrs, "op", operator);
                current = add_semantic_expr_op(
                    module,
                    block,
                    "std.logic",
                    vec![current, rhs],
                    attrs,
                    Type::Bool,
                );
            }
            Ok(current)
        }
        "not" => {
            let args = semantic_expr_args(obj, op)?;
            if args.len() != 1 {
                return Err("malformed semantic expression `not`: expected 1 arg".to_string());
            }
            let inner = lower_semantic_expr_value(module, block, scan, input, &args[0], visiting)?;
            Ok(add_semantic_expr_op(
                module,
                block,
                "std.not",
                vec![inner],
                BTreeMap::new(),
                Type::Bool,
            ))
        }
        "upper" | "lower" | "abs" | "coalesce" => {
            let args = semantic_expr_args(obj, op)?;
            let mut operands = Vec::with_capacity(args.len());
            for arg in args {
                operands.push(lower_semantic_expr_value(module, block, scan, input, arg, visiting)?);
            }
            let name = op.to_ascii_uppercase();
            let mut attrs = BTreeMap::new();
            put_len(&mut attrs, "name_len", 1);
            put_str(&mut attrs, "name.0.value", &name);
            put_str(&mut attrs, "name", &name);
            put_str(&mut attrs, "args_style", "list");
            put_len(&mut attrs, "args_len", operands.len());
            for index in 0..operands.len() {
                put_str(&mut attrs, &format!("args.{index}.kind"), "expr");
            }
            Ok(add_semantic_expr_op(
                module,
                block,
                "std.function",
                operands,
                attrs,
                expr_type(false),
            ))
        }
        "count" => {
            let Some(input_obj) = obj.get("input").and_then(Value::as_object) else {
                return Err(
                    "malformed semantic expression `count`: missing input".to_string(),
                );
            };
            if input_obj.get("op").and_then(Value::as_str) != Some("collection") {
                return Err(
                    "malformed semantic expression `count`: input must be a collection expression"
                        .to_string(),
                );
            }
            let reference = input_obj
                .get("ref")
                .and_then(Value::as_str)
                .ok_or_else(|| {
                    "malformed semantic expression `count`: collection ref missing".to_string()
                })?;
            let Some(collection_index) = scan
                .collections
                .iter()
                .position(|collection| collection.name.eq_ignore_ascii_case(reference))
            else {
                return Err(format!(
                    "semantic collection `{reference}` is not resolved for this scan"
                ));
            };
            let lowered = lower_collection_relation(
                module,
                block,
                scan,
                input,
                collection_index,
                visiting,
            )?;
            Ok(add_semantic_expr_op(
                module,
                block,
                "std.collection_count",
                lowered.keys,
                lowered.attrs,
                expr_type(false),
            ))
        }
        "sum" | "avg" | "min" | "max" | "count_distinct" => {
            let Some(input_obj) = obj.get("input").and_then(Value::as_object) else {
                return Err(format!("malformed semantic expression `{op}`: missing input"));
            };
            if input_obj.get("op").and_then(Value::as_str) != Some("collection") {
                return Err(format!(
                    "malformed semantic expression `{op}`: input must be a collection expression"
                ));
            }
            let reference = input_obj
                .get("ref")
                .and_then(Value::as_str)
                .ok_or_else(|| {
                    format!("malformed semantic expression `{op}`: collection ref missing")
                })?;
            let Some(collection_index) = scan
                .collections
                .iter()
                .position(|collection| collection.name.eq_ignore_ascii_case(reference))
            else {
                return Err(format!(
                    "semantic collection `{reference}` is not resolved for this scan"
                ));
            };
            let collection = &scan.collections[collection_index];
            let field_obj = obj.get("field").and_then(Value::as_object).ok_or_else(|| {
                format!("malformed semantic expression `{op}`: missing field expression")
            })?;
            if field_obj.get("op").and_then(Value::as_str) != Some("field") {
                return Err(format!(
                    "malformed semantic expression `{op}`: field must be a `field` expression"
                ));
            }
            let field_ref = field_obj
                .get("ref")
                .and_then(Value::as_str)
                .ok_or_else(|| format!("malformed semantic expression `{op}`: field ref missing"))?;
            if let Some((owner, _)) = field_ref.split_once('#') {
                if let Some(entity_id) = owner.strip_prefix("entity:") {
                    if format!("entity:{entity_id}") != collection.member_entity {
                        return Err(format!(
                            "semantic collection `{reference}` field `{field_ref}` must reference member entity `{}`",
                            collection.member_entity
                        ));
                    }
                } else if !owner.starts_with("extension:") {
                    return Err(format!(
                        "semantic collection `{reference}` field `{field_ref}` has unsupported owner `{owner}`"
                    ));
                }
            }
            let field_name = field_ref
                .rsplit_once('#')
                .map(|(_, field)| field)
                .unwrap_or(field_ref);
            let column = collection
                .columns
                .iter()
                .find(|column| {
                    column.field_id.eq_ignore_ascii_case(field_name)
                        || column.logical_name.eq_ignore_ascii_case(field_name)
                })
                .ok_or_else(|| {
                    format!(
                        "semantic collection `{reference}` field `{field_ref}` is not a plain physical member field"
                    )
                })?;
            if column.physical_column.trim().is_empty() {
                return Err(format!(
                    "semantic collection `{reference}` field `{field_ref}` has no physical column"
                ));
            }
            let distinct = match obj.get("distinct") {
                Some(Value::Bool(flag)) => *flag,
                Some(_) => {
                    return Err(format!(
                        "malformed semantic expression `{op}`: distinct must be boolean"
                    ))
                }
                None => false,
            };
            let mut lowered = lower_collection_relation(
                module,
                block,
                scan,
                input,
                collection_index,
                visiting,
            )?;
            put_str(&mut lowered.attrs, "function", op);
            put_str(&mut lowered.attrs, "field", &column.physical_column);
            put_bool(
                &mut lowered.attrs,
                "distinct",
                distinct || op == "count_distinct",
            );
            Ok(add_semantic_expr_op(
                module,
                block,
                "std.collection_aggregate",
                lowered.keys,
                lowered.attrs,
                expr_type(false),
            ))
        }
        "collection" => Err(
            "unsupported semantic expression op `collection`: collection is only valid as count input"
                .to_string(),
        ),
        "cast" => {
            let args = semantic_expr_args(obj, op)?;
            if args.len() != 1 {
                return Err("malformed semantic expression `cast`: expected 1 arg".to_string());
            }
            let inner = lower_semantic_expr_value(module, block, scan, input, &args[0], visiting)?;
            let target = obj
                .get("type")
                .and_then(Value::as_str)
                .ok_or_else(|| "malformed semantic expression `cast`: missing type".to_string())?;
            let target = target.trim().to_ascii_uppercase();
            if target.is_empty()
                || target.len() > 128
                || !target
                    .chars()
                    .next()
                    .is_some_and(|ch| ch.is_ascii_alphabetic())
                || !target.chars().all(|ch| {
                    ch.is_ascii_alphanumeric() || matches!(ch, '_' | ' ' | '(' | ')' | ',')
                })
            {
                return Err(format!(
                    "unsupported semantic expression `cast` target type `{target}`"
                ));
            }
            let mut attrs = BTreeMap::new();
            put_str(&mut attrs, "kind", "cast");
            put_str(&mut attrs, "target_type", &target);
            put_str(&mut attrs, "data_type", &target);
            let ty = if is_boolean_type(Some(&target)) {
                Type::Bool
            } else {
                expr_type(false)
            };
            Ok(add_semantic_expr_op(
                module,
                block,
                "std.cast",
                vec![inner],
                attrs,
                ty,
            ))
        }
        "member" => {
            let args = semantic_expr_args(obj, op)?;
            if args.len() != 1 {
                return Err("malformed semantic expression `member`: expected 1 arg".to_string());
            }
            let member = obj
                .get("member")
                .and_then(Value::as_str)
                .ok_or_else(|| "malformed semantic expression `member`: missing member".to_string())?;
            if member.is_empty() {
                return Err("malformed semantic expression `member`: empty member".to_string());
            }
            if let Some((reference, path)) = extract_member_chain(expr)? {
                if let Some((_kind, rest)) = reference.split_once(':') {
                    if let Some((_owner, field_name)) = rest.split_once('#') {
                        if let Some(field) = scan.lookup(field_name) {
                            authorize_semantic_field(scan, field)?;
                            if !field.members.is_empty() {
                                let leaf = resolve_composite_member_leaf(field, &path)?;
                                let physical = leaf.physical_column.as_deref().ok_or_else(|| {
                                    format!(
                                        "composite member `{}` on field `{}` has no physical column",
                                        leaf.field_id, field.field_id
                                    )
                                })?;
                                let prefix = if let Some(join) = &leaf.join {
                                    let alias = scan
                                        .resolved_join_aliases
                                        .get(&join.join_id)
                                        .ok_or_else(|| {
                                            format!(
                                                "semantic join `{}` for composite member `{}.{}` is not resolved",
                                                join.join_id, field.field_id, leaf.field_id
                                            )
                                        })?;
                                    vec![alias.clone()]
                                } else {
                                    scan.field_prefix.clone()
                                };
                                let raw = build_composite_member_field_op(
                                    module, block, &prefix, input, field, leaf, physical,
                                );
                                return if let Some(json_path) = &leaf.json_path {
                                    build_json_path_expr(
                                        module,
                                        block,
                                        raw,
                                        json_path,
                                        is_boolean_type(Some(&leaf.type_name)),
                                    )
                                } else {
                                    Ok(raw)
                                };
                            }
                            if let Some(expr) = &field.expr {
                                let document = lower_semantic_expr_value(
                                    module, block, scan, input, expr, visiting,
                                )?;
                                let path_text =
                                    combined_member_path(field.json_path.as_deref(), &path);
                                return build_json_path_expr(
                                    module,
                                    block,
                                    document,
                                    &path_text,
                                    is_boolean_type(field.type_name.as_deref()),
                                );
                            }
                            if let Some(physical) = &field.physical {
                                let path_text =
                                    combined_member_path(field.json_path.as_deref(), &path);
                                let prefix = field_prefix_for_lowering(scan, field)?;
                                let raw = build_qualified_field_op(
                                    module, block, &prefix, input, field, physical,
                                );
                                return build_json_path_expr(
                                    module,
                                    block,
                                    raw,
                                    &path_text,
                                    is_boolean_type(field.type_name.as_deref()),
                                );
                            }
                        }
                    }
                }
            }
            let document =
                lower_semantic_expr_value(module, block, scan, input, &args[0], visiting)?;
            let path_text = extract_member_chain(expr)?
                .map(|(_, path)| path.join("."))
                .unwrap_or_else(|| member.to_string());
            build_json_path_expr(module, block, document, &path_text, false)
        }
        "json_get" => {
            let args = semantic_expr_args(obj, op)?;
            if args.len() != 2 {
                return Err("malformed semantic expression `json_get`: expected 2 args".to_string());
            }
            let document =
                lower_semantic_expr_value(module, block, scan, input, &args[0], visiting)?;
            let Some(path_obj) = args[1].as_object() else {
                return Err(
                    "malformed semantic expression `json_get`: path must be a literal".to_string(),
                );
            };
            if path_obj.get("op").and_then(Value::as_str) != Some("literal") {
                return Err(
                    "malformed semantic expression `json_get`: path must be a literal".to_string(),
                );
            }
            let path = path_obj
                .get("value")
                .and_then(Value::as_str)
                .ok_or_else(|| {
                    "malformed semantic expression `json_get`: path literal must be a string"
                        .to_string()
                })?;
            build_json_path_expr(module, block, document, path, false)
        }
        other => Err(format!("unsupported semantic expression op `{other}`")),
    }
}

fn expand_semantic_expr_field(
    module: &mut Module,
    scan: &SemanticScanMap,
    op_index: usize,
    field: &SemanticFieldMap,
) -> Result<(), String> {
    let needs_expand =
        field.expr.is_some() || field.json_path.is_some() || field.join.is_some();
    if !needs_expand {
        return Err(format!("semantic field `{}` has no expression", field.field_id));
    }
    let (input, old_result, block_index) = {
        let op = module
            .ops
            .get(op_index)
            .ok_or_else(|| "semantic field operation out of range".to_string())?;
        let input = op
            .operands
            .first()
            .copied()
            .ok_or_else(|| format!("semantic field `{}` has no input operand", field.field_id))?;
        let old_result = op
            .results
            .first()
            .copied()
            .ok_or_else(|| format!("semantic field `{}` has no result", field.field_id))?;
        let block_index = module
            .blocks
            .iter()
            .position(|block| block.ops.iter().any(|id| id.0 as usize == op_index))
            .ok_or_else(|| format!("semantic field `{}` is not owned by a block", field.field_id))?;
        (input, old_result, block_index)
    };
    let block = BlockId(block_index as u32);
    let before = module.blocks[block_index].ops.len();
    let final_value = if let Some(expr) = field.expr.as_ref() {
        let mut visiting = BTreeSet::new();
        lower_semantic_expr_value(module, block, scan, input, expr, &mut visiting)?
    } else {
        let physical = field.physical.as_ref().ok_or_else(|| {
            format!(
                "semantic field `{}` requires a physical column",
                field.field_id
            )
        })?;
        let raw = build_semantic_field_op(module, block, scan, input, field, physical)?;
        if let Some(path) = field.json_path.as_ref() {
            build_json_path_expr(
                module,
                block,
                raw,
                path,
                is_boolean_type(field.type_name.as_deref()),
            )?
        } else {
            raw
        }
    };
    let new_ops = module.blocks[block_index].ops.split_off(before);
    let original_position = module.blocks[block_index]
        .ops
        .iter()
        .position(|id| id.0 as usize == op_index)
        .ok_or_else(|| format!("semantic field `{}` vanished from its block", field.field_id))?;
    let insert_at = original_position + 1;
    for (offset, new_op) in new_ops.into_iter().enumerate() {
        module.blocks[block_index].ops.insert(insert_at + offset, new_op);
    }
    for op in module.ops.iter_mut() {
        for operand in op.operands.iter_mut() {
            if *operand == old_result {
                *operand = final_value;
            }
        }
    }
    Ok(())
}

#[derive(Debug, Clone)]
struct PendingSemanticField {
    op_index: usize,
    part_index: usize,
    scan_index: usize,
    field: SemanticFieldMap,
}

fn walk_required_expr(
    scan: &SemanticScanMap,
    value: &Value,
    visiting: &mut BTreeSet<String>,
    out: &mut BTreeSet<String>,
) -> Result<(), String> {
    let Some(obj) = value.as_object() else {
        return Ok(());
    };
    let op = obj.get("op").and_then(Value::as_str).unwrap_or("");
    if op == "field" {
        if let Some(reference) = obj.get("ref").and_then(Value::as_str) {
            let field_name = reference
                .rsplit_once('#')
                .map(|(_, field)| field)
                .unwrap_or(reference);
            if let Some(field) = scan.lookup(field_name) {
                collect_required_joins(scan, field, visiting, out)?;
            }
        }
    }
    if op == "count" {
        if let Some(input_obj) = obj.get("input").and_then(Value::as_object) {
            if input_obj.get("op").and_then(Value::as_str) == Some("collection") {
                if let Some(reference) = input_obj.get("ref").and_then(Value::as_str) {
                    if let Some(collection) = scan
                        .collections
                        .iter()
                        .find(|collection| collection.name.eq_ignore_ascii_case(reference))
                    {
                        let parent_fields = collection
                            .hops
                            .first()
                            .map(|hop| hop.parent_fields.as_slice())
                            .unwrap_or(&collection.parent_fields);
                        for parent_ref in parent_fields {
                            let field_name = parent_ref
                                .rsplit_once('#')
                                .map(|(_, field)| field)
                                .unwrap_or(parent_ref);
                            if let Some(field) = scan.lookup(field_name) {
                                collect_required_joins(scan, field, visiting, out)?;
                            }
                        }
                    }
                }
            }
        }
    }
    match obj.get("args") {
        Some(Value::Array(items)) => {
            for item in items {
                walk_required_expr(scan, item, visiting, out)?;
            }
        }
        Some(value) => walk_required_expr(scan, value, visiting, out)?,
        None => {}
    }
    if let Some(input) = obj.get("input") {
        if input.is_object() {
            walk_required_expr(scan, input, visiting, out)?;
        }
    }
    Ok(())
}

fn collect_member_join_ids(
    members: &BTreeMap<String, ResolvedCompositeMember>,
    out: &mut BTreeSet<String>,
) {
    for member in members.values() {
        if let Some(join) = &member.join {
            out.insert(join.join_id.clone());
        }
        collect_member_join_ids(&member.members, out);
    }
}

fn collect_required_joins(
    scan: &SemanticScanMap,
    field: &SemanticFieldMap,
    visiting: &mut BTreeSet<String>,
    out: &mut BTreeSet<String>,
) -> Result<(), String> {
    if !visiting.insert(field.field_id.clone()) {
        return Ok(());
    }
    if let Some(join) = &field.join {
        out.insert(join.join_id.clone());
    }
    for join in &field.join_chain {
        out.insert(join.join_id.clone());
    }
    collect_member_join_ids(&field.members, out);
    if let Some(expr) = &field.expr {
        walk_required_expr(scan, expr, visiting, out)?;
    }
    visiting.remove(&field.field_id);
    Ok(())
}

fn build_join_field_op(
    module: &mut Module,
    block: BlockId,
    input: ValueId,
    prefix: &[String],
    column: &str,
) -> Result<ValueId, String> {
    if column.trim().is_empty() {
        return Err("semantic join column must be non-empty".to_string());
    }
    let mut attrs = BTreeMap::new();
    let mut parts = prefix.to_vec();
    parts.push(column.to_string());
    put_len(&mut attrs, "part_len", parts.len());
    for (index, part) in parts.iter().enumerate() {
        put_str(&mut attrs, &format!("part.{index}.value"), part);
    }
    put_str(&mut attrs, "name", column);
    put_str(&mut attrs, "col_id", "0");
    Ok(add_semantic_expr_op(
        module,
        block,
        "std.field",
        vec![input],
        attrs,
        expr_type(false),
    ))
}

fn resolve_scan_policy_lane(
    dialect: Dialect,
    scan: &SemanticScanMap,
    policy: &PolicyDef,
    context: Option<&RewriteContext<'_>>,
) -> Result<RlsLane, String> {
    let attestation = context.and_then(|context| context.native_rls_attestation);
    resolve_policy_rls_lane(dialect, policy, &scan.physical_relation, attestation)
        .map_err(|error| error.message)
}

fn attach_native_rls_attrs(
    module: &mut Module,
    scan: &SemanticScanMap,
    action: &str,
    policies: &[&PolicyDef],
    dialect: Dialect,
    context: Option<&RewriteContext<'_>>,
) -> Result<(), String> {
    if policies.is_empty() {
        return Ok(());
    }
    if dialect != Dialect::Pg {
        return Err(format!(
            "native_rls lane is unsupported for dialect {}",
            dialect.name()
        ));
    }
    let mut ids: Vec<String> = policies.iter().map(|policy| policy.id.clone()).collect();
    ids.sort();
    let attestation = context.and_then(|context| context.native_rls_attestation);
    let op = module
        .ops
        .get_mut(scan.scan_op_index)
        .ok_or_else(|| "semantic scan op is out of range".to_string())?;
    let attrs = &mut op.attrs;
    attrs.insert("semantic.policy.native_rls".to_string(), Attr::Bool(true));
    attrs.insert("pg.rls.native".to_string(), Attr::Bool(true));
    attrs.insert(
        "pg.rls.lane".to_string(),
        Attr::Str("native_rls".to_string()),
    );
    attrs.insert("pg.rls.policy_len".to_string(), Attr::Int(ids.len() as i64));
    for (index, id) in ids.iter().enumerate() {
        attrs.insert(
            format!("pg.rls.policy.{index}"),
            Attr::Str(id.clone()),
        );
        attrs.insert(
            format!("pg.rls.policy.{index}.action"),
            Attr::Str(action.to_string()),
        );
        attrs.insert(
            format!("pg.rls.policy.{index}.relation"),
            Attr::Str(scan.physical_relation.clone()),
        );
        attrs.insert(
            format!("pg.rls.policy.{index}.enforced"),
            Attr::Bool(true),
        );
    }
    if let Some(attestation) = attestation {
        attrs.insert(
            "pg.rls.attestation.dialect".to_string(),
            Attr::Str(attestation.dialect.name().to_string()),
        );
        attrs.insert(
            "pg.rls.attestation.provenance_len".to_string(),
            Attr::Int(attestation.provenance.len() as i64),
        );
        for (index, provenance) in attestation.provenance.iter().enumerate() {
            attrs.insert(
                format!("pg.rls.attestation.provenance.{index}"),
                Attr::Str(provenance.clone()),
            );
        }
    }
    Ok(())
}

fn build_policy_row_filter(
    module: &mut Module,
    block: BlockId,
    scan: &SemanticScanMap,
    input: ValueId,
    dialect: Dialect,
    context: Option<&RewriteContext<'_>>,
) -> Result<Option<ValueId>, String> {
    build_policy_row_filter_action(module, block, scan, input, "read", dialect, context)
}

fn build_policy_row_filter_action(
    module: &mut Module,
    block: BlockId,
    scan: &SemanticScanMap,
    input: ValueId,
    action: &str,
    dialect: Dialect,
    context: Option<&RewriteContext<'_>>,
) -> Result<Option<ValueId>, String> {
    let start_ops = module.ops.len();
    let mut combined: Option<ValueId> = None;
    let mut policy_scan = scan.clone();
    policy_scan.bypass_field_access = true;
    let mut native_policies: Vec<&PolicyDef> = Vec::new();
    for policy in &scan.policies {
        if !policy_applies_action(policy, &scan.access_roles, action) {
            continue;
        }
        let lane = resolve_scan_policy_lane(dialect, scan, policy, context)?;
        if lane == RlsLane::NativeRls {
            if policy.condition.is_none() {
                return Err(format!(
                    "semantic policy `{}` requests native_rls lane without a row condition",
                    policy.id
                ));
            }
            // Database-native RLS enforces this condition; do not synthesize a
            // duplicate semantic std.filter and do not add joins solely for it.
            native_policies.push(policy);
            continue;
        }
        let Some(condition) = &policy.condition else {
            continue;
        };
        let mut visiting = BTreeSet::new();
        let value = lower_semantic_expr_value(
            module,
            block,
            &policy_scan,
            input,
            condition.value(),
            &mut visiting,
        )?;
        let predicate = if policy.effect == PolicyEffect::Deny {
            add_semantic_expr_op(
                module,
                block,
                "std.not",
                vec![value],
                BTreeMap::new(),
                Type::Bool,
            )
        } else {
            value
        };
        combined = Some(match combined {
            None => predicate,
            Some(previous) => {
                let mut attrs = BTreeMap::new();
                put_str(&mut attrs, "op", "AND");
                add_semantic_expr_op(
                    module,
                    block,
                    "std.logic",
                    vec![previous, predicate],
                    attrs,
                    Type::Bool,
                )
            }
        });
    }
    attach_native_rls_attrs(module, scan, action, &native_policies, dialect, context)?;
    for op in module.ops.iter_mut().skip(start_ops) {
        if op.name == "std.field" {
            op.attrs
                .insert("semantic.policy_generated".to_string(), Attr::Bool(true));
        }
    }
    Ok(combined)
}

fn order_required_joins(
    scan: &SemanticScanMap,
    required: &BTreeSet<String>,
) -> Result<Vec<String>, String> {
    let mut needed = required.clone();
    loop {
        let mut changed = false;
        let current: Vec<String> = needed.iter().cloned().collect();
        for id in current {
            let Some(definition) = scan.join_defs.get(&id) else {
                return Err(format!("semantic join `{id}` is not defined on scan"));
            };
            if let Some(parent) = &definition.parent {
                if !scan.join_defs.contains_key(parent) {
                    return Err(format!(
                        "semantic join `{id}` references unknown parent join `{parent}`"
                    ));
                }
                if needed.insert(parent.clone()) {
                    changed = true;
                }
            }
        }
        if !changed {
            break;
        }
    }
    let mut remaining = needed;
    let mut ordered = Vec::new();
    let mut inserted = BTreeSet::new();
    while !remaining.is_empty() {
        let mut ready: Vec<String> = remaining
            .iter()
            .filter(|id| {
                scan.join_defs
                    .get(*id)
                    .map(|definition| {
                        definition
                            .parent
                            .as_ref()
                            .map_or(true, |parent| inserted.contains(parent))
                    })
                    .unwrap_or(false)
            })
            .cloned()
            .collect();
        ready.sort();
        let Some(id) = ready.into_iter().next() else {
            return Err(format!(
                "semantic join parent cycle among: {}",
                remaining.iter().cloned().collect::<Vec<_>>().join(", ")
            ));
        };
        remaining.remove(&id);
        inserted.insert(id.clone());
        ordered.push(id);
    }
    Ok(ordered)
}

fn insert_semantic_joins(
    module: &mut Module,
    scans: &mut [SemanticScanMap],
    pending: &[PendingSemanticField],
    initial_ops: usize,
    dialect: Dialect,
    context: Option<&RewriteContext<'_>>,
) -> Result<(), String> {
    let mut required: Vec<BTreeSet<String>> = vec![BTreeSet::new(); scans.len()];
    for task in pending {
        let mut visiting = BTreeSet::new();
        collect_required_joins(
            &scans[task.scan_index],
            &task.field,
            &mut visiting,
            &mut required[task.scan_index],
        )?;
    }
    for (scan_index, scan) in scans.iter().enumerate() {
        if scan.dml_target {
            continue;
        }
        for policy in &scan.policies {
            if !policy_applies_read(policy, &scan.access_roles) {
                continue;
            }
            let lane = resolve_scan_policy_lane(dialect, scan, policy, context)?;
            if lane == RlsLane::NativeRls {
                if policy.condition.is_none() {
                    return Err(format!(
                        "semantic policy `{}` requests native_rls lane without a row condition",
                        policy.id
                    ));
                }
                continue;
            }
            if let Some(condition) = &policy.condition {
                let mut visiting = BTreeSet::new();
                walk_required_expr(
                    scan,
                    condition.value(),
                    &mut visiting,
                    &mut required[scan_index],
                )?;
            }
        }
    }
    let mut used_aliases: BTreeSet<String> = BTreeSet::new();
    for scan in scans.iter() {
        for qualifier in &scan.qualifiers {
            used_aliases.insert(qualifier.to_ascii_lowercase());
        }
        for part in &scan.field_prefix {
            used_aliases.insert(part.to_ascii_lowercase());
        }
    }
    for op in &module.ops {
        if op.name != "std.scan" {
            continue;
        }
        if let Some(alias) = attr_str(op, "alias") {
            used_aliases.insert(alias.to_ascii_lowercase());
        }
        if let Some(table) = attr_str(op, "table") {
            used_aliases.insert(table.to_ascii_lowercase());
            if let Some(last) = table.rsplit('.').next() {
                used_aliases.insert(last.to_ascii_lowercase());
            }
        }
    }
    let mut join_counter = 0usize;
    for scan_index in 0..scans.len() {
        let join_ids = order_required_joins(&scans[scan_index], &required[scan_index])?;
        if scans[scan_index].dml_target && !join_ids.is_empty() {
            return Err(
                "semantic DML cannot reference joined/extension-table fields in this minimal lowering"
                    .to_string(),
            );
        }
        let has_policy_filter = !scans[scan_index].dml_target
            && scans[scan_index].policies.iter().any(|policy| {
                policy_applies_read(policy, &scans[scan_index].access_roles)
                    && policy.condition.is_some()
            });
        // Note: native_rls policies keep a condition and are resolved in the
        // prepass, so the loop below still runs to attach their pg.rls.*
        // provenance even when no semantic filter or join is emitted.
        if join_ids.is_empty() && !has_policy_filter {
            continue;
        }
        let scan_op_index = scans[scan_index].scan_op_index;
        let scan_op_id = OpId(scan_op_index as u32);
        let scan_value = module
            .ops
            .get(scan_op_index)
            .and_then(|op| op.results.first().copied())
            .ok_or_else(|| "semantic scan has no result value".to_string())?;
        let block_index = module
            .blocks
            .iter()
            .position(|block| block.ops.iter().any(|id| *id == scan_op_id))
            .ok_or_else(|| "semantic scan is not owned by a block".to_string())?;
        let block = BlockId(block_index as u32);
        let before = module.blocks[block_index].ops.len();
        let prefix = scans[scan_index].field_prefix.clone();
        let mut current_relation = scan_value;
        let mut join_aliases: BTreeMap<String, String> = BTreeMap::new();
        for join_id in join_ids {
            let join_def = scans[scan_index]
                .join_defs
                .get(&join_id)
                .cloned()
                .ok_or_else(|| format!("semantic join `{join_id}` is not defined on scan"))?;
            let mut alias = format!("__dendro_join_{join_counter}");
            join_counter += 1;
            while used_aliases.contains(&alias.to_ascii_lowercase()) {
                alias.push('_');
            }
            used_aliases.insert(alias.to_ascii_lowercase());
            let mut scan_attrs = BTreeMap::new();
            put_str(&mut scan_attrs, "table", &join_def.relation);
            put_str(&mut scan_attrs, "alias", &alias);
            put_str(&mut scan_attrs, "semantic.join_id", &join_id);
            let (_op, mut results) = module.add_op(
                block,
                "std.scan",
                Vec::new(),
                vec![plan_type()],
                scan_attrs,
                Vec::new(),
            );
            let joined_value = results.remove(0);
            let left_prefix = match &join_def.parent {
                Some(parent_id) => {
                    let parent_alias = join_aliases.get(parent_id).ok_or_else(|| {
                        format!(
                            "semantic join `{join_id}` parent `{parent_id}` was not resolved before child"
                        )
                    })?;
                    vec![parent_alias.clone()]
                }
                None => prefix.clone(),
            };
            let mut condition: Option<ValueId> = None;
            for pair in &join_def.on {
                let left = build_join_field_op(
                    module,
                    block,
                    current_relation,
                    &left_prefix,
                    &pair.left,
                )?;
                let right = build_join_field_op(
                    module,
                    block,
                    joined_value,
                    std::slice::from_ref(&alias),
                    &pair.right,
                )?;
                let mut attrs = BTreeMap::new();
                put_str(&mut attrs, "op", "=");
                let compare = add_semantic_expr_op(
                    module,
                    block,
                    "std.compare",
                    vec![left, right],
                    attrs,
                    Type::Bool,
                );
                condition = Some(match condition {
                    None => compare,
                    Some(previous) => {
                        let mut attrs = BTreeMap::new();
                        put_str(&mut attrs, "op", "AND");
                        add_semantic_expr_op(
                            module,
                            block,
                            "std.logic",
                            vec![previous, compare],
                            attrs,
                            Type::Bool,
                        )
                    }
                });
            }
            let Some(on) = condition else {
                return Err(format!("semantic join `{join_id}` has empty on pairs"));
            };
            let mut join_attrs = BTreeMap::new();
            put_str(&mut join_attrs, "kind", &join_def.kind);
            let (_op, mut results) = module.add_op(
                block,
                "std.join",
                vec![current_relation, joined_value, on],
                vec![plan_type()],
                join_attrs,
                Vec::new(),
            );
            current_relation = results.remove(0);
            join_aliases.insert(join_id, alias);
        }
        scans[scan_index].resolved_join_aliases = join_aliases;
        let scan_for_filter = scans[scan_index].clone();
        if let Some(predicate) = build_policy_row_filter(
            module,
            block,
            &scan_for_filter,
            current_relation,
            dialect,
            context,
        )? {
            let (_op, mut results) = module.add_op(
                block,
                "std.filter",
                vec![current_relation, predicate],
                vec![plan_type()],
                BTreeMap::new(),
                Vec::new(),
            );
            current_relation = results.remove(0);
        }
        let new_ops = module.blocks[block_index].ops.split_off(before);
        let scan_position = module.blocks[block_index]
            .ops
            .iter()
            .position(|id| *id == scan_op_id)
            .ok_or_else(|| "semantic scan vanished while inserting joins".to_string())?;
        let insert_at = scan_position + 1;
        for (offset, op_id) in new_ops.into_iter().enumerate() {
            module.blocks[block_index]
                .ops
                .insert(insert_at + offset, op_id);
        }
        for op_index in 0..initial_ops {
            for operand in module.ops[op_index].operands.iter_mut() {
                if *operand == scan_value {
                    *operand = current_relation;
                }
            }
        }
    }
    Ok(())
}

/// Apply semantic column bindings to all `std.field` operations.  Runs after
/// lowering; no-op when no semantic scans are present.  Physical columns are
/// rewritten in place; derived/Binding `expr`/jsonPath/join fields expand into
/// standard IR ops spliced before all consumers.  Missing value sources and
/// unsupported constructs fail closed.
pub(crate) fn apply_semantic_field_maps(
    module: &mut Module,
    context: Option<&RewriteContext<'_>>,
    dialect: Dialect,
) -> Result<(), String> {
    let mut scans = collect_semantic_scans(module)?;
    if scans.is_empty() {
        return Ok(());
    }
    let roles = access_roles_from_context(context);
    for scan in &mut scans {
        scan.access_roles = roles.clone();
    }
    let has_wildcard_project = module.ops.iter().any(|op| {
        op.name == "std.project" && attr_bool(op, "wildcard").unwrap_or(false)
    });
    if has_wildcard_project {
        for scan in &scans {
            if !scan.policies.is_empty() || scan.fields.iter().any(|field| field.sensitive) {
                return Err(format!(
                    "semantic policy: wildcard projection is not allowed on policy-protected semantic scan `{}`",
                    scan.object_id
                ));
            }
        }
    }
    let initial_ops = module.ops.len();
    let mut pending: Vec<PendingSemanticField> = Vec::new();
    for op_index in 0..initial_ops {
        let op = &module.ops[op_index];
        if op.name != "std.field" {
            continue;
        }
        if matches!(
            op.attrs.get("semantic.policy_generated"),
            Some(Attr::Bool(true))
        ) {
            continue;
        }
        let parts = field_parts(op);
        if parts.is_empty() {
            continue;
        }
        let mut replacement: Option<PendingSemanticField> = None;
        if parts.len() >= 2 {
            let qualifier = parts[parts.len() - 2].to_ascii_lowercase();
            let matched_scans: Vec<(usize, &SemanticScanMap)> = scans
                .iter()
                .enumerate()
                .filter(|(_, scan)| scan.qualifiers.iter().any(|q| q == &qualifier))
                .map(|(index, scan)| (index, scan))
                .collect();
            if matched_scans.len() == 1 {
                let (scan_index, scan) = matched_scans[0];
                if let Some(field) = scan.lookup(parts.last().expect("non-empty parts")) {
                    replacement = Some(PendingSemanticField {
                        op_index,
                        part_index: parts.len() - 1,
                        scan_index,
                        field: field.clone(),
                    });
                }
            } else if matched_scans.len() > 1 {
                let mut mappings = BTreeSet::new();
                let mut chosen: Option<(usize, &SemanticFieldMap)> = None;
                for (scan_index, scan) in &matched_scans {
                    if let Some(field) = scan.lookup(parts.last().expect("non-empty parts")) {
                        mappings.insert(mapping_identity(field));
                        if chosen.is_none() {
                            chosen = Some((*scan_index, field));
                        }
                    }
                }
                if mappings.len() > 1 {
                    return Err(format!(
                        "ambiguous semantic column `{}` maps to multiple sources",
                        parts.last().expect("non-empty parts")
                    ));
                }
                if let Some((scan_index, field)) = chosen {
                    replacement = Some(PendingSemanticField {
                        op_index,
                        part_index: parts.len() - 1,
                        scan_index,
                        field: field.clone(),
                    });
                }
            }
        } else {
            let name = &parts[0];
            let mut matches: Vec<(usize, &SemanticFieldMap)> = Vec::new();
            for (scan_index, scan) in scans.iter().enumerate() {
                if let Some(field) = scan.lookup(name) {
                    matches.push((scan_index, field));
                }
            }
            if !matches.is_empty() {
                let mut mappings = BTreeSet::new();
                for (_, field) in &matches {
                    mappings.insert(mapping_identity(field));
                }
                if mappings.len() > 1 {
                    return Err(format!(
                        "ambiguous semantic column `{name}` maps to multiple sources"
                    ));
                }
                let (scan_index, field) = matches[0];
                replacement = Some(PendingSemanticField {
                    op_index,
                    part_index: 0,
                    scan_index,
                    field: field.clone(),
                });
            }
        }
        if let Some(target) = replacement {
            authorize_semantic_field(&scans[target.scan_index], &target.field)?;
            pending.push(target);
        }
    }
    insert_semantic_joins(module, &mut scans, &pending, initial_ops, dialect, context)?;
    for task in pending {
        let field = &task.field;
        if field.expr.is_some() || field.json_path.is_some() || field.join.is_some() {
            expand_semantic_expr_field(module, &scans[task.scan_index], task.op_index, field)?;
        } else if let Some(physical) = field.physical.clone() {
            let op = &mut module.ops[task.op_index];
            let mut parts = field_parts(op);
            if task.part_index >= parts.len() {
                return Err(format!(
                    "semantic field `{}` mapping part {} is out of range",
                    field.field_id, task.part_index
                ));
            }
            parts[task.part_index] = physical.clone();
            for (index, part) in parts.iter().enumerate() {
                set_str(&mut op.attrs, &format!("part.{index}.value"), part.clone());
            }
            set_str(
                &mut op.attrs,
                "name",
                parts.last().cloned().unwrap_or_default(),
            );
            mark_field_attrs(&mut op.attrs, field, &physical);
        } else {
            return Err(format!(
                "unsupported semantic field `{}`: no physical column or expression",
                field.field_id
            ));
        }
    }
    apply_projection_masks(module, &scans)?;
    Ok(())
}

fn mask_for_semantic_field(
    scan: &SemanticScanMap,
    field: &SemanticFieldMap,
) -> Option<(String, FieldMaskDef)> {
    let mut policies: Vec<&PolicyDef> = scan.policies.iter().collect();
    policies.sort_by(|a, b| a.id.cmp(&b.id));
    for policy in policies {
        if policy.effect != PolicyEffect::Allow
            || !policy_applies_action(policy, &scan.access_roles, "read")
            || policy.fields.is_empty()
            || !policy_applies_to_field(policy, field)
        {
            continue;
        }
        if let Some(mask) = &policy.mask {
            return Some((policy.id.clone(), mask.clone()));
        }
    }
    None
}

fn add_mask_literal_text(module: &mut Module, block: BlockId, text: &str) -> ValueId {
    let mut attrs = BTreeMap::new();
    put_str(&mut attrs, "kind", "text");
    put_str(&mut attrs, "value", text);
    add_semantic_expr_op(module, block, "std.literal", Vec::new(), attrs, expr_type(false))
}

fn add_mask_literal_int(module: &mut Module, block: BlockId, value: usize) -> ValueId {
    let mut attrs = BTreeMap::new();
    put_str(&mut attrs, "kind", "int");
    put_str(&mut attrs, "value", value.to_string());
    add_semantic_expr_op(module, block, "std.literal", Vec::new(), attrs, expr_type(false))
}

fn add_mask_function(
    module: &mut Module,
    block: BlockId,
    name: &str,
    operands: Vec<ValueId>,
) -> ValueId {
    let mut attrs = BTreeMap::new();
    put_str(&mut attrs, "name", name);
    add_semantic_expr_op(module, block, "std.function", operands, attrs, expr_type(false))
}

fn build_mask_value(
    module: &mut Module,
    block: BlockId,
    value: ValueId,
    mask: &FieldMaskDef,
) -> ValueId {
    match mask {
        FieldMaskDef::Redact { .. } => {
            add_mask_literal_text(module, block, mask.default_replacement())
        }
        FieldMaskDef::Partial {
            keep_prefix,
            keep_suffix,
            ..
        } => {
            let replacement = mask.default_replacement();
            let prefix = if *keep_prefix > 0 {
                let one = add_mask_literal_int(module, block, 1);
                let count = add_mask_literal_int(module, block, *keep_prefix);
                add_mask_function(module, block, "SUBSTR", vec![value, one, count])
            } else {
                add_mask_literal_text(module, block, "")
            };
            let suffix = if *keep_suffix > 0 {
                let len = add_mask_function(module, block, "LENGTH", vec![value]);
                let start = if *keep_suffix > 1 {
                    let offset = add_mask_literal_int(module, block, keep_suffix - 1);
                    let mut attrs = BTreeMap::new();
                    put_str(&mut attrs, "op", "-");
                    add_semantic_expr_op(
                        module,
                        block,
                        "std.arith",
                        vec![len, offset],
                        attrs,
                        expr_type(false),
                    )
                } else {
                    len
                };
                add_mask_function(module, block, "SUBSTR", vec![value, start])
            } else {
                add_mask_literal_text(module, block, "")
            };
            let middle = add_mask_literal_text(module, block, replacement);
            add_mask_function(module, block, "CONCAT", vec![prefix, middle, suffix])
        }
    }
}

fn mask_for_semantic_field_id(
    scans: &[SemanticScanMap],
    field_id: &str,
) -> Option<(String, FieldMaskDef)> {
    for scan in scans {
        let Some(field) = scan.fields.iter().find(|field| field.field_id == field_id) else {
            continue;
        };
        if let Some(found) = mask_for_semantic_field(scan, field) {
            return Some(found);
        }
    }
    None
}

/// A masked field with `jsonPath` is lowered as `std.json_get(std.field, path)`;
/// the mask applies to the extracted field value, never to the raw JSON
/// document operand (which would corrupt the extracted path expression).
fn masked_json_path_field(
    module: &Module,
    value: ValueId,
    scans: &[SemanticScanMap],
) -> Option<(String, String, FieldMaskDef)> {
    let ValueDef::Op { op: op_id, .. } = module.values.get(value.0 as usize)?.def else {
        return None;
    };
    let op = module.ops.get(op_id.0 as usize)?;
    if op.name != "std.json_get" {
        return None;
    }
    let document = *op.operands.first()?;
    let ValueDef::Op {
        op: document_op_id,
        ..
    } = module.values.get(document.0 as usize)?.def
    else {
        return None;
    };
    let document_op = module.ops.get(document_op_id.0 as usize)?;
    if document_op.name != "std.field" {
        return None;
    }
    let field_id = attr_str(document_op, "semantic.field_id")?;
    let (policy_id, mask) = mask_for_semantic_field_id(scans, field_id)?;
    Some((field_id.to_string(), policy_id, mask))
}

fn rewrite_masked_value(
    module: &mut Module,
    block: BlockId,
    value: ValueId,
    scans: &[SemanticScanMap],
    memo: &mut BTreeMap<ValueId, ValueId>,
    applications: &mut Vec<FieldMaskApplication>,
    visiting: &mut BTreeSet<ValueId>,
) -> Result<ValueId, String> {
    if let Some(replacement) = memo.get(&value) {
        return Ok(*replacement);
    }
    if !visiting.insert(value) {
        return Ok(value);
    }
    if let Some((field_id, policy_id, mask)) = masked_json_path_field(module, value, scans) {
        let masked = build_mask_value(module, block, value, &mask);
        applications.push(FieldMaskApplication {
            field_id,
            policy_id,
            kind: mask.kind().to_string(),
        });
        memo.insert(value, masked);
        visiting.remove(&value);
        return Ok(masked);
    }
    let def = module
        .values
        .get(value.0 as usize)
        .ok_or_else(|| format!("value %{} out of range", value.0))?
        .def;
    let ValueDef::Op { op: op_id, .. } = def else {
        visiting.remove(&value);
        return Ok(value);
    };
    let op = module
        .ops
        .get(op_id.0 as usize)
        .cloned()
        .ok_or_else(|| format!("op {} out of range", op_id.0))?;
    if op.name == "std.field" {
        if let Some(field_id) = attr_str(&op, "semantic.field_id") {
            let mut selected: Option<(String, FieldMaskDef)> = None;
            for scan in scans {
                let Some(field) = scan.fields.iter().find(|field| field.field_id == field_id) else {
                    continue;
                };
                if let Some(found) = mask_for_semantic_field(scan, field) {
                    selected = Some(found);
                    break;
                }
            }
            if let Some((policy_id, mask)) = selected {
                let masked = build_mask_value(module, block, value, &mask);
                applications.push(FieldMaskApplication {
                    field_id: field_id.to_string(),
                    policy_id,
                    kind: mask.kind().to_string(),
                });
                memo.insert(value, masked);
                visiting.remove(&value);
                return Ok(masked);
            }
        }
        memo.insert(value, value);
        visiting.remove(&value);
        return Ok(value);
    }
    if op.operands.is_empty() || op.name == "std.scan" || op.name == "std.project" {
        memo.insert(value, value);
        visiting.remove(&value);
        return Ok(value);
    }
    let mut operands = op.operands.clone();
    let mut changed = false;
    for operand in operands.iter_mut() {
        let rewritten = rewrite_masked_value(
            module,
            block,
            *operand,
            scans,
            memo,
            applications,
            visiting,
        )?;
        if rewritten != *operand {
            *operand = rewritten;
            changed = true;
        }
    }
    if !changed {
        memo.insert(value, value);
        visiting.remove(&value);
        return Ok(value);
    }
    let result_types = op
        .results
        .iter()
        .map(|result| module.value_type(*result).clone())
        .collect::<Vec<_>>();
    let (_new_op, results) = module.add_op(
        block,
        op.name.clone(),
        operands,
        result_types,
        op.attrs.clone(),
        op.regions.clone(),
    );
    for (old, new) in op.results.iter().zip(&results) {
        memo.insert(*old, *new);
    }
    visiting.remove(&value);
    let replacement = op
        .results
        .iter()
        .position(|result| *result == value)
        .and_then(|position| results.get(position).copied())
        .unwrap_or(value);
    Ok(replacement)
}

fn apply_projection_masks(module: &mut Module, scans: &[SemanticScanMap]) -> Result<(), String> {
    let project_indices: Vec<usize> = module
        .ops
        .iter()
        .enumerate()
        .filter(|(_, op)| {
            op.name == "std.project"
                && !matches!(op.attrs.get("semantic.dml_projection"), Some(Attr::Bool(true)))
                && !matches!(op.attrs.get("wildcard"), Some(Attr::Bool(true)))
        })
        .map(|(index, _)| index)
        .collect();
    for project_index in project_indices {
        let project_op_id = OpId(project_index as u32);
        let block_index = module
            .blocks
            .iter()
            .position(|block| block.ops.iter().any(|id| *id == project_op_id))
            .ok_or_else(|| "std.project is not owned by a block".to_string())?;
        let block = BlockId(block_index as u32);
        let before_ops = module.blocks[block_index].ops.len();
        let operands = module.ops[project_index].operands.clone();
        let mut memo = BTreeMap::new();
        let mut visiting = BTreeSet::new();
        let mut applications = Vec::new();
        let mut rewritten_operands = operands.clone();
        for (index, operand) in operands.iter().enumerate().skip(1) {
            rewritten_operands[index] = rewrite_masked_value(
                module,
                block,
                *operand,
                scans,
                &mut memo,
                &mut applications,
                &mut visiting,
            )?;
        }
        if rewritten_operands == operands {
            continue;
        }
        let new_ops = module.blocks[block_index].ops.split_off(before_ops);
        let project_position = module.blocks[block_index]
            .ops
            .iter()
            .position(|id| *id == project_op_id)
            .ok_or_else(|| "std.project vanished while inserting mask ops".to_string())?;
        for (offset, op_id) in new_ops.into_iter().enumerate() {
            module.blocks[block_index]
                .ops
                .insert(project_position + offset, op_id);
        }
        let project = &mut module.ops[project_index];
        project.operands = rewritten_operands;
        put_len(&mut project.attrs, "semantic.mask_len", applications.len());
        for (index, application) in applications.iter().enumerate() {
            put_str(
                &mut project.attrs,
                &format!("semantic.mask.{index}.field_id"),
                application.field_id.clone(),
            );
            put_str(
                &mut project.attrs,
                &format!("semantic.mask.{index}.policy_id"),
                application.policy_id.clone(),
            );
            put_str(
                &mut project.attrs,
                &format!("semantic.mask.{index}.kind"),
                application.kind.clone(),
            );
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// 多对多结果去重与大结果集聚合下推
// ---------------------------------------------------------------------------

const LARGE_RESULT_ROWS_THRESHOLD: u64 = 1000;

fn value_references_any_alias(
    module: &Module,
    value: ValueId,
    aliases: &BTreeSet<String>,
    depth: usize,
) -> bool {
    if depth > 64 {
        return true;
    }
    let Some(op) = index_value_op(module, value) else {
        return false;
    };
    if op.name == "std.field" {
        let parts = field_parts(op);
        return parts
            .iter()
            .take(parts.len().saturating_sub(1))
            .any(|part| aliases.contains(&part.to_ascii_lowercase()));
    }
    op.operands
        .iter()
        .any(|operand| value_references_any_alias(module, *operand, aliases, depth + 1))
}

fn collection_join_aliases(module: &Module) -> BTreeSet<String> {
    let mut aliases = BTreeSet::new();
    for op in &module.ops {
        if op.name != "std.scan" {
            continue;
        }
        let Some(join_id) = attr_str(op, "semantic.join_id") else {
            continue;
        };
        if !join_id.starts_with("collection:") {
            continue;
        }
        if let Some(alias) = attr_str(op, "alias") {
            aliases.insert(alias.to_ascii_lowercase());
        }
    }
    aliases
}

/// Mark root-only projections over many-to-many collection expansion joins as
/// deduplicated (`semantic.dedup=true`; emitted as `SELECT DISTINCT`).
///
/// When a BO View query filters on collection fields from multiple collections
/// but projects only root/view fields, the underlying LEFT JOIN fan-out would
/// otherwise duplicate each root row once per member combination.  Collection
/// projections keep row-expansion semantics and are never marked distinct.
pub(crate) fn apply_many_to_many_dedup(module: &mut Module) -> Result<(), String> {
    let aliases = collection_join_aliases(module);
    if aliases.is_empty() {
        return Ok(());
    }
    let project_indices: Vec<usize> = module
        .ops
        .iter()
        .enumerate()
        .filter(|(_, op)| {
            op.name == "std.project"
                && !matches!(
                    op.attrs.get("semantic.dml_projection"),
                    Some(Attr::Bool(true))
                )
                && !attr_bool(op, "wildcard").unwrap_or(false)
                && op.operands.len() > 1
        })
        .map(|(index, _)| index)
        .collect();
    for project_index in project_indices {
        let references_collection = module.ops[project_index]
            .operands
            .iter()
            .skip(1)
            .any(|operand| value_references_any_alias(module, *operand, &aliases, 0));
        if references_collection {
            continue;
        }
        let project = &mut module.ops[project_index];
        put_bool(&mut project.attrs, "semantic.dedup", true);
        put_str(
            &mut project.attrs,
            "semantic.dedup_reason",
            "many_to_many_root_projection",
        );
        put_len(
            &mut project.attrs,
            "semantic.dedup_collection_joins",
            aliases.len(),
        );
    }
    Ok(())
}

struct AggregatePushdownSpec {
    result: ValueId,
    attrs: BTreeMap<String, Attr>,
    function: String,
    field: Option<String>,
    distinct: bool,
    key_attrs: Vec<(BTreeMap<String, Attr>, Type)>,
}

fn collect_aggregate_pushdown_spec(
    module: &Module,
    op: &Operation,
) -> Option<AggregatePushdownSpec> {
    let (function, field, distinct) = if op.name == "std.collection_count" {
        ("count".to_string(), None, false)
    } else if op.name == "std.collection_aggregate" {
        (
            attr_str(op, "function")?.to_string(),
            attr_str(op, "field").map(str::to_string),
            attr_bool(op, "distinct").unwrap_or(false),
        )
    } else {
        return None;
    };
    let mut key_attrs = Vec::with_capacity(op.operands.len());
    for operand in &op.operands {
        let key_op = index_value_op(module, *operand)?;
        if key_op.name != "std.field" {
            return None;
        }
        let ty = module.value_type(*operand).clone();
        key_attrs.push((key_op.attrs.clone(), ty));
    }
    Some(AggregatePushdownSpec {
        result: *op.results.first()?,
        attrs: op.attrs.clone(),
        function,
        field,
        distinct,
        key_attrs,
    })
}

fn derived_key_field_op(
    module: &mut Module,
    block: BlockId,
    operand: ValueId,
    derived_alias: &str,
    key_index: usize,
) -> Result<ValueId, String> {
    let mut attrs = BTreeMap::new();
    put_len(&mut attrs, "part_len", 2);
    put_str(&mut attrs, "part.0.value", derived_alias);
    let column = format!("__k{key_index}");
    put_str(&mut attrs, "part.1.value", &column);
    put_str(&mut attrs, "name", &column);
    put_str(&mut attrs, "col_id", "0");
    Ok(add_semantic_expr_op(
        module,
        block,
        "std.field",
        vec![operand],
        attrs,
        expr_type(false),
    ))
}

fn derived_value_field_op(
    module: &mut Module,
    block: BlockId,
    operand: ValueId,
    derived_alias: &str,
) -> ValueId {
    let mut attrs = BTreeMap::new();
    put_len(&mut attrs, "part_len", 2);
    put_str(&mut attrs, "part.0.value", derived_alias);
    put_str(&mut attrs, "part.1.value", "__value");
    put_str(&mut attrs, "name", "__value");
    put_str(&mut attrs, "col_id", "0");
    add_semantic_expr_op(
        module,
        block,
        "std.field",
        vec![operand],
        attrs,
        expr_type(false),
    )
}

fn zero_literal_op(module: &mut Module, block: BlockId) -> ValueId {
    let mut attrs = BTreeMap::new();
    put_str(&mut attrs, "kind", "int");
    put_str(&mut attrs, "value", "0");
    add_semantic_expr_op(module, block, "std.literal", Vec::new(), attrs, expr_type(false))
}

fn coalesce_zero_op(module: &mut Module, block: BlockId, value: ValueId) -> ValueId {
    let zero = zero_literal_op(module, block);
    let mut attrs = BTreeMap::new();
    put_len(&mut attrs, "name_len", 1);
    put_str(&mut attrs, "name.0.value", "COALESCE");
    put_str(&mut attrs, "name", "COALESCE");
    put_str(&mut attrs, "args_style", "list");
    put_len(&mut attrs, "args_len", 2);
    put_str(&mut attrs, "args.0.kind", "expr");
    put_str(&mut attrs, "args.1.kind", "expr");
    add_semantic_expr_op(
        module,
        block,
        "std.function",
        vec![value, zero],
        attrs,
        expr_type(false),
    )
}

/// Push large-result collection count/aggregate expressions down into grouped
/// `LEFT JOIN (SELECT ... GROUP BY ...)` derived tables.
///
/// Activation is deterministic and conservative:
/// - only a single semantic root scan with no pre-existing joins is eligible;
/// - only when the query carries a `std.limit`/`std.offset` pagination clause or
///   the root scan's usable statistics report at least
///   [`LARGE_RESULT_ROWS_THRESHOLD`] rows;
/// - every aggregate key must be a plain root `std.field` expression.
///
/// Applied rewrites record `cost.aggregate_pushdown.*` provenance on the root
/// scan; ineligible shapes keep the correlated scalar subquery unchanged.
pub(crate) fn apply_large_result_aggregate_pushdown(
    module: &mut Module,
    context: Option<&RewriteContext<'_>>,
) -> Result<(), String> {
    if module.ops.iter().any(|op| op.name == "std.join") {
        return Ok(());
    }
    let root_scans: Vec<usize> = module
        .ops
        .iter()
        .enumerate()
        .filter(|(_, op)| {
            op.name == "std.scan"
                && attr_str(op, "semantic.object_id").is_some()
                && attr_str(op, "semantic.join_id").is_none()
        })
        .map(|(index, _)| index)
        .collect();
    if root_scans.len() != 1 {
        return Ok(());
    }
    let scan_index = root_scans[0];
    let aggregate_indices: Vec<usize> = module
        .ops
        .iter()
        .enumerate()
        .filter(|(_, op)| {
            op.name == "std.collection_count" || op.name == "std.collection_aggregate"
        })
        .map(|(index, _)| index)
        .collect();
    if aggregate_indices.is_empty() {
        return Ok(());
    }
    let has_pagination = module
        .ops
        .iter()
        .any(|op| op.name == "std.limit");
    let scan_op = &module.ops[scan_index];
    let stats_usable = matches!(
        scan_op.attrs.get("semantic.stats.usable"),
        Some(Attr::Bool(true))
    ) && !matches!(
        scan_op.attrs.get("semantic.stats.stale"),
        Some(Attr::Bool(true))
    );
    let stats_rows = attr_u64(scan_op, "semantic.stats.rows");
    let table_rows = if let Some(context) = context {
        if let Some(table) = attr_str(scan_op, "table") {
            context
                .meta
                .stats(&table_name_from_attr(table))
                .ok()
                .flatten()
                .map(|stats| stats.rows)
        } else {
            None
        }
    } else {
        None
    };
    let observed_rows = if stats_usable { stats_rows } else { None }.or(table_rows);
    let large_rows = observed_rows.is_some_and(|rows| rows >= LARGE_RESULT_ROWS_THRESHOLD);
    if !has_pagination && !large_rows {
        return Ok(());
    }
    let mut specs = Vec::with_capacity(aggregate_indices.len());
    for index in &aggregate_indices {
        let Some(spec) = collect_aggregate_pushdown_spec(module, &module.ops[*index]) else {
            return Ok(());
        };
        specs.push(spec);
    }
    let Some(root_value) = module.ops[scan_index].results.first().copied() else {
        return Ok(());
    };
    let scan_op_id = OpId(scan_index as u32);
    let Some(block_index) = module
        .blocks
        .iter()
        .position(|block| block.ops.iter().any(|id| *id == scan_op_id))
    else {
        return Ok(());
    };
    let block = BlockId(block_index as u32);
    let original_ops_len = module.ops.len();
    let before_block_len = module.blocks[block_index].ops.len();

    let mut used_aliases: BTreeSet<String> = BTreeSet::new();
    for op in &module.ops {
        if let Some(alias) = attr_str(op, "alias") {
            used_aliases.insert(alias.to_ascii_lowercase());
        }
    }
    let mut current_left = root_value;
    let mut replacements: BTreeMap<ValueId, ValueId> = BTreeMap::new();
    for (aggregate_index, spec) in specs.iter().enumerate() {
        let mut derived_alias = format!("__dendro_agg_{aggregate_index}");
        while used_aliases.contains(&derived_alias.to_ascii_lowercase()) {
            derived_alias.push('_');
        }
        used_aliases.insert(derived_alias.to_ascii_lowercase());
        let mut derived_attrs = spec.attrs.clone();
        put_str(&mut derived_attrs, "function", &spec.function);
        if let Some(field) = &spec.field {
            put_str(&mut derived_attrs, "field", field);
        }
        put_bool(&mut derived_attrs, "distinct", spec.distinct);
        put_str(&mut derived_attrs, "derived_alias", &derived_alias);
        let (_derived_op, derived_results) = module.add_op(
            block,
            "std.derived_aggregate",
            Vec::new(),
            vec![plan_type()],
            derived_attrs,
            Vec::new(),
        );
        let derived_value = derived_results[0];
        let mut condition: Option<ValueId> = None;
        for (key_index, (key_attrs, key_ty)) in spec.key_attrs.iter().enumerate() {
            let left_key = add_semantic_expr_op(
                module,
                block,
                "std.field",
                vec![root_value],
                key_attrs.clone(),
                key_ty.clone(),
            );
            let right_key = derived_key_field_op(
                module,
                block,
                derived_value,
                &derived_alias,
                key_index,
            )?;
            let mut compare_attrs = BTreeMap::new();
            put_str(&mut compare_attrs, "op", "=");
            let compare = add_semantic_expr_op(
                module,
                block,
                "std.compare",
                vec![left_key, right_key],
                compare_attrs,
                Type::Bool,
            );
            condition = Some(match condition {
                None => compare,
                Some(previous) => {
                    let mut logic_attrs = BTreeMap::new();
                    put_str(&mut logic_attrs, "op", "AND");
                    add_semantic_expr_op(
                        module,
                        block,
                        "std.logic",
                        vec![previous, compare],
                        logic_attrs,
                        Type::Bool,
                    )
                }
            });
        }
        let Some(on) = condition else {
            return Ok(());
        };
        let mut join_attrs = BTreeMap::new();
        put_str(&mut join_attrs, "kind", "left");
        let (_join_op, join_results) = module.add_op(
            block,
            "std.join",
            vec![current_left, derived_value, on],
            vec![plan_type()],
            join_attrs,
            Vec::new(),
        );
        current_left = join_results[0];
        let value_field =
            derived_value_field_op(module, block, current_left, &derived_alias);
        let replacement = if matches!(
            spec.function.as_str(),
            "count" | "count_distinct" | "sum"
        ) {
            coalesce_zero_op(module, block, value_field)
        } else {
            value_field
        };
        replacements.insert(spec.result, replacement);
    }
    let new_ops = module.blocks[block_index].ops.split_off(before_block_len);
    let scan_position = module.blocks[block_index]
        .ops
        .iter()
        .position(|id| *id == scan_op_id)
        .ok_or_else(|| "aggregate pushdown root scan vanished".to_string())?;
    let insert_at = scan_position + 1;
    for (offset, op_id) in new_ops.into_iter().enumerate() {
        module.blocks[block_index]
            .ops
            .insert(insert_at + offset, op_id);
    }
    for op_index in 0..original_ops_len {
        for operand in module.ops[op_index].operands.iter_mut() {
            if *operand == root_value {
                *operand = current_left;
            } else if let Some(replacement) = replacements.get(operand) {
                *operand = *replacement;
            }
        }
    }
    let scan = &mut module.ops[scan_index];
    put_bool(&mut scan.attrs, "cost.aggregate_pushdown", true);
    put_str(
        &mut scan.attrs,
        "cost.aggregate_pushdown_reason",
        if large_rows {
            "large_result_grouped_aggregate"
        } else {
            "pagination_grouped_aggregate"
        },
    );
    put_len(
        &mut scan.attrs,
        "cost.aggregate_pushdown_count",
        replacements.len(),
    );
    if let Some(rows) = observed_rows {
        scan.attrs.insert(
            "cost.aggregate_pushdown_rows".to_string(),
            Attr::Int(rows.min(i64::MAX as u64) as i64),
        );
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// 索引提示 provenance 驱动的代价选择与下推
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum IndexPredicate {
    Equality,
    Range {
        lower: Option<i64>,
        upper: Option<i64>,
    },
}

fn index_value_op<'a>(module: &'a Module, value: ValueId) -> Option<&'a Operation> {
    let def = module.values.get(value.0 as usize)?.def;
    let ValueDef::Op { op, .. } = def else {
        return None;
    };
    module.ops.get(op.0 as usize)
}

fn index_literal_int(module: &Module, value: ValueId) -> Option<i64> {
    let op = index_value_op(module, value)?;
    match op.name.as_str() {
        "std.literal" => {
            let kind = attr_str(op, "kind").unwrap_or("");
            if !matches!(kind, "int" | "integer") {
                return None;
            }
            attr_str(op, "value")?.parse::<i64>().ok()
        }
        "std.neg" => index_literal_int(module, *op.operands.first()?).and_then(|v| v.checked_neg()),
        "std.pos" => index_literal_int(module, *op.operands.first()?),
        _ => None,
    }
}

fn index_expr_has_field(module: &Module, value: ValueId, depth: usize) -> bool {
    if depth > 64 {
        return true;
    }
    let Some(op) = index_value_op(module, value) else {
        return false;
    };
    if op.name == "std.field" {
        return true;
    }
    op.operands
        .iter()
        .any(|operand| index_expr_has_field(module, *operand, depth + 1))
}

fn index_field_column_for_scan(
    module: &Module,
    value: ValueId,
    scan_value: Option<ValueId>,
    qualifiers: &BTreeSet<String>,
) -> Option<String> {
    let op = index_value_op(module, value)?;
    if op.name != "std.field" {
        return None;
    }
    let parts = field_parts(op);
    let column = if let Some(last) = parts.last() {
        last.clone()
    } else {
        attr_str(op, "name")?.to_string()
    };
    if column.trim().is_empty() {
        return None;
    }
    let qualifier_match = parts.len() >= 2
        && parts[..parts.len() - 1]
            .iter()
            .any(|part| qualifiers.contains(&part.to_ascii_lowercase()));
    let operand_match = scan_value.is_some_and(|scan| {
        index_operand_roots_at_scan(
            module,
            op.operands.first().copied(),
            scan,
            0,
        )
    });
    (qualifier_match || operand_match).then_some(column)
}

/// A semantic field op may reference a policy-filtered (or otherwise unary
/// wrapped) scan plan rather than the raw scan result; treat such bases as
/// the same scan for index predicate matching.
fn index_operand_roots_at_scan(
    module: &Module,
    value: Option<ValueId>,
    scan_value: ValueId,
    depth: usize,
) -> bool {
    if depth > 32 {
        return false;
    }
    let Some(value) = value else {
        return false;
    };
    if value == scan_value {
        return true;
    }
    let Some(op) = index_value_op(module, value) else {
        return false;
    };
    if matches!(
        op.name.as_str(),
        "std.filter" | "std.sort" | "std.limit" | "std.distinct"
    ) {
        return index_operand_roots_at_scan(
            module,
            op.operands.first().copied(),
            scan_value,
            depth + 1,
        );
    }
    false
}

fn merge_index_predicate(existing: Option<IndexPredicate>, incoming: IndexPredicate) -> IndexPredicate {
    let Some(existing) = existing else {
        return incoming;
    };
    match (existing, incoming) {
        (IndexPredicate::Equality, _) | (_, IndexPredicate::Equality) => {
            IndexPredicate::Equality
        }
        (
            IndexPredicate::Range {
                lower: left_lower,
                upper: left_upper,
            },
            IndexPredicate::Range {
                lower: right_lower,
                upper: right_upper,
            },
        ) => {
            let lower = match (left_lower, right_lower) {
                (Some(a), Some(b)) => Some(a.max(b)),
                (Some(a), None) | (None, Some(a)) => Some(a),
                (None, None) => None,
            };
            let upper = match (left_upper, right_upper) {
                (Some(a), Some(b)) => Some(a.min(b)),
                (Some(a), None) | (None, Some(a)) => Some(a),
                (None, None) => None,
            };
            IndexPredicate::Range { lower, upper }
        }
    }
}

fn add_index_predicate(
    predicates: &mut BTreeMap<String, IndexPredicate>,
    column: &str,
    incoming: IndexPredicate,
) {
    let key = column.to_ascii_lowercase();
    let merged = merge_index_predicate(predicates.get(&key).copied(), incoming);
    predicates.insert(key, merged);
}

fn add_compare_index_predicate(
    predicates: &mut BTreeMap<String, IndexPredicate>,
    column: &str,
    operator: &str,
    constant: ValueId,
    module: &Module,
    field_on_right: bool,
) {
    match operator {
        "=" => add_index_predicate(predicates, column, IndexPredicate::Equality),
        "<" | "<=" | ">" | ">=" => {
            let bound = index_literal_int(module, constant);
            let mut lower = None;
            let mut upper = None;
            match (operator, field_on_right) {
                ("<", false) | (">", true) => upper = bound,
                ("<=", false) | (">=", true) => upper = bound,
                (">", false) | ("<", true) => lower = bound,
                (">=", false) | ("<=", true) => lower = bound,
                _ => {}
            }
            add_index_predicate(predicates, column, IndexPredicate::Range { lower, upper });
        }
        _ => {}
    }
}

fn collect_index_predicates(
    module: &Module,
    value: ValueId,
    scan_value: Option<ValueId>,
    qualifiers: &BTreeSet<String>,
    predicates: &mut BTreeMap<String, IndexPredicate>,
    depth: usize,
) {
    if depth > 64 {
        return;
    }
    let Some(op) = index_value_op(module, value) else {
        return;
    };
    match op.name.as_str() {
        "std.logic" => {
            if attr_str(op, "op")
                .map(|operator| operator.eq_ignore_ascii_case("AND"))
                .unwrap_or(false)
            {
                for operand in &op.operands {
                    collect_index_predicates(
                        module,
                        *operand,
                        scan_value,
                        qualifiers,
                        predicates,
                        depth + 1,
                    );
                }
            }
        }
        "std.compare" => {
            if op.operands.len() != 2 {
                return;
            }
            let operator = attr_str(op, "op").unwrap_or("");
            let left = index_field_column_for_scan(
                module,
                op.operands[0],
                scan_value,
                qualifiers,
            );
            let right = index_field_column_for_scan(
                module,
                op.operands[1],
                scan_value,
                qualifiers,
            );
            match (left, right) {
                (Some(column), None)
                    if !index_expr_has_field(module, op.operands[1], 0) =>
                {
                    add_compare_index_predicate(
                        predicates,
                        &column,
                        operator,
                        op.operands[1],
                        module,
                        false,
                    );
                }
                (None, Some(column))
                    if !index_expr_has_field(module, op.operands[0], 0) =>
                {
                    add_compare_index_predicate(
                        predicates,
                        &column,
                        operator,
                        op.operands[0],
                        module,
                        true,
                    );
                }
                _ => {}
            }
        }
        "std.in_list" => {
            if attr_bool(op, "negated").unwrap_or(false) || op.operands.len() < 2 {
                return;
            }
            if let Some(column) = index_field_column_for_scan(
                module,
                op.operands[0],
                scan_value,
                qualifiers,
            ) {
                if op.operands[1..]
                    .iter()
                    .all(|value| !index_expr_has_field(module, *value, 0))
                {
                    add_index_predicate(predicates, &column, IndexPredicate::Equality);
                }
            }
        }
        "std.between" => {
            if attr_bool(op, "negated").unwrap_or(false) || op.operands.len() != 3 {
                return;
            }
            if let Some(column) = index_field_column_for_scan(
                module,
                op.operands[0],
                scan_value,
                qualifiers,
            ) {
                if !index_expr_has_field(module, op.operands[1], 0)
                    && !index_expr_has_field(module, op.operands[2], 0)
                {
                    let lower = index_literal_int(module, op.operands[1]);
                    let upper = index_literal_int(module, op.operands[2]);
                    add_index_predicate(
                        predicates,
                        &column,
                        IndexPredicate::Range { lower, upper },
                    );
                }
            }
        }
        _ => {}
    }
}

fn table_name_from_attr(table: &str) -> TableName {
    match table.split_once('.') {
        Some((schema, name)) if !schema.is_empty() && !name.is_empty() => {
            TableName::qualified(schema.to_string(), name.to_string())
        }
        _ => TableName::simple(table.to_string()),
    }
}

struct SelectedIndex {
    index: PhysicalIndexProvenance,
    prefix_columns: Vec<String>,
    selectivity: f64,
    estimated_rows: f64,
    cost: f64,
}

fn evaluate_index_candidate(
    index: &PhysicalIndexProvenance,
    predicates: &BTreeMap<String, IndexPredicate>,
    model: &CostModel,
    table_key: &str,
    table_stats: Option<&TableStats>,
    rows: f64,
) -> Option<SelectedIndex> {
    if index.key_columns.is_empty() {
        return None;
    }
    let mut prefix_columns = Vec::new();
    let mut selectivity = 1.0f64;
    for column in &index.key_columns {
        let Some(predicate) = predicates.get(&column.to_ascii_lowercase()) else {
            break;
        };
        match predicate {
            IndexPredicate::Equality => {
                let eq = model.equality_selectivity(table_key, column);
                selectivity *= eq;
                prefix_columns.push(column.clone());
            }
            IndexPredicate::Range { lower, upper } => {
                let has_bounds = lower.is_some() || upper.is_some();
                let has_column_stats = table_stats
                    .and_then(|stats| stats.columns.get(column))
                    .is_some();
                let range = if has_bounds && has_column_stats {
                    model.range_selectivity(table_key, column, *lower, *upper)
                } else {
                    0.33
                };
                selectivity *= range;
                prefix_columns.push(column.clone());
                break;
            }
        }
    }
    if prefix_columns.is_empty() {
        return None;
    }
    let selectivity = selectivity.clamp(0.0, 1.0);
    let cost = model.index_scan_cost(rows, selectivity).total();
    let scan_cost = model.scan_cost(rows).total();
    if !(cost < scan_cost) {
        return None;
    }
    let estimated_rows = (rows * selectivity).max(0.0);
    Some(SelectedIndex {
        index: index.clone(),
        prefix_columns,
        selectivity,
        estimated_rows,
        cost,
    })
}

fn attach_index_selection_attrs(
    attrs: &mut BTreeMap<String, Attr>,
    selected: &SelectedIndex,
    candidate_count: usize,
    scan_cost: f64,
    dialect: Dialect,
) {
    put_bool(attrs, "cost.index.selected", true);
    put_str(attrs, "cost.index.name", &selected.index.name);
    put_str(attrs, "cost.index.relation", &selected.index.relation);
    put_str(attrs, "cost.index.method", &selected.index.method);
    put_bool(attrs, "cost.index.unique", selected.index.unique);
    put_bool(attrs, "cost.index.primary", selected.index.primary);
    put_str(attrs, "cost.index.provenance", "physical_enforced");
    put_len(attrs, "cost.index.key_len", selected.index.key_columns.len());
    for (index, column) in selected.index.key_columns.iter().enumerate() {
        put_str(attrs, &format!("cost.index.key.{index}"), column);
    }
    put_len(
        attrs,
        "cost.index.prefix_len",
        selected.prefix_columns.len(),
    );
    for (index, column) in selected.prefix_columns.iter().enumerate() {
        put_str(attrs, &format!("cost.index.prefix.{index}"), column);
    }
    put_len(attrs, "cost.index.candidates", candidate_count);
    put_str(
        attrs,
        "cost.index.selectivity",
        format!("{:.6}", selected.selectivity),
    );
    put_str(
        attrs,
        "cost.index.estimated_cost",
        format!("{:.6}", selected.cost),
    );
    put_str(attrs, "cost.index.scan_cost", format!("{:.6}", scan_cost));
    let estimated_rows = selected
        .estimated_rows
        .round()
        .clamp(0.0, i64::MAX as f64) as i64;
    attrs.insert(
        "cost.index.estimated_rows".to_string(),
        Attr::Int(estimated_rows),
    );
    put_str(attrs, "cost.index.reason", "lowest_cost");
    let pushdown = matches!(dialect, Dialect::Mysql | Dialect::Sqlite);
    put_bool(attrs, "cost.index.pushdown", pushdown);
    if pushdown {
        put_str(
            attrs,
            "cost.index.pushdown_style",
            match dialect {
                Dialect::Mysql => "use_index",
                Dialect::Sqlite => "indexed_by",
                _ => "annotation_only",
            },
        );
    }
}

/// Resolve semantic index-hint provenance for each semantic scan, select the
/// lowest-cost physically enforced index whose leading columns match the
/// query's equality/range predicates, and record deterministic `cost.index.*`
/// provenance.  Logical/unverified indexes never drive selection or SQL
/// pushdown; MySQL/SQLite additionally push the chosen index name into SQL
/// (`USE INDEX` / `INDEXED BY`), PostgreSQL/DuckDB keep the IR annotation.
pub(crate) fn apply_index_selection(
    module: &mut Module,
    context: Option<&RewriteContext<'_>>,
    dialect: Dialect,
) -> Result<(), String> {
    let Some(context) = context else {
        return Ok(());
    };
    let Some(provider) = context.semantic else {
        return Ok(());
    };
    let snapshot = provider
        .active_snapshot()
        .map_err(|error| format!("index selection semantic snapshot: {}", error.message))?;
    let Some(snapshot) = snapshot else {
        return Ok(());
    };
    let scope = semantic_scope_for_context(Some(context), dialect)?;
    let scans = collect_semantic_scans(module)?;
    if scans.is_empty() {
        return Ok(());
    }
    let mut updates: Vec<(usize, BTreeMap<String, Attr>)> = Vec::new();
    for scan in &scans {
        let entity_id = scan
            .object_id
            .strip_prefix("entity:")
            .unwrap_or(scan.object_id.as_str());
        if !snapshot.entities.contains_key(entity_id) {
            continue;
        }
        let hints = dendro_aef::semantic::resolve_entity_index_hints_in_scope_from_provider(
            &snapshot,
            entity_id,
            &scope,
            context.meta,
        )
        .map_err(|error| {
            format!(
                "index hint resolution for entity `{}`: {}",
                entity_id, error.message
            )
        })?;
        if hints.is_empty() {
            continue;
        }
        let mut attrs = BTreeMap::new();
        let hints_json = serde_json::to_string(&hints)
            .map_err(|error| format!("encode index hint provenance: {error}"))?;
        put_str(&mut attrs, "semantic.index_hints", hints_json);
        put_len(&mut attrs, "semantic.index_hint_len", hints.len());

        let scan_op = &module.ops[scan.scan_op_index];
        let table = attr_str(scan_op, "table")
            .unwrap_or(scan.physical_relation.as_str())
            .to_string();
        let scan_value = scan_op.results.first().copied();
        let mut qualifiers: BTreeSet<String> = scan
            .qualifiers
            .iter()
            .map(|qualifier| qualifier.to_ascii_lowercase())
            .collect();
        qualifiers.insert(table.to_ascii_lowercase());
        if let Some((_, bare)) = table.rsplit_once('.') {
            qualifiers.insert(bare.to_ascii_lowercase());
        }
        let mut predicates = BTreeMap::new();
        for op in &module.ops {
            if op.name == "std.filter" && op.operands.len() >= 2 {
                collect_index_predicates(
                    module,
                    op.operands[1],
                    scan_value,
                    &qualifiers,
                    &mut predicates,
                    0,
                );
            }
        }
        if predicates.is_empty() {
            updates.push((scan.scan_op_index, attrs));
            continue;
        }

        let candidates = rewrite_safe_indexes(&hints);
        if candidates.is_empty() {
            updates.push((scan.scan_op_index, attrs));
            continue;
        }
        let table_name = table_name_from_attr(&table);
        let table_stats = context
            .meta
            .stats(&table_name)
            .map_err(|error| format!("index selection statistics for `{table}`: {error}"))?;
        let rows = table_stats
            .as_ref()
            .map(|stats| stats.rows as f64)
            .filter(|rows| *rows > 0.0)
            .or_else(|| {
                let usable = matches!(
                    scan_op.attrs.get("semantic.stats.usable"),
                    Some(Attr::Bool(true))
                );
                let stale = matches!(
                    scan_op.attrs.get("semantic.stats.stale"),
                    Some(Attr::Bool(true))
                );
                (usable && !stale)
                    .then(|| attr_u64(scan_op, "semantic.stats.rows").map(|rows| rows as f64))
                    .flatten()
            })
            .unwrap_or(1000.0);
        let model = if let Some(stats) = &table_stats {
            CostModel::new().with_table(table.clone(), stats.clone())
        } else {
            CostModel::new()
        };
        let scan_cost = model.scan_cost(rows).total();
        let mut best: Option<SelectedIndex> = None;
        for candidate in &candidates {
            let Some(selected) = evaluate_index_candidate(
                candidate,
                &predicates,
                &model,
                &table,
                table_stats.as_ref(),
                rows,
            ) else {
                continue;
            };
            let better = match &best {
                None => true,
                Some(current) => {
                    let ordering = selected.cost.total_cmp(&current.cost);
                    ordering.is_lt()
                        || (ordering.is_eq() && selected.index.name < current.index.name)
                }
            };
            if better {
                best = Some(selected);
            }
        }
        if let Some(selected) = best {
            attach_index_selection_attrs(
                &mut attrs,
                &selected,
                candidates.len(),
                scan_cost,
                dialect,
            );
        }
        updates.push((scan.scan_op_index, attrs));
    }
    for (op_index, attrs) in updates {
        if let Some(op) = module.ops.get_mut(op_index) {
            op.attrs.extend(attrs);
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// 代价感知改写：基于 Entity/View 运行时统计交换 INNER JOIN 左右输入
// ---------------------------------------------------------------------------

struct ScanCostStats {
    usable: bool,
    stale: bool,
    epoch: u64,
    rows: Option<u64>,
}

fn attr_u64(op: &Operation, key: &str) -> Option<u64> {
    match op.attrs.get(key) {
        Some(Attr::Int(value)) if *value >= 0 => Some(*value as u64),
        _ => None,
    }
}

fn scan_cost_stats(op: &Operation) -> Option<ScanCostStats> {
    if op.name != "std.scan" {
        return None;
    }
    let usable = match op.attrs.get("semantic.stats.usable") {
        Some(Attr::Bool(value)) => *value,
        _ => return None,
    };
    let stale = match op.attrs.get("semantic.stats.stale") {
        Some(Attr::Bool(value)) => *value,
        _ => true,
    };
    let epoch = attr_u64(op, "semantic.stats.observability_epoch")?;
    let rows = attr_u64(op, "semantic.stats.rows");
    Some(ScanCostStats {
        usable,
        stale,
        epoch,
        rows,
    })
}

fn nested_loop_cost(left_rows: u64, right_rows: u64) -> u64 {
    left_rows
        .saturating_add(left_rows.saturating_mul(right_rows.max(1)))
}

/// Apply minimal cost-aware rewrites driven by resolved Entity/View
/// observability statistics.
///
/// Safety rules:
/// - only `std.join` with `kind=inner` whose two operands are direct
///   `std.scan` ops are considered;
/// - any wildcard projection disables reordering (relation column order from
///   `*` is observable);
/// - both scans need usable, non-stale, same-epoch row estimates and the right
///   side must be strictly smaller; otherwise the original order is kept;
/// - applied swaps record deterministic `cost.*` provenance attributes.
pub(crate) fn apply_cost_aware_rewrites(module: &mut Module) -> Result<(), String> {
    if module
        .ops
        .iter()
        .any(|op| op.name == "std.project"
            && matches!(op.attrs.get("wildcard"), Some(Attr::Bool(true))))
    {
        return Ok(());
    }
    let mut value_defs: BTreeMap<ValueId, usize> = BTreeMap::new();
    for (index, op) in module.ops.iter().enumerate() {
        for result in &op.results {
            value_defs.insert(*result, index);
        }
    }
    let join_indices: Vec<usize> = module
        .ops
        .iter()
        .enumerate()
        .filter(|(_, op)| {
            op.name == "std.join"
                && matches!(op.attrs.get("kind"), Some(Attr::Str(kind)) if kind == "inner")
                && op.operands.len() == 3
        })
        .map(|(index, _)| index)
        .collect();
    for join_index in join_indices {
        let (left_value, right_value) = {
            let join = &module.ops[join_index];
            (join.operands[0], join.operands[1])
        };
        let Some(&left_index) = value_defs.get(&left_value) else {
            continue;
        };
        let Some(&right_index) = value_defs.get(&right_value) else {
            continue;
        };
        if left_index == right_index {
            continue;
        }
        let Some(left_stats) = scan_cost_stats(&module.ops[left_index]) else {
            continue;
        };
        let Some(right_stats) = scan_cost_stats(&module.ops[right_index]) else {
            continue;
        };
        let decision = decide_inner_join_swap(
            left_stats.usable,
            right_stats.usable,
            left_stats.stale,
            right_stats.stale,
            left_stats.epoch,
            right_stats.epoch,
            left_stats.rows,
            right_stats.rows,
        );
        if !decision.applied {
            continue;
        }
        let (Some(left_rows), Some(right_rows)) = (left_stats.rows, right_stats.rows) else {
            continue;
        };
        let cost_before = nested_loop_cost(left_rows, right_rows);
        let cost_after = nested_loop_cost(right_rows, left_rows);
        let join = &mut module.ops[join_index];
        join.operands[0] = right_value;
        join.operands[1] = left_value;
        put_bool(&mut join.attrs, "cost.rewritten", true);
        put_str(&mut join.attrs, "cost.reason", decision.reason);
        join.attrs.insert(
            "cost.before_left_rows".to_string(),
            Attr::Int(left_rows.min(i64::MAX as u64) as i64),
        );
        join.attrs.insert(
            "cost.before_right_rows".to_string(),
            Attr::Int(right_rows.min(i64::MAX as u64) as i64),
        );
        join.attrs.insert(
            "cost.after_left_rows".to_string(),
            Attr::Int(right_rows.min(i64::MAX as u64) as i64),
        );
        join.attrs.insert(
            "cost.after_right_rows".to_string(),
            Attr::Int(left_rows.min(i64::MAX as u64) as i64),
        );
        join.attrs.insert(
            "cost.nested_loop_before".to_string(),
            Attr::Int(cost_before.min(i64::MAX as u64) as i64),
        );
        join.attrs.insert(
            "cost.nested_loop_after".to_string(),
            Attr::Int(cost_after.min(i64::MAX as u64) as i64),
        );
        if let Some(epoch) = decision.stats_epoch {
            join.attrs.insert(
                "cost.stats_epoch".to_string(),
                Attr::Int(epoch.min(i64::MAX as u64) as i64),
            );
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use dendro_ir::meta::InMemoryCatalog;
    use dendro_aef::semantic::{
        BindingDef, BindingFieldDef, BindingScope, EntityDef, RecordVersioning, SemanticCatalogSnapshot,
        SemanticFieldDef,
    };
    use dendro_semantic::InMemorySemanticProvider;

    fn test_snapshot() -> SemanticCatalogSnapshot {
        let field = |id: &str, ty: &str| SemanticFieldDef {
            id: id.into(),
            name: None,
            labels: BTreeMap::new(),
            aliases: Vec::new(),
            type_name: ty.into(),
            nullable: false,
            writable: false,
            sensitive: false,
            unique: false,
            default: None,
            derived: None,
            constraints: Vec::new(),
            binding: None,
            index_hints: Vec::new(),
            annotations: BTreeMap::new(),
            extension_id: None,
        };
        let mut snapshot = SemanticCatalogSnapshot {
            scope: "default".into(),
            snapshot_id: "snap_test".into(),
            content_hash: "hash".into(),
            ..Default::default()
        };
        snapshot.entities.insert(
            "sales.order".into(),
            EntityDef {
                id: "sales.order".into(),
                label: None,
                labels: BTreeMap::new(),
                versioning: RecordVersioning::Latest,
                extensible: Default::default(),
                keys: Vec::new(),
                fields: vec![field("id", "uuid"), field("order_no", "string(32)")],
                constraints: Vec::new(),
                provenance: Vec::new(),
            },
        );
        let mut fields = BTreeMap::new();
        fields.insert(
            "id".into(),
            BindingFieldDef {
                column: Some("id".into()),
                expr: None,
                json_path: None,
                join: None,
                members: BTreeMap::new(),
            },
        );
        fields.insert(
            "order_no".into(),
            BindingFieldDef {
                column: Some("order_number".into()),
                expr: None,
                json_path: None,
                join: None,
                members: BTreeMap::new(),
            },
        );
        snapshot.bindings.insert(
            "b".into(),
            BindingDef {
                id: "b".into(),
                target: "entity:sales.order".into(),
                scope: BindingScope::default(),
                relation: "orders".into(),
                joins: BTreeMap::new(),
                fields,
                field_groups: Vec::new(),
                write: None,
                annotations: BTreeMap::new(),
                provenance: Vec::new(),
            },
        );
        snapshot
    }

    #[test]
    fn pg_and_mysql_context_lowering_resolve_entities() {
        let meta = InMemoryCatalog::new(true);
        let provider = InMemorySemanticProvider::new(test_snapshot());
        let ctx = RewriteContext::with_semantic(&meta, &provider);

        let (pg_module, pg_root) =
            crate::lowering::pg::lower_pg("SELECT order_no FROM sales_order", Some(ctx), Dialect::Pg)
                .expect("pg semantic resolution");
        dendro_ir::verify(&pg_module).expect("pg verified");
        let pg_sql = crate::emit_ir::emit_sql(&pg_module, pg_root, Dialect::Pg).expect("emit pg");
        assert!(pg_sql.contains("order_number"), "pg: {pg_sql}");
        assert!(pg_sql.contains("FROM orders AS sales_order"), "pg: {pg_sql}");

        let (my_module, my_root) =
            crate::lowering::my::lower_my("SELECT order_no FROM sales_order", Some(ctx), Dialect::Mysql)
                .expect("mysql semantic resolution");
        dendro_ir::verify(&my_module).expect("my verified");
        let my_sql = crate::emit_ir::emit_sql(&my_module, my_root, Dialect::Mysql).expect("emit mysql");
        assert!(my_sql.contains("order_number"), "mysql: {my_sql}");
        assert!(my_sql.contains("FROM orders AS sales_order"), "mysql: {my_sql}");
    }
}

/// Render one compiled semantic row-policy condition as PostgreSQL predicate
/// SQL against the physical binding of `entity_id`.  Used by the explicit RLS
/// deployment DDL projection, never by query lowering.
pub(crate) fn render_semantic_condition_sql(
    snapshot: &dendro_aef::semantic::SemanticCatalogSnapshot,
    entity_id: &str,
    dialect: Dialect,
    expr: &dendro_aef::semantic::SemanticExpr,
) -> Result<String, String> {
    if dialect != Dialect::Pg {
        return Err(format!(
            "semantic RLS condition rendering is supported only for PostgreSQL, got {}",
            dialect.name()
        ));
    }
    let resolved = snapshot
        .resolve_relation(entity_id, dialect)
        .map_err(|error| format!("semantic RLS condition resolution for `{entity_id}`: {error}"))?
        .ok_or_else(|| format!("semantic RLS target `{entity_id}` is not a known entity"))?;
    if resolved.object_kind != SemanticObjectKind::Entity {
        return Err(format!(
            "semantic RLS condition target `{entity_id}` must be an entity, got {:?}",
            resolved.object_kind
        ));
    }
    let physical = physical_relation_string(&resolved.physical_relation);
    let resolution = ResolvedScan {
        table: physical,
        alias: None,
        logical_table: entity_id.to_string(),
        semantic: Some(resolved),
        statistics: None,
    };
    let mut ir = super::channel::IrLowerer::new(dialect, "rls_predicate");
    let mut scan_attrs = BTreeMap::new();
    resolution.write_attrs(&mut scan_attrs);
    let input = ir.standard_plan("std.scan", Vec::new(), scan_attrs, None)?;
    let mut scans = collect_semantic_scans(&ir.module)?;
    let mut scan = scans
        .pop()
        .ok_or_else(|| "semantic RLS condition scan metadata missing".to_string())?;
    scan.bypass_field_access = true;
    scan.field_prefix.clear();
    let mut visiting = BTreeSet::new();
    let value = lower_semantic_expr_value(
        &mut ir.module,
        ir.block,
        &scan,
        input,
        expr.value(),
        &mut visiting,
    )?;
    if !matches!(ir.module.value_type(value), Type::Bool) {
        return Err("semantic RLS condition must lower to a boolean predicate".to_string());
    }
    crate::emit_ir::render_expression_sql(&ir.module, value, dialect)
}
