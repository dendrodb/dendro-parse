//! Logical index hint provenance against physical `MetadataSnapshot`.
//!
//! Semantic `indexHints` are advisory: they never become physical DDL and a
//! logical `unique: true` hint is not a correctness guarantee.  This module
//! resolves each hint through the entity's binding into physical relation
//! columns and reports which validated physical indexes (with provenance)
//! actually back it, plus whether uniqueness is physically enforced.

use std::collections::BTreeMap;

use dendro_ir::channel::Dialect;
use dendro_ir::meta::{IndexMethod, MetadataSnapshot, RelationMetadata};
use dendro_ir::semantic::{
    BindingDef, BindingFieldDef, SemanticCatalogSnapshot, SemanticFieldDef, SemanticIndexHint,
};
use serde::{Deserialize, Serialize};

use crate::error::{SemanticError, SemanticResult};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PhysicalIndexProvenance {
    pub name: String,
    pub relation: String,
    pub method: String,
    pub unique: bool,
    pub primary: bool,
    pub valid: bool,
    pub ready: bool,
    pub key_columns: Vec<String>,
    pub expression_keys: Vec<String>,
    pub predicate: Option<String>,
    pub include_columns: Vec<String>,
    pub origin: Option<String>,
    pub definition: Option<String>,
    pub relation_sources: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IndexHintProvenance {
    pub entity_id: String,
    pub field_id: String,
    pub hint_id: String,
    pub hint_fields: Vec<String>,
    pub declared_unique: bool,
    pub binding_id: Option<String>,
    pub physical_relation: Option<String>,
    pub mapped_columns: Vec<String>,
    pub matched_indexes: Vec<PhysicalIndexProvenance>,
    /// True only when a valid, ready, non-partial physical unique/primary
    /// index enforces exactly the hinted physical columns.
    pub physical_unique_enforced: bool,
    pub issues: Vec<String>,
}

fn method_name(method: &IndexMethod) -> String {
    match method {
        IndexMethod::BTree => "btree".into(),
        IndexMethod::Hash => "hash".into(),
        IndexMethod::Fulltext => "fulltext".into(),
        IndexMethod::Vector => "vector".into(),
        IndexMethod::Gin => "gin".into(),
        IndexMethod::Gist => "gist".into(),
        IndexMethod::Brin => "brin".into(),
        IndexMethod::Spatial => "spatial".into(),
        IndexMethod::Bitmap => "bitmap".into(),
        IndexMethod::Other { raw } => raw.clone(),
        _ => "other".into(),
    }
}

fn relation_display(relation: &dendro_ir::meta::RelationMeta) -> String {
    match &relation.name.schema {
        Some(schema) if !schema.is_empty() => format!("{schema}.{}", relation.name.name),
        _ => relation.name.name.clone(),
    }
}

fn find_relation<'a>(
    metadata: &'a MetadataSnapshot,
    relation: &dendro_ir::meta::TableName,
) -> Option<&'a RelationMetadata> {
    metadata.relations.iter().find(|candidate| {
        if !candidate
            .relation
            .name
            .name
            .eq_ignore_ascii_case(&relation.name)
        {
            return false;
        }
        match (&relation.schema, &candidate.relation.name.schema) {
            (Some(schema), Some(candidate_schema)) => {
                schema.eq_ignore_ascii_case(candidate_schema)
            }
            (Some(_), None) => false,
            (None, _) => true,
        }
    })
}

fn find_entity_field<'a>(
    snapshot: &'a SemanticCatalogSnapshot,
    entity_id: &str,
    reference: &str,
) -> Option<&'a SemanticFieldDef> {
    let field_name = if let Some((kind, rest)) = reference.split_once(':') {
        if kind == "entity" {
            let (owner, field) = rest.split_once('#')?;
            if owner != entity_id {
                return None;
            }
            field
        } else if kind == "extension" {
            let (owner, field) = rest.split_once('#')?;
            let extension = snapshot.extensions.get(owner)?;
            if extension.target != format!("entity:{entity_id}") {
                return None;
            }
            return extension
                .fields
                .iter()
                .find(|field_def| field_def.names().any(|name| name.eq_ignore_ascii_case(field)));
        } else {
            return None;
        }
    } else if let Some((_owner, field)) = reference.rsplit_once('#') {
        field
    } else {
        reference
    };
    snapshot
        .entity_fields(entity_id)
        .into_iter()
        .find(|(field, _)| {
            field
                .names()
                .any(|name| name.eq_ignore_ascii_case(field_name))
        })
        .map(|(field, _)| field)
}

fn binding_mapping<'a>(
    binding: &'a BindingDef,
    field: &SemanticFieldDef,
) -> Option<&'a BindingFieldDef> {
    binding.fields.get(&field.id).or_else(|| {
        binding.fields.iter().find_map(|(name, mapping)| {
            field
                .names()
                .any(|candidate| candidate.eq_ignore_ascii_case(name))
                .then_some(mapping)
        })
    })
}

fn collect_hints<'a>(
    snapshot: &'a SemanticCatalogSnapshot,
    entity_id: &str,
) -> Vec<(&'a SemanticFieldDef, &'a SemanticIndexHint)> {
    let mut out = Vec::new();
    for (field, _) in snapshot.entity_fields(entity_id) {
        for hint in &field.index_hints {
            out.push((field, hint));
        }
    }
    out
}

/// Resolve all semantic index hints on entities/extensions in `snapshot`
/// through `dialect` bindings and the supplied physical metadata snapshot.
pub fn resolve_index_hints(
    snapshot: &SemanticCatalogSnapshot,
    dialect: Dialect,
    metadata: &MetadataSnapshot,
) -> SemanticResult<Vec<IndexHintProvenance>> {
    let mut out = Vec::new();
    for (entity_id, _) in &snapshot.entities {
        let binding = snapshot
            .binding_for_entity(entity_id, dialect)
            .map_err(|error| {
                SemanticError::new(
                    "semantic_index",
                    format!("index hint resolution for entity `{entity_id}`: {}", error.message),
                )
            })?;
        let mut relation_cache: BTreeMap<Option<String>, Option<&RelationMetadata>> = BTreeMap::new();
        for (field, hint) in collect_hints(snapshot, entity_id) {
            let mut issues = Vec::new();
            let mut mapped_columns = Vec::new();
            let mut seen_columns = std::collections::BTreeSet::new();
            for reference in &hint.fields {
                let Some(target_field) = find_entity_field(snapshot, entity_id, reference) else {
                    issues.push(format!("hint field `{reference}` does not resolve on entity `{entity_id}`"));
                    continue;
                };
                let Some(binding) = binding else {
                    issues.push(format!(
                        "entity `{entity_id}` has no binding for dialect {}",
                        dialect.name()
                    ));
                    break;
                };
                let Some(mapping) = binding_mapping(binding, target_field) else {
                    issues.push(format!(
                        "field `{}` is not mapped by binding `{}`",
                        target_field.id, binding.id
                    ));
                    continue;
                };
                if mapping.expr.is_some() || mapping.json_path.is_some() {
                    issues.push(format!(
                        "field `{}` is expression/JSON-path mapped and is not a direct physical column",
                        target_field.id
                    ));
                    continue;
                }
                let Some(column) = mapping.physical_column() else {
                    issues.push(format!(
                        "field `{}` has no physical column in binding `{}`",
                        target_field.id, binding.id
                    ));
                    continue;
                };
                let lower = column.to_ascii_lowercase();
                if seen_columns.insert(lower) {
                    mapped_columns.push(column.to_string());
                }
            }

            let physical_relation = binding.map(|binding| {
                let relation = binding.relation_table_name();
                match &relation.schema {
                    Some(schema) if !schema.is_empty() => format!("{schema}.{}", relation.name),
                    _ => relation.name.clone(),
                }
            });
            let mut matched_indexes = Vec::new();
            let mut physical_unique_enforced = false;
            if let Some(binding) = binding {
                let relation = binding.relation_table_name();
                let cache_key = relation.schema.clone();
                let relation_meta = if let Some(cached) = relation_cache.get(&cache_key) {
                    *cached
                } else {
                    let found = find_relation(metadata, &relation);
                    relation_cache.insert(cache_key, found);
                    found
                };
                match relation_meta {
                    None => issues.push(format!(
                        "physical relation for binding `{}` is absent from metadata",
                        binding.id
                    )),
                    Some(relation_meta) if !mapped_columns.is_empty() && issues.is_empty() => {
                        for index in &relation_meta.indexes {
                            let key_columns: Vec<String> = index
                                .columns
                                .iter()
                                .filter(|column| !column.included)
                                .filter_map(|column| column.column.clone())
                                .collect();
                            let expression_keys: Vec<String> = index
                                .columns
                                .iter()
                                .filter(|column| !column.included)
                                .filter_map(|column| column.expression.clone())
                                .collect();
                            let leading_match = key_columns.len() >= mapped_columns.len()
                                && key_columns
                                    .iter()
                                    .take(mapped_columns.len())
                                    .zip(&mapped_columns)
                                    .all(|(left, right)| left.eq_ignore_ascii_case(right));
                            if !leading_match {
                                continue;
                            }
                            // Provenance gate: file/semantic declarations and
                            // unverified/invalid/partial/expression indexes
                            // never count as physically enforced uniqueness.
                            let exact_unique_enforced = relation_meta
                                .index_provenance(index)
                                .allows_rewrite()
                                && index.unique
                                && index.valid
                                && index.ready
                                && index.predicate.is_none()
                                && expression_keys.is_empty()
                                && key_columns.len() == mapped_columns.len();
                            physical_unique_enforced |= exact_unique_enforced;
                            matched_indexes.push(PhysicalIndexProvenance {
                                name: index.name.clone(),
                                relation: relation_display(&relation_meta.relation),
                                method: method_name(&index.method),
                                unique: index.unique,
                                primary: index.primary,
                                valid: index.valid,
                                ready: index.ready,
                                key_columns,
                                expression_keys,
                                predicate: index.predicate.clone(),
                                include_columns: index.include_columns.clone(),
                                origin: index.origin.clone(),
                                definition: index.definition.clone(),
                                relation_sources: relation_meta.sources.clone(),
                            });
                        }
                        matched_indexes.sort_by(|a, b| a.name.cmp(&b.name));
                        if matched_indexes.is_empty() {
                            issues.push(format!(
                                "no physical index on `{}` has leading columns matching the hinted fields",
                                relation_display(&relation_meta.relation)
                            ));
                        }
                    }
                    Some(_) => {}
                }
            }
            if hint.unique && !physical_unique_enforced && issues.is_empty() {
                issues.push(
                    "declared unique hint is not backed by a valid, ready, non-partial physical unique index on exactly those columns"
                        .to_string(),
                );
            }
            out.push(IndexHintProvenance {
                entity_id: entity_id.clone(),
                field_id: field.id.clone(),
                hint_id: hint.id.clone(),
                hint_fields: hint.fields.clone(),
                declared_unique: hint.unique,
                binding_id: binding.map(|binding| binding.id.clone()),
                physical_relation,
                mapped_columns,
                matched_indexes,
                physical_unique_enforced,
                issues,
            });
        }
    }
    out.sort_by(|a, b| {
        (
            a.entity_id.as_str(),
            a.field_id.as_str(),
            a.hint_id.as_str(),
        )
            .cmp(&(b.entity_id.as_str(), b.field_id.as_str(), b.hint_id.as_str()))
    });
    Ok(out)
}
