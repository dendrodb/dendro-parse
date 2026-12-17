//! Table-name resolution layer for lowering: physical metadata first, then
//! optional semantic provider entity/view fallback.
//!
//! The semantic layer is intentionally an extra provider on
//! [`RewriteContext`], because its storage does not have to be the connected
//! database.  When a table name misses the physical catalog, the resolver
//! asks the semantic provider; a resolved entity/view rewrites the scan to
//! its physical relation and attaches semantic metadata to `std.scan`.  A
//! post-lowering pass maps logical field names to the bound physical columns
//! and records semantic field provenance on `std.field` ops.

use std::collections::BTreeMap;

use dendro_ir::channel::Dialect;
use dendro_ir::meta::TableName;
use dendro_ir::observe::RewriteContext;
use dendro_ir::semantic::{ResolvedSemanticRelation, SemanticObjectKind};
use dendro_ir::{Attr, Module, Operation};

/// Result of resolving one SQL table reference.
#[derive(Debug, Clone)]
pub(crate) struct ResolvedScan {
    pub table: String,
    pub alias: Option<String>,
    pub logical_table: String,
    pub semantic: Option<ResolvedSemanticRelation>,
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
                        dendro_ir::semantic::RecordVersioning::Latest => "latest",
                        dendro_ir::semantic::RecordVersioning::Pinned => "pinned",
                        dendro_ir::semantic::RecordVersioning::Inherit => "inherit",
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
                            dendro_ir::semantic::ResolvedColumnKind::Base => "base",
                            dendro_ir::semantic::ResolvedColumnKind::Extension => "extension",
                            dendro_ir::semantic::ResolvedColumnKind::Derived => "derived",
                            dendro_ir::semantic::ResolvedColumnKind::View => "view",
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
pub(crate) fn resolve_scan(
    context: Option<&RewriteContext<'_>>,
    dialect: Dialect,
    raw_table: &str,
    explicit_alias: Option<&str>,
) -> Result<ResolvedScan, String> {
    if let Some(context) = context {
        if !physical_table_exists(context, raw_table) {
            if let Some(semantic_provider) = context.semantic {
                if let Some(resolved) = semantic_provider
                    .resolve_relation(raw_table, dialect)
                    .map_err(|error| format!("semantic resolution for `{raw_table}`: {error}"))?
                {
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
    })
}

#[derive(Debug, Clone)]
struct SemanticFieldMap {
    names: Vec<String>,
    field_id: String,
    physical: Option<String>,
}

#[derive(Debug, Clone)]
struct SemanticScanMap {
    qualifiers: Vec<String>,
    fields: Vec<SemanticFieldMap>,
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

fn collect_semantic_scans(module: &Module) -> Vec<SemanticScanMap> {
    let mut scans = Vec::new();
    for op in &module.ops {
        if op.name != "std.scan" || attr_str(op, "semantic.object_id").is_none() {
            continue;
        }
        let logical = attr_str(op, "semantic.logical_table").unwrap_or("");
        let mut qualifiers = vec![logical.to_ascii_lowercase()];
        if let Some(alias) = attr_str(op, "alias") {
            qualifiers.push(alias.to_ascii_lowercase());
        }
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
            fields.push(SemanticFieldMap {
                names,
                field_id: field_id.to_string(),
                physical: attr_str(op, &format!("semantic.field.{index}.physical"))
                    .map(str::to_string),
            });
        }
        scans.push(SemanticScanMap { qualifiers, fields });
    }
    scans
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

/// Apply semantic column bindings to all `std.field` operations.  Runs after
/// lowering; no-op when no semantic scans are present.  Derived fields without
/// a physical binding fail closed instead of leaking a logical name as SQL.
pub(crate) fn apply_semantic_field_maps(module: &mut Module) -> Result<(), String> {
    let scans = collect_semantic_scans(module);
    if scans.is_empty() {
        return Ok(());
    }
    for op_index in 0..module.ops.len() {
        let op = &module.ops[op_index];
        if op.name != "std.field" {
            continue;
        }
        let parts = field_parts(op);
        if parts.is_empty() {
            continue;
        }
        let mut replacement: Option<(usize, String, SemanticFieldMap)> = None;
        if parts.len() >= 2 {
            let qualifier = parts[parts.len() - 2].to_ascii_lowercase();
            let matched_scans: Vec<&SemanticScanMap> = scans
                .iter()
                .filter(|scan| scan.qualifiers.iter().any(|q| q == &qualifier))
                .collect();
            if matched_scans.len() == 1 {
                if let Some(field) = matched_scans[0].lookup(parts.last().expect("non-empty parts")) {
                    let Some(physical) = &field.physical else {
                        return Err(format!(
                            "unsupported semantic field `{}` on `{}`: derived/expression binding cannot be emitted by this frontend",
                            field.field_id, parts[parts.len() - 2]
                        ));
                    };
                    replacement = Some((parts.len() - 1, physical.clone(), field.clone()));
                }
            } else if matched_scans.len() > 1 {
                let mut mappings = std::collections::BTreeSet::new();
                let mut chosen: Option<(&SemanticFieldMap, String)> = None;
                for scan in &matched_scans {
                    if let Some(field) = scan.lookup(parts.last().expect("non-empty parts")) {
                        let Some(physical) = &field.physical else {
                            return Err(format!(
                                "unsupported semantic field `{}`: derived/expression binding cannot be emitted by this frontend",
                                field.field_id
                            ));
                        };
                        mappings.insert(physical.clone());
                        if chosen.is_none() {
                            chosen = Some((field, physical.clone()));
                        }
                    }
                }
                if mappings.len() > 1 {
                    return Err(format!(
                        "ambiguous semantic column `{}` maps to multiple physical columns",
                        parts.last().expect("non-empty parts")
                    ));
                }
                if let Some((field, physical)) = chosen {
                    replacement = Some((parts.len() - 1, physical, field.clone()));
                }
            }
        } else {
            let name = &parts[0];
            let mut matches: Vec<&SemanticFieldMap> = Vec::new();
            for scan in &scans {
                if let Some(field) = scan.lookup(name) {
                    matches.push(field);
                }
            }
            if !matches.is_empty() {
                let mut mappings = std::collections::BTreeSet::new();
                for field in &matches {
                    let Some(physical) = &field.physical else {
                        return Err(format!(
                            "unsupported semantic field `{}`: derived/expression binding cannot be emitted by this frontend",
                            field.field_id
                        ));
                    };
                    mappings.insert(physical.clone());
                }
                if mappings.len() > 1 {
                    return Err(format!(
                        "ambiguous semantic column `{name}` maps to multiple physical columns"
                    ));
                }
                let physical = mappings.into_iter().next().expect("non-empty mappings");
                replacement = Some((0, physical, matches[0].clone()));
            }
        }
        if let Some((part_index, physical, field)) = replacement {
            let op = &mut module.ops[op_index];
            let mut parts = field_parts(op);
            parts[part_index] = physical.clone();
            for (index, part) in parts.iter().enumerate() {
                set_str(&mut op.attrs, &format!("part.{index}.value"), part.clone());
            }
            set_str(&mut op.attrs, "name", parts.last().cloned().unwrap_or_default());
            mark_field_attrs(&mut op.attrs, &field, &physical);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use dendro_ir::meta::InMemoryCatalog;
    use dendro_ir::semantic::{
        BindingDef, BindingFieldDef, BindingScope, EntityDef, RecordVersioning, SemanticCatalogSnapshot,
        SemanticFieldDef,
    };
    use dendro_semantic::InMemorySemanticProvider;

    fn test_snapshot() -> SemanticCatalogSnapshot {
        let field = |id: &str, ty: &str| SemanticFieldDef {
            id: id.into(),
            name: None,
            aliases: Vec::new(),
            type_name: ty.into(),
            nullable: false,
            writable: false,
            sensitive: false,
            unique: false,
            default: None,
            derived: None,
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
                versioning: RecordVersioning::Latest,
                extensible: Default::default(),
                keys: Vec::new(),
                fields: vec![field("id", "uuid"), field("order_no", "string(32)")],
                provenance: Vec::new(),
            },
        );
        let mut fields = BTreeMap::new();
        fields.insert(
            "id".into(),
            BindingFieldDef {
                column: Some("id".into()),
                expr: None,
            },
        );
        fields.insert(
            "order_no".into(),
            BindingFieldDef {
                column: Some("order_number".into()),
                expr: None,
            },
        );
        snapshot.bindings.insert(
            "b".into(),
            BindingDef {
                id: "b".into(),
                target: "entity:sales.order".into(),
                scope: BindingScope::default(),
                relation: "orders".into(),
                fields,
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
