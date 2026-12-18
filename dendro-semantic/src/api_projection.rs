//! Explicit neutral API / OpenAPI 3.1 and declarative UI metadata projection.
//!
//! Projections are pure functions of an immutable compiled semantic snapshot:
//! they contain only semantic metadata (no physical bindings/relations/columns,
//! no raw SQL, no gateway/wire behavior) and never run as a side effect of
//! compile/load/activate/sync.  Callers invoke [`build_api_projection`]
//! explicitly and render JSON documents with the deterministic renderers.

use std::collections::{BTreeMap, BTreeSet};

use dendro_aef::api_projection::*;
use dendro_aef::search::SearchIndexDef;
use dendro_aef::semantic::*;
use serde_json::{json, Map, Value as Json};
use sha2::{Digest, Sha256};

use crate::error::{SemanticError, SemanticResult};

fn api_err(message: impl Into<String>) -> SemanticError {
    SemanticError::new("semantic_api_projection", message)
}

/// Canonical SHA-256 hash over the projection with `projection_id` and
/// `projection_hash` cleared.
pub fn api_projection_hash(projection: &ApiProjection) -> String {
    let mut canonical = projection.clone();
    canonical.projection_id.clear();
    canonical.projection_hash.clear();
    let json = serde_json::to_vec(&canonical).unwrap_or_default();
    let digest = Sha256::digest(&json);
    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn sanitize_identifier(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.trim().chars() {
        if ch.is_ascii_alphanumeric() || ch == '_' {
            out.push(ch);
        } else {
            out.push('_');
        }
    }
    let out = out.trim_matches('_').to_string();
    if out.is_empty() {
        "unnamed".to_string()
    } else if out.chars().next().is_some_and(|ch| ch.is_ascii_digit()) {
        format!("_{out}")
    } else {
        out
    }
}

fn resource_schema_name(kind: ApiResourceKind, id: &str) -> String {
    let prefix = match kind {
        ApiResourceKind::Entity => "Entity",
        ApiResourceKind::View => "View",
    };
    format!("{prefix}_{}", sanitize_identifier(id))
}

fn resource_operation_id(kind: ApiResourceKind, id: &str) -> String {
    format!("list_{}_{}", kind.as_str(), sanitize_identifier(id))
}

fn type_schema_name(id: &str) -> String {
    format!("Type_{}", sanitize_identifier(id))
}

fn validate_route_prefix(prefix: &str) -> SemanticResult<String> {
    let trimmed = prefix.trim();
    if trimmed.is_empty() {
        return Err(api_err("API projection route_prefix must be non-empty"));
    }
    if !trimmed.starts_with('/') {
        return Err(api_err(format!(
            "API projection route_prefix `{prefix}` must start with `/`"
        )));
    }
    if trimmed.contains("//") || trimmed.contains("..") || trimmed.contains('?') || trimmed.contains('#') {
        return Err(api_err(format!(
            "API projection route_prefix `{prefix}` contains an unsupported path sequence"
        )));
    }
    if !trimmed.chars().all(|ch| {
        ch.is_ascii_alphanumeric() || matches!(ch, '/' | '_' | '-' | '.')
    }) {
        return Err(api_err(format!(
            "API projection route_prefix `{prefix}` contains unsupported characters"
        )));
    }
    let normalized = if trimmed == "/" {
        String::new()
    } else {
        trimmed.trim_end_matches('/').to_string()
    };
    Ok(normalized)
}

fn resource_route(prefix: &str, kind: ApiResourceKind, id: &str) -> String {
    match kind {
        ApiResourceKind::Entity => format!("{prefix}/entities/{id}"),
        ApiResourceKind::View => format!("{prefix}/views/{id}"),
    }
}

fn root_entity_id(snapshot: &SemanticCatalogSnapshot, target: &str) -> Option<String> {
    if let Some(entity_id) = target.strip_prefix("entity:") {
        return snapshot
            .entities
            .contains_key(entity_id)
            .then(|| entity_id.to_string());
    }
    if let Some(aggregate_id) = target.strip_prefix("aggregate:") {
        let aggregate = snapshot.aggregates.get(aggregate_id)?;
        let root = aggregate.root.strip_prefix("entity:").unwrap_or(&aggregate.root);
        return snapshot
            .entities
            .contains_key(root)
            .then(|| root.to_string());
    }
    None
}

fn field_is_deprecated(
    snapshot: &SemanticCatalogSnapshot,
    field: &SemanticFieldDef,
) -> bool {
    field
        .extension_id
        .as_deref()
        .and_then(|extension_id| snapshot.extensions.get(extension_id))
        .is_some_and(|extension| extension.is_field_deprecated(&field.id))
}

fn split_type_signature(type_name: &str) -> (&str, Option<&str>) {
    let trimmed = type_name.trim();
    if let Some(open) = trimmed.find('(') {
        if let Some(inner) = trimmed[open + 1..].strip_suffix(')') {
            return (trimmed[..open].trim(), Some(inner.trim()));
        }
    }
    (trimmed, None)
}

fn dictionary_enum_values(dictionary: &DictionaryDef) -> Vec<String> {
    let mut items: Vec<&DictionaryItemDef> =
        dictionary.items.iter().filter(|item| item.enabled).collect();
    items.sort_by(|left, right| {
        (left.sort_order, left.code.as_str()).cmp(&(right.sort_order, right.code.as_str()))
    });
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    for item in items {
        if seen.insert(item.code.clone()) {
            out.push(item.code.clone());
        }
    }
    out
}

fn build_value_schema(
    snapshot: &SemanticCatalogSnapshot,
    type_name: &str,
    depth: usize,
) -> SemanticResult<ApiValueSchema> {
    if depth > 32 {
        return Err(api_err(
            "API projection type nesting exceeds 32 levels",
        ));
    }
    let trimmed = type_name.trim();
    if trimmed.is_empty() {
        return Err(api_err("field type must be non-empty"));
    }
    if let Some(dictionary_id) = trimmed.strip_prefix("dictionary:") {
        let dictionary = snapshot.dictionaries.get(dictionary_id).ok_or_else(|| {
            api_err(format!(
                "type `{trimmed}` references unknown dictionary `{dictionary_id}`"
            ))
        })?;
        return Ok(ApiValueSchema {
            kind: ApiSchemaKind::String,
            dictionary_id: Some(dictionary.id.clone()),
            enum_values: dictionary_enum_values(dictionary),
            ..ApiValueSchema::default()
        });
    }
    let type_id = trimmed.strip_prefix("type:").unwrap_or(trimmed);
    if let Some(type_def) = snapshot.types.get(type_id) {
        return match type_def.form {
            SemanticTypeForm::Struct => Ok(ApiValueSchema {
                kind: ApiSchemaKind::Object,
                type_ref: Some(type_def.id.clone()),
                properties: type_def
                    .fields
                    .iter()
                    .map(|field| {
                        Ok((
                            field.id.clone(),
                            build_value_schema(snapshot, &field.type_name, depth + 1)?,
                        ))
                    })
                    .collect::<SemanticResult<BTreeMap<_, _>>>()?,
                required: type_def
                    .fields
                    .iter()
                    .filter(|field| !field.nullable)
                    .map(|field| field.id.clone())
                    .collect(),
                ..ApiValueSchema::default()
            }),
            SemanticTypeForm::Enum => Ok(ApiValueSchema {
                kind: ApiSchemaKind::String,
                type_ref: Some(type_def.id.clone()),
                enum_values: type_def.variants.clone(),
                ..ApiValueSchema::default()
            }),
            SemanticTypeForm::Scalar => Ok(ApiValueSchema {
                kind: ApiSchemaKind::Unknown,
                type_ref: Some(type_def.id.clone()),
                ..ApiValueSchema::default()
            }),
        };
    }
    let (base_raw, args) = split_type_signature(trimmed);
    let base = base_raw.to_ascii_lowercase();
    let mut schema = ApiValueSchema::default();
    match base.as_str() {
        "enum" => {
            let inner = args.ok_or_else(|| api_err(format!("type `{trimmed}` requires values")))?;
            schema.kind = ApiSchemaKind::String;
            schema.enum_values = inner
                .split(',')
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .map(str::to_string)
                .collect();
        }
        "bool" | "boolean" => schema.kind = ApiSchemaKind::Boolean,
        "int" | "integer" | "tinyint" | "smallint" | "mediumint" => {
            schema.kind = ApiSchemaKind::Integer;
            schema.format = Some("int32".to_string());
        }
        "bigint" | "serial" | "bigserial" | "smallserial" => {
            schema.kind = ApiSchemaKind::Integer;
            schema.format = Some("int64".to_string());
        }
        "decimal" | "numeric" | "number" => {
            schema.kind = ApiSchemaKind::Number;
            schema.format = Some("decimal".to_string());
        }
        "float" | "real" => {
            schema.kind = ApiSchemaKind::Number;
            schema.format = Some("float".to_string());
        }
        "double" => {
            schema.kind = ApiSchemaKind::Number;
            schema.format = Some("double".to_string());
        }
        "text" | "clob" => {
            schema.kind = ApiSchemaKind::String;
        }
        "string" | "varchar" | "nvarchar" | "char" | "nchar" => {
            schema.kind = ApiSchemaKind::String;
            if let Some(inner) = args {
                if !inner.is_empty() {
                    schema.max_length = Some(
                        inner
                            .parse::<u64>()
                            .map_err(|_| api_err(format!("type `{trimmed}` has invalid length")))?,
                    );
                }
            }
        }
        "uuid" => {
            schema.kind = ApiSchemaKind::String;
            schema.format = Some("uuid".to_string());
        }
        "date" => {
            schema.kind = ApiSchemaKind::String;
            schema.format = Some("date".to_string());
        }
        "time" => {
            schema.kind = ApiSchemaKind::String;
            schema.format = Some("time".to_string());
        }
        "timestamp" | "timestamptz" | "datetime" => {
            schema.kind = ApiSchemaKind::String;
            schema.format = Some("date-time".to_string());
        }
        "binary" | "bytea" | "blob" | "varbinary" => {
            schema.kind = ApiSchemaKind::String;
            schema.format = Some("byte".to_string());
            if let Some(inner) = args {
                if !inner.is_empty() {
                    schema.max_length = Some(
                        inner
                            .parse::<u64>()
                            .map_err(|_| api_err(format!("type `{trimmed}` has invalid length")))?,
                    );
                }
            }
        }
        "json" | "jsonb" => schema.kind = ApiSchemaKind::Json,
        _ => {
            return Err(api_err(format!(
                "API projection cannot map logical type `{type_name}`"
            )))
        }
    }
    Ok(schema)
}

fn policy_applies_to_read(policy: &ApiPolicyProjection) -> bool {
    policy.actions.is_empty()
        || policy
            .actions
            .iter()
            .any(|action| action.eq_ignore_ascii_case("read"))
}

fn policy_matches_field(policy: &ApiPolicyProjection, names: &[String]) -> bool {
    if policy.fields.is_empty() {
        return true;
    }
    policy.fields.iter().any(|reference| {
        let field = reference
            .rsplit_once('#')
            .map(|(_, field)| field)
            .unwrap_or(reference);
        names
            .iter()
            .any(|candidate| candidate.eq_ignore_ascii_case(field))
    })
}

fn field_access_for(
    policies: &[ApiPolicyProjection],
    names: &[String],
) -> ApiFieldAccessProjection {
    let mut access = ApiFieldAccessProjection::default();
    for policy in policies {
        if !policy_applies_to_read(policy) {
            continue;
        }
        if policy.fields.is_empty() && policy.condition.is_some() {
            // Condition-only policies are row policies, not field policies.
            continue;
        }
        if !policy_matches_field(policy, names) {
            continue;
        }
        if !access.policy_ids.iter().any(|id| id == &policy.id) {
            access.policy_ids.push(policy.id.clone());
        }
        match policy.effect {
            PolicyEffect::Allow => {
                if !access.allow_policy_ids.iter().any(|id| id == &policy.id) {
                    access.allow_policy_ids.push(policy.id.clone());
                }
                if let Some(mask) = &policy.mask {
                    access.masks.push(ApiMaskPolicyProjection {
                        policy_id: policy.id.clone(),
                        roles: policy.roles.clone(),
                        mask: mask.clone(),
                    });
                }
            }
            PolicyEffect::Deny => {
                if !access.deny_policy_ids.iter().any(|id| id == &policy.id) {
                    access.deny_policy_ids.push(policy.id.clone());
                }
            }
        }
    }
    access
}

struct FieldProjectionInput<'a> {
    snapshot: &'a SemanticCatalogSnapshot,
    field: &'a SemanticFieldDef,
    exposed_name: &'a str,
    locale: &'a str,
    policies: &'a [ApiPolicyProjection],
    field_group_id: Option<String>,
    force_read_only: bool,
}

fn build_field_projection(input: FieldProjectionInput<'_>) -> SemanticResult<ApiFieldProjection> {
    let FieldProjectionInput {
        snapshot,
        field,
        exposed_name,
        locale,
        policies,
        field_group_id,
        force_read_only,
    } = input;
    let mut schema = build_value_schema(snapshot, &field.type_name, 0)?;
    for constraint in &field.constraints {
        if let FieldConstraint::Enum { values } = constraint {
            if !values.is_empty() {
                schema.enum_values = values.clone();
            }
        }
    }
    schema.nullable = field.nullable;
    let derived = field.derived.is_some();
    let writable = !force_read_only && field.writable && !derived;
    let mut names = vec![field.id.clone(), exposed_name.to_string()];
    if field.exposed_name() != exposed_name {
        names.push(field.exposed_name().to_string());
    }
    names.extend(field.aliases.iter().cloned());
    names.sort();
    names.dedup();
    let access = field_access_for(policies, &names);
    Ok(ApiFieldProjection {
        field_id: field.id.clone(),
        name: exposed_name.to_string(),
        title: field.localized_label(locale),
        labels: field.labels.clone(),
        aliases: field.aliases.clone(),
        type_name: field.type_name.clone(),
        schema,
        nullable: field.nullable,
        writable,
        read_only: !writable,
        required: !field.nullable,
        sensitive: field.sensitive,
        deprecated: field_is_deprecated(snapshot, field),
        derived,
        extension_id: field.extension_id.clone(),
        field_group_id,
        constraints: field.constraints.clone(),
        annotations: field.annotations.clone(),
        access,
    })
}

fn collect_resource_groups(
    snapshot: &SemanticCatalogSnapshot,
    extension_targets: &[String],
    exposed_field_ids: &BTreeSet<String>,
) -> (Vec<ApiFieldGroupProjection>, BTreeMap<String, String>) {
    let mut groups = Vec::new();
    let mut field_groups = BTreeMap::new();
    for extension in snapshot.extensions.values() {
        if extension.is_tombstoned() || !extension_targets.iter().any(|t| t == &extension.target) {
            continue;
        }
        for group in &extension.field_groups {
            let fields: Vec<String> = group
                .fields
                .iter()
                .filter(|field| exposed_field_ids.contains(&field.to_ascii_lowercase()))
                .cloned()
                .collect();
            if fields.is_empty() {
                continue;
            }
            for field in &fields {
                field_groups
                    .entry(field.to_ascii_lowercase())
                    .or_insert_with(|| group.id.clone());
            }
            groups.push(ApiFieldGroupProjection {
                id: group.id.clone(),
                extension_id: Some(extension.id.clone()),
                fields,
            });
        }
    }
    groups.sort_by(|left, right| {
        (left.extension_id.as_deref().unwrap_or(""), left.id.as_str())
            .cmp(&(right.extension_id.as_deref().unwrap_or(""), right.id.as_str()))
    });
    (groups, field_groups)
}

fn collect_resource_policies(
    snapshot: &SemanticCatalogSnapshot,
    resources: &BTreeSet<String>,
) -> Vec<ApiPolicyProjection> {
    let mut policies: Vec<ApiPolicyProjection> = snapshot
        .policies
        .values()
        .filter(|policy| resources.contains(&policy.resource))
        .map(|policy| ApiPolicyProjection {
            id: policy.id.clone(),
            resource: policy.resource.clone(),
            fields: policy.fields.clone(),
            actions: policy.actions.clone(),
            effect: policy.effect,
            roles: policy.roles.clone(),
            condition: policy.condition.clone(),
            mask: policy.mask.clone(),
            lane: policy.lane,
        })
        .collect();
    policies.sort_by(|left, right| left.id.cmp(&right.id));
    policies
}

fn entity_policy_resources(snapshot: &SemanticCatalogSnapshot, entity_id: &str) -> BTreeSet<String> {
    let entity_ref = format!("entity:{entity_id}");
    let mut resources = BTreeSet::new();
    resources.insert(entity_ref.clone());
    for aggregate in snapshot.aggregates.values() {
        if aggregate.root == entity_ref {
            resources.insert(aggregate.aggregate_ref());
        }
    }
    resources
}

fn view_policy_resources(snapshot: &SemanticCatalogSnapshot, view: &ViewDef) -> BTreeSet<String> {
    let mut resources = BTreeSet::new();
    resources.insert(view.view_ref());
    if let Some(root) = root_entity_id(snapshot, &view.target) {
        resources.extend(entity_policy_resources(snapshot, &root));
    }
    if view.target.starts_with("aggregate:") {
        resources.insert(view.target.clone());
    }
    resources
}

fn search_indexes_for_target(
    snapshot: &SemanticCatalogSnapshot,
    target: &str,
) -> Vec<SearchIndexDef> {
    snapshot
        .search_indexes_for_target(target)
        .into_iter()
        .cloned()
        .collect()
}

fn query_capabilities(
    search_indexes: &[ApiSearchIndexProjection],
    has_collections: bool,
) -> ApiQueryCapabilities {
    let search_index_ids: Vec<String> = search_indexes.iter().map(|index| index.id.clone()).collect();
    let mut parameters = vec![
        "$filter".to_string(),
        "$select".to_string(),
        "$orderby".to_string(),
        "$top".to_string(),
        "$skip".to_string(),
        "$skiptoken".to_string(),
        "$count".to_string(),
    ];
    if !search_index_ids.is_empty() {
        parameters.insert(1, "$search".to_string());
    }
    if has_collections {
        parameters.push("$expand".to_string());
    }
    ApiQueryCapabilities {
        odata: true,
        filter: true,
        search: !search_index_ids.is_empty(),
        select: true,
        expand: has_collections,
        orderby: true,
        top: true,
        skip: true,
        skiptoken: true,
        count: true,
        search_index_ids,
        supported_parameters: parameters,
    }
}

struct EntityResourceInput<'a> {
    snapshot: &'a SemanticCatalogSnapshot,
    entity: &'a EntityDef,
    locale: &'a str,
    route_prefix: &'a str,
}

fn build_entity_resource(input: EntityResourceInput<'_>) -> SemanticResult<ApiResourceProjection> {
    let EntityResourceInput {
        snapshot,
        entity,
        locale,
        route_prefix,
    } = input;
    let object_id = entity.entity_ref();
    let policies = collect_resource_policies(snapshot, &entity_policy_resources(snapshot, &entity.id));
    let fields_with_kinds = snapshot.entity_fields(&entity.id);
    let mut field_defs: Vec<&SemanticFieldDef> = fields_with_kinds
        .iter()
        .map(|(field, _)| *field)
        .collect();
    field_defs.sort_by(|left, right| left.id.cmp(&right.id));
    let exposed_ids: BTreeSet<String> = field_defs.iter().map(|field| field.id.to_ascii_lowercase()).collect();
    let (groups, group_map) = collect_resource_groups(
        snapshot,
        &[object_id.clone()],
        &exposed_ids,
    );
    let mut fields = Vec::with_capacity(field_defs.len());
    let mut seen_names = BTreeSet::new();
    for field in &field_defs {
        let name = field.exposed_name().to_string();
        if !seen_names.insert(name.to_ascii_lowercase()) {
            return Err(api_err(format!(
                "entity `{}` exposes duplicate API field name `{name}`",
                entity.id
            )));
        }
        fields.push(build_field_projection(FieldProjectionInput {
            snapshot,
            field,
            exposed_name: &name,
            locale,
            policies: &policies,
            field_group_id: group_map.get(&field.id.to_ascii_lowercase()).cloned(),
            force_read_only: false,
        })?);
    }
    let key_fields = entity
        .keys
        .iter()
        .find(|key| key.primary)
        .map(|key| key.fields.clone())
        .unwrap_or_default();
    let search_indexes: Vec<ApiSearchIndexProjection> = search_indexes_for_target(snapshot, &object_id)
        .into_iter()
        .map(|index| ApiSearchIndexProjection {
            id: index.id,
            target: index.target,
            fields: index.fields,
            lane: index.lane,
            provider: index.provider,
            language: index.language,
        })
        .collect();
    let writable = fields.iter().any(|field| field.writable);
    Ok(ApiResourceProjection {
        object_id: object_id.clone(),
        kind: ApiResourceKind::Entity,
        id: entity.id.clone(),
        schema_name: resource_schema_name(ApiResourceKind::Entity, &entity.id),
        operation_id: resource_operation_id(ApiResourceKind::Entity, &entity.id),
        route: resource_route(route_prefix, ApiResourceKind::Entity, &entity.id),
        title: entity.localized_label(locale),
        labels: entity.labels.clone(),
        versioning: entity.versioning,
        fields,
        key_fields,
        collections: Vec::new(),
        field_groups: groups,
        policies,
        query: query_capabilities(&search_indexes, false),
        writable,
    })
}

struct CollectionDef {
    name: String,
    member_entity_id: String,
}

fn collect_collection_defs(
    snapshot: &SemanticCatalogSnapshot,
    view: &ViewDef,
) -> SemanticResult<BTreeMap<String, CollectionDef>> {
    let mut defs = BTreeMap::new();
    let Some(aggregate_id) = view.target.strip_prefix("aggregate:") else {
        return Ok(defs);
    };
    let aggregate = snapshot.aggregates.get(aggregate_id).ok_or_else(|| {
        api_err(format!(
            "view `{}` targets unknown aggregate `{aggregate_id}`",
            view.id
        ))
    })?;
    let mut members = aggregate.members.clone();
    for extension in snapshot.extensions.values() {
        if extension.is_tombstoned() || extension.target != aggregate.aggregate_ref() {
            continue;
        }
        members.extend(extension.members.clone());
    }
    for member in members {
        let Some(collection) = member.collection.clone() else {
            continue;
        };
        let entity_id = member
            .entity
            .strip_prefix("entity:")
            .unwrap_or(&member.entity)
            .to_string();
        if !snapshot.entities.contains_key(&entity_id) {
            return Err(api_err(format!(
                "view `{}` collection `{collection}` references unknown entity `{entity_id}`",
                view.id
            )));
        }
        defs.insert(
            collection.to_ascii_lowercase(),
            CollectionDef {
                name: collection,
                member_entity_id: entity_id,
            },
        );
    }
    Ok(defs)
}

fn resolve_view_collection_path<'a>(
    path: &str,
    defs: &'a BTreeMap<String, CollectionDef>,
) -> Option<(&'a CollectionDef, String)> {
    let trimmed = path.trim();
    if trimmed.starts_with("entity:")
        || trimmed.starts_with("extension:")
        || trimmed.starts_with("view:")
    {
        return None;
    }
    let (collection, field) = trimmed.split_once('.')?;
    let def = defs.get(&collection.to_ascii_lowercase())?;
    Some((def, field.to_string()))
}

fn collection_field_excluded(view: &ViewDef, collection: &str, field: &SemanticFieldDef) -> bool {
    view.exclude.iter().any(|excluded| {
        let trimmed = excluded.trim();
        if trimmed == "*" {
            return false;
        }
        if let Some((excluded_collection, excluded_field)) = trimmed.split_once('.') {
            if excluded_collection.eq_ignore_ascii_case(collection) {
                return excluded_field == "*"
                    || excluded_field.eq_ignore_ascii_case(&field.id)
                    || field
                        .names()
                        .any(|name| name.eq_ignore_ascii_case(excluded_field));
            }
        }
        false
    })
}

fn resolve_root_field<'a>(
    entity_fields: &'a [&'a SemanticFieldDef],
    path: &str,
) -> Option<&'a SemanticFieldDef> {
    let trimmed = path.trim();
    if trimmed.is_empty() {
        return None;
    }
    let candidate = trimmed
        .rsplit_once('#')
        .map(|(_, field)| field)
        .unwrap_or(trimmed);
    entity_fields
        .iter()
        .copied()
        .find(|field| field.names().any(|name| name.eq_ignore_ascii_case(candidate)))
}

fn root_field_excluded(view: &ViewDef, field: &SemanticFieldDef, output_name: &str) -> bool {
    view.exclude.iter().any(|excluded| {
        let trimmed = excluded.trim();
        if trimmed == "*" {
            return true;
        }
        if trimmed.is_empty() {
            return false;
        }
        if let Some((collection, _)) = trimmed.split_once('.') {
            // Collection exclusions are handled during collection expansion
            // unless the prefix resolves to a root field id/name.
            if !field.names().any(|name| name.eq_ignore_ascii_case(collection))
                && !output_name.eq_ignore_ascii_case(collection)
            {
                return false;
            }
            let tail = trimmed.rsplit('.').next().unwrap_or(trimmed);
            return tail == "*"
                || field.names().any(|name| name.eq_ignore_ascii_case(tail))
                || output_name.eq_ignore_ascii_case(tail);
        }
        let candidate = trimmed
            .rsplit_once('#')
            .map(|(_, field)| field)
            .unwrap_or(trimmed);
        field
            .names()
            .any(|name| name.eq_ignore_ascii_case(candidate))
            || output_name.eq_ignore_ascii_case(candidate)
    })
}

struct ViewResourceInput<'a> {
    snapshot: &'a SemanticCatalogSnapshot,
    view: &'a ViewDef,
    locale: &'a str,
    route_prefix: &'a str,
}

fn build_view_resource(input: ViewResourceInput<'_>) -> SemanticResult<ApiResourceProjection> {
    let ViewResourceInput {
        snapshot,
        view,
        locale,
        route_prefix,
    } = input;
    let object_id = view.view_ref();
    let root_id = root_entity_id(snapshot, &view.target).ok_or_else(|| {
        api_err(format!(
            "view `{}` target `{}` does not resolve to an entity",
            view.id, view.target
        ))
    })?;
    let root_entity = snapshot.entities.get(&root_id).ok_or_else(|| {
        api_err(format!(
            "view `{}` target entity `{root_id}` does not exist",
            view.id
        ))
    })?;
    let target_fields_all = snapshot.entity_fields(&root_id);
    let target_field_defs: Vec<&SemanticFieldDef> = target_fields_all
        .iter()
        .map(|(field, _)| *field)
        .collect();
    let collection_defs = collect_collection_defs(snapshot, view)?;

    // Determine root fields and aliases from view.select.
    let has_star = view.select.is_empty()
        || view
            .select
            .iter()
            .any(|item| item.path.trim() == "*");
    let mut alias_by_field: BTreeMap<String, String> = BTreeMap::new();
    let mut selected_fields: Vec<&SemanticFieldDef> = Vec::new();
    if has_star {
        selected_fields.extend(target_field_defs.iter().copied());
    }
    for item in &view.select {
        let path = item.path.trim();
        if path == "*" || resolve_view_collection_path(path, &collection_defs).is_some() {
            continue;
        }
        let field = resolve_root_field(&target_field_defs, path).ok_or_else(|| {
            api_err(format!(
                "view `{}` select field `{path}` does not resolve on target `{}`",
                view.id, view.target
            ))
        })?;
        if !has_star && !selected_fields.iter().any(|existing| existing.id == field.id) {
            selected_fields.push(field);
        }
        if let Some(alias) = &item.alias {
            alias_by_field.insert(field.id.clone(), alias.clone());
        }
    }
    // View-owned fields and extensions targeting the view are appended as
    // read-only derived fields.
    let mut derived_fields: Vec<&SemanticFieldDef> = view.fields.iter().collect();
    for extension in snapshot.extensions.values() {
        if extension.is_tombstoned() || extension.target != object_id {
            continue;
        }
        for field in &extension.fields {
            if !derived_fields.iter().any(|existing| existing.id == field.id) {
                derived_fields.push(field);
            }
        }
    }
    let mut root_field_entries: Vec<(&SemanticFieldDef, String, &'static str)> = Vec::new();
    for field in selected_fields {
        let output_name = alias_by_field
            .get(&field.id)
            .cloned()
            .unwrap_or_else(|| field.exposed_name().to_string());
        if root_field_excluded(view, field, &output_name) {
            continue;
        }
        root_field_entries.push((field, output_name, "root"));
    }
    for field in derived_fields {
        let output_name = field.exposed_name().to_string();
        if root_field_excluded(view, field, &output_name) {
            continue;
        }
        root_field_entries.push((field, output_name, "derived"));
    }

    let policies = collect_resource_policies(snapshot, &view_policy_resources(snapshot, view));
    let exposed_ids: BTreeSet<String> = root_field_entries
        .iter()
        .map(|(field, _, _)| field.id.to_ascii_lowercase())
        .collect();
    let extension_targets = vec![format!("entity:{root_id}"), object_id.clone()];
    let (groups, group_map) = collect_resource_groups(snapshot, &extension_targets, &exposed_ids);

    let mut fields = Vec::with_capacity(root_field_entries.len());
    let mut used_names = BTreeSet::new();
    for (field, output_name, _kind) in &root_field_entries {
        if !used_names.insert(output_name.to_ascii_lowercase()) {
            return Err(api_err(format!(
                "view `{}` exposes duplicate API field name `{output_name}`",
                view.id
            )));
        }
        fields.push(build_field_projection(FieldProjectionInput {
            snapshot,
            field,
            exposed_name: output_name,
            locale,
            policies: &policies,
            field_group_id: group_map.get(&field.id.to_ascii_lowercase()).cloned(),
            force_read_only: true,
        })?);
    }

    // Expand exposed collections selected by the view into flat output fields.
    let mut collections: Vec<ApiCollectionProjection> = Vec::new();
    for item in &view.select {
        let path = item.path.trim();
        let Some((collection_def, field_part)) =
            resolve_view_collection_path(path, &collection_defs)
        else {
            continue;
        };
        let member_id = collection_def.member_entity_id.clone();
        let member_fields_all = snapshot.entity_fields(&member_id);
        let member_fields: Vec<&SemanticFieldDef> = member_fields_all
            .iter()
            .map(|(field, _)| *field)
            .collect();
        let mut new_fields: Vec<(&SemanticFieldDef, String)> = Vec::new();
        if field_part == "*" {
            for field in &member_fields {
                if collection_field_excluded(view, &collection_def.name, field) {
                    continue;
                }
                let output_name = match &item.alias {
                    Some(prefix) => format!("{prefix}_{}", field.exposed_name()),
                    None => field.exposed_name().to_string(),
                };
                new_fields.push((field, output_name));
            }
        } else {
            let field = member_fields
                .iter()
                .copied()
                .find(|field| {
                    field.id.eq_ignore_ascii_case(&field_part)
                        || field
                            .names()
                            .any(|name| name.eq_ignore_ascii_case(&field_part))
                })
                .ok_or_else(|| {
                    api_err(format!(
                        "view `{}` selects unknown field `{field_part}` on collection `{}`",
                        view.id, collection_def.name
                    ))
                })?;
            if !collection_field_excluded(view, &collection_def.name, field) {
                let output_name = item
                    .alias
                    .clone()
                    .unwrap_or_else(|| field.exposed_name().to_string());
                new_fields.push((field, output_name));
            }
        }
        if new_fields.is_empty() {
            continue;
        }
        let collection_index = if let Some(index) = collections
            .iter()
            .position(|existing| existing.name.eq_ignore_ascii_case(&collection_def.name))
        {
            index
        } else {
            collections.push(ApiCollectionProjection {
                name: collection_def.name.clone(),
                member_entity: format!("entity:{member_id}"),
                alias: item.alias.clone(),
                fields: Vec::new(),
            });
            collections.len() - 1
        };
        for (field, output_name) in new_fields {
            if !used_names.insert(output_name.to_ascii_lowercase()) {
                return Err(api_err(format!(
                    "view `{}` exposes duplicate API output name `{output_name}`",
                    view.id
                )));
            }
            let projected = build_field_projection(FieldProjectionInput {
                snapshot,
                field,
                exposed_name: &output_name,
                locale,
                policies: &policies,
                field_group_id: group_map.get(&field.id.to_ascii_lowercase()).cloned(),
                force_read_only: true,
            })?;
            collections[collection_index]
                .fields
                .push(ApiCollectionFieldProjection {
                    field_id: format!("{}.{}", collection_def.name, field.id),
                    member_field_id: field.id.clone(),
                    name: projected.name,
                    title: projected.title,
                    labels: projected.labels,
                    type_name: projected.type_name,
                    schema: projected.schema,
                    nullable: projected.nullable,
                    sensitive: projected.sensitive,
                    deprecated: projected.deprecated,
                    extension_id: projected.extension_id,
                    constraints: projected.constraints,
                    access: projected.access,
                });
        }
    }

    let key_fields = root_entity
        .keys
        .iter()
        .find(|key| key.primary)
        .map(|key| key.fields.clone())
        .unwrap_or_default();
    let search_indexes: Vec<ApiSearchIndexProjection> = search_indexes_for_target(snapshot, &object_id)
        .into_iter()
        .map(|index| ApiSearchIndexProjection {
            id: index.id,
            target: index.target,
            fields: index.fields,
            lane: index.lane,
            provider: index.provider,
            language: index.language,
        })
        .collect();
    let writable = false;
    let has_collections = !collections.is_empty();
    Ok(ApiResourceProjection {
        object_id: object_id.clone(),
        kind: ApiResourceKind::View,
        id: view.id.clone(),
        schema_name: resource_schema_name(ApiResourceKind::View, &view.id),
        operation_id: resource_operation_id(ApiResourceKind::View, &view.id),
        route: resource_route(route_prefix, ApiResourceKind::View, &view.id),
        title: view.label.clone(),
        labels: BTreeMap::new(),
        versioning: root_entity.versioning,
        fields,
        key_fields,
        collections,
        field_groups: groups,
        policies,
        query: query_capabilities(&search_indexes, has_collections),
        writable,
    })
}

fn build_type_projection(
    snapshot: &SemanticCatalogSnapshot,
    type_def: &SemanticTypeDef,
) -> SemanticResult<ApiTypeProjection> {
    let mut fields = Vec::with_capacity(type_def.fields.len());
    for field in &type_def.fields {
        let mut schema = build_value_schema(snapshot, &field.type_name, 0)?;
        schema.nullable = field.nullable;
        fields.push(ApiTypeFieldProjection {
            id: field.id.clone(),
            type_name: field.type_name.clone(),
            nullable: field.nullable,
            schema,
        });
    }
    Ok(ApiTypeProjection {
        id: type_def.id.clone(),
        schema_name: type_schema_name(&type_def.id),
        form: type_def.form,
        fields,
        variants: type_def.variants.clone(),
    })
}

fn build_dictionary_projection(
    dictionary: &DictionaryDef,
    locale: &str,
) -> ApiDictionaryProjection {
    let mut items: Vec<&DictionaryItemDef> = dictionary.items.iter().collect();
    items.sort_by(|left, right| {
        (left.sort_order, left.code.as_str()).cmp(&(right.sort_order, right.code.as_str()))
    });
    ApiDictionaryProjection {
        id: dictionary.id.clone(),
        title: dictionary.localized_label(locale),
        labels: dictionary.labels.clone(),
        items: items
            .into_iter()
            .map(|item| ApiDictionaryItemProjection {
                code: item.code.clone(),
                title: item.localized_label(locale),
                labels: item.labels.clone(),
                enabled: item.enabled,
                sort_order: item.sort_order,
                parent: item.parent.clone(),
                attributes: item.attributes.clone(),
            })
            .collect(),
    }
}

fn ui_control_for(
    snapshot: &SemanticCatalogSnapshot,
    field: &ApiFieldProjection,
) -> UiControlKind {
    if field.schema.dictionary_id.is_some()
        || field
            .constraints
            .iter()
            .any(|constraint| matches!(constraint, FieldConstraint::Enum { .. }))
    {
        return UiControlKind::Select;
    }
    if field
        .constraints
        .iter()
        .any(|constraint| matches!(constraint, FieldConstraint::Currency { .. }))
    {
        return UiControlKind::Money;
    }
    if field
        .constraints
        .iter()
        .any(|constraint| matches!(constraint, FieldConstraint::Unit { .. }))
    {
        return UiControlKind::Unit;
    }
    let base = {
        let trimmed = field.type_name.trim();
        let trimmed = trimmed.strip_prefix("type:").unwrap_or(trimmed);
        trimmed
            .split('(')
            .next()
            .unwrap_or(trimmed)
            .trim()
            .to_ascii_lowercase()
    };
    match field.schema.kind {
        ApiSchemaKind::Boolean => UiControlKind::Checkbox,
        ApiSchemaKind::Integer | ApiSchemaKind::Number => UiControlKind::Number,
        ApiSchemaKind::Json => UiControlKind::Json,
        ApiSchemaKind::Object => UiControlKind::Object,
        ApiSchemaKind::String => match base.as_str() {
            "text" | "clob" => UiControlKind::Textarea,
            "date" => UiControlKind::Date,
            "time" => UiControlKind::Time,
            "timestamp" | "timestamptz" | "datetime" => UiControlKind::DateTime,
            _ => {
                if snapshot.types.get(&base).is_some_and(|ty| {
                    ty.form == SemanticTypeForm::Enum || ty.form == SemanticTypeForm::Struct
                }) {
                    UiControlKind::Select
                } else if field.schema.enum_values.len() > 1
                    || !field.schema.enum_values.is_empty()
                {
                    UiControlKind::Select
                } else {
                    UiControlKind::Text
                }
            }
        },
        ApiSchemaKind::Array | ApiSchemaKind::Unknown => UiControlKind::Unknown,
    }
}

fn ui_options_for(
    snapshot: &SemanticCatalogSnapshot,
    field: &ApiFieldProjection,
    locale: &str,
) -> Vec<UiOptionProjection> {
    for constraint in &field.constraints {
        if let FieldConstraint::Enum { values } = constraint {
            if !values.is_empty() {
                return values
                    .iter()
                    .map(|value| UiOptionProjection {
                        value: value.clone(),
                        label: None,
                        labels: BTreeMap::new(),
                        enabled: true,
                        parent: None,
                    })
                    .collect();
            }
        }
    }
    if let Some(type_ref) = &field.schema.type_ref {
        if let Some(type_def) = snapshot.types.get(type_ref) {
            if type_def.form == SemanticTypeForm::Enum {
                return type_def
                    .variants
                    .iter()
                    .map(|value| UiOptionProjection {
                        value: value.clone(),
                        label: None,
                        labels: BTreeMap::new(),
                        enabled: true,
                        parent: None,
                    })
                    .collect();
            }
        }
    }
    if let Some(dictionary_id) = &field.schema.dictionary_id {
        if let Some(dictionary) = snapshot.dictionaries.get(dictionary_id) {
            let mut items: Vec<&DictionaryItemDef> = dictionary.items.iter().collect();
            items.sort_by(|left, right| {
                (left.sort_order, left.code.as_str()).cmp(&(right.sort_order, right.code.as_str()))
            });
            return items
                .into_iter()
                .map(|item| UiOptionProjection {
                    value: item.code.clone(),
                    label: item.localized_label(locale),
                    labels: item.labels.clone(),
                    enabled: item.enabled,
                    parent: item.parent.clone(),
                })
                .collect();
        }
    }
    Vec::new()
}

fn state_machine_for_field(
    snapshot: &SemanticCatalogSnapshot,
    resource_object_id: &str,
    field_id: &str,
    field_name: &str,
) -> Option<String> {
    snapshot
        .state_machines
        .values()
        .filter(|machine| {
            machine.target.eq_ignore_ascii_case(resource_object_id)
                && (machine.field.eq_ignore_ascii_case(field_id)
                    || machine.field.eq_ignore_ascii_case(field_name))
        })
        .map(|machine| machine.id.clone())
        .min()
}

fn build_ui_field(
    snapshot: &SemanticCatalogSnapshot,
    field: &ApiFieldProjection,
    locale: &str,
    searchable_fields: &BTreeSet<String>,
    resource_object_id: &str,
    state_machines: &[ApiStateMachineProjection],
    _force_read_only: bool,
) -> UiFieldProjection {
    let control = ui_control_for(snapshot, field);
    let options = ui_options_for(snapshot, field, locale);
    let state_machine_id = state_machines
        .iter()
        .filter(|machine| machine.target.eq_ignore_ascii_case(resource_object_id))
        .filter(|machine| {
            machine.field.eq_ignore_ascii_case(&field.field_id)
                || machine.field.eq_ignore_ascii_case(&field.name)
        })
        .map(|machine| machine.id.clone())
        .min()
        .or_else(|| state_machine_for_field(snapshot, resource_object_id, &field.field_id, &field.name));
    UiFieldProjection {
        field_id: field.field_id.clone(),
        name: field.name.clone(),
        title: field.title.clone(),
        labels: field.labels.clone(),
        control,
        required: field.required,
        nullable: field.nullable,
        read_only: field.read_only,
        sensitive: field.sensitive,
        masked: !field.access.masks.is_empty(),
        deprecated: field.deprecated,
        field_group_id: field.field_group_id.clone(),
        extension_id: field.extension_id.clone(),
        dictionary_id: field.schema.dictionary_id.clone(),
        options,
        constraints: field.constraints.clone(),
        annotations: field.annotations.clone(),
        searchable: searchable_fields.contains(&field.field_id.to_ascii_lowercase()),
        state_machine_id,
        policy_ids: field.access.policy_ids.clone(),
    }
}

fn build_ui_collection_field(
    snapshot: &SemanticCatalogSnapshot,
    field: &ApiCollectionFieldProjection,
    locale: &str,
    state_machines: &[ApiStateMachineProjection],
    resource_object_id: &str,
) -> UiFieldProjection {
    let as_field = ApiFieldProjection {
        field_id: field.member_field_id.clone(),
        name: field.name.clone(),
        title: field.title.clone(),
        labels: field.labels.clone(),
        aliases: Vec::new(),
        type_name: field.type_name.clone(),
        schema: field.schema.clone(),
        nullable: field.nullable,
        writable: false,
        read_only: true,
        required: !field.nullable,
        sensitive: field.sensitive,
        deprecated: field.deprecated,
        derived: false,
        extension_id: field.extension_id.clone(),
        field_group_id: None,
        constraints: field.constraints.clone(),
        annotations: BTreeMap::new(),
        access: field.access.clone(),
    };
    build_ui_field(
        snapshot,
        &as_field,
        locale,
        &BTreeSet::new(),
        resource_object_id,
        state_machines,
        true,
    )
}

fn build_ui_resource(
    snapshot: &SemanticCatalogSnapshot,
    resource: &ApiResourceProjection,
    locale: &str,
    state_machines: &[ApiStateMachineProjection],
) -> UiResourceProjection {
    let searchable_fields: BTreeSet<String> = resource
        .query
        .search_index_ids
        .iter()
        .filter_map(|id| snapshot.search_indexes.get(id))
        .flat_map(|index| index.fields.iter().map(|field| field.to_ascii_lowercase()))
        .collect();
    let ui_fields: Vec<UiFieldProjection> = resource
        .fields
        .iter()
        .map(|field| {
            build_ui_field(
                snapshot,
                field,
                locale,
                &searchable_fields,
                &resource.object_id,
                state_machines,
                resource.kind == ApiResourceKind::View,
            )
        })
        .collect();
    let grouped_fields: BTreeSet<String> = resource
        .field_groups
        .iter()
        .flat_map(|group| group.fields.iter().map(|field| field.to_ascii_lowercase()))
        .collect();
    let mut sections = Vec::new();
    let main_fields: Vec<String> = resource
        .fields
        .iter()
        .filter(|field| {
            !grouped_fields.contains(&field.field_id.to_ascii_lowercase())
        })
        .map(|field| field.field_id.clone())
        .collect();
    if !main_fields.is_empty() {
        sections.push(UiSectionProjection {
            id: "main".to_string(),
            title: resource.title.clone(),
            extension_id: None,
            field_ids: main_fields,
        });
    }
    for group in &resource.field_groups {
        let field_ids: Vec<String> = group
            .fields
            .iter()
            .filter(|field_id| {
                resource
                    .fields
                    .iter()
                    .any(|field| field.field_id.eq_ignore_ascii_case(field_id))
            })
            .cloned()
            .collect();
        if field_ids.is_empty() {
            continue;
        }
        let section_id = match &group.extension_id {
            Some(extension_id) => format!("{extension_id}.{}", group.id),
            None => group.id.clone(),
        };
        sections.push(UiSectionProjection {
            id: section_id,
            title: Some(group.id.clone()),
            extension_id: group.extension_id.clone(),
            field_ids,
        });
    }
    if sections.is_empty() {
        sections.push(UiSectionProjection {
            id: "main".to_string(),
            title: resource.title.clone(),
            extension_id: None,
            field_ids: resource
                .fields
                .iter()
                .map(|field| field.field_id.clone())
                .collect(),
        });
    }
    let collections = resource
        .collections
        .iter()
        .map(|collection| UiCollectionProjection {
            name: collection.name.clone(),
            member_entity: collection.member_entity.clone(),
            fields: collection
                .fields
                .iter()
                .map(|field| {
                    build_ui_collection_field(
                        snapshot,
                        field,
                        locale,
                        state_machines,
                        &resource.object_id,
                    )
                })
                .collect(),
        })
        .collect();
    UiResourceProjection {
        object_id: resource.object_id.clone(),
        route: resource.route.clone(),
        title: resource.title.clone(),
        labels: resource.labels.clone(),
        fields: ui_fields,
        sections,
        collections,
        query: resource.query.clone(),
        writable: resource.writable,
        policy_ids: resource.policies.iter().map(|policy| policy.id.clone()).collect(),
    }
}

/// Explicitly build a neutral API / UI metadata projection from a compiled
/// semantic snapshot.
pub fn build_api_projection(
    snapshot: &SemanticCatalogSnapshot,
    options: &ApiProjectionOptions,
) -> SemanticResult<ApiProjection> {
    let locale = options.locale.trim();
    if locale.is_empty() {
        return Err(api_err("API projection locale must be non-empty"));
    }
    let route_prefix = validate_route_prefix(&options.route_prefix)?;

    let mut resources = Vec::new();
    for entity in snapshot.entities.values() {
        resources.push(build_entity_resource(EntityResourceInput {
            snapshot,
            entity,
            locale,
            route_prefix: &route_prefix,
        })?);
    }
    for view in snapshot.views.values() {
        resources.push(build_view_resource(ViewResourceInput {
            snapshot,
            view,
            locale,
            route_prefix: &route_prefix,
        })?);
    }

    let mut types = Vec::with_capacity(snapshot.types.len());
    for type_def in snapshot.types.values() {
        types.push(build_type_projection(snapshot, type_def)?);
    }
    let dictionaries: Vec<ApiDictionaryProjection> = snapshot
        .dictionaries
        .values()
        .map(|dictionary| build_dictionary_projection(dictionary, locale))
        .collect();
    let state_machines: Vec<ApiStateMachineProjection> = snapshot
        .state_machines
        .values()
        .map(|machine| ApiStateMachineProjection {
            id: machine.id.clone(),
            target: machine.target.clone(),
            field: machine.field.clone(),
            initial: machine.initial.clone(),
            states: machine.states.clone(),
            transitions: machine.transitions.clone(),
        })
        .collect();
    let search_indexes: Vec<ApiSearchIndexProjection> = snapshot
        .search_indexes
        .values()
        .map(|index| ApiSearchIndexProjection {
            id: index.id.clone(),
            target: index.target.clone(),
            fields: index.fields.clone(),
            lane: index.lane,
            provider: index.provider.clone(),
            language: index.language.clone(),
        })
        .collect();

    let ui_resources: Vec<UiResourceProjection> = resources
        .iter()
        .map(|resource| build_ui_resource(snapshot, resource, locale, &state_machines))
        .collect();
    let ui = UiMetadataProjection {
        version: UI_METADATA_VERSION.to_string(),
        locale: locale.to_string(),
        resources: ui_resources,
        dictionaries: dictionaries.clone(),
        state_machines: state_machines.clone(),
        search_indexes: search_indexes.clone(),
    };

    let mut projection = ApiProjection {
        projection_version: API_PROJECTION_VERSION.to_string(),
        projection_id: String::new(),
        projection_hash: String::new(),
        openapi_version: OPENAPI_VERSION.to_string(),
        ui_version: UI_METADATA_VERSION.to_string(),
        snapshot_id: snapshot.snapshot_id.clone(),
        content_hash: snapshot.content_hash.clone(),
        scope: snapshot.scope.clone(),
        locale: locale.to_string(),
        route_prefix: route_prefix,
        resources,
        types,
        dictionaries,
        state_machines,
        search_indexes,
        ui,
    };
    let hash = api_projection_hash(&projection);
    projection.projection_hash = hash.clone();
    projection.projection_id = format!("api_{hash}");
    validate_api_projection(&projection)?;
    Ok(projection)
}

fn validate_schema_refs(
    schema: &ApiValueSchema,
    type_ids: &BTreeSet<String>,
    context: &str,
) -> SemanticResult<()> {
    if let Some(type_ref) = &schema.type_ref {
        if !type_ids.contains(type_ref) {
            return Err(api_err(format!(
                "{context}: schema references unknown semantic type `{type_ref}`"
            )));
        }
    }
    for (name, property) in &schema.properties {
        validate_schema_refs(property, type_ids, &format!("{context}.{name}"))?;
    }
    if let Some(items) = &schema.items {
        validate_schema_refs(items, type_ids, &format!("{context}[]"))?;
    }
    Ok(())
}

/// Validate structural/hash invariants of an explicit API projection.
pub fn validate_api_projection(projection: &ApiProjection) -> SemanticResult<()> {
    if projection.projection_version != API_PROJECTION_VERSION {
        return Err(api_err(format!(
            "unsupported API projection version `{}`",
            projection.projection_version
        )));
    }
    if projection.openapi_version != OPENAPI_VERSION {
        return Err(api_err(format!(
            "unsupported OpenAPI version `{}`",
            projection.openapi_version
        )));
    }
    if projection.ui_version != UI_METADATA_VERSION {
        return Err(api_err(format!(
            "unsupported UI metadata version `{}`",
            projection.ui_version
        )));
    }
    if projection.snapshot_id.trim().is_empty() || projection.content_hash.trim().is_empty() {
        return Err(api_err(
            "API projection requires non-empty snapshot_id and content_hash",
        ));
    }
    if projection.locale.trim().is_empty() {
        return Err(api_err("API projection locale must be non-empty"));
    }
    let normalized_prefix = validate_route_prefix(&projection.route_prefix)?;
    if normalized_prefix != projection.route_prefix {
        return Err(api_err(
            "API projection route_prefix must be normalized (no trailing slash)",
        ));
    }
    if projection.projection_id.trim().is_empty() || projection.projection_hash.trim().is_empty() {
        return Err(api_err(
            "API projection requires non-empty projection_id and projection_hash",
        ));
    }
    let expected_hash = api_projection_hash(projection);
    if expected_hash != projection.projection_hash {
        return Err(api_err(format!(
            "API projection hash mismatch: expected `{expected_hash}`, found `{}`",
            projection.projection_hash
        )));
    }
    if projection.projection_id != format!("api_{expected_hash}") {
        return Err(api_err(
            "API projection id does not match its content hash",
        ));
    }
    let type_ids: BTreeSet<String> = projection.types.iter().map(|ty| ty.id.clone()).collect();
    let mut schema_names = BTreeSet::new();
    let mut operation_ids = BTreeSet::new();
    let mut routes = BTreeSet::new();
    let mut object_ids = BTreeSet::new();
    for type_def in &projection.types {
        if type_def.id.trim().is_empty() || type_def.schema_name.trim().is_empty() {
            return Err(api_err("API type projection requires id and schema_name"));
        }
        if !schema_names.insert(type_def.schema_name.clone()) {
            return Err(api_err(format!(
                "duplicate API schema name `{}`",
                type_def.schema_name
            )));
        }
        for field in &type_def.fields {
            validate_schema_refs(
                &field.schema,
                &type_ids,
                &format!("type `{}` field `{}`", type_def.id, field.id),
            )?;
        }
    }
    for resource in &projection.resources {
        if resource.object_id.trim().is_empty()
            || resource.id.trim().is_empty()
            || resource.schema_name.trim().is_empty()
            || resource.operation_id.trim().is_empty()
            || resource.route.trim().is_empty()
        {
            return Err(api_err(
                "API resource projection requires object_id/id/schema/operation/route",
            ));
        }
        if !object_ids.insert(resource.object_id.clone()) {
            return Err(api_err(format!(
                "duplicate API resource object `{}`",
                resource.object_id
            )));
        }
        if !schema_names.insert(resource.schema_name.clone()) {
            return Err(api_err(format!(
                "duplicate API schema name `{}`",
                resource.schema_name
            )));
        }
        if !operation_ids.insert(resource.operation_id.clone()) {
            return Err(api_err(format!(
                "duplicate API operation id `{}`",
                resource.operation_id
            )));
        }
        if !routes.insert(resource.route.clone()) {
            return Err(api_err(format!(
                "duplicate API route `{}`",
                resource.route
            )));
        }
        if resource.fields.is_empty() {
            return Err(api_err(format!(
                "API resource `{}` requires at least one field",
                resource.object_id
            )));
        }
        let mut field_names = BTreeSet::new();
        for field in &resource.fields {
            if field.field_id.trim().is_empty() || field.name.trim().is_empty() {
                return Err(api_err(format!(
                    "API resource `{}` has a field without id/name",
                    resource.object_id
                )));
            }
            if !field_names.insert(field.name.to_ascii_lowercase()) {
                return Err(api_err(format!(
                    "API resource `{}` has duplicate field name `{}`",
                    resource.object_id, field.name
                )));
            }
            validate_schema_refs(
                &field.schema,
                &type_ids,
                &format!("resource `{}` field `{}`", resource.object_id, field.field_id),
            )?;
        }
        for collection in &resource.collections {
            for field in &collection.fields {
                if !field_names.insert(field.name.to_ascii_lowercase()) {
                    return Err(api_err(format!(
                        "API resource `{}` has duplicate collection output name `{}`",
                        resource.object_id, field.name
                    )));
                }
                validate_schema_refs(
                    &field.schema,
                    &type_ids,
                    &format!(
                        "resource `{}` collection `{}` field `{}`",
                        resource.object_id, collection.name, field.field_id
                    ),
                )?;
            }
        }
        if resource.query.search && resource.query.search_index_ids.is_empty() {
            return Err(api_err(format!(
                "API resource `{}` marks search supported without search indexes",
                resource.object_id
            )));
        }
        if resource.query.expand && resource.collections.is_empty() {
            return Err(api_err(format!(
                "API resource `{}` marks expand supported without collections",
                resource.object_id
            )));
        }
    }
    if projection.ui.version != UI_METADATA_VERSION {
        return Err(api_err("UI metadata projection has unsupported version"));
    }
    if projection.ui.locale != projection.locale {
        return Err(api_err("UI metadata locale must match projection locale"));
    }
    for ui_resource in &projection.ui.resources {
        if ui_resource.sections.is_empty() {
            return Err(api_err(format!(
                "UI resource `{}` requires at least one section",
                ui_resource.object_id
            )));
        }
        let field_ids: BTreeSet<&str> = ui_resource
            .fields
            .iter()
            .map(|field| field.field_id.as_str())
            .collect();
        for section in &ui_resource.sections {
            for field_id in &section.field_ids {
                if !field_ids.contains(field_id.as_str()) {
                    return Err(api_err(format!(
                        "UI resource `{}` section `{}` references unknown field `{field_id}`",
                        ui_resource.object_id, section.id
                    )));
                }
            }
        }
    }
    Ok(())
}

fn type_component_map(projection: &ApiProjection) -> BTreeMap<String, String> {
    projection
        .types
        .iter()
        .map(|ty| (ty.id.clone(), ty.schema_name.clone()))
        .collect()
}

fn schema_to_openapi(
    schema: &ApiValueSchema,
    type_components: &BTreeMap<String, String>,
) -> Json {
    if let Some(type_ref) = &schema.type_ref {
        let component = type_components
            .get(type_ref)
            .cloned()
            .unwrap_or_else(|| type_schema_name(type_ref));
        let reference = format!("#/components/schemas/{component}");
        if schema.nullable {
            return json!({
                "anyOf": [
                    { "$ref": reference },
                    { "type": "null" }
                ]
            });
        }
        return json!({ "$ref": reference });
    }
    let mut map = Map::new();
    let json_type = match schema.kind {
        ApiSchemaKind::String => Some("string"),
        ApiSchemaKind::Integer => Some("integer"),
        ApiSchemaKind::Number => Some("number"),
        ApiSchemaKind::Boolean => Some("boolean"),
        ApiSchemaKind::Object => Some("object"),
        ApiSchemaKind::Array => Some("array"),
        ApiSchemaKind::Json | ApiSchemaKind::Unknown => None,
    };
    if let Some(json_type) = json_type {
        if schema.nullable {
            map.insert(
                "type".to_string(),
                json!([json_type, "null"]),
            );
        } else {
            map.insert("type".to_string(), json!(json_type));
        }
    }
    if let Some(format) = &schema.format {
        map.insert("format".to_string(), json!(format));
    }
    if let Some(dictionary_id) = &schema.dictionary_id {
        map.insert(
            "x-dendro-dictionary-id".to_string(),
            json!(dictionary_id),
        );
    }
    if !schema.enum_values.is_empty() {
        map.insert("enum".to_string(), json!(schema.enum_values));
    }
    if let Some(max_length) = schema.max_length {
        map.insert("maxLength".to_string(), json!(max_length));
    }
    if !schema.properties.is_empty() {
        let mut properties = Map::new();
        for (name, property) in &schema.properties {
            properties.insert(
                name.clone(),
                schema_to_openapi(property, type_components),
            );
        }
        map.insert("properties".to_string(), Json::Object(properties));
    }
    if !schema.required.is_empty() {
        map.insert("required".to_string(), json!(schema.required));
    }
    if let Some(items) = &schema.items {
        map.insert(
            "items".to_string(),
            schema_to_openapi(items, type_components),
        );
    }
    match schema.kind {
        ApiSchemaKind::Json => {
            map.insert("x-dendro-schema-kind".to_string(), json!("json"));
        }
        ApiSchemaKind::Unknown => {
            map.insert("x-dendro-schema-kind".to_string(), json!("unknown"));
        }
        _ => {}
    }
    Json::Object(map)
}

fn openapi_field_property(
    field: &ApiFieldProjection,
    type_components: &BTreeMap<String, String>,
) -> Json {
    let schema = schema_to_openapi(&field.schema, type_components);
    let mut map = match schema {
        Json::Object(map) => map,
        other => {
            let mut map = Map::new();
            map.insert("allOf".to_string(), json!([other]));
            map
        }
    };
    map.insert("x-dendro-field-id".to_string(), json!(field.field_id));
    map.insert("x-dendro-type".to_string(), json!(field.type_name));
    map.insert("x-dendro-nullable".to_string(), json!(field.nullable));
    map.insert("x-dendro-writable".to_string(), json!(field.writable));
    map.insert("x-dendro-read-only".to_string(), json!(field.read_only));
    map.insert("x-dendro-sensitive".to_string(), json!(field.sensitive));
    map.insert("x-dendro-deprecated".to_string(), json!(field.deprecated));
    map.insert("x-dendro-derived".to_string(), json!(field.derived));
    if field.read_only {
        map.insert("readOnly".to_string(), json!(true));
    }
    if let Some(title) = &field.title {
        map.insert("x-dendro-title".to_string(), json!(title));
    }
    if !field.labels.is_empty() {
        map.insert("x-dendro-labels".to_string(), json!(field.labels));
    }
    if !field.aliases.is_empty() {
        map.insert("x-dendro-aliases".to_string(), json!(field.aliases));
    }
    if let Some(extension_id) = &field.extension_id {
        map.insert("x-dendro-extension-id".to_string(), json!(extension_id));
    }
    if let Some(group_id) = &field.field_group_id {
        map.insert("x-dendro-field-group-id".to_string(), json!(group_id));
    }
    if !field.constraints.is_empty() {
        map.insert(
            "x-dendro-constraints".to_string(),
            serde_json::to_value(&field.constraints).unwrap_or(Json::Null),
        );
    }
    if !field.access.policy_ids.is_empty() {
        map.insert(
            "x-dendro-policy-ids".to_string(),
            json!(field.access.policy_ids),
        );
    }
    if !field.access.deny_policy_ids.is_empty() {
        map.insert(
            "x-dendro-deny-policy-ids".to_string(),
            json!(field.access.deny_policy_ids),
        );
    }
    if !field.access.masks.is_empty() {
        map.insert(
            "x-dendro-masks".to_string(),
            serde_json::to_value(&field.access.masks).unwrap_or(Json::Null),
        );
    }
    Json::Object(map)
}

fn openapi_query_parameters(resource: &ApiResourceProjection) -> Vec<Json> {
    let mut parameters = Vec::new();
    let mut add = |name: &str, schema: Json, description: &str| {
        parameters.push(json!({
            "name": name,
            "in": "query",
            "required": false,
            "description": description,
            "schema": schema
        }));
    };
    if resource.query.filter {
        add(
            "$filter",
            json!({ "type": "string" }),
            "OData v4 filter expression lowered to semantic IR/SSA",
        );
    }
    if resource.query.search {
        add(
            "$search",
            json!({ "type": "string", "minLength": 1 }),
            &format!(
                "Full-text search query using declared index(es): {}",
                resource.query.search_index_ids.join(", ")
            ),
        );
    }
    if resource.query.select {
        add(
            "$select",
            json!({ "type": "string" }),
            "Comma-separated projected fields or `*`",
        );
    }
    if resource.query.expand {
        let collections: Vec<&str> = resource
            .collections
            .iter()
            .map(|collection| collection.name.as_str())
            .collect();
        add(
            "$expand",
            json!({ "type": "string" }),
            &format!(
                "Comma-separated exposed collections ({}); flat output aliases",
                collections.join(", ")
            ),
        );
    }
    if resource.query.orderby {
        add(
            "$orderby",
            json!({ "type": "string" }),
            "Comma-separated sort expressions with optional asc/desc",
        );
    }
    if resource.query.top {
        add(
            "$top",
            json!({ "type": "integer", "minimum": 0 }),
            "Maximum number of rows",
        );
    }
    if resource.query.skip {
        add(
            "$skip",
            json!({ "type": "integer", "minimum": 0 }),
            "Number of rows to skip",
        );
    }
    if resource.query.skiptoken {
        add(
            "$skiptoken",
            json!({ "type": "string", "minLength": 1 }),
            "Opaque keyset continuation cursor; requires deterministic $orderby and cannot be combined with $skip",
        );
    }
    if resource.query.count {
        add(
            "$count",
            json!({ "type": "boolean" }),
            "Request a companion total count query",
        );
    }
    parameters
}

fn openapi_type_schema(
    type_def: &ApiTypeProjection,
    type_components: &BTreeMap<String, String>,
) -> Json {
    match type_def.form {
        SemanticTypeForm::Struct => {
            let mut properties = Map::new();
            let mut required = Vec::new();
            for field in &type_def.fields {
                properties.insert(
                    field.id.clone(),
                    schema_to_openapi(&field.schema, type_components),
                );
                if !field.nullable {
                    required.push(field.id.clone());
                }
            }
            let mut map = Map::new();
            map.insert("type".to_string(), json!("object"));
            map.insert("properties".to_string(), Json::Object(properties));
            if !required.is_empty() {
                map.insert("required".to_string(), json!(required));
            }
            map.insert("x-dendro-type-id".to_string(), json!(type_def.id));
            map.insert("x-dendro-type-form".to_string(), json!("struct"));
            Json::Object(map)
        }
        SemanticTypeForm::Enum => json!({
            "type": "string",
            "enum": type_def.variants,
            "x-dendro-type-id": type_def.id,
            "x-dendro-type-form": "enum"
        }),
        SemanticTypeForm::Scalar => json!({
            "x-dendro-type-id": type_def.id,
            "x-dendro-type-form": "scalar"
        }),
    }
}

fn error_response_schema() -> Json {
    json!({
        "type": "object",
        "properties": {
            "error": {
                "type": "object",
                "properties": {
                    "code": { "type": "string" },
                    "message": { "type": "string" }
                },
                "required": ["code", "message"]
            }
        },
        "required": ["error"]
    })
}

/// Render a deterministic OpenAPI 3.1 document from a neutral projection.
pub fn render_openapi_document(projection: &ApiProjection) -> SemanticResult<Json> {
    validate_api_projection(projection)?;
    let type_components = type_component_map(projection);
    let mut schema_components = Map::new();
    for type_def in &projection.types {
        schema_components.insert(
            type_def.schema_name.clone(),
            openapi_type_schema(type_def, &type_components),
        );
    }
    let mut paths = Map::new();
    for resource in &projection.resources {
        let mut properties = Map::new();
        let mut required = Vec::new();
        for field in &resource.fields {
            properties.insert(
                field.name.clone(),
                openapi_field_property(field, &type_components),
            );
            if !field.nullable {
                required.push(field.name.clone());
            }
        }
        let mut resource_schema = Map::new();
        resource_schema.insert("type".to_string(), json!("object"));
        if let Some(title) = &resource.title {
            resource_schema.insert("title".to_string(), json!(title));
        }
        resource_schema.insert("properties".to_string(), Json::Object(properties));
        if !required.is_empty() {
            resource_schema.insert("required".to_string(), json!(required));
        }
        resource_schema.insert(
            "x-dendro-object-id".to_string(),
            json!(resource.object_id),
        );
        resource_schema.insert(
            "x-dendro-resource-kind".to_string(),
            json!(resource.kind.as_str()),
        );
        resource_schema.insert(
            "x-dendro-versioning".to_string(),
            json!(resource.versioning),
        );
        resource_schema.insert("x-dendro-keys".to_string(), json!(resource.key_fields));
        resource_schema.insert(
            "x-dendro-field-groups".to_string(),
            serde_json::to_value(&resource.field_groups).unwrap_or(Json::Null),
        );
        resource_schema.insert(
            "x-dendro-collections".to_string(),
            serde_json::to_value(&resource.collections).unwrap_or(Json::Null),
        );
        resource_schema.insert(
            "x-dendro-policies".to_string(),
            serde_json::to_value(&resource.policies).unwrap_or(Json::Null),
        );
        resource_schema.insert(
            "x-dendro-query".to_string(),
            serde_json::to_value(&resource.query).unwrap_or(Json::Null),
        );
        schema_components.insert(
            resource.schema_name.clone(),
            Json::Object(resource_schema),
        );

        let parameters = openapi_query_parameters(resource);
        let mut get_operation = Map::new();
        get_operation.insert(
            "operationId".to_string(),
            json!(resource.operation_id),
        );
        let summary = resource
            .title
            .clone()
            .unwrap_or_else(|| format!("Query {}", resource.object_id));
        get_operation.insert("summary".to_string(), json!(summary));
        get_operation.insert("tags".to_string(), json!([resource.object_id]));
        get_operation.insert("parameters".to_string(), json!(parameters));
        let response_schema = json!({
            "type": "object",
            "properties": {
                "value": {
                    "type": "array",
                    "items": { "$ref": format!("#/components/schemas/{}", resource.schema_name) }
                },
                "@odata.count": { "type": "integer" }
            },
            "required": ["value"]
        });
        get_operation.insert(
            "responses".to_string(),
            json!({
                "200": {
                    "description": "Query result",
                    "content": {
                        "application/json": {
                            "schema": response_schema
                        }
                    }
                },
                "400": {
                    "description": "Invalid OData query option, filter or unsupported form",
                    "content": {
                        "application/json": { "schema": error_response_schema() }
                    }
                },
                "403": {
                    "description": "Requested field or row is denied by the active semantic policy",
                    "content": {
                        "application/json": { "schema": error_response_schema() }
                    }
                }
            }),
        );
        get_operation.insert(
            "x-dendro-object-id".to_string(),
            json!(resource.object_id),
        );
        get_operation.insert(
            "x-dendro-resource-kind".to_string(),
            json!(resource.kind.as_str()),
        );
        get_operation.insert(
            "x-dendro-snapshot-id".to_string(),
            json!(projection.snapshot_id),
        );
        let mut path_item = Map::new();
        path_item.insert("get".to_string(), Json::Object(get_operation));
        paths.insert(resource.route.clone(), Json::Object(path_item));
    }

    let mut components = Map::new();
    components.insert("schemas".to_string(), Json::Object(schema_components));

    let document = json!({
        "openapi": projection.openapi_version,
        "info": {
            "title": "Dendro Semantic API",
            "version": projection.content_hash,
            "description": format!(
                "Explicit API projection of semantic snapshot `{}` (scope `{}`)",
                projection.snapshot_id, projection.scope
            ),
            "x-dendro-projection-id": projection.projection_id,
            "x-dendro-projection-hash": projection.projection_hash,
            "x-dendro-projection-version": projection.projection_version,
            "x-dendro-snapshot-id": projection.snapshot_id,
            "x-dendro-content-hash": projection.content_hash,
            "x-dendro-scope": projection.scope,
            "x-dendro-locale": projection.locale
        },
        "paths": Json::Object(paths),
        "components": Json::Object(components),
        "x-dendro-dictionaries": serde_json::to_value(&projection.dictionaries).unwrap_or(Json::Null),
        "x-dendro-state-machines": serde_json::to_value(&projection.state_machines).unwrap_or(Json::Null),
        "x-dendro-search-indexes": serde_json::to_value(&projection.search_indexes).unwrap_or(Json::Null)
    });
    Ok(document)
}

/// Render deterministic pretty JSON for the OpenAPI 3.1 document.
pub fn render_openapi_json(projection: &ApiProjection) -> SemanticResult<String> {
    let document = render_openapi_document(projection)?;
    serde_json::to_string_pretty(&document)
        .map_err(|error| api_err(format!("serialize OpenAPI document: {error}")))
}

/// Render deterministic pretty JSON for the declarative UI metadata document.
pub fn render_ui_metadata_json(projection: &ApiProjection) -> SemanticResult<String> {
    validate_api_projection(projection)?;
    serde_json::to_string_pretty(&projection.ui)
        .map_err(|error| api_err(format!("serialize UI metadata: {error}")))
}
