//! Compile, link and validate semantic text declarations into an immutable
//! [`SemanticCatalogSnapshot`].

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::Path;

use dendro_ir::channel::Dialect;
use dendro_aef::search::{SearchIndexDef, SearchLane};
use dendro_aef::semantic::*;
use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::declaration::*;
use crate::error::{SemanticError, SemanticResult};

/// Load a directory of YAML/JSON semantic declarations, validate them and
/// return a content-addressed compiled snapshot.
pub fn compile_directory(
    root: impl AsRef<Path>,
    scope: impl Into<String>,
) -> SemanticResult<SemanticCatalogSnapshot> {
    let records = load_directory_records(root.as_ref())?;
    compile_records(records, scope.into())
}

fn err(source: &str, code: &'static str, message: impl Into<String>) -> SemanticError {
    SemanticError::at(source, code, message)
}

fn validate_identifier(id: &str, source: &str, what: &str) -> SemanticResult<()> {
    if id.is_empty() || id.len() > 128 {
        return Err(err(source, "semantic_id", format!("{what} id must be 1..=128 chars")));
    }
    if id.starts_with('.') || id.ends_with('.') || id.contains("..") {
        return Err(err(source, "semantic_id", format!("{what} id `{id}` has invalid dots")));
    }
    if !id
        .chars()
        .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '.' | '_' | '-'))
    {
        return Err(err(
            source,
            "semantic_id",
            format!("{what} id `{id}` contains unsupported characters"),
        ));
    }
    Ok(())
}

fn validate_field_name(name: &str, source: &str, what: &str) -> SemanticResult<()> {
    if name.is_empty() || name.len() > 128 {
        return Err(err(source, "semantic_field", format!("{what} name must be 1..=128 chars")));
    }
    if name.contains('#') || name.contains(':') || name.chars().any(char::is_whitespace) {
        return Err(err(
            source,
            "semantic_field",
            format!("{what} name `{name}` contains reserved characters"),
        ));
    }
    Ok(())
}

fn validate_expr(
    value: &Value,
    source: &str,
    what: &str,
    allow_collection: bool,
) -> SemanticResult<SemanticExpr> {
    crate::expr::validate_expr(value, source, what, allow_collection)
}

fn parse_versioning(raw: Option<&str>, source: &str, what: &str) -> SemanticResult<RecordVersioning> {
    match raw.map(str::trim) {
        None | Some("latest") => Ok(RecordVersioning::Latest),
        Some("pinned") => Ok(RecordVersioning::Pinned),
        Some("inherit") => Ok(RecordVersioning::Inherit),
        Some(other) => Err(err(
            source,
            "semantic_versioning",
            format!("{what}: unknown versioning `{other}` (expected latest|pinned|inherit)"),
        )),
    }
}

fn parse_extensible(raw: Option<RawExtensible>) -> ExtensibleCapabilities {
    match raw {
        Some(raw) => ExtensibleCapabilities {
            fields: raw.fields,
            field_policies: raw.field_policies,
            index_hints: raw.index_hints,
            members: raw.members,
        },
        None => ExtensibleCapabilities::default(),
    }
}

fn parse_localized_labels(
    raw: Option<BTreeMap<String, String>>,
    source: &str,
    what: &str,
) -> SemanticResult<BTreeMap<String, String>> {
    let mut labels = BTreeMap::new();
    let mut seen = BTreeSet::new();
    for (locale, text) in raw.unwrap_or_default() {
        let locale = locale.trim().to_string();
        if locale.is_empty()
            || !locale
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_'))
        {
            return Err(err(
                source,
                "semantic_label",
                format!("{what}: locale `{locale}` must be a non-empty locale tag"),
            ));
        }
        let text = text.trim().to_string();
        if text.is_empty() {
            return Err(err(
                source,
                "semantic_label",
                format!("{what}: label `{locale}` must be non-empty"),
            ));
        }
        if !seen.insert(locale.to_ascii_lowercase()) {
            return Err(err(
                source,
                "semantic_label",
                format!("{what}: duplicate locale `{locale}`"),
            ));
        }
        labels.insert(locale, text);
    }
    Ok(labels)
}

fn constraint_err(source: &str, message: impl Into<String>) -> SemanticError {
    err(source, "semantic_constraint", message)
}

fn constraint_object<'a>(
    value: &'a Value,
    allowed: &[&str],
    source: &str,
    what: &str,
) -> SemanticResult<&'a serde_json::Map<String, Value>> {
    let Some(obj) = value.as_object() else {
        return Err(constraint_err(
            source,
            format!("{what}: constraint must be a structured object"),
        ));
    };
    for key in obj.keys() {
        if !allowed.iter().any(|allowed| *allowed == key.as_str()) {
            return Err(constraint_err(
                source,
                format!("{what}: constraint does not allow key `{key}`"),
            ));
        }
    }
    Ok(obj)
}

fn constraint_string_list(
    value: Option<&Value>,
    required: bool,
    source: &str,
    what: &str,
    field: &str,
) -> SemanticResult<Vec<String>> {
    match value {
        None if !required => Ok(Vec::new()),
        None => Err(constraint_err(
            source,
            format!("{what}: constraint requires `{field}`"),
        )),
        Some(Value::Array(items)) => {
            let mut out = Vec::with_capacity(items.len());
            let mut seen = BTreeSet::new();
            for item in items {
                let Some(text) = item.as_str().map(str::trim).filter(|text| !text.is_empty()) else {
                    return Err(constraint_err(
                        source,
                        format!("{what}: `{field}` entries must be non-empty strings"),
                    ));
                };
                if !seen.insert(text.to_string()) {
                    return Err(constraint_err(
                        source,
                        format!("{what}: `{field}` repeats `{text}`"),
                    ));
                }
                out.push(text.to_string());
            }
            if required && out.is_empty() {
                return Err(constraint_err(
                    source,
                    format!("{what}: `{field}` must be non-empty"),
                ));
            }
            Ok(out)
        }
        Some(_) => Err(constraint_err(
            source,
            format!("{what}: `{field}` must be an array"),
        )),
    }
}

fn constraint_string(
    obj: &serde_json::Map<String, Value>,
    keys: &[&str],
    required: bool,
    source: &str,
    what: &str,
) -> SemanticResult<Option<String>> {
    let mut found: Option<String> = None;
    for key in keys {
        if let Some(value) = obj.get(*key) {
            let Some(text) = value.as_str().map(str::trim).filter(|text| !text.is_empty()) else {
                return Err(constraint_err(
                    source,
                    format!("{what}: `{key}` must be a non-empty string"),
                ));
            };
            if found.is_some() {
                return Err(constraint_err(
                    source,
                    format!("{what}: specify only one of {}", keys.join("/")),
                ));
            }
            found = Some(text.to_string());
        }
    }
    if required && found.is_none() {
        return Err(constraint_err(
            source,
            format!("{what}: constraint requires `{}`", keys[0]),
        ));
    }
    Ok(found)
}

fn parse_field_constraints(
    raw: Option<Vec<Value>>,
    source: &str,
    field_id: &str,
) -> SemanticResult<Vec<FieldConstraint>> {
    let mut constraints = Vec::new();
    let mut kinds = BTreeSet::new();
    for (index, value) in raw.unwrap_or_default().iter().enumerate() {
        let what = format!("field `{field_id}` constraint[{index}]");
        let Some(kind) = value.get("kind").and_then(Value::as_str) else {
            return Err(constraint_err(
                source,
                format!("{what}: constraint requires a string `kind`"),
            ));
        };
        let kind = kind.trim();
        if !kinds.insert(kind.to_ascii_lowercase()) {
            return Err(constraint_err(
                source,
                format!("{what}: duplicate constraint kind `{kind}` on field `{field_id}`"),
            ));
        }
        match kind {
            "enum" => {
                let obj = constraint_object(value, &["kind", "values"], source, &what)?;
                let values = constraint_string_list(
                    obj.get("values"),
                    true,
                    source,
                    &what,
                    "values",
                )?;
                constraints.push(FieldConstraint::Enum { values });
            }
            "range" => {
                let obj = constraint_object(
                    value,
                    &[
                        "kind",
                        "min",
                        "max",
                        "exclusiveMin",
                        "exclusive_min",
                        "exclusiveMax",
                        "exclusive_max",
                    ],
                    source,
                    &what,
                )?;
                let number = |key: &str| -> SemanticResult<Option<f64>> {
                    match obj.get(key) {
                        None | Some(Value::Null) => Ok(None),
                        Some(Value::Number(number)) => number.as_f64().filter(|v| v.is_finite()).map(Some).ok_or_else(|| {
                            constraint_err(source, format!("{what}: `{key}` must be a finite number"))
                        }),
                        Some(_) => Err(constraint_err(
                            source,
                            format!("{what}: `{key}` must be a number"),
                        )),
                    }
                };
                let min = number("min")?;
                let max = number("max")?;
                if min.is_none() && max.is_none() {
                    return Err(constraint_err(
                        source,
                        format!("{what}: range requires `min` and/or `max`"),
                    ));
                }
                if let (Some(min), Some(max)) = (min, max) {
                    if min > max {
                        return Err(constraint_err(
                            source,
                            format!("{what}: range min {min} exceeds max {max}"),
                        ));
                    }
                }
                let flag = |canonical: &str, alias: &str| -> SemanticResult<bool> {
                    let mut result = false;
                    for key in [canonical, alias] {
                        if let Some(value) = obj.get(key) {
                            let Some(flag) = value.as_bool() else {
                                return Err(constraint_err(
                                    source,
                                    format!("{what}: `{key}` must be boolean"),
                                ));
                            };
                            result = flag;
                        }
                    }
                    Ok(result)
                };
                let exclusive_min = flag("exclusiveMin", "exclusive_min")?;
                let exclusive_max = flag("exclusiveMax", "exclusive_max")?;
                constraints.push(FieldConstraint::Range {
                    min,
                    max,
                    exclusive_min,
                    exclusive_max,
                });
            }
            "currency" => {
                let obj = constraint_object(
                    value,
                    &[
                        "kind",
                        "precision",
                        "scale",
                        "currencies",
                        "currencyField",
                        "currency_field",
                    ],
                    source,
                    &what,
                )?;
                let precision = obj
                    .get("precision")
                    .and_then(Value::as_u64)
                    .filter(|value| *value >= 1 && *value <= 38)
                    .ok_or_else(|| {
                        constraint_err(
                            source,
                            format!("{what}: currency requires precision in 1..=38"),
                        )
                    })? as u32;
                let scale = obj
                    .get("scale")
                    .and_then(Value::as_u64)
                    .filter(|value| *value <= precision as u64)
                    .ok_or_else(|| {
                        constraint_err(
                            source,
                            format!("{what}: currency requires scale <= precision"),
                        )
                    })? as u32;
                let currencies = constraint_string_list(
                    obj.get("currencies"),
                    false,
                    source,
                    &what,
                    "currencies",
                )?;
                let currency_field = constraint_string(
                    obj,
                    &["currencyField", "currency_field"],
                    true,
                    source,
                    &what,
                )?
                .expect("required");
                constraints.push(FieldConstraint::Currency {
                    precision,
                    scale,
                    currencies,
                    currency_field,
                });
            }
            "unit" => {
                let obj = constraint_object(
                    value,
                    &[
                        "kind",
                        "allowedUnits",
                        "allowed_units",
                        "unitField",
                        "unit_field",
                    ],
                    source,
                    &what,
                )?;
                let mut units_value: Option<&Value> = None;
                for key in ["allowedUnits", "allowed_units"] {
                    if let Some(value) = obj.get(key) {
                        if units_value.is_some() {
                            return Err(constraint_err(
                                source,
                                format!("{what}: specify only one of allowedUnits/allowed_units"),
                            ));
                        }
                        units_value = Some(value);
                    }
                }
                let allowed_units = constraint_string_list(
                    units_value,
                    true,
                    source,
                    &what,
                    "allowedUnits",
                )?;
                let unit_field = constraint_string(
                    obj,
                    &["unitField", "unit_field"],
                    true,
                    source,
                    &what,
                )?
                .expect("required");
                constraints.push(FieldConstraint::Unit {
                    allowed_units,
                    unit_field,
                });
            }
            other => {
                return Err(constraint_err(
                    source,
                    format!(
                        "{what}: unknown constraint kind `{other}` (expected enum|range|currency|unit)"
                    ),
                ))
            }
        }
    }
    Ok(constraints)
}

fn compile_field(
    raw: RawField,
    source: &str,
    extension_id: Option<&str>,
    allow_collection: bool,
) -> SemanticResult<SemanticFieldDef> {
    if extension_id.is_none()
        && (raw.lifecycle.is_some() || raw.replaced_by.is_some() || raw.reason.is_some())
    {
        return Err(err(
            source,
            "semantic_extension",
            format!(
                "field `{}` lifecycle metadata is only valid on extension fields",
                raw.id
            ),
        ));
    }
    validate_field_name(&raw.id, source, "field id")?;
    if let Some(name) = &raw.name {
        validate_field_name(name, source, "field name")?;
    }
    for alias in &raw.aliases {
        validate_field_name(alias, source, "field alias")?;
    }
    if raw.type_name.trim().is_empty() {
        return Err(err(source, "semantic_field", format!("field `{}` needs a type", raw.id)));
    }
    let default = raw
        .default
        .as_ref()
        .map(|value| validate_expr(value, source, &format!("field `{}` default", raw.id), allow_collection))
        .transpose()?;
    let derived = raw
        .derived
        .as_ref()
        .map(|value| validate_expr(value, source, &format!("field `{}` derived", raw.id), allow_collection))
        .transpose()?;
    let labels = parse_localized_labels(
        raw.labels,
        source,
        &format!("field `{}` labels", raw.id),
    )?;
    let constraints = parse_field_constraints(raw.constraints, source, &raw.id)?;
    let writable = raw.writable.unwrap_or(false);
    if derived.is_some() && writable {
        return Err(err(
            source,
            "semantic_field",
            format!("field `{}` cannot be both derived and writable", raw.id),
        ));
    }
    if derived.is_some() && raw.binding.is_some() {
        return Err(err(
            source,
            "semantic_field",
            format!("field `{}` has both derived and binding value sources", raw.id),
        ));
    }
    let mut index_hints = Vec::new();
    let mut hint_ids = BTreeSet::new();
    for hint in raw.index_hints.unwrap_or_default() {
        validate_identifier(&hint.id, source, "index hint")?;
        if !hint_ids.insert(hint.id.clone()) {
            return Err(err(
                source,
                "semantic_field",
                format!("field `{}` defines duplicate index hint `{}`", raw.id, hint.id),
            ));
        }
        if hint.fields.is_empty() {
            return Err(err(
                source,
                "semantic_field",
                format!("field `{}` index hint `{}` needs fields", raw.id, hint.id),
            ));
        }
        index_hints.push(SemanticIndexHint {
            id: hint.id,
            fields: hint.fields,
            unique: hint.unique,
        });
    }
    Ok(SemanticFieldDef {
        id: raw.id,
        name: raw.name,
        labels,
        aliases: raw.aliases,
        type_name: raw.type_name,
        nullable: raw.nullable.unwrap_or(true),
        writable,
        sensitive: raw.sensitive.unwrap_or(false),
        unique: raw.unique.unwrap_or(false),
        default,
        derived,
        constraints,
        binding: raw.binding,
        index_hints,
        annotations: raw.annotations.unwrap_or_default(),
        extension_id: extension_id.map(str::to_string),
    })
}

fn validate_field_namespace(fields: &[SemanticFieldDef], source: &str, owner: &str) -> SemanticResult<()> {
    let mut seen: BTreeMap<String, String> = BTreeMap::new();
    for field in fields {
        for name in field.names() {
            let key = name.to_ascii_lowercase();
            if let Some(existing) = seen.insert(key, field.id.clone()) {
                if existing != field.id {
                    return Err(err(
                        source,
                        "semantic_field",
                        format!(
                            "{owner}: field name `{name}` collides between `{existing}` and `{}`",
                            field.id
                        ),
                    ));
                }
            }
        }
    }
    Ok(())
}

fn compile_entity(body: RawEntityBody, id: &str, source: &str) -> SemanticResult<EntityDef> {
    validate_identifier(id, source, "entity")?;
    let versioning = parse_versioning(body.versioning.as_deref(), source, &format!("entity `{id}`"))?;
    let fields = body
        .fields
        .into_iter()
        .map(|field| compile_field(field, source, None, false))
        .collect::<SemanticResult<Vec<_>>>()?;
    if fields.is_empty() {
        return Err(err(source, "semantic_entity", format!("entity `{id}` has no fields")));
    }
    validate_field_namespace(&fields, source, &format!("entity `{id}`"))?;
    let mut keys = Vec::new();
    for raw_key in body.keys {
        if raw_key.fields.is_empty() {
            return Err(err(source, "semantic_entity", format!("entity `{id}` has an empty key")));
        }
        let mut resolved = Vec::new();
        for name in raw_key.fields {
            let field = fields
                .iter()
                .find(|field| field.names().any(|n| n.eq_ignore_ascii_case(&name)))
                .ok_or_else(|| {
                    err(
                        source,
                        "semantic_entity",
                        format!("entity `{id}` key references unknown field `{name}`"),
                    )
                })?;
            if !resolved.contains(&field.id) {
                resolved.push(field.id.clone());
            }
        }
        keys.push(SemanticKeyDef {
            fields: resolved,
            primary: raw_key.primary,
        });
    }
    let labels = parse_localized_labels(
        body.labels,
        source,
        &format!("entity `{id}` labels"),
    )?;
    let mut constraints = Vec::new();
    let mut constraint_ids = BTreeSet::new();
    for raw in body.cross_field_constraints {
        validate_identifier(&raw.id, source, "cross-field constraint")?;
        if !constraint_ids.insert(raw.id.clone()) {
            return Err(err(
                source,
                "semantic_constraint",
                format!("entity `{id}` repeats cross-field constraint `{}`", raw.id),
            ));
        }
        let condition = validate_expr(
            &raw.condition,
            source,
            &format!("entity `{id}` cross-field constraint `{}` condition", raw.id),
            false,
        )?;
        if raw.message.as_ref().is_some_and(|message| message.trim().is_empty()) {
            return Err(err(
                source,
                "semantic_constraint",
                format!("entity `{id}` cross-field constraint `{}` message must be non-empty", raw.id),
            ));
        }
        if raw.code.as_ref().is_some_and(|code| code.trim().is_empty()) {
            return Err(err(
                source,
                "semantic_constraint",
                format!("entity `{id}` cross-field constraint `{}` code must be non-empty", raw.id),
            ));
        }
        constraints.push(CrossFieldConstraint {
            id: raw.id,
            condition,
            message: raw.message,
            code: raw.code,
        });
    }
    Ok(EntityDef {
        id: id.to_string(),
        label: body.label,
        labels,
        versioning,
        extensible: parse_extensible(body.extensible),
        keys,
        fields,
        constraints,
        provenance: vec![source.to_string()],
    })
}

fn parse_delete_policy(
    raw: Option<&str>,
    source: &str,
    what: &str,
) -> SemanticResult<AggregateDeletePolicy> {
    match raw.map(str::trim) {
        None | Some("") | Some("cascade") => Ok(AggregateDeletePolicy::Cascade),
        Some("restrict") => Ok(AggregateDeletePolicy::Restrict),
        Some("soft_delete") | Some("softDelete") | Some("soft-delete") => {
            Ok(AggregateDeletePolicy::SoftDelete)
        }
        Some(other) => Err(err(
            source,
            "semantic_aggregate",
            format!(
                "{what}: unknown delete policy `{other}` (expected cascade|restrict|soft_delete)"
            ),
        )),
    }
}

fn parse_soft_delete_fields(
    policy: AggregateDeletePolicy,
    delete_policy_raw: Option<&str>,
    field: Option<String>,
    value: Option<Value>,
    source: &str,
    what: &str,
) -> SemanticResult<(Option<String>, Option<Value>)> {
    let field = field
        .map(|field| field.trim().to_string())
        .filter(|field| !field.is_empty());
    if policy == AggregateDeletePolicy::SoftDelete {
        let Some(field_name) = field else {
            return Err(err(
                source,
                "semantic_aggregate",
                format!("{what}: soft_delete policy requires a non-empty softDeleteField"),
            ));
        };
        if let Some(value) = &value {
            if value.is_null() || value.is_array() || value.is_object() {
                return Err(err(
                    source,
                    "semantic_aggregate",
                    format!("{what}: softDeleteValue must be a non-null scalar"),
                ));
            }
        }
        Ok((Some(field_name), value))
    } else {
        if field.is_some() || value.is_some() {
            return Err(err(
                source,
                "semantic_aggregate",
                format!(
                    "{what}: softDeleteField/softDeleteValue require deletePolicy soft_delete (got {})",
                    delete_policy_raw.unwrap_or("cascade")
                ),
            ));
        }
        Ok((None, None))
    }
}

fn compile_member(raw: RawMember, source: &str) -> SemanticResult<AggregateMemberDef> {
    if !raw.entity.starts_with("entity:") {
        return Err(err(
            source,
            "semantic_aggregate",
            format!("aggregate member entity `{}` must be an entity: reference", raw.entity),
        ));
    }
    let role = match raw.role.as_deref().unwrap_or("child") {
        "child" => MemberRole::Child,
        "extension" => MemberRole::Extension,
        "detail" => MemberRole::Detail,
        other => {
            return Err(err(
                source,
                "semantic_aggregate",
                format!("unknown aggregate member role `{other}`"),
            ))
        }
    };
    let ownership = raw.ownership.unwrap_or_else(|| "owned".to_string());
    if ownership != "owned" {
        return Err(err(
            source,
            "semantic_aggregate",
            format!("aggregate member ownership must be `owned`, got `{ownership}`"),
        ));
    }
    let cardinality = match raw.cardinality.as_deref().unwrap_or("many") {
        "one" => Cardinality::One,
        "many" => Cardinality::Many,
        other => {
            return Err(err(
                source,
                "semantic_aggregate",
                format!("unknown aggregate member cardinality `{other}`"),
            ))
        }
    };
    let versioning = parse_versioning(raw.versioning.as_deref(), source, "aggregate member")?;
    if versioning != RecordVersioning::Inherit {
        return Err(err(
            source,
            "semantic_versioning",
            format!("aggregate owned member `{}` must use versioning inherit", raw.entity),
        ));
    }
    let join = raw.join.unwrap_or(RawJoin {
        member_fields: Vec::new(),
        parent_fields: Vec::new(),
    });
    if join.member_fields.is_empty() || join.member_fields.len() != join.parent_fields.len() {
        return Err(err(
            source,
            "semantic_aggregate",
            format!(
                "aggregate member `{}` join needs equal non-empty member_fields/parent_fields",
                raw.entity
            ),
        ));
    }
    let delete_policy_raw = raw.delete_policy.as_deref();
    let delete_policy = parse_delete_policy(
        delete_policy_raw,
        source,
        &format!("aggregate member `{}`", raw.entity),
    )?;
    let (soft_delete_field, soft_delete_value) = parse_soft_delete_fields(
        delete_policy,
        delete_policy_raw,
        raw.soft_delete_field,
        raw.soft_delete_value,
        source,
        &format!("aggregate member `{}`", raw.entity),
    )?;
    Ok(AggregateMemberDef {
        entity: raw.entity,
        role,
        parent: raw.parent,
        ownership: Some(ownership),
        collection: raw.collection,
        cardinality,
        versioning,
        join: AggregateJoin {
            member_fields: join.member_fields,
            parent_fields: join.parent_fields,
        },
        delete_policy,
        soft_delete_field,
        soft_delete_value,
    })
}

fn compile_aggregate(body: RawAggregateBody, id: &str, source: &str) -> SemanticResult<AggregateDef> {
    validate_identifier(id, source, "aggregate")?;
    if !body.root.starts_with("entity:") {
        return Err(err(
            source,
            "semantic_aggregate",
            format!("aggregate `{id}` root `{}` must be an entity: reference", body.root),
        ));
    }
    let delete_policy_raw = body.delete_policy.as_deref();
    let delete_policy = parse_delete_policy(
        delete_policy_raw,
        source,
        &format!("aggregate `{id}`"),
    )?;
    let (soft_delete_field, soft_delete_value) = parse_soft_delete_fields(
        delete_policy,
        delete_policy_raw,
        body.soft_delete_field,
        body.soft_delete_value,
        source,
        &format!("aggregate `{id}`"),
    )?;
    let members = body
        .members
        .into_iter()
        .map(|member| compile_member(member, source))
        .collect::<SemanticResult<Vec<_>>>()?;
    Ok(AggregateDef {
        id: id.to_string(),
        label: body.label,
        root: body.root,
        extensible: parse_extensible(body.extensible),
        delete_policy,
        soft_delete_field,
        soft_delete_value,
        members,
        provenance: vec![source.to_string()],
    })
}

fn compile_view(body: RawViewBody, id: &str, source: &str) -> SemanticResult<ViewDef> {
    validate_identifier(id, source, "view")?;
    if !body.target.starts_with("entity:") && !body.target.starts_with("aggregate:") {
        return Err(err(
            source,
            "semantic_view",
            format!("view `{id}` target `{}` must be an entity: or aggregate: reference", body.target),
        ));
    }
    let mut select = Vec::new();
    for item in body.select {
        let (path, alias) = match item {
            RawSelectItem::Path(path) => (path, None),
            RawSelectItem::Map(map) => (map.field, map.alias),
        };
        if path.trim().is_empty() {
            return Err(err(source, "semantic_view", format!("view `{id}` has an empty select path")));
        }
        if let Some(alias) = &alias {
            validate_field_name(alias, source, "view select alias")?;
        }
        select.push(ViewSelectItem { path, alias });
    }
    for exclude in &body.exclude {
        if exclude.trim().is_empty() {
            return Err(err(source, "semantic_view", format!("view `{id}` has an empty exclude path")));
        }
    }
    let fields = body
        .fields
        .into_iter()
        .map(|field| compile_field(field, source, None, true))
        .collect::<SemanticResult<Vec<_>>>()?;
    for field in &fields {
        if field.derived.is_none() {
            return Err(err(
                source,
                "semantic_view",
                format!("view `{id}` field `{}` must be derived", field.id),
            ));
        }
        if field.writable {
            return Err(err(
                source,
                "semantic_view",
                format!("view `{id}` field `{}` cannot be writable", field.id),
            ));
        }
        if field.binding.is_some() {
            return Err(err(
                source,
                "semantic_view",
                format!("view `{id}` field `{}` cannot declare a binding", field.id),
            ));
        }
    }
    validate_field_namespace(&fields, source, &format!("view `{id}`"))?;
    let persistence = match body.persistence.as_deref().unwrap_or("inline") {
        "inline" => ViewPersistence::Inline,
        "runtime-cte" | "runtime_cte" => ViewPersistence::RuntimeCte,
        other => {
            return Err(err(
                source,
                "semantic_view",
                format!("view `{id}` has unknown persistence `{other}`"),
            ))
        }
    };
    Ok(ViewDef {
        id: id.to_string(),
        label: body.label,
        target: body.target,
        select,
        exclude: body.exclude,
        fields,
        persistence,
        extensible: parse_extensible(body.extensible),
        provenance: vec![source.to_string()],
    })
}

fn parse_extension_lifecycle(
    raw: Option<&str>,
    source: &str,
    what: &str,
) -> SemanticResult<ExtensionLifecycle> {
    match raw.map(str::trim) {
        None | Some("active") => Ok(ExtensionLifecycle::Active),
        Some("deprecated") => Ok(ExtensionLifecycle::Deprecated),
        Some("tombstoned") => Ok(ExtensionLifecycle::Tombstoned),
        Some(other) => Err(err(
            source,
            "semantic_extension",
            format!("{what}: unknown lifecycle `{other}` (expected active|deprecated|tombstoned)"),
        )),
    }
}

fn compile_extension(
    body: RawExtensionBody,
    id: &str,
    source: &str,
) -> SemanticResult<(ExtensionDef, Vec<PolicyDef>)> {
    validate_identifier(id, source, "extension")?;
    if !body.target.starts_with("entity:")
        && !body.target.starts_with("view:")
        && !body.target.starts_with("aggregate:")
    {
        return Err(err(
            source,
            "semantic_extension",
            format!(
                "extension `{id}` target `{}` must be entity:/view:/aggregate: reference",
                body.target
            ),
        ));
    }
    let target = body.target.clone();
    let allow_collection = target.starts_with("view:");
    let extension_lifecycle = parse_extension_lifecycle(
        body.lifecycle.as_deref(),
        source,
        &format!("extension `{id}`"),
    )?;
    let declared_ids: BTreeSet<String> = body.fields.iter().map(|field| field.id.clone()).collect();
    let mut fields = Vec::new();
    let mut field_lifecycle = Vec::new();
    let mut seen = BTreeSet::new();
    for raw in body.fields {
        let field_id = raw.id.clone();
        if !seen.insert(field_id.clone()) {
            return Err(err(
                source,
                "semantic_extension",
                format!("extension `{id}` has duplicate field id `{field_id}`"),
            ));
        }
        let declared_lifecycle = parse_extension_lifecycle(
            raw.lifecycle.as_deref(),
            source,
            &format!("extension `{id}` field `{field_id}`"),
        )?;
        let replaced_by = raw.replaced_by.clone();
        let reason = raw.reason.clone();
        if declared_lifecycle == ExtensionLifecycle::Active
            && (replaced_by.is_some() || reason.is_some())
        {
            return Err(err(
                source,
                "semantic_extension",
                format!(
                    "extension `{id}` field `{field_id}`: replacedBy/reason require deprecated or tombstoned lifecycle"
                ),
            ));
        }
        if let Some(replaced) = &replaced_by {
            if replaced == &field_id {
                return Err(err(
                    source,
                    "semantic_extension",
                    format!(
                        "extension `{id}` field `{field_id}` cannot replace itself"
                    ),
                ));
            }
            if !declared_ids.contains(replaced) {
                return Err(err(
                    source,
                    "semantic_extension",
                    format!(
                        "extension `{id}` field `{field_id}` replacedBy `{replaced}` is not declared in this extension"
                    ),
                ));
            }
        }
        let field = compile_field(raw, source, Some(id), allow_collection)?;
        let effective = if extension_lifecycle == ExtensionLifecycle::Tombstoned {
            ExtensionLifecycle::Tombstoned
        } else {
            declared_lifecycle
        };
        if effective == ExtensionLifecycle::Tombstoned {
            field_lifecycle.push(ExtensionFieldLifecycle {
                field_id,
                lifecycle: ExtensionLifecycle::Tombstoned,
                replaced_by,
                reason,
            });
        } else {
            if effective == ExtensionLifecycle::Deprecated {
                field_lifecycle.push(ExtensionFieldLifecycle {
                    field_id,
                    lifecycle: ExtensionLifecycle::Deprecated,
                    replaced_by,
                    reason,
                });
            }
            fields.push(field);
        }
    }
    field_lifecycle.sort_by(|a, b| a.field_id.cmp(&b.field_id));
    validate_field_namespace(&fields, source, &format!("extension `{id}`"))?;
    let active_field_ids: BTreeSet<&str> = fields.iter().map(|field| field.id.as_str()).collect();
    let mut field_groups = Vec::new();
    let mut group_ids = BTreeSet::new();
    let mut grouped_fields = BTreeSet::new();
    let declared_groups = if extension_lifecycle == ExtensionLifecycle::Tombstoned {
        Vec::new()
    } else {
        body.field_groups
    };
    for raw_group in declared_groups {
        validate_identifier(&raw_group.id, source, "field group")?;
        if !group_ids.insert(raw_group.id.clone()) {
            return Err(err(
                source,
                "semantic_extension",
                format!("extension `{id}` has duplicate field group `{}`", raw_group.id),
            ));
        }
        if raw_group.fields.is_empty() {
            return Err(err(
                source,
                "semantic_extension",
                format!("extension `{id}` field group `{}` needs fields", raw_group.id),
            ));
        }
        let mut group_fields = Vec::with_capacity(raw_group.fields.len());
        for member in raw_group.fields {
            if !declared_ids.contains(&member) {
                return Err(err(
                    source,
                    "semantic_extension",
                    format!(
                        "extension `{id}` field group `{}` references unknown field `{member}`",
                        raw_group.id
                    ),
                ));
            }
            if !active_field_ids.contains(member.as_str()) {
                return Err(err(
                    source,
                    "semantic_extension",
                    format!(
                        "extension `{id}` field group `{}` cannot reference tombstoned field `{member}`",
                        raw_group.id
                    ),
                ));
            }
            if !grouped_fields.insert(member.clone()) {
                return Err(err(
                    source,
                    "semantic_extension",
                    format!(
                        "extension `{id}` field `{member}` belongs to more than one field group"
                    ),
                ));
            }
            group_fields.push(member);
        }
        field_groups.push(ExtensionFieldGroup {
            id: raw_group.id,
            fields: group_fields,
        });
    }
    let members = body
        .members
        .into_iter()
        .map(|member| compile_member(member, source))
        .collect::<SemanticResult<Vec<_>>>()?;
    let mut expose = Vec::new();
    for item in body.expose {
        if item.field.trim().is_empty() {
            return Err(err(
                source,
                "semantic_extension",
                format!("extension `{id}` exposes an empty field reference"),
            ));
        }
        if let Some(alias) = &item.alias {
            validate_field_name(alias, source, "view expose alias")?;
        }
        expose.push(ViewExposeDef {
            field: item.field,
            alias: item.alias,
        });
    }
    let mut policies = Vec::new();
    if extension_lifecycle != ExtensionLifecycle::Tombstoned {
        for raw in body.policies {
            policies.push(compile_extension_policy(
                raw, id, &target, &fields, source,
            )?);
        }
    }
    if extension_lifecycle == ExtensionLifecycle::Tombstoned {
        expose.clear();
        field_groups.clear();
    }
    let members = if extension_lifecycle == ExtensionLifecycle::Tombstoned {
        Vec::new()
    } else {
        members
    };
    Ok((
        ExtensionDef {
            id: id.to_string(),
            version: body.version,
            namespace: body.namespace,
            owner: body.owner,
            lifecycle: extension_lifecycle,
            target,
            fields,
            field_lifecycle,
            field_groups,
            expose,
            members,
            provenance: vec![source.to_string()],
        },
        policies,
    ))
}

fn compile_extension_policy(
    raw: RawExtensionPolicy,
    extension_id: &str,
    target: &str,
    extension_fields: &[SemanticFieldDef],
    source: &str,
) -> SemanticResult<PolicyDef> {
    validate_identifier(&raw.id, source, "policy")?;
    let effect = match raw.effect.as_deref() {
        Some("deny") => PolicyEffect::Deny,
        Some("allow") => {
            return Err(err(
                source,
                "semantic_extension",
                format!(
                    "extension `{extension_id}` policy `{}` must use effect deny: extensions cannot relax policies",
                    raw.id
                ),
            ))
        }
        Some(other) => {
            return Err(err(
                source,
                "semantic_extension",
                format!(
                    "extension `{extension_id}` policy `{}` has unknown effect `{other}`",
                    raw.id
                ),
            ))
        }
        None => {
            return Err(err(
                source,
                "semantic_extension",
                format!(
                    "extension `{extension_id}` policy `{}` must declare effect deny",
                    raw.id
                ),
            ))
        }
    };
    if raw.fields.is_empty() {
        return Err(err(
            source,
            "semantic_extension",
            format!(
                "extension `{extension_id}` policy `{}` needs extension field references",
                raw.id
            ),
        ));
    }
    let mut normalized_fields = Vec::new();
    let mut seen_fields = BTreeSet::new();
    for reference in &raw.fields {
        let reference = reference.trim();
        if reference.is_empty() {
            return Err(err(
                source,
                "semantic_extension",
                format!(
                    "extension `{extension_id}` policy `{}` has an empty field reference",
                    raw.id
                ),
            ));
        }
        let field_name = if reference.contains(':') || reference.contains('#') {
            let (kind, rest) = reference.split_once(':').ok_or_else(|| {
                err(
                    source,
                    "semantic_extension",
                    format!(
                        "extension `{extension_id}` policy `{}` field reference `{reference}` must use extension:<id>#<field>",
                        raw.id
                    ),
                )
            })?;
            let (owner, field_name) = rest.split_once('#').ok_or_else(|| {
                err(
                    source,
                    "semantic_extension",
                    format!(
                        "extension `{extension_id}` policy `{}` field reference `{reference}` must use extension:<id>#<field>",
                        raw.id
                    ),
                )
            })?;
            if kind != "extension" || owner != extension_id || field_name.is_empty() {
                return Err(err(
                    source,
                    "semantic_extension",
                    format!(
                        "extension `{extension_id}` policy `{}` may only reference its own fields, got `{reference}`",
                        raw.id
                    ),
                ));
            }
            field_name
        } else {
            reference
        };
        let Some(field) = extension_fields
            .iter()
            .find(|field| field.names().any(|name| name.eq_ignore_ascii_case(field_name)))
        else {
            return Err(err(
                source,
                "semantic_extension",
                format!(
                    "extension `{extension_id}` policy `{}` references unknown extension field `{reference}`",
                    raw.id
                ),
            ));
        };
        let canonical = format!("extension:{extension_id}#{}", field.id);
        if seen_fields.insert(canonical.clone()) {
            normalized_fields.push(canonical);
        }
    }
    for action in &raw.actions {
        if action.trim().is_empty() {
            return Err(err(
                source,
                "semantic_extension",
                format!(
                    "extension `{extension_id}` policy `{}` has an empty action",
                    raw.id
                ),
            ));
        }
    }
    let condition = raw
        .condition
        .as_ref()
        .map(|value| {
            validate_expr(
                value,
                source,
                &format!("extension `{extension_id}` policy `{}` condition", raw.id),
                false,
            )
        })
        .transpose()?;
    Ok(PolicyDef {
        id: raw.id,
        resource: target.to_string(),
        fields: normalized_fields,
        actions: raw.actions,
        effect,
        roles: raw.roles,
        condition,
        mask: None,
        lane: None,
        extension_id: Some(extension_id.to_string()),
        provenance: vec![source.to_string()],
    })
}

fn parse_dialect(raw: Option<&str>, source: &str, binding_id: &str) -> SemanticResult<Option<Dialect>> {
    let Some(raw) = raw else {
        return Ok(None);
    };
    let value = raw.trim().to_ascii_lowercase();
    if value.is_empty() || value == "any" {
        return Ok(None);
    }
    match value.as_str() {
        "pg" | "postgres" | "postgresql" => Ok(Some(Dialect::Pg)),
        "mysql" => Ok(Some(Dialect::Mysql)),
        "sqlite" => Ok(Some(Dialect::Sqlite)),
        "duckdb" => Ok(Some(Dialect::Duckdb)),
        other => Err(err(
            source,
            "semantic_binding",
            format!("binding `{binding_id}` has unknown scope dialect `{other}`"),
        )),
    }
}

fn compile_binding_field(
    raw: RawBindingField,
    binding_id: &str,
    field_path: &str,
    joins: &BTreeMap<String, BindingJoinDef>,
    source: &str,
) -> SemanticResult<BindingFieldDef> {
    match raw {
        RawBindingField::Column(column) => {
            let column = column.trim().to_string();
            if column.is_empty() {
                return Err(err(
                    source,
                    "semantic_binding",
                    format!("binding `{binding_id}` field `{field_path}` has an empty column"),
                ));
            }
            Ok(BindingFieldDef {
                column: Some(column),
                expr: None,
                json_path: None,
                join: None,
                members: BTreeMap::new(),
            })
        }
        RawBindingField::Object(object) => {
            let column = object
                .column
                .map(|column| column.trim().to_string())
                .filter(|column| !column.is_empty());
            let expr = object
                .expr
                .as_ref()
                .map(|value| {
                    validate_expr(
                        value,
                        source,
                        &format!("binding `{binding_id}` field `{field_path}` expr"),
                        false,
                    )
                })
                .transpose()?;
            let json_path = match object.json_path {
                Some(raw_path) => {
                    let path = raw_path.trim().to_string();
                    if path.is_empty() {
                        return Err(err(
                            source,
                            "semantic_binding",
                            format!(
                                "binding `{binding_id}` field `{field_path}` has an empty jsonPath"
                            ),
                        ));
                    }
                    if let Err(message) = dendro_aef::semantic::parse_json_path(&path) {
                        return Err(err(
                            source,
                            "semantic_binding",
                            format!(
                                "binding `{binding_id}` field `{field_path}` jsonPath: {}",
                                message.message
                            ),
                        ));
                    }
                    Some(path)
                }
                None => None,
            };
            let join = match object.join {
                Some(raw_join) => {
                    let join = raw_join.trim().to_string();
                    if join.is_empty() {
                        return Err(err(
                            source,
                            "semantic_binding",
                            format!(
                                "binding `{binding_id}` field `{field_path}` has an empty join id"
                            ),
                        ));
                    }
                    if !joins.contains_key(&join) {
                        return Err(err(
                            source,
                            "semantic_binding",
                            format!(
                                "binding `{binding_id}` field `{field_path}` references unknown join `{join}`"
                            ),
                        ));
                    }
                    Some(join)
                }
                None => None,
            };
            let mut members = BTreeMap::new();
            for (member_name, raw_member) in object.members {
                if member_name.trim().is_empty() {
                    return Err(err(
                        source,
                        "semantic_binding",
                        format!(
                            "binding `{binding_id}` field `{field_path}` has an empty member key"
                        ),
                    ));
                }
                let member = compile_binding_field(
                    raw_member,
                    binding_id,
                    &format!("{field_path}.{member_name}"),
                    joins,
                    source,
                )?;
                members.insert(member_name, member);
            }
            if !members.is_empty() {
                if column.is_some()
                    || expr.is_some()
                    || json_path.is_some()
                    || join.is_some()
                {
                    return Err(err(
                        source,
                        "semantic_binding",
                        format!(
                            "binding `{binding_id}` field `{field_path}` cannot combine members with column/expr/jsonPath/join"
                        ),
                    ));
                }
                return Ok(BindingFieldDef {
                    column: None,
                    expr: None,
                    json_path: None,
                    join: None,
                    members,
                });
            }
            if join.is_some() {
                if column.is_none() {
                    return Err(err(
                        source,
                        "semantic_binding",
                        format!(
                            "binding `{binding_id}` field `{field_path}` join mapping requires a column"
                        ),
                    ));
                }
                if expr.is_some() {
                    return Err(err(
                        source,
                        "semantic_binding",
                        format!(
                            "binding `{binding_id}` field `{field_path}` cannot combine join with expr"
                        ),
                    ));
                }
            }
            if json_path.is_some() {
                if column.is_none() {
                    return Err(err(
                        source,
                        "semantic_binding",
                        format!(
                            "binding `{binding_id}` field `{field_path}` jsonPath requires a physical column"
                        ),
                    ));
                }
                if expr.is_some() {
                    return Err(err(
                        source,
                        "semantic_binding",
                        format!(
                            "binding `{binding_id}` field `{field_path}` cannot combine jsonPath with expr"
                        ),
                    ));
                }
            }
            match (column.is_some(), expr.is_some()) {
                (true, false) | (false, true) => {}
                _ => {
                    return Err(err(
                        source,
                        "semantic_binding",
                        format!(
                            "binding `{binding_id}` field `{field_path}` needs exactly one of column or expr"
                        ),
                    ))
                }
            }
            Ok(BindingFieldDef {
                column,
                expr,
                json_path,
                join,
                members: BTreeMap::new(),
            })
        }
    }
}

fn validate_composite_field_binding(
    snapshot: &SemanticCatalogSnapshot,
    binding_id: &str,
    field_path: &str,
    type_name: &str,
    mapping: &BindingFieldDef,
    source: &str,
    depth: usize,
) -> SemanticResult<()> {
    if depth > 32 {
        return Err(err(
            source,
            "semantic_binding",
            format!(
                "binding `{binding_id}` composite member binding `{field_path}` exceeds 32 levels"
            ),
        ));
    }
    if mapping.members.is_empty() {
        return Ok(());
    }
    if mapping.column.is_some()
        || mapping.expr.is_some()
        || mapping.json_path.is_some()
        || mapping.join.is_some()
    {
        return Err(err(
            source,
            "semantic_binding",
            format!(
                "binding `{binding_id}` field `{field_path}` cannot combine members with column/expr/jsonPath/join"
            ),
        ));
    }
    let type_id = type_name
        .trim()
        .strip_prefix("type:")
        .unwrap_or(type_name.trim());
    let Some(type_def) = snapshot
        .types
        .get(type_id)
        .filter(|definition| definition.form == SemanticTypeForm::Struct)
    else {
        return Err(err(
            source,
            "semantic_binding",
            format!(
                "binding `{binding_id}` field `{field_path}` uses `members` but type `{type_name}` is not a declared struct Type"
            ),
        ));
    };
    for key in mapping.members.keys() {
        if !type_def
            .fields
            .iter()
            .any(|field| field.id.eq_ignore_ascii_case(key))
        {
            return Err(err(
                source,
                "semantic_binding",
                format!(
                    "binding `{binding_id}` composite field `{field_path}` maps unknown member `{key}` of type `{type_id}`"
                ),
            ));
        }
    }
    for type_field in &type_def.fields {
        let Some(child) = mapping
            .members
            .iter()
            .find(|(key, _)| key.eq_ignore_ascii_case(&type_field.id))
            .map(|(_, value)| value)
        else {
            return Err(err(
                source,
                "semantic_binding",
                format!(
                    "binding `{binding_id}` composite field `{field_path}` is missing member `{}` of type `{type_id}`",
                    type_field.id
                ),
            ));
        };
        if child.expr.is_some() {
            return Err(err(
                source,
                "semantic_binding",
                format!(
                    "binding `{binding_id}` composite member `{field_path}.{}` cannot use expr; use column/jsonPath/members",
                    type_field.id
                ),
            ));
        }
        validate_composite_field_binding(
            snapshot,
            binding_id,
            &format!("{field_path}.{}", type_field.id),
            &type_field.type_name,
            child,
            source,
            depth + 1,
        )?;
    }
    Ok(())
}

fn normalize_binding_json_path(
    raw: &str,
    source: &str,
    what: &str,
    relative: bool,
) -> SemanticResult<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(err(
            source,
            "semantic_binding",
            format!("{what}: jsonPath must be non-empty"),
        ));
    }
    if relative && trimmed.starts_with('$') {
        return Err(err(
            source,
            "semantic_binding",
            format!("{what}: relative jsonPath must not start with `$`"),
        ));
    }
    let segments = parse_json_path(trimmed).map_err(|error| {
        err(
            source,
            "semantic_binding",
            format!("{what}: jsonPath: {}", error.message),
        )
    })?;
    render_json_path(&segments).map_err(|error| {
        err(
            source,
            "semantic_binding",
            format!("{what}: jsonPath: {}", error.message),
        )
    })
}

fn compile_binding_field_group(
    raw: RawBindingFieldGroup,
    binding_id: &str,
    joins: &BTreeMap<String, BindingJoinDef>,
    source: &str,
) -> SemanticResult<BindingFieldGroupDef> {
    let extension_id = raw.extension.trim().to_string();
    if extension_id.is_empty() {
        return Err(err(
            source,
            "semantic_binding",
            format!("binding `{binding_id}` field group needs an extension id"),
        ));
    }
    let group_id = raw.group.trim().to_string();
    if group_id.is_empty() {
        return Err(err(
            source,
            "semantic_binding",
            format!("binding `{binding_id}` field group needs a group id"),
        ));
    }
    let what = format!("binding `{binding_id}` field group `{extension_id}#{group_id}`");
    let column = match raw.column {
        Some(column) if column.trim().is_empty() => {
            return Err(err(
                source,
                "semantic_binding",
                format!("{what}: column must be non-empty"),
            ))
        }
        Some(column) => Some(column.trim().to_string()),
        None => None,
    };
    let json_path = match raw.json_path {
        Some(path) => Some(normalize_binding_json_path(&path, source, &what, false)?),
        None => None,
    };
    let join = match raw.join {
        Some(join) if join.trim().is_empty() => {
            return Err(err(
                source,
                "semantic_binding",
                format!("{what}: join must be non-empty"),
            ))
        }
        Some(join) => {
            let join = join.trim().to_string();
            if !joins.contains_key(&join) {
                return Err(err(
                    source,
                    "semantic_binding",
                    format!("{what}: references unknown join `{join}`"),
                ));
            }
            Some(join)
        }
        None => None,
    };
    if column.is_none() && join.is_none() {
        return Err(err(
            source,
            "semantic_binding",
            format!(
                "{what}: needs `column` for a shared JSON column or `join` for extension-table columns"
            ),
        ));
    }
    if column.is_none() && json_path.is_some() {
        return Err(err(
            source,
            "semantic_binding",
            format!("{what}: group jsonPath requires a shared `column`"),
        ));
    }
    if raw.fields.is_empty() {
        return Err(err(
            source,
            "semantic_binding",
            format!("{what}: needs at least one member field mapping"),
        ));
    }
    let shared_column = column.is_some();
    let mut fields = BTreeMap::new();
    for (raw_field, raw_member) in raw.fields {
        let field = raw_field.trim().to_string();
        if field.is_empty() {
            return Err(err(
                source,
                "semantic_binding",
                format!("{what}: has an empty member field key"),
            ));
        }
        if fields.contains_key(&field) {
            return Err(err(
                source,
                "semantic_binding",
                format!("{what}: maps member field `{field}` more than once"),
            ));
        }
        let member = if shared_column {
            let path = match raw_member {
                RawBindingFieldGroupMemberSpec::ColumnOrPath(path) => path,
                RawBindingFieldGroupMemberSpec::Object(object) => {
                    if object.column.is_some() {
                        return Err(err(
                            source,
                            "semantic_binding",
                            format!(
                                "{what}: member `{field}` cannot specify `column` when the group has a shared `column`"
                            ),
                        ));
                    }
                    object.json_path.ok_or_else(|| {
                        err(
                            source,
                            "semantic_binding",
                            format!("{what}: member `{field}` needs `jsonPath`"),
                        )
                    })?
                }
            };
            BindingFieldGroupMemberDef {
                column: None,
                json_path: Some(normalize_binding_json_path(
                    &path,
                    source,
                    &format!("{what} member `{field}`"),
                    true,
                )?),
            }
        } else {
            let column = match raw_member {
                RawBindingFieldGroupMemberSpec::ColumnOrPath(column) => column,
                RawBindingFieldGroupMemberSpec::Object(object) => {
                    if object.json_path.is_some() {
                        return Err(err(
                            source,
                            "semantic_binding",
                            format!(
                                "{what}: member `{field}` cannot specify `jsonPath` without a group shared `column`"
                            ),
                        ));
                    }
                    object.column.ok_or_else(|| {
                        err(
                            source,
                            "semantic_binding",
                            format!("{what}: member `{field}` needs `column`"),
                        )
                    })?
                }
            };
            let column = column.trim().to_string();
            if column.is_empty() {
                return Err(err(
                    source,
                    "semantic_binding",
                    format!("{what}: member `{field}` column must be non-empty"),
                ));
            }
            BindingFieldGroupMemberDef {
                column: Some(column),
                json_path: None,
            }
        };
        fields.insert(field, member);
    }
    Ok(BindingFieldGroupDef {
        extension_id,
        group_id,
        column,
        json_path,
        join,
        fields,
    })
}

fn compile_binding(body: RawBindingBody, id: &str, source: &str) -> SemanticResult<BindingDef> {
    validate_identifier(id, source, "binding")?;
    if !body.target.starts_with("entity:")
        && !body.target.starts_with("extension_table:")
    {
        return Err(err(
            source,
            "semantic_binding",
            format!(
                "binding `{id}` target `{}` must be an entity: or extension_table: reference",
                body.target
            ),
        ));
    }
    if body.relation.trim().is_empty() {
        return Err(err(
            source,
            "semantic_binding",
            format!("binding `{id}` needs a physical relation"),
        ));
    }
    let scope = match body.scope {
        None => BindingScope::default(),
        Some(raw) => BindingScope {
            dialect: parse_dialect(raw.dialect.as_deref(), source, id)?,
            deployment: raw.deployment,
            tenant: raw.tenant,
        },
    };
    let mut joins = BTreeMap::new();
    for raw_join in body.joins {
        validate_identifier(&raw_join.id, source, "binding join")?;
        if joins.contains_key(&raw_join.id) {
            return Err(err(
                source,
                "semantic_binding",
                format!("binding `{id}` has duplicate join id `{}`", raw_join.id),
            ));
        }
        let relation = raw_join.relation.trim().to_string();
        if relation.is_empty() {
            return Err(err(
                source,
                "semantic_binding",
                format!("binding `{id}` join `{}` needs a physical relation", raw_join.id),
            ));
        }
        let parent = raw_join
            .parent
            .map(|parent| parent.trim().to_string())
            .filter(|parent| !parent.is_empty());
        if let Some(parent) = &parent {
            if parent == &raw_join.id {
                return Err(err(
                    source,
                    "semantic_binding",
                    format!(
                        "binding `{id}` join `{}` cannot use itself as parent",
                        raw_join.id
                    ),
                ));
            }
        }
        let kind = match raw_join.kind.as_deref().unwrap_or("left") {
            "left" => BindingJoinKind::Left,
            "inner" => BindingJoinKind::Inner,
            other => {
                return Err(err(
                    source,
                    "semantic_binding",
                    format!(
                        "binding `{id}` join `{}` has unknown kind `{other}` (expected left|inner)",
                        raw_join.id
                    ),
                ))
            }
        };
        if raw_join.on.is_empty() {
            return Err(err(
                source,
                "semantic_binding",
                format!("binding `{id}` join `{}` needs non-empty on pairs", raw_join.id),
            ));
        }
        let mut on = Vec::with_capacity(raw_join.on.len());
        let mut seen_pairs = BTreeSet::new();
        for pair in raw_join.on {
            let left = pair.left.trim().to_string();
            let right = pair.right.trim().to_string();
            if left.is_empty() || right.is_empty() {
                return Err(err(
                    source,
                    "semantic_binding",
                    format!(
                        "binding `{id}` join `{}` has an empty join column",
                        raw_join.id
                    ),
                ));
            }
            if !seen_pairs.insert((left.clone(), right.clone())) {
                return Err(err(
                    source,
                    "semantic_binding",
                    format!(
                        "binding `{id}` join `{}` repeats on pair `{left}` = `{right}`",
                        raw_join.id
                    ),
                ));
            }
            on.push(BindingJoinColumnPair { left, right });
        }
        joins.insert(
            raw_join.id.clone(),
            BindingJoinDef {
                id: raw_join.id,
                parent,
                relation,
                kind,
                on,
            },
        );
    }
    for join in joins.values() {
        if let Some(parent) = &join.parent {
            if !joins.contains_key(parent) {
                return Err(err(
                    source,
                    "semantic_binding",
                    format!(
                        "binding `{id}` join `{}` references unknown parent join `{parent}`",
                        join.id
                    ),
                ));
            }
        }
    }
    for join_id in joins.keys() {
        let mut seen = BTreeSet::new();
        let mut cursor = Some(join_id.as_str());
        while let Some(current) = cursor {
            if !seen.insert(current.to_string()) {
                return Err(err(
                    source,
                    "semantic_binding",
                    format!(
                        "binding `{id}` join parent cycle at `{current}`"
                    ),
                ));
            }
            cursor = joins
                .get(current)
                .and_then(|join| join.parent.as_deref());
        }
    }
    let mut field_groups = Vec::new();
    let mut seen_groups = BTreeSet::new();
    for raw_group in body.field_groups {
        let group = compile_binding_field_group(raw_group, id, &joins, source)?;
        if !seen_groups.insert((group.extension_id.clone(), group.group_id.clone())) {
            return Err(err(
                source,
                "semantic_binding",
                format!(
                    "binding `{id}` maps field group `{}#{}` more than once",
                    group.extension_id, group.group_id
                ),
            ));
        }
        field_groups.push(group);
    }
    let mut fields = BTreeMap::new();
    for (name, raw) in body.fields {
        if name.trim().is_empty() {
            return Err(err(
                source,
                "semantic_binding",
                format!("binding `{id}` has an empty field key"),
            ));
        }
        let field = compile_binding_field(raw, id, &name, &joins, source)?;
        fields.insert(name, field);
    }
    let write = body
        .write
        .as_ref()
        .map(|value| crate::expr::validate_write_plan(value, source, &format!("binding `{id}` write")))
        .transpose()?;
    Ok(BindingDef {
        id: id.to_string(),
        target: body.target,
        scope,
        relation: body.relation,
        joins,
        fields,
        field_groups,
        write,
        annotations: body.annotations,
        provenance: vec![source.to_string()],
    })
}

fn compile_policy(body: RawPolicyBody, id: &str, source: &str) -> SemanticResult<PolicyDef> {
    validate_identifier(id, source, "policy")?;
    let effect = match body.effect.as_deref().unwrap_or("allow") {
        "allow" => PolicyEffect::Allow,
        "deny" => PolicyEffect::Deny,
        other => {
            return Err(err(
                source,
                "semantic_policy",
                format!("policy `{id}` has unknown effect `{other}`"),
            ))
        }
    };
    let condition = body
        .condition
        .as_ref()
        .map(|value| validate_expr(value, source, &format!("policy `{id}` condition"), false))
        .transpose()?;
    let mask = match body.mask {
        None => None,
        Some(raw) => {
            if body.fields.is_empty() {
                return Err(err(
                    source,
                    "semantic_policy",
                    format!("policy `{id}` with `mask` requires non-empty fields"),
                ));
            }
            if effect == PolicyEffect::Deny {
                return Err(err(
                    source,
                    "semantic_policy",
                    format!("policy `{id}` with `mask` must use effect allow"),
                ));
            }
            let has_read = body.actions.is_empty()
                || body
                    .actions
                    .iter()
                    .any(|action| action.eq_ignore_ascii_case("read"));
            if !has_read {
                return Err(err(
                    source,
                    "semantic_policy",
                    format!("policy `{id}` with `mask` requires read action (or empty actions)"),
                ));
            }
            let replacement = match raw.replacement {
                Some(value) => {
                    if value.is_empty() || value.chars().count() > 64 {
                        return Err(err(
                            source,
                            "semantic_policy",
                            format!("policy `{id}` mask replacement must be 1..=64 chars"),
                        ));
                    }
                    Some(value)
                }
                None => None,
            };
            let parsed = match raw.kind.trim() {
                "redact" => {
                    if raw.keep_prefix.is_some() || raw.keep_suffix.is_some() {
                        return Err(err(
                            source,
                            "semantic_policy",
                            format!(
                                "policy `{id}` redact mask only accepts optional `replacement`"
                            ),
                        ));
                    }
                    FieldMaskDef::Redact { replacement }
                }
                "partial" => {
                    let keep_prefix = raw.keep_prefix.unwrap_or(0);
                    let keep_suffix = raw.keep_suffix.unwrap_or(0);
                    if keep_prefix == 0 && keep_suffix == 0 {
                        return Err(err(
                            source,
                            "semantic_policy",
                            format!(
                                "policy `{id}` partial mask requires keep_prefix or keep_suffix > 0"
                            ),
                        ));
                    }
                    FieldMaskDef::Partial {
                        keep_prefix,
                        keep_suffix,
                        replacement,
                    }
                }
                other => {
                    return Err(err(
                        source,
                        "semantic_policy",
                        format!(
                            "policy `{id}` has unknown mask kind `{other}` (expected redact|partial)"
                        ),
                    ))
                }
            };
            Some(parsed)
        }
    };
    let lane = match body.lane.as_deref().map(str::trim) {
        None | Some("") | Some("semantic_filter") | Some("semantic") => None,
        Some("native_rls") | Some("native") => {
            if condition.is_none() {
                return Err(err(
                    source,
                    "semantic_policy",
                    format!("policy `{id}` native_rls lane requires a row condition"),
                ));
            }
            Some(RlsLane::NativeRls)
        }
        Some(other) => {
            return Err(err(
                source,
                "semantic_policy",
                format!(
                    "policy `{id}` has unknown lane `{other}` (expected semantic_filter|native_rls)"
                ),
            ))
        }
    };
    Ok(PolicyDef {
        id: id.to_string(),
        resource: body.resource,
        fields: body.fields,
        actions: body.actions,
        effect,
        roles: body.roles,
        condition,
        mask,
        lane,
        extension_id: None,
        provenance: vec![source.to_string()],
    })
}

fn compile_type(body: RawTypeBody, id: &str, source: &str) -> SemanticResult<SemanticTypeDef> {
    validate_identifier(id, source, "type")?;
    let form = match body.form.as_deref().unwrap_or("scalar") {
        "scalar" => SemanticTypeForm::Scalar,
        "struct" => SemanticTypeForm::Struct,
        "enum" => SemanticTypeForm::Enum,
        other => {
            return Err(err(
                source,
                "semantic_type",
                format!("type `{id}` has unknown form `{other}`"),
            ))
        }
    };
    if form != SemanticTypeForm::Struct && !body.fields.is_empty() {
        return Err(err(
            source,
            "semantic_type",
            format!("type `{id}` form `{form:?}` cannot declare fields"),
        ));
    }
    if form != SemanticTypeForm::Enum && !body.variants.is_empty() {
        return Err(err(
            source,
            "semantic_type",
            format!("type `{id}` form `{form:?}` cannot declare variants"),
        ));
    }
    let mut fields = Vec::new();
    let mut seen = BTreeSet::new();
    for raw in body.fields {
        validate_field_name(&raw.id, source, "type field")?;
        if raw.type_name.trim().is_empty() {
            return Err(err(
                source,
                "semantic_type",
                format!("type `{id}` field `{}` needs a type", raw.id),
            ));
        }
        if !seen.insert(raw.id.clone()) {
            return Err(err(
                source,
                "semantic_type",
                format!("type `{id}` has duplicate field `{}`", raw.id),
            ));
        }
        fields.push(SemanticTypeField {
            id: raw.id,
            type_name: raw.type_name,
            nullable: raw.nullable.unwrap_or(true),
        });
    }
    if form == SemanticTypeForm::Struct && fields.is_empty() {
        return Err(err(source, "semantic_type", format!("struct type `{id}` needs fields")));
    }
    if form == SemanticTypeForm::Enum && body.variants.is_empty() {
        return Err(err(source, "semantic_type", format!("enum type `{id}` needs variants")));
    }
    let mut variants = Vec::new();
    let mut seen_variants = BTreeSet::new();
    for variant in body.variants {
        let variant = variant.trim().to_string();
        if variant.is_empty() {
            return Err(err(
                source,
                "semantic_type",
                format!("enum type `{id}` has an empty variant"),
            ));
        }
        if !seen_variants.insert(variant.clone()) {
            return Err(err(
                source,
                "semantic_type",
                format!("enum type `{id}` has duplicate variant `{variant}`"),
            ));
        }
        variants.push(variant);
    }
    Ok(SemanticTypeDef {
        id: id.to_string(),
        form,
        fields,
        variants,
        provenance: vec![source.to_string()],
    })
}

fn is_builtin_type_name(raw: &str) -> bool {
    let raw = raw.trim();
    if raw.is_empty() {
        return false;
    }
    let (base, args) = match raw.find('(') {
        Some(open) => {
            if !raw.ends_with(')') {
                return false;
            }
            let inner = &raw[open + 1..raw.len() - 1];
            if inner.contains('(') || inner.contains(')') {
                return false;
            }
            (&raw[..open], Some(inner))
        }
        None => (raw, None),
    };
    let base = base.trim().to_ascii_lowercase();
    let base = base.as_str();
    match args {
        None => matches!(
            base,
            "bool"
                | "boolean"
                | "int"
                | "integer"
                | "tinyint"
                | "smallint"
                | "mediumint"
                | "bigint"
                | "decimal"
                | "numeric"
                | "number"
                | "float"
                | "double"
                | "real"
                | "serial"
                | "bigserial"
                | "smallserial"
                | "text"
                | "string"
                | "varchar"
                | "nvarchar"
                | "char"
                | "nchar"
                | "clob"
                | "uuid"
                | "date"
                | "time"
                | "timestamp"
                | "timestamptz"
                | "datetime"
                | "binary"
                | "bytea"
                | "blob"
                | "varbinary"
                | "json"
                | "jsonb"
        ),
        Some(inner) => {
            let inner = inner.trim();
            if inner.is_empty() {
                return false;
            }
            match base {
                "enum" => {
                    let mut seen = BTreeSet::new();
                    inner.split(',').all(|variant| {
                        let variant = variant.trim();
                        !variant.is_empty() && seen.insert(variant.to_string())
                    })
                }
                "decimal" | "numeric" | "number" => {
                    let parts: Vec<&str> = inner.split(',').map(str::trim).collect();
                    (1..=2).contains(&parts.len())
                        && parts.iter().all(|part| {
                            !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit())
                        })
                }
                "string" | "varchar" | "nvarchar" | "char" | "nchar" | "binary"
                | "varbinary" | "timestamp" | "time" | "datetime" => {
                    inner.bytes().all(|byte| byte.is_ascii_digit())
                }
                _ => false,
            }
        }
    }
}

fn validate_type_reference(
    raw: &str,
    snapshot: &SemanticCatalogSnapshot,
    source: &str,
    what: &str,
) -> SemanticResult<Option<String>> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(err(
            source,
            "semantic_type",
            format!("{what} needs a logical type"),
        ));
    }
    if let Some(type_id) = trimmed.strip_prefix("type:") {
        if !snapshot.types.contains_key(type_id) {
            return Err(err(
                source,
                "semantic_type",
                format!("{what} references unknown Type `{type_id}`"),
            ));
        }
        return Ok(Some(type_id.to_string()));
    }
    if let Some(dictionary_id) = trimmed.strip_prefix("dictionary:") {
        if dictionary_id.trim().is_empty() || !snapshot.dictionaries.contains_key(dictionary_id) {
            return Err(err(
                source,
                "semantic_type",
                format!("{what} references unknown dictionary `{dictionary_id}`"),
            ));
        }
        return Ok(None);
    }
    if snapshot.types.contains_key(trimmed) {
        return Ok(Some(trimmed.to_string()));
    }
    if is_builtin_type_name(trimmed) {
        return Ok(None);
    }
    Err(err(
        source,
        "semantic_type",
        format!(
            "{what} has unsupported logical type `{raw}` (not a builtin or declared `type:<id>`)"
        ),
    ))
}

fn compile_dictionary(
    body: RawDictionaryBody,
    id: &str,
    source: &str,
) -> SemanticResult<DictionaryDef> {
    validate_identifier(id, source, "dictionary")?;
    let labels = parse_localized_labels(
        body.labels,
        source,
        &format!("dictionary `{id}` labels"),
    )?;
    if body.label.as_ref().is_some_and(|label| label.trim().is_empty()) {
        return Err(err(
            source,
            "semantic_dictionary",
            format!("dictionary `{id}` label must be non-empty when present"),
        ));
    }
    if body.items.is_empty() {
        return Err(err(
            source,
            "semantic_dictionary",
            format!("dictionary `{id}` requires at least one item"),
        ));
    }
    let mut items = Vec::with_capacity(body.items.len());
    let mut codes = BTreeSet::new();
    for raw in body.items {
        let code = raw.code.trim().to_string();
        if code.is_empty() || code.chars().any(char::is_whitespace) {
            return Err(err(
                source,
                "semantic_dictionary",
                format!("dictionary `{id}` item code `{}` must be a non-empty token", raw.code),
            ));
        }
        if !codes.insert(code.to_ascii_lowercase()) {
            return Err(err(
                source,
                "semantic_dictionary",
                format!("dictionary `{id}` repeats item code `{code}`"),
            ));
        }
        if raw.label.as_ref().is_some_and(|label| label.trim().is_empty()) {
            return Err(err(
                source,
                "semantic_dictionary",
                format!("dictionary `{id}` item `{code}` label must be non-empty"),
            ));
        }
        let item_labels = parse_localized_labels(
            raw.labels,
            source,
            &format!("dictionary `{id}` item `{code}` labels"),
        )?;
        let sort_order = raw.sort_order.unwrap_or(0);
        if sort_order < 0 {
            return Err(err(
                source,
                "semantic_dictionary",
                format!("dictionary `{id}` item `{code}` sortOrder must be >= 0"),
            ));
        }
        let parent = match raw.parent {
            None => None,
            Some(parent) => {
                let parent = parent.trim().to_string();
                if parent.is_empty() {
                    return Err(err(
                        source,
                        "semantic_dictionary",
                        format!("dictionary `{id}` item `{code}` parent must be non-empty"),
                    ));
                }
                Some(parent)
            }
        };
        let mut attributes = BTreeMap::new();
        for (key, value) in raw.attributes.unwrap_or_default() {
            let key = key.trim().to_string();
            if key.is_empty() {
                return Err(err(
                    source,
                    "semantic_dictionary",
                    format!("dictionary `{id}` item `{code}` has an empty attribute key"),
                ));
            }
            if value.is_null() || value.is_array() || value.is_object() {
                return Err(err(
                    source,
                    "semantic_dictionary",
                    format!(
                        "dictionary `{id}` item `{code}` attribute `{key}` must be a scalar"
                    ),
                ));
            }
            attributes.insert(key, value);
        }
        items.push(DictionaryItemDef {
            code,
            label: raw.label.map(|label| label.trim().to_string()),
            labels: item_labels,
            enabled: raw.enabled.unwrap_or(true),
            sort_order,
            parent,
            attributes,
        });
    }
    // Hierarchy must reference existing items, not self, and be acyclic.
    let codes_by_lower: BTreeMap<String, String> = items
        .iter()
        .map(|item| (item.code.to_ascii_lowercase(), item.code.clone()))
        .collect();
    let mut parent_map: BTreeMap<String, String> = BTreeMap::new();
    for item in &mut items {
        if let Some(parent) = &item.parent {
            let Some(canonical) = codes_by_lower.get(&parent.to_ascii_lowercase()) else {
                return Err(err(
                    source,
                    "semantic_dictionary",
                    format!(
                        "dictionary `{id}` item `{}` references unknown parent `{parent}`",
                        item.code
                    ),
                ));
            };
            if canonical.eq_ignore_ascii_case(&item.code) {
                return Err(err(
                    source,
                    "semantic_dictionary",
                    format!("dictionary `{id}` item `{}` cannot be its own parent", item.code),
                ));
            }
            item.parent = Some(canonical.clone());
            parent_map.insert(item.code.clone(), canonical.clone());
        }
    }
    for code in parent_map.keys() {
        let mut cursor = code.as_str();
        let mut seen = BTreeSet::new();
        while let Some(parent) = parent_map.get(cursor) {
            if !seen.insert(cursor.to_string()) {
                return Err(err(
                    source,
                    "semantic_dictionary",
                    format!("dictionary `{id}` item parent cycle at `{cursor}`"),
                ));
            }
            cursor = parent.as_str();
        }
    }
    Ok(DictionaryDef {
        id: id.to_string(),
        label: body.label.map(|label| label.trim().to_string()),
        labels,
        items,
        provenance: vec![source.to_string()],
    })
}

fn compile_extension_table(
    body: RawExtensionTableBody,
    id: &str,
    source: &str,
) -> SemanticResult<ExtensionTableDef> {
    validate_identifier(id, source, "extension table")?;
    if body.fields.is_empty() {
        return Err(err(
            source,
            "semantic_extension_table",
            format!("extension table `{id}` needs at least one field"),
        ));
    }
    let fields = body
        .fields
        .into_iter()
        .map(|field| compile_field(field, source, None, false))
        .collect::<SemanticResult<Vec<_>>>()?;
    for field in &fields {
        if field.derived.is_some() {
            return Err(err(
                source,
                "semantic_extension_table",
                format!("extension table `{id}` field `{}` cannot be derived", field.id),
            ));
        }
        if field.binding.is_some() {
            return Err(err(
                source,
                "semantic_extension_table",
                format!(
                    "extension table `{id}` field `{}` cannot declare a binding; use Binding target extension_table:{id}",
                    field.id
                ),
            ));
        }
    }
    validate_field_namespace(&fields, source, &format!("extension table `{id}`"))?;
    Ok(ExtensionTableDef {
        id: id.to_string(),
        label: body.label,
        fields,
        provenance: vec![source.to_string()],
    })
}

fn compile_rule(body: RawRuleBody, id: &str, source: &str) -> SemanticResult<SemanticRuleDef> {
    validate_identifier(id, source, "rule")?;
    let target = body.target.trim().to_string();
    if !(target.starts_with("entity:")
        || target.starts_with("aggregate:")
        || target.starts_with("view:"))
    {
        return Err(err(
            source,
            "semantic_rule",
            format!(
                "rule `{id}` target `{target}` must be an entity:/aggregate:/view: reference"
            ),
        ));
    }
    let when = body
        .when
        .as_ref()
        .map(|value| validate_expr(value, source, &format!("rule `{id}` when"), false))
        .transpose()?;
    let condition = validate_expr(
        &body.condition,
        source,
        &format!("rule `{id}` condition"),
        false,
    )?;
    let phase = match body.phase.as_deref().map(str::trim) {
        None | Some("invariant") => RulePhase::Invariant,
        Some("pre_write") | Some("preWrite") | Some("pre-write") => RulePhase::PreWrite,
        Some("post_write") | Some("postWrite") | Some("post-write") => RulePhase::PostWrite,
        Some(other) => {
            return Err(err(
                source,
                "semantic_rule",
                format!(
                    "rule `{id}` has unknown phase `{other}` (expected pre_write|post_write|invariant)"
                ),
            ))
        }
    };
    let severity = match body.severity.as_deref().map(str::trim) {
        None | Some("error") => RuleSeverity::Error,
        Some("warning") => RuleSeverity::Warning,
        Some("info") => RuleSeverity::Info,
        Some(other) => {
            return Err(err(
                source,
                "semantic_rule",
                format!("rule `{id}` has unknown severity `{other}` (expected error|warning|info)"),
            ))
        }
    };
    if body.message.as_ref().is_some_and(|message| message.trim().is_empty()) {
        return Err(err(
            source,
            "semantic_rule",
            format!("rule `{id}` message must be non-empty when present"),
        ));
    }
    let mut actions = Vec::new();
    let mut seen_actions = BTreeSet::new();
    for action in body.actions {
        let action = action.trim().to_string();
        if action.is_empty() {
            return Err(err(
                source,
                "semantic_rule",
                format!("rule `{id}` has an empty action reference"),
            ));
        }
        if !seen_actions.insert(action.clone()) {
            return Err(err(
                source,
                "semantic_rule",
                format!("rule `{id}` references action `{action}` more than once"),
            ));
        }
        actions.push(action);
    }
    Ok(SemanticRuleDef {
        id: id.to_string(),
        target,
        when,
        condition,
        phase,
        severity,
        message: body.message,
        actions,
        provenance: vec![source.to_string()],
    })
}

fn compile_action(body: RawActionBody, id: &str, source: &str) -> SemanticResult<SemanticActionDef> {
    validate_identifier(id, source, "action")?;
    let target = body.target.trim().to_string();
    if !(target.starts_with("entity:")
        || target.starts_with("aggregate:")
        || target.starts_with("view:"))
    {
        return Err(err(
            source,
            "semantic_action",
            format!(
                "action `{id}` target `{target}` must be an entity:/aggregate:/view: reference"
            ),
        ));
    }
    let when = body
        .when
        .as_ref()
        .map(|value| validate_expr(value, source, &format!("action `{id}` when"), false))
        .transpose()?;
    let effect = match body.effect.trim() {
        "reject" => {
            if body.field.is_some()
                || body.value.is_some()
                || body.event.is_some()
                || body.payload.is_some()
                || body.handler.is_some()
                || body.input.is_some()
            {
                return Err(err(
                    source,
                    "semantic_action",
                    format!(
                        "action `{id}` reject effect only accepts optional `message`"
                    ),
                ));
            }
            ActionEffect::Reject {
                message: body.message,
            }
        }
        "set_field" | "setField" => {
            if body.message.is_some()
                || body.event.is_some()
                || body.payload.is_some()
                || body.handler.is_some()
                || body.input.is_some()
            {
                return Err(err(
                    source,
                    "semantic_action",
                    format!(
                        "action `{id}` set_field effect only accepts `field` and `value`"
                    ),
                ));
            }
            let field = body.field.ok_or_else(|| {
                err(
                    source,
                    "semantic_action",
                    format!("action `{id}` set_field requires `field`"),
                )
            })?;
            if field.trim().is_empty() {
                return Err(err(
                    source,
                    "semantic_action",
                    format!("action `{id}` set_field `field` must be non-empty"),
                ));
            }
            let value = body.value.as_ref().ok_or_else(|| {
                err(
                    source,
                    "semantic_action",
                    format!("action `{id}` set_field requires `value` expression"),
                )
            })?;
            let value = validate_expr(
                value,
                source,
                &format!("action `{id}` set_field value"),
                false,
            )?;
            ActionEffect::SetField {
                field: field.trim().to_string(),
                value,
            }
        }
        "emit_event" | "emitEvent" => {
            if body.message.is_some()
                || body.field.is_some()
                || body.value.is_some()
                || body.handler.is_some()
                || body.input.is_some()
            {
                return Err(err(
                    source,
                    "semantic_action",
                    format!(
                        "action `{id}` emit_event effect only accepts `event` and `payload`"
                    ),
                ));
            }
            let event = body.event.ok_or_else(|| {
                err(
                    source,
                    "semantic_action",
                    format!("action `{id}` emit_event requires `event`"),
                )
            })?;
            if event.trim().is_empty() {
                return Err(err(
                    source,
                    "semantic_action",
                    format!("action `{id}` emit_event `event` must be non-empty"),
                ));
            }
            let mut payload = BTreeMap::new();
            for (key, value) in body.payload.unwrap_or_default() {
                if key.trim().is_empty() {
                    return Err(err(
                        source,
                        "semantic_action",
                        format!("action `{id}` emit_event has an empty payload key"),
                    ));
                }
                let expr = validate_expr(
                    &value,
                    source,
                    &format!("action `{id}` emit_event payload `{key}`"),
                    false,
                )?;
                payload.insert(key, expr);
            }
            ActionEffect::EmitEvent {
                event: event.trim().to_string(),
                payload,
            }
        }
        "invoke_handler" | "invokeHandler" | "handler" => {
            if body.message.is_some()
                || body.field.is_some()
                || body.value.is_some()
                || body.event.is_some()
                || body.payload.is_some()
            {
                return Err(err(
                    source,
                    "semantic_action",
                    format!(
                        "action `{id}` invoke_handler effect only accepts `handler` and `input`"
                    ),
                ));
            }
            let handler = body.handler.ok_or_else(|| {
                err(
                    source,
                    "semantic_action",
                    format!("action `{id}` invoke_handler requires `handler`"),
                )
            })?;
            let handler = handler.trim().to_string();
            if handler.is_empty() {
                return Err(err(
                    source,
                    "semantic_action",
                    format!("action `{id}` invoke_handler `handler` must be non-empty"),
                ));
            }
            if handler.chars().any(char::is_whitespace) {
                return Err(err(
                    source,
                    "semantic_action",
                    format!("action `{id}` invoke_handler `handler` cannot contain whitespace"),
                ));
            }
            let mut input = BTreeMap::new();
            for (key, value) in body.input.unwrap_or_default() {
                if key.trim().is_empty() {
                    return Err(err(
                        source,
                        "semantic_action",
                        format!("action `{id}` invoke_handler has an empty input key"),
                    ));
                }
                let expr = validate_expr(
                    &value,
                    source,
                    &format!("action `{id}` invoke_handler input `{key}`"),
                    false,
                )?;
                input.insert(key, expr);
            }
            ActionEffect::InvokeHandler { handler, input }
        }
        other => {
            return Err(err(
                source,
                "semantic_action",
                format!(
                    "action `{id}` has unknown effect `{other}` (expected reject|set_field|emit_event|invoke_handler)"
                ),
            ))
        }
    };
    Ok(SemanticActionDef {
        id: id.to_string(),
        target,
        when,
        effect,
        provenance: vec![source.to_string()],
    })
}

fn compile_state_machine(
    body: RawStateMachineBody,
    id: &str,
    source: &str,
) -> SemanticResult<StateMachineDef> {
    validate_identifier(id, source, "state machine")?;
    let target = body.target.trim().to_string();
    if !(target.starts_with("entity:")
        || target.starts_with("aggregate:")
        || target.starts_with("view:"))
    {
        return Err(err(
            source,
            "semantic_state_machine",
            format!(
                "state machine `{id}` target `{target}` must be an entity:/aggregate:/view: reference"
            ),
        ));
    }
    let field = body.field.trim().to_string();
    if field.is_empty() {
        return Err(err(
            source,
            "semantic_state_machine",
            format!("state machine `{id}` requires a non-empty `field`"),
        ));
    }
    let initial = body.initial.trim().to_string();
    if initial.is_empty() {
        return Err(err(
            source,
            "semantic_state_machine",
            format!("state machine `{id}` requires a non-empty `initial` state"),
        ));
    }
    if body.states.is_empty() {
        return Err(err(
            source,
            "semantic_state_machine",
            format!("state machine `{id}` requires at least one state"),
        ));
    }
    let mut states = Vec::with_capacity(body.states.len());
    let mut state_names = BTreeSet::new();
    for raw in body.states {
        let name = raw.name.trim().to_string();
        if name.is_empty() {
            return Err(err(
                source,
                "semantic_state_machine",
                format!("state machine `{id}` has an empty state name"),
            ));
        }
        if !state_names.insert(name.clone()) {
            return Err(err(
                source,
                "semantic_state_machine",
                format!("state machine `{id}` repeats state `{name}`"),
            ));
        }
        states.push(StateDef {
            name,
            terminal: raw.terminal.unwrap_or(false),
        });
    }
    if !state_names.contains(&initial) {
        return Err(err(
            source,
            "semantic_state_machine",
            format!("state machine `{id}` initial state `{initial}` is not declared"),
        ));
    }
    let mut transitions = Vec::with_capacity(body.transitions.len());
    let mut transition_ids = BTreeSet::new();
    for raw in body.transitions {
        validate_identifier(&raw.id, source, "state transition")?;
        if !transition_ids.insert(raw.id.clone()) {
            return Err(err(
                source,
                "semantic_state_machine",
                format!("state machine `{id}` has duplicate transition id `{}`", raw.id),
            ));
        }
        let from = raw.from.trim().to_string();
        let to = raw.to.trim().to_string();
        if from.is_empty() || to.is_empty() {
            return Err(err(
                source,
                "semantic_state_machine",
                format!(
                    "state machine `{id}` transition `{}` requires non-empty from/to states",
                    raw.id
                ),
            ));
        }
        if !state_names.contains(&from) {
            return Err(err(
                source,
                "semantic_state_machine",
                format!(
                    "state machine `{id}` transition `{}` references unknown from state `{from}`",
                    raw.id
                ),
            ));
        }
        if !state_names.contains(&to) {
            return Err(err(
                source,
                "semantic_state_machine",
                format!(
                    "state machine `{id}` transition `{}` references unknown to state `{to}`",
                    raw.id
                ),
            ));
        }
        let guard = raw
            .guard
            .as_ref()
            .map(|value| {
                validate_expr(
                    value,
                    source,
                    &format!("state machine `{id}` transition `{}` guard", raw.id),
                    false,
                )
            })
            .transpose()?;
        let mut actions = Vec::new();
        let mut seen_actions = BTreeSet::new();
        for action in raw.actions {
            let action = action.trim().to_string();
            if action.is_empty() {
                return Err(err(
                    source,
                    "semantic_state_machine",
                    format!(
                        "state machine `{id}` transition `{}` has an empty action reference",
                        raw.id
                    ),
                ));
            }
            if !seen_actions.insert(action.clone()) {
                return Err(err(
                    source,
                    "semantic_state_machine",
                    format!(
                        "state machine `{id}` transition `{}` repeats action `{action}`",
                        raw.id
                    ),
                ));
            }
            actions.push(action);
        }
        let approval = match raw.approval {
            None => None,
            Some(raw_approval) => {
                let mut roles = Vec::new();
                let mut seen_roles = BTreeSet::new();
                for role in raw_approval.roles {
                    let role = role.trim().to_string();
                    if role.is_empty() {
                        return Err(err(
                            source,
                            "semantic_state_machine",
                            format!(
                                "state machine `{id}` transition `{}` approval has an empty role",
                                raw.id
                            ),
                        ));
                    }
                    if !seen_roles.insert(role.to_ascii_lowercase()) {
                        return Err(err(
                            source,
                            "semantic_state_machine",
                            format!(
                                "state machine `{id}` transition `{}` approval repeats role `{role}`",
                                raw.id
                            ),
                        ));
                    }
                    roles.push(role);
                }
                if roles.is_empty() {
                    return Err(err(
                        source,
                        "semantic_state_machine",
                        format!(
                            "state machine `{id}` transition `{}` approval requires non-empty roles",
                            raw.id
                        ),
                    ));
                }
                let approvals_required = raw_approval.approvals_required.unwrap_or(1);
                if approvals_required == 0 {
                    return Err(err(
                        source,
                        "semantic_state_machine",
                        format!(
                            "state machine `{id}` transition `{}` approvalsRequired must be >= 1",
                            raw.id
                        ),
                    ));
                }
                let reject_to = match raw_approval.reject_to {
                    None => None,
                    Some(reject_to) => {
                        let reject_to = reject_to.trim().to_string();
                        if reject_to.is_empty() {
                            return Err(err(
                                source,
                                "semantic_state_machine",
                                format!(
                                    "state machine `{id}` transition `{}` rejectTo must be non-empty",
                                    raw.id
                                ),
                            ));
                        }
                        if !state_names.contains(&reject_to) {
                            return Err(err(
                                source,
                                "semantic_state_machine",
                                format!(
                                    "state machine `{id}` transition `{}` rejectTo references unknown state `{reject_to}`",
                                    raw.id
                                ),
                            ));
                        }
                        Some(reject_to)
                    }
                };
                Some(StateApprovalDef {
                    roles,
                    approvals_required,
                    reject_to,
                })
            }
        };
        transitions.push(StateTransitionDef {
            id: raw.id,
            from,
            to,
            guard,
            actions,
            approval,
        });
    }
    Ok(StateMachineDef {
        id: id.to_string(),
        target,
        field,
        initial,
        states,
        transitions,
        provenance: vec![source.to_string()],
    })
}

fn validate_search_token(value: &str, source: &str, what: &str) -> SemanticResult<String> {
    let trimmed = value.trim();
    if trimmed.is_empty() || trimmed.len() > 64 {
        return Err(err(
            source,
            "semantic_search",
            format!("search index {what} must be 1..=64 chars"),
        ));
    }
    let mut chars = trimmed.chars();
    let first = chars.next().expect("non-empty");
    let valid = (first.is_ascii_alphanumeric() || first == '_')
        && chars.all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '_' | '-' | '.'));
    if !valid {
        return Err(err(
            source,
            "semantic_search",
            format!("search index {what} `{trimmed}` contains unsupported characters"),
        ));
    }
    Ok(trimmed.to_string())
}

fn compile_search_index(
    raw: RawSearchIndexBody,
    id: &str,
    source: &str,
) -> SemanticResult<SearchIndexDef> {
    validate_identifier(id, source, "search index")?;
    let target = raw.target.trim();
    if target.is_empty() {
        return Err(err(
            source,
            "semantic_search",
            format!("search index `{id}` target must be non-empty"),
        ));
    }
    let (target_kind, target_id) = split_ref(target, source, "semantic_search")?;
    if target_kind != "entity" && target_kind != "view" {
        return Err(err(
            source,
            "semantic_search",
            format!(
                "search index `{id}` target `{target}` must use entity:<id> or view:<id>"
            ),
        ));
    }
    if target_id.contains('#') {
        return Err(err(
            source,
            "semantic_search",
            format!("search index `{id}` target `{target}` must not include a field fragment"),
        ));
    }
    let lane = match raw.lane.as_deref().map(str::trim) {
        None | Some("") | Some("db_native") => SearchLane::DbNative,
        Some("external") => SearchLane::External,
        Some(other) => {
            return Err(err(
                source,
                "semantic_search",
                format!(
                    "search index `{id}` has unknown lane `{other}` (expected db_native|external)"
                ),
            ))
        }
    };
    let provider = match raw.provider.as_deref().map(str::trim) {
        None | Some("") => None,
        Some(value) => Some(validate_search_token(value, source, "provider")?),
    };
    match lane {
        SearchLane::DbNative if provider.is_some() => {
            return Err(err(
                source,
                "semantic_search",
                format!("search index `{id}` with lane db_native must not declare a provider"),
            ))
        }
        SearchLane::External if provider.is_none() => {
            return Err(err(
                source,
                "semantic_search",
                format!("search index `{id}` with lane external requires a provider"),
            ))
        }
        _ => {}
    }
    let language = match raw.language.as_deref().map(str::trim) {
        None | Some("") => "simple".to_string(),
        Some(value) => validate_search_token(value, source, "language")?,
    };
    Ok(SearchIndexDef {
        id: id.to_string(),
        target: target.to_string(),
        fields: raw
            .fields
            .into_iter()
            .map(|field| field.trim().to_string())
            .collect(),
        lane,
        provider,
        language,
        provenance: Vec::new(),
    })
}

fn search_target_field_lookup(
    snapshot: &SemanticCatalogSnapshot,
    target: &str,
    source: &str,
    index_id: &str,
) -> SemanticResult<BTreeMap<String, (String, String)>> {
    let (target_kind, target_id) = split_ref(target, source, "semantic_search")?;
    let mut out = BTreeMap::new();
    let mut insert_field = |field: &SemanticFieldDef| {
        for name in field.names() {
            out.entry(name.to_ascii_lowercase())
                .or_insert_with(|| (field.id.clone(), field.type_name.clone()));
        }
    };
    match target_kind {
        "entity" => {
            if !snapshot.entities.contains_key(target_id) {
                return Err(err(
                    source,
                    "semantic_search",
                    format!("search index `{index_id}` target entity `{target_id}` does not exist"),
                ));
            }
            for (field, _) in snapshot.entity_fields(target_id) {
                insert_field(field);
            }
        }
        "view" => {
            let Some(view) = snapshot.views.get(target_id) else {
                return Err(err(
                    source,
                    "semantic_search",
                    format!("search index `{index_id}` target view `{target_id}` does not exist"),
                ));
            };
            if let Some(root) = target_root_entity(snapshot, &format!("view:{target_id}")) {
                for (field, _) in snapshot.entity_fields(&root) {
                    insert_field(field);
                }
            }
            for field in &view.fields {
                insert_field(field);
            }
            for item in &view.select {
                let Some(alias) = &item.alias else {
                    continue;
                };
                let path = item.path.trim();
                if path == "*" || path.contains('.') {
                    continue;
                }
                if let Some(entry) = out.get(&path.to_ascii_lowercase()).cloned() {
                    out.entry(alias.to_ascii_lowercase()).or_insert(entry);
                }
            }
        }
        _ => {
            return Err(err(
                source,
                "semantic_search",
                format!("search index `{index_id}` target `{target}` must be entity or view"),
            ))
        }
    }
    Ok(out)
}

fn validate_search_indexes(
    snapshot: &mut SemanticCatalogSnapshot,
    sources: &BTreeMap<String, String>,
) -> SemanticResult<()> {
    let ids: Vec<String> = snapshot.search_indexes.keys().cloned().collect();
    for id in ids {
        let source = sources
            .get(&format!("search_index:{id}"))
            .cloned()
            .unwrap_or_else(|| "<search_index>".into());
        let mut def = snapshot
            .search_indexes
            .get(&id)
            .cloned()
            .expect("search index exists");
        let lookup = search_target_field_lookup(snapshot, &def.target, &source, &id)?;
        if def.fields.is_empty() {
            return Err(err(
                &source,
                "semantic_search",
                format!("search index `{id}` requires at least one field"),
            ));
        }
        let (target_kind, target_id) = split_ref(&def.target, &source, "semantic_search")?;
        let mut canonical_fields = Vec::with_capacity(def.fields.len());
        let mut seen = BTreeSet::new();
        for raw in &def.fields {
            let trimmed = raw.trim();
            if trimmed.is_empty() {
                return Err(err(
                    &source,
                    "semantic_search",
                    format!("search index `{id}` field reference must be non-empty"),
                ));
            }
            let (canonical, type_name) = if trimmed.contains('#') {
                let (kind, owner, field) =
                    parse_field_ref(trimmed, &source, "semantic_search").map_err(|error| {
                        err(
                            &source,
                            "semantic_search",
                            format!("search index `{id}` field `{trimmed}` is invalid: {}", error.message),
                        )
                    })?;
                if kind != target_kind || owner != target_id {
                    return Err(err(
                        &source,
                        "semantic_search",
                        format!(
                            "search index `{id}` field `{trimmed}` does not belong to `{}`",
                            def.target
                        ),
                    ));
                }
                lookup
                    .get(&field.to_ascii_lowercase())
                    .cloned()
                    .ok_or_else(|| {
                        err(
                            &source,
                            "semantic_search",
                            format!(
                                "search index `{id}` references unknown field `{trimmed}` on `{}`",
                                def.target
                            ),
                        )
                    })?
            } else {
                lookup
                    .get(&trimmed.to_ascii_lowercase())
                    .cloned()
                    .ok_or_else(|| {
                        err(
                            &source,
                            "semantic_search",
                            format!(
                                "search index `{id}` references unknown field `{trimmed}` on `{}`",
                                def.target
                            ),
                        )
                    })?
            };
            let base_type = type_name
                .trim()
                .split('(')
                .next()
                .unwrap_or("")
                .trim()
                .to_ascii_lowercase();
            if matches!(base_type.as_str(), "bool" | "boolean") {
                return Err(err(
                    &source,
                    "semantic_search",
                    format!(
                        "search index `{id}` field `{canonical}` has non-searchable type `{type_name}`"
                    ),
                ));
            }
            if !seen.insert(canonical.to_ascii_lowercase()) {
                return Err(err(
                    &source,
                    "semantic_search",
                    format!("search index `{id}` repeats field `{canonical}`"),
                ));
            }
            canonical_fields.push(canonical);
        }
        def.fields = canonical_fields;
        snapshot.search_indexes.insert(id, def);
    }
    Ok(())
}

fn validate_state_machines(
    snapshot: &SemanticCatalogSnapshot,
    sources: &BTreeMap<String, String>,
) -> SemanticResult<()> {
    for (machine_id, machine) in &snapshot.state_machines {
        let source = sources
            .get(&format!("state_machine:{machine_id}"))
            .cloned()
            .unwrap_or_else(|| "<state_machine>".into());
        let Some(root_entity) = target_root_entity(snapshot, &machine.target) else {
            return Err(err(
                &source,
                "semantic_state_machine",
                format!(
                    "state machine `{machine_id}` target `{}` does not resolve",
                    machine.target
                ),
            ));
        };
        let Some(field_def) = snapshot.entity_field(&root_entity, &machine.field) else {
            return Err(err(
                &source,
                "semantic_state_machine",
                format!(
                    "state machine `{machine_id}` field `{}` does not resolve on entity `{root_entity}`",
                    machine.field
                ),
            ));
        };
        if field_def.derived.is_some() {
            return Err(err(
                &source,
                "semantic_state_machine",
                format!(
                    "state machine `{machine_id}` field `{}` cannot be derived",
                    field_def.id
                ),
            ));
        }
        let states: BTreeMap<&str, bool> = machine
            .states
            .iter()
            .map(|state| (state.name.as_str(), state.terminal))
            .collect();
        for transition in &machine.transitions {
            if states.get(transition.from.as_str()).copied().unwrap_or(false) {
                return Err(err(
                    &source,
                    "semantic_state_machine",
                    format!(
                        "state machine `{machine_id}` transition `{}` leaves terminal state `{}`",
                        transition.id, transition.from
                    ),
                ));
            }
            for action_ref in &transition.actions {
                let action_id = action_ref
                    .strip_prefix("action:")
                    .unwrap_or(action_ref.as_str());
                let Some(action) = snapshot.actions.get(action_id) else {
                    return Err(err(
                        &source,
                        "semantic_state_machine",
                        format!(
                            "state machine `{machine_id}` transition `{}` references unknown action `{action_ref}`",
                            transition.id
                        ),
                    ));
                };
                let action_root = target_root_entity(snapshot, &action.target).ok_or_else(|| {
                    err(
                        &source,
                        "semantic_state_machine",
                        format!(
                            "state machine `{machine_id}` action `{action_ref}` target does not resolve"
                        ),
                    )
                })?;
                if action_root != root_entity {
                    return Err(err(
                        &source,
                        "semantic_state_machine",
                        format!(
                            "state machine `{machine_id}` action `{action_ref}` targets `{action_root}`, expected `{root_entity}`"
                        ),
                    ));
                }
            }
        }
    }
    Ok(())
}

fn validate_unique_refs(
    source: &str,
    package_id: &str,
    field: &str,
    refs: Vec<String>,
) -> SemanticResult<Vec<String>> {
    let mut out = Vec::with_capacity(refs.len());
    let mut seen = BTreeSet::new();
    for reference in refs {
        let reference = reference.trim().to_string();
        if reference.is_empty() {
            return Err(err(
                source,
                "semantic_package",
                format!("package `{package_id}` field `{field}` has an empty reference"),
            ));
        }
        if !seen.insert(reference.clone()) {
            return Err(err(
                source,
                "semantic_package",
                format!("package `{package_id}` field `{field}` repeats `{reference}`"),
            ));
        }
        out.push(reference);
    }
    Ok(out)
}

fn compile_package(body: RawPackageBody, id: &str, source: &str) -> SemanticResult<PackageDef> {
    validate_identifier(id, source, "package")?;
    if let Some(version) = &body.version {
        if version.trim().is_empty() || version.len() > 64 {
            return Err(err(
                source,
                "semantic_package",
                format!("package `{id}` version must be 1..=64 chars"),
            ));
        }
    }
    if let Some(namespace) = &body.namespace {
        validate_identifier(namespace, source, "package namespace")?;
    }
    if body
        .description
        .as_ref()
        .is_some_and(|text| text.len() > 2048)
    {
        return Err(err(
            source,
            "semantic_package",
            format!("package `{id}` description exceeds 2048 chars"),
        ));
    }
    let mut dependencies = Vec::new();
    let mut seen_deps = BTreeSet::new();
    for dep in body.dependencies {
        if dep.id.trim().is_empty() {
            return Err(err(
                source,
                "semantic_package",
                format!("package `{id}` has an empty dependency id"),
            ));
        }
        if dep.id == id {
            return Err(err(
                source,
                "semantic_package",
                format!("package `{id}` cannot depend on itself"),
            ));
        }
        if dep.version.as_ref().is_some_and(|version| version.trim().is_empty()) {
            return Err(err(
                source,
                "semantic_package",
                format!("package `{id}` dependency `{}` has empty version", dep.id),
            ));
        }
        if !seen_deps.insert(dep.id.clone()) {
            return Err(err(
                source,
                "semantic_package",
                format!("package `{id}` repeats dependency `{}`", dep.id),
            ));
        }
        dependencies.push(PackageDependency {
            id: dep.id,
            version: dep.version,
        });
    }
    Ok(PackageDef {
        id: id.to_string(),
        version: body.version,
        namespace: body.namespace,
        label: body.label,
        description: body.description,
        dependencies,
        extensions: validate_unique_refs(source, id, "extensions", body.extensions)?,
        views: validate_unique_refs(source, id, "views", body.views)?,
        bindings: validate_unique_refs(source, id, "bindings", body.bindings)?,
        policies: validate_unique_refs(source, id, "policies", body.policies)?,
        types: validate_unique_refs(source, id, "types", body.types)?,
        extension_tables: validate_unique_refs(
            source,
            id,
            "extensionTables",
            body.extension_tables,
        )?,
        rules: validate_unique_refs(source, id, "rules", body.rules)?,
        actions: validate_unique_refs(source, id, "actions", body.actions)?,
        provenance: vec![source.to_string()],
    })
}

fn validate_field_constraints(
    snapshot: &SemanticCatalogSnapshot,
    sources: &BTreeMap<String, String>,
) -> SemanticResult<()> {
    for (entity_id, _) in &snapshot.entities {
        let source = sources
            .get(&format!("entity:{entity_id}"))
            .cloned()
            .unwrap_or_else(|| "<entity>".into());
        for (field, _) in snapshot.entity_fields(entity_id) {
            for constraint in &field.constraints {
                match constraint {
                    FieldConstraint::Currency {
                        currency_field, ..
                    } => {
                        let Some(companion) = snapshot.entity_field(entity_id, currency_field) else {
                            return Err(err(
                                &source,
                                "semantic_constraint",
                                format!(
                                    "field `{}` currency constraint references unknown currencyField `{currency_field}` on entity `{entity_id}`",
                                    field.id
                                ),
                            ));
                        };
                        if companion.id == field.id {
                            return Err(err(
                                &source,
                                "semantic_constraint",
                                format!(
                                    "field `{}` currency constraint currencyField cannot reference itself",
                                    field.id
                                ),
                            ));
                        }
                    }
                    FieldConstraint::Unit { unit_field, .. } => {
                        let Some(companion) = snapshot.entity_field(entity_id, unit_field) else {
                            return Err(err(
                                &source,
                                "semantic_constraint",
                                format!(
                                    "field `{}` unit constraint references unknown unitField `{unit_field}` on entity `{entity_id}`",
                                    field.id
                                ),
                            ));
                        };
                        if companion.id == field.id {
                            return Err(err(
                                &source,
                                "semantic_constraint",
                                format!(
                                    "field `{}` unit constraint unitField cannot reference itself",
                                    field.id
                                ),
                            ));
                        }
                    }
                    FieldConstraint::Enum { .. } | FieldConstraint::Range { .. } => {}
                }
            }
        }
    }
    Ok(())
}

fn validate_semantic_types(
    snapshot: &SemanticCatalogSnapshot,
    sources: &BTreeMap<String, String>,
) -> SemanticResult<()> {
    let mut type_edges: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for (type_id, type_def) in &snapshot.types {
        let source = sources
            .get(&format!("type:{type_id}"))
            .cloned()
            .unwrap_or_else(|| "<type>".into());
        let mut edges = BTreeSet::new();
        for field in &type_def.fields {
            if let Some(referenced) = validate_type_reference(
                &field.type_name,
                snapshot,
                &source,
                &format!("type `{type_id}` field `{}`", field.id),
            )? {
                edges.insert(referenced);
            }
        }
        type_edges.insert(type_id.clone(), edges);
    }
    for (entity_id, entity) in &snapshot.entities {
        let source = sources
            .get(&format!("entity:{entity_id}"))
            .cloned()
            .unwrap_or_else(|| "<entity>".into());
        for field in &entity.fields {
            validate_type_reference(
                &field.type_name,
                snapshot,
                &source,
                &format!("entity `{entity_id}` field `{}`", field.id),
            )?;
        }
    }
    for (extension_id, extension) in &snapshot.extensions {
        let source = sources
            .get(&format!("extension:{extension_id}"))
            .cloned()
            .unwrap_or_else(|| "<extension>".into());
        for field in &extension.fields {
            validate_type_reference(
                &field.type_name,
                snapshot,
                &source,
                &format!("extension `{extension_id}` field `{}`", field.id),
            )?;
        }
    }
    for (view_id, view) in &snapshot.views {
        let source = sources
            .get(&format!("view:{view_id}"))
            .cloned()
            .unwrap_or_else(|| "<view>".into());
        for field in &view.fields {
            validate_type_reference(
                &field.type_name,
                snapshot,
                &source,
                &format!("view `{view_id}` field `{}`", field.id),
            )?;
        }
    }
    for (table_id, table) in &snapshot.extension_tables {
        let source = sources
            .get(&format!("extension_table:{table_id}"))
            .cloned()
            .unwrap_or_else(|| "<extension_table>".into());
        for field in &table.fields {
            validate_type_reference(
                &field.type_name,
                snapshot,
                &source,
                &format!("extension table `{table_id}` field `{}`", field.id),
            )?;
        }
    }
    fn visit_type(
        node: &str,
        edges: &BTreeMap<String, BTreeSet<String>>,
        state: &mut BTreeMap<String, u8>,
        stack: &mut Vec<String>,
    ) -> Result<(), Vec<String>> {
        match state.get(node).copied().unwrap_or(0) {
            1 => {
                let cycle = stack
                    .iter()
                    .skip_while(|item| item.as_str() != node)
                    .cloned()
                    .chain(std::iter::once(node.to_string()))
                    .collect::<Vec<_>>()
                    .join(" -> ");
                return Err(vec![cycle]);
            }
            2 => return Ok(()),
            _ => {}
        }
        state.insert(node.to_string(), 1);
        stack.push(node.to_string());
        if let Some(children) = edges.get(node) {
            for child in children {
                if edges.contains_key(child) {
                    visit_type(child, edges, state, stack)?;
                }
            }
        }
        stack.pop();
        state.insert(node.to_string(), 2);
        Ok(())
    }
    let mut state = BTreeMap::new();
    for type_id in snapshot.types.keys() {
        let mut stack = Vec::new();
        if let Err(cycle) = visit_type(type_id, &type_edges, &mut state, &mut stack) {
            let source = sources
                .get(&format!("type:{type_id}"))
                .cloned()
                .unwrap_or_else(|| "<type>".into());
            return Err(err(
                &source,
                "semantic_type",
                format!("cyclic Type reference: {}", cycle.join(" -> ")),
            ));
        }
    }
    Ok(())
}

fn split_ref<'a>(reference: &'a str, source: &str, code: &'static str) -> SemanticResult<(&'a str, &'a str)> {
    let Some((kind, rest)) = reference.split_once(':') else {
        return Err(err(
            source,
            code,
            format!("reference `{reference}` must have a typed prefix"),
        ));
    };
    if rest.is_empty() {
        return Err(err(
            source,
            code,
            format!("reference `{reference}` has an empty id"),
        ));
    }
    Ok((kind, rest))
}

fn parse_field_ref<'a>(
    reference: &'a str,
    source: &str,
    code: &'static str,
) -> SemanticResult<(&'a str, &'a str, &'a str)> {
    let (kind, rest) = split_ref(reference, source, code)?;
    let Some((owner, field)) = rest.split_once('#') else {
        return Err(err(
            source,
            code,
            format!("field reference `{reference}` must use `<kind>:<id>#<field>`"),
        ));
    };
    if field.is_empty() || field.contains('#') {
        return Err(err(
            source,
            code,
            format!("field reference `{reference}` has an invalid field id"),
        ));
    }
    Ok((kind, owner, field))
}

fn all_entity_field_names(
    snapshot: &SemanticCatalogSnapshot,
    entity_id: &str,
) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    for (field, _) in snapshot.entity_fields(entity_id) {
        for name in field.names() {
            out.insert(name.to_ascii_lowercase(), field.id.clone());
        }
    }
    out
}

fn field_exists_on_entity(
    snapshot: &SemanticCatalogSnapshot,
    entity_id: &str,
    field: &str,
) -> bool {
    all_entity_field_names(snapshot, entity_id)
        .contains_key(&field.to_ascii_lowercase())
}

fn validate_index_hints(
    fields: &[SemanticFieldDef],
    snapshot: &SemanticCatalogSnapshot,
    target_entity: &str,
    source: &str,
    owner: &str,
) -> SemanticResult<()> {
    for field in fields {
        for hint in &field.index_hints {
            for reference in &hint.fields {
                if reference.starts_with("entity:") || reference.starts_with("extension:") {
                    let (kind, owner_id, field_id) = parse_field_ref(reference, source, "semantic_index")?;
                    match kind {
                        "entity" => {
                            if owner_id != target_entity || !field_exists_on_entity(snapshot, owner_id, field_id) {
                                return Err(err(
                                    source,
                                    "semantic_index",
                                    format!("{owner}: index hint `{}` references unknown field `{reference}`", hint.id),
                                ));
                            }
                        }
                        "extension" => {
                            let Some(extension) = snapshot.extensions.get(owner_id) else {
                                return Err(err(
                                    source,
                                    "semantic_index",
                                    format!("{owner}: index hint `{}` references unknown extension `{owner_id}`", hint.id),
                                ));
                            };
                            if extension.target != format!("entity:{target_entity}")
                                || !extension.fields.iter().any(|candidate| candidate.id == field_id)
                            {
                                return Err(err(
                                    source,
                                    "semantic_index",
                                    format!("{owner}: index hint `{}` references unknown extension field `{reference}`", hint.id),
                                ));
                            }
                        }
                        _ => {
                            return Err(err(
                                source,
                                "semantic_index",
                                format!("{owner}: invalid index hint field reference `{reference}`"),
                            ))
                        }
                    }
                } else if !field_exists_on_entity(snapshot, target_entity, reference) {
                    return Err(err(
                        source,
                        "semantic_index",
                        format!("{owner}: index hint `{}` references unknown field `{reference}`", hint.id),
                    ));
                }
            }
        }
    }
    Ok(())
}

fn validate_extension_targets(
    snapshot: &mut SemanticCatalogSnapshot,
    sources: &BTreeMap<String, String>,
) -> SemanticResult<()> {
    let extension_ids: Vec<String> = snapshot.extensions.keys().cloned().collect();
    let mut entity_extension_names: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut view_extension_names: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();

    for ext_id in &extension_ids {
        let extension = snapshot
            .extensions
            .get(ext_id)
            .cloned()
            .expect("extension id collected from snapshot");
        let source = sources
            .get(&format!("extension:{ext_id}"))
            .cloned()
            .unwrap_or_else(|| "<extension>".into());
        let (kind, target_id) = split_ref(&extension.target, &source, "semantic_extension")?;
        let extension_has_policies = snapshot
            .policies
            .values()
            .any(|policy| policy.extension_id.as_deref() == Some(ext_id.as_str()));
        match kind {
            "entity" => {
                let Some(entity) = snapshot.entities.get(target_id).cloned() else {
                    return Err(err(
                        &source,
                        "semantic_extension",
                        format!("extension `{ext_id}` targets unknown entity `{target_id}`"),
                    ));
                };
                if extension_has_policies && !entity.extensible.field_policies {
                    return Err(err(
                        &source,
                        "semantic_extension",
                        format!("entity `{target_id}` does not allow extension field policies"),
                    ));
                }
                if !extension.fields.is_empty() && !entity.extensible.fields {
                    return Err(err(
                        &source,
                        "semantic_extension",
                        format!("entity `{target_id}` does not allow field extensions"),
                    ));
                }
                if !extension.expose.is_empty() || !extension.members.is_empty() {
                    return Err(err(
                        &source,
                        "semantic_extension",
                        format!("extension `{ext_id}` targeting entity `{target_id}` may only add fields"),
                    ));
                }
                let known = entity_extension_names
                    .entry(target_id.to_string())
                    .or_insert_with(|| {
                        entity
                            .fields
                            .iter()
                            .flat_map(|f| f.names().map(|n| n.to_ascii_lowercase()))
                            .collect()
                    });
                for field in &extension.fields {
                    let mut local = BTreeSet::new();
                    for name in field.names() {
                        let key = name.to_ascii_lowercase();
                        if !local.insert(key.clone()) {
                            continue;
                        }
                        if !known.insert(key) {
                            return Err(err(
                                &source,
                                "semantic_extension",
                                format!(
                                    "extension `{ext_id}` field `{}` exposed name `{name}` collides on entity `{target_id}`",
                                    field.id
                                ),
                            ));
                        }
                    }
                    if !field.index_hints.is_empty() && !entity.extensible.index_hints {
                        return Err(err(
                            &source,
                            "semantic_extension",
                            format!("entity `{target_id}` does not allow index hints"),
                        ));
                    }
                }
                if !extension.fields.is_empty() && entity.extensible.fields == false {
                    return Err(err(
                        &source,
                        "semantic_extension",
                        format!("entity `{target_id}` is not extensible for fields"),
                    ));
                }
            }
            "view" => {
                let Some(view) = snapshot.views.get(target_id).cloned() else {
                    return Err(err(
                        &source,
                        "semantic_extension",
                        format!("extension `{ext_id}` targets unknown view `{target_id}`"),
                    ));
                };
                if extension_has_policies && !view.extensible.field_policies {
                    return Err(err(
                        &source,
                        "semantic_extension",
                        format!("view `{target_id}` does not allow extension field policies"),
                    ));
                }
                if (!extension.fields.is_empty() || !extension.expose.is_empty())
                    && !view.extensible.fields
                {
                    return Err(err(
                        &source,
                        "semantic_extension",
                        format!("view `{target_id}` does not allow field extensions"),
                    ));
                }
                if !extension.members.is_empty() {
                    return Err(err(
                        &source,
                        "semantic_extension",
                        format!("extension `{ext_id}` targeting view `{target_id}` cannot add members"),
                    ));
                }
                for field in &extension.fields {
                    if field.derived.is_none() {
                        return Err(err(
                            &source,
                            "semantic_extension",
                            format!("view extension field `{}` must be derived", field.id),
                        ));
                    }
                    if field.writable || field.binding.is_some() {
                        return Err(err(
                            &source,
                            "semantic_extension",
                            format!("view extension field `{}` must be read-only without binding", field.id),
                        ));
                    }
                }
                let known = view_extension_names
                    .entry(target_id.to_string())
                    .or_insert_with(|| {
                        view.fields
                            .iter()
                            .flat_map(|f| f.names().map(|n| n.to_ascii_lowercase()))
                            .collect()
                    });
                for field in &extension.fields {
                    let mut local = BTreeSet::new();
                    for name in field.names() {
                        let key = name.to_ascii_lowercase();
                        if !local.insert(key.clone()) {
                            continue;
                        }
                        if !known.insert(key) {
                            return Err(err(
                                &source,
                                "semantic_extension",
                                format!(
                                    "extension `{ext_id}` view field `{}` name `{name}` collides on view `{target_id}`",
                                    field.id
                                ),
                            ));
                        }
                    }
                }
                for expose in &extension.expose {
                    let Some(alias) = &expose.alias else {
                        continue;
                    };
                    if !known.insert(alias.to_ascii_lowercase()) {
                        return Err(err(
                            &source,
                            "semantic_extension",
                            format!(
                                "extension `{ext_id}` expose alias `{alias}` collides on view `{target_id}`"
                            ),
                        ));
                    }
                }
            }
            "aggregate" => {
                let Some(aggregate) = snapshot.aggregates.get(target_id).cloned() else {
                    return Err(err(
                        &source,
                        "semantic_extension",
                        format!("extension `{ext_id}` targets unknown aggregate `{target_id}`"),
                    ));
                };
                if extension_has_policies && !aggregate.extensible.field_policies {
                    return Err(err(
                        &source,
                        "semantic_extension",
                        format!("aggregate `{target_id}` does not allow extension field policies"),
                    ));
                }
                if !extension.members.is_empty() && !aggregate.extensible.members {
                    return Err(err(
                        &source,
                        "semantic_extension",
                        format!("aggregate `{target_id}` does not allow member extensions"),
                    ));
                }
                if !extension.fields.is_empty() || !extension.expose.is_empty() {
                    return Err(err(
                        &source,
                        "semantic_extension",
                        format!("extension `{ext_id}` targeting aggregate `{target_id}` may only add members"),
                    ));
                }
            }
            other => {
                return Err(err(
                    &source,
                    "semantic_extension",
                    format!("extension `{ext_id}` has unsupported target kind `{other}`"),
                ))
            }
        }
    }

    // Now that every extension field exists in the snapshot, validate index hints.
    for extension in snapshot.extensions.values() {
        if let Some((kind, target_id)) = extension.target.split_once(':') {
            if kind == "entity" {
                if let Some(source) = sources.get(&format!("extension:{}", extension.id)) {
                    validate_index_hints(
                        &extension.fields,
                        snapshot,
                        target_id,
                        source,
                        &format!("extension `{}`", extension.id),
                    )?;
                }
            }
        }
    }
    Ok(())
}

fn validate_aggregates(
    snapshot: &SemanticCatalogSnapshot,
    sources: &BTreeMap<String, String>,
) -> SemanticResult<()> {
    let mut owned: BTreeMap<String, String> = BTreeMap::new(); // entity id -> aggregate id
    let mut roots: BTreeSet<String> = BTreeSet::new();
    let aggregate_ids: Vec<String> = snapshot.aggregates.keys().cloned().collect();
    for aggregate_id in aggregate_ids {
        let aggregate = snapshot
            .aggregates
            .get(&aggregate_id)
            .expect("aggregate id");
        let source = sources
            .get(&format!("aggregate:{aggregate_id}"))
            .cloned()
            .unwrap_or_else(|| "<aggregate>".into());
        let (root_kind, root_id) = split_ref(&aggregate.root, &source, "semantic_aggregate")?;
        if root_kind != "entity" {
            return Err(err(
                &source,
                "semantic_aggregate",
                format!("aggregate `{aggregate_id}` root must be entity: reference"),
            ));
        }
        let Some(root_entity) = snapshot.entities.get(root_id) else {
            return Err(err(
                &source,
                "semantic_aggregate",
                format!("aggregate `{aggregate_id}` root entity `{root_id}` does not exist"),
            ));
        };
        if root_entity.versioning == RecordVersioning::Inherit {
            return Err(err(
                &source,
                "semantic_versioning",
                format!("aggregate `{aggregate_id}` root `{root_id}` cannot use versioning inherit"),
            ));
        }
        if !roots.insert(root_id.to_string()) {
            return Err(err(
                &source,
                "semantic_aggregate",
                format!("entity `{root_id}` is root of multiple aggregates"),
            ));
        }
        if aggregate.delete_policy == AggregateDeletePolicy::SoftDelete {
            let Some(field_name) = aggregate.soft_delete_field.as_deref() else {
                return Err(err(
                    &source,
                    "semantic_aggregate",
                    format!("aggregate `{aggregate_id}` soft_delete requires softDeleteField"),
                ));
            };
            let Some(field) = snapshot.entity_field(root_id, field_name) else {
                return Err(err(
                    &source,
                    "semantic_aggregate",
                    format!(
                        "aggregate `{aggregate_id}` softDeleteField `{field_name}` does not exist on root entity `{root_id}`"
                    ),
                ));
            };
            if field.derived.is_some() || !field.writable {
                return Err(err(
                    &source,
                    "semantic_aggregate",
                    format!(
                        "aggregate `{aggregate_id}` softDeleteField `{field_name}` must be writable and non-derived"
                    ),
                ));
            }
        }

        let mut members: Vec<(AggregateMemberDef, String)> = aggregate
            .members
            .iter()
            .cloned()
            .map(|member| (member, source.clone()))
            .collect();
        for extension in snapshot.extensions.values() {
            if extension.target == format!("aggregate:{aggregate_id}") {
                let ext_source = sources
                    .get(&format!("extension:{}", extension.id))
                    .cloned()
                    .unwrap_or_else(|| "<extension>".into());
                for member in &extension.members {
                    members.push((member.clone(), ext_source.clone()));
                }
            }
        }

        let mut collections = BTreeSet::new();
        let mut member_ids = BTreeSet::new();
        let mut normalized_members = Vec::new();
        for (mut member, member_source) in members {
            let (member_kind, member_id) =
                split_ref(&member.entity, &member_source, "semantic_aggregate")?;
            if member_kind != "entity" {
                return Err(err(
                    &member_source,
                    "semantic_aggregate",
                    format!("aggregate `{aggregate_id}` member `{}` must be entity: ref", member.entity),
                ));
            }
            let Some(member_entity) = snapshot.entities.get(member_id) else {
                return Err(err(
                    &member_source,
                    "semantic_aggregate",
                    format!("aggregate `{aggregate_id}` member entity `{member_id}` does not exist"),
                ));
            };
            if member_id == root_id {
                return Err(err(
                    &member_source,
                    "semantic_aggregate",
                    format!("aggregate `{aggregate_id}` member cannot be its root `{root_id}`"),
                ));
            }
            if member.versioning != RecordVersioning::Inherit {
                return Err(err(
                    &member_source,
                    "semantic_versioning",
                    format!("aggregate member `{member_id}` must use inherit"),
                ));
            }
            if member_entity.versioning != RecordVersioning::Inherit {
                return Err(err(
                    &member_source,
                    "semantic_versioning",
                    format!(
                        "owned member entity `{member_id}` must declare versioning inherit (found {:?})",
                        member_entity.versioning
                    ),
                ));
            }
            if !member_ids.insert(member_id.to_string()) {
                return Err(err(
                    &member_source,
                    "semantic_aggregate",
                    format!("aggregate `{aggregate_id}` repeats member `{member_id}`"),
                ));
            }
            if member.delete_policy == AggregateDeletePolicy::SoftDelete {
                if aggregate.delete_policy != AggregateDeletePolicy::SoftDelete {
                    return Err(err(
                        &member_source,
                        "semantic_aggregate",
                        format!(
                            "aggregate `{aggregate_id}` member `{member_id}` soft_delete requires aggregate deletePolicy soft_delete"
                        ),
                    ));
                }
                let Some(field_name) = member.soft_delete_field.as_deref() else {
                    return Err(err(
                        &member_source,
                        "semantic_aggregate",
                        format!(
                            "aggregate `{aggregate_id}` member `{member_id}` soft_delete requires softDeleteField"
                        ),
                    ));
                };
                let Some(field) = snapshot.entity_field(member_id, field_name) else {
                    return Err(err(
                        &member_source,
                        "semantic_aggregate",
                        format!(
                            "aggregate `{aggregate_id}` member `{member_id}` softDeleteField `{field_name}` does not exist"
                        ),
                    ));
                };
                if field.derived.is_some() || !field.writable {
                    return Err(err(
                        &member_source,
                        "semantic_aggregate",
                        format!(
                            "aggregate `{aggregate_id}` member `{member_id}` softDeleteField `{field_name}` must be writable and non-derived"
                        ),
                    ));
                }
            }
            let collection = member
                .collection
                .clone()
                .filter(|value| !value.trim().is_empty())
                .ok_or_else(|| {
                    err(
                        &member_source,
                        "semantic_aggregate",
                        format!("aggregate member `{member_id}` needs a collection name"),
                    )
                })?;
            if !collections.insert(collection.clone()) {
                return Err(err(
                    &member_source,
                    "semantic_aggregate",
                    format!("aggregate `{aggregate_id}` has duplicate collection `{collection}`"),
                ));
            }
            member.collection = Some(collection);
            let parent_ref = member
                .parent
                .clone()
                .unwrap_or_else(|| aggregate.root.clone());
            let (parent_kind, parent_id) =
                split_ref(&parent_ref, &member_source, "semantic_aggregate")?;
            if parent_kind != "entity" {
                return Err(err(
                    &member_source,
                    "semantic_aggregate",
                    format!("aggregate member `{member_id}` parent must be entity: ref"),
                ));
            }
            if parent_id != root_id && !member_ids.contains(parent_id) && !aggregate.members.iter().chain(
                snapshot.extensions.values()
                    .filter(|ext| ext.target == format!("aggregate:{aggregate_id}"))
                    .flat_map(|ext| ext.members.iter())
            ).any(|candidate| candidate.entity == parent_ref) {
                // `member_ids` only contains members already visited; check the
                // declared member list separately below.
            }
            member.parent = Some(parent_ref);
            if let Some(previous) = owned.insert(member_id.to_string(), aggregate_id.clone()) {
                if previous != aggregate_id {
                    return Err(err(
                        &member_source,
                        "semantic_aggregate",
                        format!(
                            "entity `{member_id}` is owned by multiple aggregates (`{previous}`, `{aggregate_id}`)"
                        ),
                    ));
                }
            }
            if member.join.member_fields.len() != member.join.parent_fields.len()
                || member.join.member_fields.is_empty()
            {
                return Err(err(
                    &member_source,
                    "semantic_aggregate",
                    format!("aggregate member `{member_id}` has invalid join fields"),
                ));
            }
            for reference in &member.join.member_fields {
                let (kind, owner, field) =
                    parse_field_ref(reference, &member_source, "semantic_aggregate")?;
                if kind != "entity" || owner != member_id || !field_exists_on_entity(snapshot, owner, field) {
                    return Err(err(
                        &member_source,
                        "semantic_aggregate",
                        format!("member join field `{reference}` is invalid for member `{member_id}`"),
                    ));
                }
            }
            normalized_members.push(member);
        }

        // All member parents must be root or a declared member of this aggregate.
        let member_entity_refs: BTreeSet<String> = normalized_members
            .iter()
            .map(|member| member.entity.clone())
            .collect();
        for member in &normalized_members {
            let Some(parent) = &member.parent else { continue };
            if parent != &aggregate.root && !member_entity_refs.contains(parent) {
                let source = sources
                    .get(&format!("aggregate:{aggregate_id}"))
                    .cloned()
                    .unwrap_or_else(|| "<aggregate>".into());
                return Err(err(
                    &source,
                    "semantic_aggregate",
                    format!(
                        "aggregate `{aggregate_id}` member `{}` parent `{parent}` is not root or member",
                        member.entity
                    ),
                ));
            }
            if member.join.parent_fields.len() != member.join.member_fields.len() || member.join.parent_fields.is_empty() {
                return Err(err(
                    &source,
                    "semantic_aggregate",
                    format!("aggregate member `{}` has invalid parent join fields", member.entity),
                ));
            }
            for reference in &member.join.parent_fields {
                let (kind, owner, field) =
                    parse_field_ref(reference, &source, "semantic_aggregate")?;
                let expected_owner = parent
                    .strip_prefix("entity:")
                    .unwrap_or(parent.as_str());
                if kind != "entity" || owner != expected_owner || !field_exists_on_entity(snapshot, owner, field) {
                    return Err(err(
                        &source,
                        "semantic_aggregate",
                        format!("member parent join field `{reference}` is invalid for parent `{parent}`"),
                    ));
                }
            }
        }

        // Cycle detection on member -> parent entity edges.
        let parent_map: BTreeMap<&str, &str> = normalized_members
            .iter()
            .filter_map(|member| {
                let member_id = member.entity.strip_prefix("entity:")?;
                let parent = member.parent.as_deref()?;
                let parent_id = parent.strip_prefix("entity:")?;
                Some((member_id, parent_id))
            })
            .collect();
        for member_id in parent_map.keys() {
            let mut cursor = *member_id;
            let mut seen = BTreeSet::new();
            while let Some(parent) = parent_map.get(cursor) {
                if !seen.insert(cursor) {
                    return Err(err(
                        sources
                            .get(&format!("aggregate:{aggregate_id}"))
                            .map(String::as_str)
                            .unwrap_or("<aggregate>"),
                        "semantic_aggregate",
                        format!("aggregate `{aggregate_id}` member parent cycle at `{cursor}`"),
                    ));
                }
                cursor = *parent;
                if cursor == root_id {
                    break;
                }
            }
        }
    }

    // Root entities cannot be owned members; inherit entities must be owned
    // by exactly one aggregate and cannot be roots.
    for root_id in &roots {
        if let Some(owner) = owned.get(root_id) {
            return Err(SemanticError::new(
                "semantic_versioning",
                format!("entity `{root_id}` is root of an aggregate and also owned by `{owner}`"),
            ));
        }
    }
    for (entity_id, entity) in &snapshot.entities {
        let is_owned = owned.contains_key(entity_id);
        match (entity.versioning, is_owned) {
            (RecordVersioning::Inherit, true) => {}
            (RecordVersioning::Inherit, false) => {
                return Err(SemanticError::new(
                    "semantic_versioning",
                    format!("entity `{entity_id}` declares inherit but is not an owned aggregate member"),
                ))
            }
            (_, true) => {
                return Err(SemanticError::new(
                    "semantic_versioning",
                    format!("owned aggregate member `{entity_id}` must declare versioning inherit"),
                ))
            }
            (_, false) => {}
        }
    }
    Ok(())
}

fn validate_views(snapshot: &SemanticCatalogSnapshot, sources: &BTreeMap<String, String>) -> SemanticResult<()> {
    for (view_id, view) in &snapshot.views {
        let source = sources
            .get(&format!("view:{view_id}"))
            .cloned()
            .unwrap_or_else(|| "<view>".into());
        let (target_kind, target_id) = split_ref(&view.target, &source, "semantic_view")?;
        let target_entity = match target_kind {
            "entity" => snapshot.entities.get(target_id).ok_or_else(|| {
                err(
                    &source,
                    "semantic_view",
                    format!("view `{view_id}` target entity `{target_id}` does not exist"),
                )
            })?,
            "aggregate" => {
                let aggregate = snapshot.aggregates.get(target_id).ok_or_else(|| {
                    err(
                        &source,
                        "semantic_view",
                        format!("view `{view_id}` target aggregate `{target_id}` does not exist"),
                    )
                })?;
                snapshot
                    .entities
                    .get(aggregate.root.strip_prefix("entity:").unwrap_or(&aggregate.root))
                    .ok_or_else(|| {
                        err(
                            &source,
                            "semantic_view",
                            format!("view `{view_id}` target aggregate root does not resolve"),
                        )
                    })?
            }
            other => {
                return Err(err(
                    &source,
                    "semantic_view",
                    format!("view `{view_id}` has unsupported target kind `{other}`"),
                ))
            }
        };
        let target_fields = all_entity_field_names(snapshot, &target_entity.id);
        for field in &view.fields {
            for name in field.names() {
                if target_fields.contains_key(&name.to_ascii_lowercase()) {
                    return Err(err(
                        &source,
                        "semantic_view",
                        format!("view `{view_id}` field `{name}` collides with target entity field"),
                    ));
                }
            }
        }
        let collections: BTreeMap<String, String> = if target_kind == "aggregate" {
            let mut out = BTreeMap::new();
            if let Some(aggregate) = snapshot.aggregates.get(target_id) {
                for member in &aggregate.members {
                    if let Some(collection) = &member.collection {
                        let entity_id = member
                            .entity
                            .strip_prefix("entity:")
                            .unwrap_or(&member.entity)
                            .to_string();
                        out.insert(collection.clone(), entity_id);
                    }
                }
            }
            for extension in snapshot.extensions.values() {
                if extension.target != format!("aggregate:{target_id}") {
                    continue;
                }
                for member in &extension.members {
                    if let Some(collection) = &member.collection {
                        let entity_id = member
                            .entity
                            .strip_prefix("entity:")
                            .unwrap_or(&member.entity)
                            .to_string();
                        out.entry(collection.clone()).or_insert(entity_id);
                    }
                }
            }
            out
        } else {
            BTreeMap::new()
        };
        let collection_member = |collection: &str| -> Option<&String> {
            collections
                .iter()
                .find(|(name, _)| name.eq_ignore_ascii_case(collection))
                .map(|(_, entity)| entity)
        };
        let collection_field_excluded = |collection: &str, field: &SemanticFieldDef| -> bool {
            view.exclude.iter().any(|excluded| {
                let trimmed = excluded.trim();
                if trimmed == "*" {
                    return false;
                }
                if let Some((excluded_collection, excluded_field)) = trimmed.split_once('.') {
                    if excluded_collection.eq_ignore_ascii_case(collection) {
                        return excluded_field == "*"
                            || field.names().any(|name| {
                                name.eq_ignore_ascii_case(excluded_field)
                            });
                    }
                }
                let qualified = format!("{}.{}", collection, field.id);
                trimmed.eq_ignore_ascii_case(&qualified)
            })
        };
        let validate_path = |path: &str| -> SemanticResult<()> {
            if path == "*" {
                return Ok(());
            }
            if let Some(collection) = path.strip_suffix(".*") {
                let Some(member_id) = collection_member(collection) else {
                    return Err(err(
                        &source,
                        "semantic_view",
                        format!("view `{view_id}` selects unknown collection `{collection}`"),
                    ));
                };
                if !snapshot.entities.contains_key(member_id) {
                    return Err(err(
                        &source,
                        "semantic_view",
                        format!(
                            "view `{view_id}` collection `{collection}` member entity `{member_id}` does not exist"
                        ),
                    ));
                }
                return Ok(());
            }
            if let Some((collection, field)) = path.split_once('.') {
                if !collection.contains(':') {
                    if let Some(member_id) = collection_member(collection) {
                        if field.is_empty() {
                            return Err(err(
                                &source,
                                "semantic_view",
                                format!(
                                    "view `{view_id}` collection path `{path}` has an empty field"
                                ),
                            ));
                        }
                        if !field_exists_on_entity(snapshot, member_id, field) {
                            return Err(err(
                                &source,
                                "semantic_view",
                                format!(
                                    "view `{view_id}` selects unknown field `{field}` on collection `{collection}`"
                                ),
                            ));
                        }
                        return Ok(());
                    }
                }
            }
            if path.starts_with("entity:") || path.starts_with("extension:") || path.starts_with("view:") {
                let field_id = if let Some((_, rest)) = path.split_once('#') {
                    rest
                } else {
                    path.rsplit('.').next().unwrap_or(path)
                };
                let known = target_fields.keys().any(|name| name == &field_id.to_ascii_lowercase())
                    || view.fields.iter().any(|field| {
                        field.names().any(|n| n.eq_ignore_ascii_case(field_id))
                    });
                if !known {
                    return Err(err(
                        &source,
                        "semantic_view",
                        format!("view `{view_id}` select path `{path}` references unknown field"),
                    ));
                }
                return Ok(());
            }
            if !target_fields.contains_key(&path.to_ascii_lowercase()) && !view.fields.iter().any(|field| field.names().any(|n| n.eq_ignore_ascii_case(path))) {
                return Err(err(
                    &source,
                    "semantic_view",
                    format!("view `{view_id}` select path `{path}` references unknown field"),
                ));
            }
            Ok(())
        };
        for item in &view.select {
            validate_path(&item.path)?;
        }
        for path in &view.exclude {
            validate_path(path)?;
        }
        if target_kind == "aggregate" {
            let mut used_names: BTreeSet<String> = target_fields.keys().cloned().collect();
            for select_item in &view.select {
                let path = select_item.path.as_str();
                let Some((collection, field_part)) = path.split_once('.') else {
                    if let Some(alias) = &select_item.alias {
                        used_names.insert(alias.to_ascii_lowercase());
                    }
                    continue;
                };
                if collection.contains(':') {
                    if let Some(alias) = &select_item.alias {
                        used_names.insert(alias.to_ascii_lowercase());
                    }
                    continue;
                }
                let Some(member_id) = collection_member(collection) else {
                    if let Some(alias) = &select_item.alias {
                        used_names.insert(alias.to_ascii_lowercase());
                    }
                    continue;
                };
                let mut expanded = Vec::new();
                if field_part == "*" {
                    for (field, _) in snapshot.entity_fields(member_id) {
                        if field.derived.is_some()
                            || collection_field_excluded(collection, field)
                        {
                            continue;
                        }
                        let logical_name = match &select_item.alias {
                            Some(prefix) => format!("{prefix}_{}", field.exposed_name()),
                            None => field.exposed_name().to_string(),
                        };
                        expanded.push((
                            format!("{}.{}", collection, field.id),
                            logical_name,
                        ));
                    }
                } else {
                    let (field, _) = snapshot
                        .entity_fields(member_id)
                        .into_iter()
                        .find(|(field, _)| {
                            field.names().any(|name| name.eq_ignore_ascii_case(field_part))
                        })
                        .ok_or_else(|| {
                            err(
                                &source,
                                "semantic_view",
                                format!(
                                    "view `{view_id}` selects unknown field `{field_part}` on collection `{collection}`"
                                ),
                            )
                        })?;
                    if !collection_field_excluded(collection, field) {
                        let logical_name = select_item
                            .alias
                            .clone()
                            .unwrap_or_else(|| field.exposed_name().to_string());
                        expanded.push((
                            format!("{}.{}", collection, field.id),
                            logical_name,
                        ));
                    }
                }
                for (field_id, logical_name) in expanded {
                    let mut own = BTreeSet::new();
                    for name in std::iter::once(field_id.as_str())
                        .chain(std::iter::once(logical_name.as_str()))
                    {
                        let lower = name.to_ascii_lowercase();
                        if !own.insert(lower.clone()) {
                            continue;
                        }
                        if !used_names.insert(lower) {
                            return Err(err(
                                &source,
                                "semantic_view",
                                format!(
                                    "view `{view_id}` expanded column name `{name}` collides; use an explicit `as` alias or `exclude`"
                                ),
                            ));
                        }
                    }
                }
            }
            for field in &view.fields {
                for name in field.names() {
                    if used_names.contains(&name.to_ascii_lowercase())
                        && !target_fields.contains_key(&name.to_ascii_lowercase())
                    {
                        return Err(err(
                            &source,
                            "semantic_view",
                            format!(
                                "view `{view_id}` expanded column name `{name}` collides; use an explicit `as` alias or `exclude`"
                            ),
                        ));
                    }
                }
            }
        }
    }
    Ok(())
}

fn resolve_binding_write_field(
    raw: &str,
    kind: &str,
    target_id: &str,
    lookup: &BTreeMap<String, String>,
    source: &str,
    what: &str,
) -> SemanticResult<String> {
    let field_name = if let Some((owner, field)) = raw.split_once('#') {
        let expected = format!("{kind}:{target_id}");
        if owner != expected && !owner.starts_with("extension:") {
            return Err(err(
                source,
                "semantic_binding",
                format!(
                    "{what}: field reference `{raw}` targets `{owner}`, expected `{expected}`"
                ),
            ));
        }
        field
    } else {
        raw
    };
    lookup
        .get(&field_name.to_ascii_lowercase())
        .cloned()
        .ok_or_else(|| {
            err(
                source,
                "semantic_binding",
                format!("{what}: unknown field `{raw}`"),
            )
        })
}

fn binding_write_field_relation(
    binding: &BindingDef,
    field_id: &str,
    field_info: &BTreeMap<String, SemanticFieldDef>,
    source: &str,
    what: &str,
) -> SemanticResult<String> {
    let field = field_info.get(field_id).ok_or_else(|| {
        err(
            source,
            "semantic_binding",
            format!("{what}: unknown field `{field_id}`"),
        )
    })?;
    if field.derived.is_some() {
        return Err(err(
            source,
            "semantic_binding",
            format!("{what}: field `{field_id}` is derived and cannot be written or used as a key"),
        ));
    }
    let mapping = binding.fields.get(field_id).ok_or_else(|| {
        err(
            source,
            "semantic_binding",
            format!("{what}: field `{field_id}` has no binding mapping"),
        )
    })?;
    if mapping.expr.is_some() || mapping.json_path.is_some() || !mapping.members.is_empty() {
        return Err(err(
            source,
            "semantic_binding",
            format!(
                "{what}: field `{field_id}` must use a direct physical column mapping in a write plan"
            ),
        ));
    }
    let column = mapping.column.as_deref().unwrap_or("").trim();
    if column.is_empty() {
        return Err(err(
            source,
            "semantic_binding",
            format!("{what}: field `{field_id}` has no physical column for write plan"),
        ));
    }
    if let Some(join_id) = &mapping.join {
        let join = binding.joins.get(join_id).ok_or_else(|| {
            err(
                source,
                "semantic_binding",
                format!("{what}: field `{field_id}` references unknown join `{join_id}`"),
            )
        })?;
        return Ok(join.relation.trim().to_string());
    }
    Ok(binding.relation.trim().to_string())
}

fn canonicalize_write_field_list(
    raw: &[String],
    kind: &str,
    target_id: &str,
    binding: &BindingDef,
    target_relation: &str,
    field_info: &BTreeMap<String, SemanticFieldDef>,
    lookup: &BTreeMap<String, String>,
    source: &str,
    what: &str,
    writable_required: bool,
) -> SemanticResult<Vec<String>> {
    let mut out = Vec::with_capacity(raw.len());
    let mut seen = BTreeSet::new();
    for name in raw {
        let field_id = resolve_binding_write_field(name, kind, target_id, lookup, source, what)?;
        if !seen.insert(field_id.clone()) {
            return Err(err(
                source,
                "semantic_binding",
                format!("{what}: field `{field_id}` is repeated through aliases"),
            ));
        }
        let relation = binding_write_field_relation(binding, &field_id, field_info, source, what)?;
        if relation != target_relation {
            return Err(err(
                source,
                "semantic_binding",
                format!(
                    "{what}: field `{field_id}` maps to relation `{relation}`, not step relation `{target_relation}`"
                ),
            ));
        }
        let field = field_info.get(&field_id).expect("field validated");
        if writable_required && !field.writable {
            return Err(err(
                source,
                "semantic_binding",
                format!("{what}: field `{field_id}` is not writable"),
            ));
        }
        out.push(field_id);
    }
    Ok(out)
}

fn canonicalize_binding_write_plan(
    binding: &BindingDef,
    kind: &str,
    target_id: &str,
    field_info: &BTreeMap<String, SemanticFieldDef>,
    lookup: &BTreeMap<String, String>,
    source: &str,
    binding_id: &str,
) -> SemanticResult<BindingWritePlan> {
    let mut steps = Vec::with_capacity(binding.write.as_ref().map_or(0, |plan| plan.steps.len()));
    let base_relation = binding.relation.trim().to_string();
    let allowed_relations: BTreeSet<String> = std::iter::once(base_relation.clone())
        .chain(binding.joins.values().map(|join| join.relation.trim().to_string()))
        .collect();
    let Some(plan) = binding.write.as_ref() else {
        return Ok(BindingWritePlan { steps });
    };
    for (index, step) in plan.steps.iter().enumerate() {
        let what = format!("binding `{binding_id}` write step {index}");
        let target_relation = step
            .relation
            .as_deref()
            .map(str::trim)
            .filter(|relation| !relation.is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| base_relation.clone());
        if !allowed_relations.contains(&target_relation) {
            return Err(err(
                source,
                "semantic_binding",
                format!(
                    "{what}: relation `{target_relation}` is not the binding relation or a declared join relation"
                ),
            ));
        }
        let keys = canonicalize_write_field_list(
            &step.keys,
            kind,
            target_id,
            binding,
            &target_relation,
            field_info,
            lookup,
            source,
            &what,
            matches!(step.op, BindingWriteOp::Upsert | BindingWriteOp::Merge),
        )?;
        let conflict_keys = if step.conflict_keys.is_empty()
            && matches!(step.op, BindingWriteOp::Upsert | BindingWriteOp::Merge)
        {
            keys.clone()
        } else {
            canonicalize_write_field_list(
                &step.conflict_keys,
                kind,
                target_id,
                binding,
                &target_relation,
                field_info,
                lookup,
                source,
                &what,
                matches!(step.op, BindingWriteOp::Upsert | BindingWriteOp::Merge),
            )?
        };
        let assignments = canonicalize_write_field_list(
            &step.assignments,
            kind,
            target_id,
            binding,
            &target_relation,
            field_info,
            lookup,
            source,
            &what,
            true,
        )?;
        match step.op {
            BindingWriteOp::Insert => {
                if !keys.is_empty() || !conflict_keys.is_empty() {
                    return Err(err(
                        source,
                        "semantic_binding",
                        format!("{what}: insert step must not declare keys/conflict"),
                    ));
                }
            }
            BindingWriteOp::Update | BindingWriteOp::Delete => {
                if keys.is_empty() {
                    return Err(err(
                        source,
                        "semantic_binding",
                        format!("{what}: step requires non-empty keys"),
                    ));
                }
                if !conflict_keys.is_empty() {
                    return Err(err(
                        source,
                        "semantic_binding",
                        format!("{what}: only upsert/merge steps may declare a conflict target"),
                    ));
                }
                if !assignments.is_empty() && assignments.iter().any(|field| keys.contains(field)) {
                    return Err(err(
                        source,
                        "semantic_binding",
                        format!("{what}: key fields cannot also be assignments"),
                    ));
                }
            }
            BindingWriteOp::Upsert | BindingWriteOp::Merge => {
                if keys.is_empty() {
                    return Err(err(
                        source,
                        "semantic_binding",
                        format!("{what}: step requires non-empty keys"),
                    ));
                }
                if conflict_keys.is_empty() {
                    return Err(err(
                        source,
                        "semantic_binding",
                        format!("{what}: upsert/merge requires a non-empty conflict target"),
                    ));
                }
                if conflict_keys.iter().any(|field| !keys.contains(field)) {
                    return Err(err(
                        source,
                        "semantic_binding",
                        format!("{what}: conflict target fields must be a subset of keys"),
                    ));
                }
                if assignments
                    .iter()
                    .any(|field| keys.contains(field) || conflict_keys.contains(field))
                {
                    return Err(err(
                        source,
                        "semantic_binding",
                        format!("{what}: key/conflict fields cannot also be assignments"),
                    ));
                }
            }
        }
        steps.push(BindingWriteStep {
            op: step.op,
            relation: step.relation.as_ref().map(|relation| relation.trim().to_string()),
            keys,
            conflict_keys,
            assignments,
        });
    }
    Ok(BindingWritePlan { steps })
}

fn expand_binding_field_groups(
    snapshot: &SemanticCatalogSnapshot,
    binding: &BindingDef,
    binding_id: &str,
    kind: &str,
    field_info: &BTreeMap<String, SemanticFieldDef>,
    lookup: &BTreeMap<String, String>,
    explicit_fields: &BTreeMap<String, BindingFieldDef>,
    canonical_fields: &mut BTreeMap<String, BindingFieldDef>,
    source: &str,
) -> SemanticResult<Vec<BindingFieldGroupDef>> {
    if binding.field_groups.is_empty() {
        return Ok(Vec::new());
    }
    if kind != "entity" {
        return Err(err(
            source,
            "semantic_binding",
            format!("binding `{binding_id}` fieldGroups are supported only for entity bindings"),
        ));
    }
    let mut seen_groups = BTreeSet::new();
    let mut mapped_fields: BTreeMap<String, String> = BTreeMap::new();
    let mut normalized_groups = Vec::new();
    for group in &binding.field_groups {
        let what = format!(
            "binding `{binding_id}` field group `{}#{}`",
            group.extension_id, group.group_id
        );
        if !seen_groups.insert((group.extension_id.clone(), group.group_id.clone())) {
            return Err(err(
                source,
                "semantic_binding",
                format!(
                    "binding `{binding_id}` maps field group `{}#{}` more than once",
                    group.extension_id, group.group_id
                ),
            ));
        }
        let Some(extension) = snapshot.extensions.get(&group.extension_id) else {
            return Err(err(
                source,
                "semantic_binding",
                format!(
                    "{what}: extension `{}` does not exist",
                    group.extension_id
                ),
            ));
        };
        if extension.target != binding.target {
            return Err(err(
                source,
                "semantic_binding",
                format!(
                    "{what}: extension targets `{}`, not binding target `{}`",
                    extension.target, binding.target
                ),
            ));
        }
        if extension.is_tombstoned() {
            return Err(err(
                source,
                "semantic_binding",
                format!(
                    "{what}: extension `{}` is tombstoned",
                    group.extension_id
                ),
            ));
        }
        let Some(declared_group) = extension
            .field_groups
            .iter()
            .find(|candidate| candidate.id == group.group_id)
        else {
            return Err(err(
                source,
                "semantic_binding",
                format!(
                    "{what}: extension `{}` has no field group `{}`",
                    group.extension_id, group.group_id
                ),
            ));
        };
        let member_ids: BTreeSet<&str> = declared_group
            .fields
            .iter()
            .map(String::as_str)
            .collect();
        let extension_fields: BTreeMap<&str, &SemanticFieldDef> = extension
            .fields
            .iter()
            .map(|field| (field.id.as_str(), field))
            .collect();
        let mut group_fields: BTreeMap<String, BindingFieldGroupMemberDef> = BTreeMap::new();
        for (raw_field, member) in &group.fields {
            let Some(canonical_id) = lookup.get(&raw_field.to_ascii_lowercase()).cloned() else {
                return Err(err(
                    source,
                    "semantic_binding",
                    format!("{what}: maps unknown member field `{raw_field}`"),
                ));
            };
            let field = field_info.get(&canonical_id).ok_or_else(|| {
                err(
                    source,
                    "semantic_binding",
                    format!("{what}: member field `{raw_field}` does not resolve"),
                )
            })?;
            if field.extension_id.as_deref() != Some(group.extension_id.as_str())
                || !member_ids.contains(canonical_id.as_str())
            {
                return Err(err(
                    source,
                    "semantic_binding",
                    format!(
                        "{what}: field `{raw_field}` is not a member of the declared field group"
                    ),
                ));
            }
            if group_fields.contains_key(&canonical_id) {
                return Err(err(
                    source,
                    "semantic_binding",
                    format!("{what}: maps member field `{canonical_id}` more than once"),
                ));
            }
            if explicit_fields.contains_key(&canonical_id) {
                return Err(err(
                    source,
                    "semantic_binding",
                    format!(
                        "binding `{binding_id}` maps field `{canonical_id}` in both `fields` and `fieldGroups`"
                    ),
                ));
            }
            if let Some(owner) = mapped_fields.get(&canonical_id) {
                return Err(err(
                    source,
                    "semantic_binding",
                    format!(
                        "binding `{binding_id}` maps field `{canonical_id}` in both field groups `{owner}` and `{}#{}`",
                        group.extension_id, group.group_id
                    ),
                ));
            }
            if field.derived.is_some() {
                return Err(err(
                    source,
                    "semantic_binding",
                    format!("{what}: member field `{canonical_id}` is derived and cannot be mapped"),
                ));
            }
            mapped_fields.insert(
                canonical_id.clone(),
                format!("{}#{}", group.extension_id, group.group_id),
            );
            group_fields.insert(canonical_id, member.clone());
        }
        for member_id in &declared_group.fields {
            let Some(field) = extension_fields.get(member_id.as_str()) else {
                return Err(err(
                    source,
                    "semantic_binding",
                    format!(
                        "{what}: declared field group member `{member_id}` does not exist on extension `{}`",
                        group.extension_id
                    ),
                ));
            };
            if field.derived.is_some() {
                continue;
            }
            if !group_fields.contains_key(member_id) {
                return Err(err(
                    source,
                    "semantic_binding",
                    format!(
                        "{what}: must map all non-derived group members; missing `{member_id}`"
                    ),
                ));
            }
        }
        if group_fields.is_empty() {
            return Err(err(
                source,
                "semantic_binding",
                format!("{what}: has no bindable non-derived member fields"),
            ));
        }
        let member_mappings = group_fields.clone();
        for (field_id, member) in &member_mappings {
            let expanded = if group.column.is_some() {
                let column = group
                    .column
                    .clone()
                    .expect("shared column group checked above");
                let relative = member.json_path.as_deref().ok_or_else(|| {
                    err(
                        source,
                        "semantic_binding",
                        format!(
                            "{what}: member `{field_id}` requires a relative jsonPath"
                        ),
                    )
                })?;
                let full_path = combine_json_paths(group.json_path.as_deref(), relative)
                    .map_err(|error| {
                        err(
                            source,
                            "semantic_binding",
                            format!(
                                "{what}: member `{field_id}` jsonPath: {}",
                                error.message
                            ),
                        )
                    })?;
                BindingFieldDef {
                    column: Some(column),
                    expr: None,
                    json_path: Some(full_path),
                    join: group.join.clone(),
                    members: BTreeMap::new(),
                }
            } else {
                let column = member.column.clone().ok_or_else(|| {
                    err(
                        source,
                        "semantic_binding",
                        format!(
                            "{what}: member `{field_id}` requires a direct physical column"
                        ),
                    )
                })?;
                BindingFieldDef {
                    column: Some(column),
                    expr: None,
                    json_path: None,
                    join: group.join.clone(),
                    members: BTreeMap::new(),
                }
            };
            canonical_fields.insert(field_id.clone(), expanded);
        }
        normalized_groups.push(BindingFieldGroupDef {
            extension_id: group.extension_id.clone(),
            group_id: group.group_id.clone(),
            column: group.column.clone(),
            json_path: group.json_path.clone(),
            join: group.join.clone(),
            fields: group_fields,
        });
    }
    Ok(normalized_groups)
}

fn validate_bindings(snapshot: &mut SemanticCatalogSnapshot, sources: &BTreeMap<String, String>) -> SemanticResult<()> {
    let mut scope_keys = HashSet::new();
    let binding_ids: Vec<String> = snapshot.bindings.keys().cloned().collect();
    for binding_id in binding_ids {
        let binding = snapshot
            .bindings
            .get(&binding_id)
            .cloned()
            .expect("binding id");
        let source = sources
            .get(&format!("binding:{binding_id}"))
            .cloned()
            .unwrap_or_else(|| "<binding>".into());
        let (kind, target_id) = split_ref(&binding.target, &source, "semantic_binding")?;
        if kind != "entity" && kind != "extension_table" {
            return Err(err(
                &source,
                "semantic_binding",
                format!(
                    "binding `{binding_id}` target must be entity: or extension_table: ref"
                ),
            ));
        }
        let field_info: BTreeMap<String, SemanticFieldDef> = if kind == "entity" {
            if !snapshot.entities.contains_key(target_id) {
                return Err(err(
                    &source,
                    "semantic_binding",
                    format!("binding `{binding_id}` targets unknown entity `{target_id}`"),
                ));
            }
            snapshot
                .entity_fields(target_id)
                .into_iter()
                .map(|(field, _)| (field.id.clone(), field.clone()))
                .collect()
        } else {
            let table = snapshot.extension_tables.get(target_id).ok_or_else(|| {
                err(
                    &source,
                    "semantic_binding",
                    format!(
                        "binding `{binding_id}` targets unknown extension table `{target_id}`"
                    ),
                )
            })?;
            table
                .fields
                .iter()
                .map(|field| (field.id.clone(), field.clone()))
                .collect()
        };
        let mut lookup: BTreeMap<String, String> = BTreeMap::new();
        for field in field_info.values() {
            for name in field.names() {
                lookup.insert(name.to_ascii_lowercase(), field.id.clone());
            }
        }
        let scope_key = (
            binding.target.clone(),
            binding.scope.dialect,
            binding.scope.deployment.clone(),
            binding.scope.tenant.clone(),
        );
        if !scope_keys.insert(scope_key) {
            return Err(err(
                &source,
                "semantic_binding",
                format!("binding `{binding_id}` duplicates another binding for the same target/scope"),
            ));
        }
        let mut canonical = BTreeMap::new();
        for (raw_key, value) in &binding.fields {
            let Some(canonical_id) = lookup.get(&raw_key.to_ascii_lowercase()).cloned() else {
                return Err(err(
                    &source,
                    "semantic_binding",
                    format!(
                        "binding `{binding_id}` maps unknown field `{raw_key}` on {kind} `{target_id}`"
                    ),
                ));
            };
            if canonical.contains_key(&canonical_id) {
                return Err(err(
                    &source,
                    "semantic_binding",
                    format!("binding `{binding_id}` maps field `{canonical_id}` more than once"),
                ));
            }
            let field = field_info.get(&canonical_id).ok_or_else(|| {
                err(
                    &source,
                    "semantic_binding",
                    format!("binding `{binding_id}` field `{canonical_id}` disappeared"),
                )
            })?;
            if field.derived.is_some() {
                return Err(err(
                    &source,
                    "semantic_binding",
                    format!("binding `{binding_id}` must not map derived field `{canonical_id}`"),
                ));
            }
            canonical.insert(canonical_id, value.clone());
        }
        let explicit_fields = canonical.clone();
        let field_groups = expand_binding_field_groups(
            snapshot,
            &binding,
            &binding_id,
            kind,
            &field_info,
            &lookup,
            &explicit_fields,
            &mut canonical,
            &source,
        )?;
        for (field_id, mapping) in &canonical {
            let Some(field) = field_info.get(field_id) else {
                continue;
            };
            validate_composite_field_binding(
                snapshot,
                &binding_id,
                field_id,
                &field.type_name,
                mapping,
                &source,
                0,
            )?;
        }
        for (field_id, field) in &field_info {
            if field.derived.is_none() && !canonical.contains_key(field_id) {
                return Err(err(
                    &source,
                    "semantic_binding",
                    format!(
                        "binding `{binding_id}` is missing value source for field `{field_id}` on {kind} `{target_id}`"
                    ),
                ));
            }
        }
        if binding.write.is_none()
            && canonical
                .keys()
                .any(|field_id| field_info.get(field_id).is_some_and(|field| field.writable))
        {
            return Err(err(
                &source,
                "semantic_binding",
                format!("binding `{binding_id}` maps writable fields but has no write plan"),
            ));
        }
        // Normalize keys to stable field ids and expand group mappings into
        // equivalent field mappings while retaining group metadata.
        let mut normalized = binding.clone();
        normalized.fields = canonical;
        normalized.field_groups = field_groups;
        normalized.write = match binding.write.as_ref() {
            Some(_) => Some(canonicalize_binding_write_plan(
                &normalized,
                kind,
                target_id,
                &field_info,
                &lookup,
                &source,
                &binding_id,
            )?),
            None => None,
        };
        snapshot.bindings.insert(binding_id.clone(), normalized);
    }

    // Every non-derived entity field needs a value source in at least one
    // binding; field-level binding references must point to a covering binding.
    for (entity_id, _entity) in &snapshot.entities {
        let target = format!("entity:{entity_id}");
        let field_info: BTreeMap<String, &SemanticFieldDef> = snapshot
            .entity_fields(entity_id)
            .into_iter()
            .map(|(field, _)| (field.id.clone(), field))
            .collect();
        let entity_bindings: Vec<&BindingDef> = snapshot
            .bindings
            .values()
            .filter(|binding| binding.target == target)
            .collect();
        for (field_id, field) in &field_info {
            if field.derived.is_none() && entity_bindings.is_empty() {
                return Err(SemanticError::new(
                    "semantic_binding",
                    format!("entity `{entity_id}` field `{field_id}` has no binding"),
                ));
            }
            if let Some(binding_ref) = &field.binding {
                let Some(binding_id) = binding_ref.strip_prefix("binding:") else {
                    return Err(SemanticError::new(
                        "semantic_binding",
                        format!("entity `{entity_id}` field `{field_id}` binding `{binding_ref}` lacks binding: prefix"),
                    ));
                };
                let Some(binding) = snapshot.bindings.get(binding_id) else {
                    return Err(SemanticError::new(
                        "semantic_binding",
                        format!("entity `{entity_id}` field `{field_id}` references unknown binding `{binding_ref}`"),
                    ));
                };
                if binding.target != target || !binding.fields.contains_key(field_id) {
                    return Err(SemanticError::new(
                        "semantic_binding",
                        format!(
                            "entity `{entity_id}` field `{field_id}` binding `{binding_ref}` does not cover this field"
                        ),
                    ));
                }
            }
        }
        // Entity base fields should not collide with extension fields; extension
        // validation already checked, but re-check the merged namespace here.
        let _ = entity_bindings;
    }
    for (table_id, table) in &snapshot.extension_tables {
        let target = format!("extension_table:{table_id}");
        let table_bindings: Vec<&BindingDef> = snapshot
            .bindings
            .values()
            .filter(|binding| binding.target == target)
            .collect();
        for field in &table.fields {
            if field.derived.is_none() && table_bindings.is_empty() {
                return Err(SemanticError::new(
                    "semantic_binding",
                    format!("extension table `{table_id}` field `{}` has no binding", field.id),
                ));
            }
        }
    }
    Ok(())
}

fn target_root_entity(snapshot: &SemanticCatalogSnapshot, target: &str) -> Option<String> {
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
    if let Some(view_id) = target.strip_prefix("view:") {
        let view = snapshot.views.get(view_id)?;
        return target_root_entity(snapshot, &view.target);
    }
    None
}

fn action_field_def<'a>(
    snapshot: &'a SemanticCatalogSnapshot,
    target: &str,
    field: &str,
) -> Option<&'a SemanticFieldDef> {
    let root = target_root_entity(snapshot, target)?;
    let field_name = field.rsplit_once('#').map(|(_, name)| name).unwrap_or(field);
    snapshot.entity_field(&root, field_name)
}

fn validate_packages(
    snapshot: &SemanticCatalogSnapshot,
    sources: &BTreeMap<String, String>,
) -> SemanticResult<()> {
    for (action_id, action) in &snapshot.actions {
        let source = sources
            .get(&format!("action:{action_id}"))
            .cloned()
            .unwrap_or_else(|| "<action>".into());
        let Some(root_entity) = target_root_entity(snapshot, &action.target) else {
            return Err(err(
                &source,
                "semantic_action",
                format!("action `{action_id}` target `{}` does not resolve", action.target),
            ));
        };
        if let ActionEffect::SetField { field, .. } = &action.effect {
            let Some(field_def) = action_field_def(snapshot, &action.target, field) else {
                return Err(err(
                    &source,
                    "semantic_action",
                    format!(
                        "action `{action_id}` set_field `{field}` does not resolve on entity `{root_entity}`"
                    ),
                ));
            };
            if !field_def.writable || field_def.derived.is_some() {
                return Err(err(
                    &source,
                    "semantic_action",
                    format!(
                        "action `{action_id}` set_field `{field}` targets a non-writable/derived field"
                    ),
                ));
            }
        }
    }

    for (rule_id, rule) in &snapshot.rules {
        let source = sources
            .get(&format!("rule:{rule_id}"))
            .cloned()
            .unwrap_or_else(|| "<rule>".into());
        let Some(rule_root) = target_root_entity(snapshot, &rule.target) else {
            return Err(err(
                &source,
                "semantic_rule",
                format!("rule `{rule_id}` target `{}` does not resolve", rule.target),
            ));
        };
        for action_ref in &rule.actions {
            let action_id = action_ref
                .strip_prefix("action:")
                .unwrap_or(action_ref.as_str());
            let Some(action) = snapshot.actions.get(action_id) else {
                return Err(err(
                    &source,
                    "semantic_rule",
                    format!("rule `{rule_id}` references unknown action `{action_ref}`"),
                ));
            };
            let action_root = target_root_entity(snapshot, &action.target).ok_or_else(|| {
                err(
                    &source,
                    "semantic_rule",
                    format!(
                        "rule `{rule_id}` action `{action_ref}` target `{}` does not resolve",
                        action.target
                    ),
                )
            })?;
            if action_root != rule_root {
                return Err(err(
                    &source,
                    "semantic_rule",
                    format!(
                        "rule `{rule_id}` target `{}` and action `{action_ref}` target `{}` are different aggregate/entity roots",
                        rule.target, action.target
                    ),
                ));
            }
        }
    }

    let mut ownership: BTreeMap<( &'static str, String), String> = BTreeMap::new();
    for (package_id, package) in &snapshot.packages {
        let source = sources
            .get(&format!("package:{package_id}"))
            .cloned()
            .unwrap_or_else(|| "<package>".into());
        for dependency in &package.dependencies {
            let Some(dep_package) = snapshot.packages.get(&dependency.id) else {
                return Err(err(
                    &source,
                    "semantic_package",
                    format!(
                        "package `{package_id}` depends on unknown package `{}`",
                        dependency.id
                    ),
                ));
            };
            if let Some(required) = &dependency.version {
                if dep_package.version.as_deref() != Some(required.as_str()) {
                    return Err(err(
                        &source,
                        "semantic_package",
                        format!(
                            "package `{package_id}` requires `{}` version `{required}`, found `{}`",
                            dependency.id,
                            dep_package.version.as_deref().unwrap_or("<none>")
                        ),
                    ));
                }
            }
        }
        let mut claim = |kind: &'static str,
                         ids: &[String],
                         source: &str|
         -> SemanticResult<()> {
            for id in ids {
                let exists = match kind {
                    "extension" => snapshot.extensions.contains_key(id),
                    "view" => snapshot.views.contains_key(id),
                    "binding" => snapshot.bindings.contains_key(id),
                    "policy" => snapshot.policies.contains_key(id),
                    "type" => snapshot.types.contains_key(id),
                    "extension_table" => snapshot.extension_tables.contains_key(id),
                    "rule" => snapshot.rules.contains_key(id),
                    "action" => snapshot.actions.contains_key(id),
                    _ => false,
                };
                if !exists {
                    return Err(err(
                        source,
                        "semantic_package",
                        format!("package `{package_id}` references unknown {kind} `{id}`"),
                    ));
                }
                let key = (kind, id.clone());
                if let Some(existing) = ownership.insert(key, package_id.clone()) {
                    return Err(err(
                        source,
                        "semantic_package",
                        format!(
                            "object `{id}` ({kind}) is claimed by both package `{existing}` and `{package_id}`"
                        ),
                    ));
                }
            }
            Ok(())
        };
        claim("extension", &package.extensions, &source)?;
        claim("view", &package.views, &source)?;
        claim("binding", &package.bindings, &source)?;
        claim("policy", &package.policies, &source)?;
        claim("type", &package.types, &source)?;
        claim("extension_table", &package.extension_tables, &source)?;
        claim("rule", &package.rules, &source)?;
        claim("action", &package.actions, &source)?;
    }

    // Detect dependency cycles deterministically.
    fn visit(
        snapshot: &SemanticCatalogSnapshot,
        package_id: &str,
        visiting: &mut BTreeSet<String>,
        visited: &mut BTreeSet<String>,
        source: &str,
    ) -> SemanticResult<()> {
        if visited.contains(package_id) {
            return Ok(());
        }
        if !visiting.insert(package_id.to_string()) {
            return Err(err(
                source,
                "semantic_package",
                format!("package dependency cycle involves `{package_id}`"),
            ));
        }
        if let Some(package) = snapshot.packages.get(package_id) {
            for dependency in &package.dependencies {
                visit(snapshot, &dependency.id, visiting, visited, source)?;
            }
        }
        visiting.remove(package_id);
        visited.insert(package_id.to_string());
        Ok(())
    }
    let mut visited = BTreeSet::new();
    let mut visiting = BTreeSet::new();
    for package_id in snapshot.packages.keys() {
        let source = sources
            .get(&format!("package:{package_id}"))
            .cloned()
            .unwrap_or_else(|| "<package>".into());
        visit(snapshot, package_id, &mut visiting, &mut visited, &source)?;
    }
    Ok(())
}

fn validate_policies(snapshot: &SemanticCatalogSnapshot, sources: &BTreeMap<String, String>) -> SemanticResult<()> {
    for (policy_id, policy) in &snapshot.policies {
        let source = sources
            .get(&format!("policy:{policy_id}"))
            .cloned()
            .unwrap_or_else(|| "<policy>".into());
        let (kind, id) = split_ref(&policy.resource, &source, "semantic_policy")?;
        let exists = match kind {
            "entity" => snapshot.entities.contains_key(id),
            "view" => snapshot.views.contains_key(id),
            "aggregate" => snapshot.aggregates.contains_key(id),
            _ => false,
        };
        if !exists {
            return Err(err(
                &source,
                "semantic_policy",
                format!("policy `{policy_id}` references unknown resource `{}`", policy.resource),
            ));
        }
        if policy.actions.is_empty() && policy.fields.is_empty() {
            return Err(err(
                &source,
                "semantic_policy",
                format!("policy `{policy_id}` needs actions or fields"),
            ));
        }
        for field in &policy.fields {
            if field.trim().is_empty() {
                return Err(err(
                    &source,
                    "semantic_policy",
                    format!("policy `{policy_id}` has an empty field reference"),
                ));
            }
        }
        if let Some(extension_id) = &policy.extension_id {
            let Some(extension) = snapshot.extensions.get(extension_id) else {
                return Err(err(
                    &source,
                    "semantic_policy",
                    format!(
                        "policy `{policy_id}` references unknown owning extension `{extension_id}`"
                    ),
                ));
            };
            if !matches!(policy.effect, PolicyEffect::Deny) {
                return Err(err(
                    &source,
                    "semantic_policy",
                    format!(
                        "extension `{extension_id}` policy `{policy_id}` must use effect deny"
                    ),
                ));
            }
            if policy.resource != extension.target {
                return Err(err(
                    &source,
                    "semantic_policy",
                    format!(
                        "extension `{extension_id}` policy `{policy_id}` must target `{}`",
                        extension.target
                    ),
                ));
            }
            if policy.fields.is_empty() {
                return Err(err(
                    &source,
                    "semantic_policy",
                    format!(
                        "extension `{extension_id}` policy `{policy_id}` needs extension fields"
                    ),
                ));
            }
            let prefix = format!("extension:{extension_id}#");
            for field in &policy.fields {
                let Some(field_id) = field.strip_prefix(&prefix) else {
                    return Err(err(
                        &source,
                        "semantic_policy",
                        format!(
                            "extension `{extension_id}` policy `{policy_id}` field `{field}` must reference its own extension"
                        ),
                    ));
                };
                if !extension.fields.iter().any(|candidate| candidate.id == field_id) {
                    return Err(err(
                        &source,
                        "semantic_policy",
                        format!(
                            "extension `{extension_id}` policy `{policy_id}` references unknown field `{field}`"
                        ),
                    ));
                }
            }
        }
    }
    Ok(())
}

fn validate_extension_expose(
    snapshot: &SemanticCatalogSnapshot,
    sources: &BTreeMap<String, String>,
) -> SemanticResult<()> {
    for extension in snapshot.extensions.values() {
        if extension.expose.is_empty() {
            continue;
        }
        let source = sources
            .get(&format!("extension:{}", extension.id))
            .cloned()
            .unwrap_or_else(|| "<extension>".into());
        let Some(view_id) = extension.target.strip_prefix("view:") else {
            return Err(err(
                &source,
                "semantic_extension",
                format!("extension `{}` expose requires a view target", extension.id),
            ));
        };
        let Some(view) = snapshot.views.get(view_id) else {
            continue;
        };
        let target_entity_id = match view.target.split_once(':') {
            Some(("entity", id)) => Some(id.to_string()),
            Some(("aggregate", id)) => snapshot
                .aggregates
                .get(id)
                .and_then(|aggregate| aggregate.root.strip_prefix("entity:").map(str::to_string)),
            _ => None,
        };
        let Some(target_entity_id) = target_entity_id else {
            continue;
        };
        for expose in &extension.expose {
            let field_id = expose.field.rsplit('#').next().unwrap_or(&expose.field);
            let known = field_exists_on_entity(snapshot, &target_entity_id, field_id)
                || view.fields.iter().any(|field| field.names().any(|name| name.eq_ignore_ascii_case(field_id)))
                || extension.fields.iter().any(|field| field.names().any(|name| name.eq_ignore_ascii_case(field_id)));
            if !known {
                return Err(err(
                    &source,
                    "semantic_extension",
                    format!(
                        "extension `{}` view expose references unknown field `{}`",
                        extension.id, expose.field
                    ),
                ));
            }
        }
    }
    Ok(())
}

pub(crate) fn snapshot_content_hash(snapshot: &SemanticCatalogSnapshot) -> String {
    let mut canonical = snapshot.clone();
    canonical.snapshot_id.clear();
    canonical.content_hash.clear();
    let json = serde_json::to_vec(&canonical).unwrap_or_default();
    let digest = Sha256::digest(&json);
    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn compile_records(
    mut records: Vec<RawRecord>,
    scope: String,
) -> SemanticResult<SemanticCatalogSnapshot> {
    records.sort_by(|a, b| (a.source.as_str(), a.id.as_str()).cmp(&(b.source.as_str(), b.id.as_str())));
    if scope.is_empty() || scope.len() > 128 {
        return Err(SemanticError::new(
            "semantic_id",
            "scope must be 1..=128 chars",
        ));
    }
    let mut snapshot = SemanticCatalogSnapshot {
        scope,
        ..Default::default()
    };
    let mut sources: BTreeMap<String, String> = BTreeMap::new();
    for record in records {
        let source = record.source.clone();
        let id = record.id.clone();
        match record.body {
            RawBody::Entity(body) => {
                let key = format!("entity:{id}");
                if snapshot.entities.contains_key(&id) {
                    return Err(err(&source, "semantic_duplicate", format!("duplicate entity `{id}`")));
                }
                let def = compile_entity(body, &id, &source)?;
                sources.insert(key.clone(), source.clone());
                snapshot.provenance.insert(key, vec![source]);
                snapshot.entities.insert(id, def);
            }
            RawBody::Aggregate(body) => {
                let key = format!("aggregate:{id}");
                if snapshot.aggregates.contains_key(&id) {
                    return Err(err(&source, "semantic_duplicate", format!("duplicate aggregate `{id}`")));
                }
                let def = compile_aggregate(body, &id, &source)?;
                sources.insert(key.clone(), source.clone());
                snapshot.provenance.insert(key, vec![source]);
                snapshot.aggregates.insert(id, def);
            }
            RawBody::View(body) => {
                let key = format!("view:{id}");
                if snapshot.views.contains_key(&id) {
                    return Err(err(&source, "semantic_duplicate", format!("duplicate view `{id}`")));
                }
                let def = compile_view(body, &id, &source)?;
                sources.insert(key.clone(), source.clone());
                snapshot.provenance.insert(key, vec![source]);
                snapshot.views.insert(id, def);
            }
            RawBody::Extension(body) => {
                let key = format!("extension:{id}");
                if snapshot.extensions.contains_key(&id) {
                    return Err(err(&source, "semantic_duplicate", format!("duplicate extension `{id}`")));
                }
                let (def, policies) = compile_extension(body, &id, &source)?;
                sources.insert(key.clone(), source.clone());
                snapshot.provenance.insert(key, vec![source.clone()]);
                snapshot.extensions.insert(id, def);
                for policy in policies {
                    if snapshot.policies.contains_key(&policy.id) {
                        return Err(err(
                            &source,
                            "semantic_duplicate",
                            format!("duplicate policy `{}`", policy.id),
                        ));
                    }
                    let pkey = format!("policy:{}", policy.id);
                    sources.insert(pkey.clone(), source.clone());
                    snapshot.provenance.insert(pkey, vec![source.clone()]);
                    snapshot.policies.insert(policy.id.clone(), policy);
                }
            }
            RawBody::Binding(body) => {
                let key = format!("binding:{id}");
                if snapshot.bindings.contains_key(&id) {
                    return Err(err(&source, "semantic_duplicate", format!("duplicate binding `{id}`")));
                }
                let def = compile_binding(body, &id, &source)?;
                sources.insert(key.clone(), source.clone());
                snapshot.provenance.insert(key, vec![source]);
                snapshot.bindings.insert(id, def);
            }
            RawBody::Policy(body) => {
                let key = format!("policy:{id}");
                if snapshot.policies.contains_key(&id) {
                    return Err(err(&source, "semantic_duplicate", format!("duplicate policy `{id}`")));
                }
                let def = compile_policy(body, &id, &source)?;
                sources.insert(key.clone(), source.clone());
                snapshot.provenance.insert(key, vec![source]);
                snapshot.policies.insert(id, def);
            }
            RawBody::Type(body) => {
                let key = format!("type:{id}");
                if snapshot.types.contains_key(&id) {
                    return Err(err(&source, "semantic_duplicate", format!("duplicate type `{id}`")));
                }
                let def = compile_type(body, &id, &source)?;
                sources.insert(key.clone(), source.clone());
                snapshot.provenance.insert(key, vec![source]);
                snapshot.types.insert(id, def);
            }
            RawBody::Dictionary(body) => {
                let key = format!("dictionary:{id}");
                if snapshot.dictionaries.contains_key(&id) {
                    return Err(err(
                        &source,
                        "semantic_duplicate",
                        format!("duplicate dictionary `{id}`"),
                    ));
                }
                let def = compile_dictionary(body, &id, &source)?;
                sources.insert(key.clone(), source.clone());
                snapshot.provenance.insert(key, vec![source]);
                snapshot.dictionaries.insert(id, def);
            }
            RawBody::ExtensionTable(body) => {
                let key = format!("extension_table:{id}");
                if snapshot.extension_tables.contains_key(&id) {
                    return Err(err(
                        &source,
                        "semantic_duplicate",
                        format!("duplicate extension table `{id}`"),
                    ));
                }
                let def = compile_extension_table(body, &id, &source)?;
                sources.insert(key.clone(), source.clone());
                snapshot.provenance.insert(key, vec![source]);
                snapshot.extension_tables.insert(id, def);
            }
            RawBody::Rule(body) => {
                let key = format!("rule:{id}");
                if snapshot.rules.contains_key(&id) {
                    return Err(err(&source, "semantic_duplicate", format!("duplicate rule `{id}`")));
                }
                let def = compile_rule(body, &id, &source)?;
                sources.insert(key.clone(), source.clone());
                snapshot.provenance.insert(key, vec![source]);
                snapshot.rules.insert(id, def);
            }
            RawBody::Action(body) => {
                let key = format!("action:{id}");
                if snapshot.actions.contains_key(&id) {
                    return Err(err(
                        &source,
                        "semantic_duplicate",
                        format!("duplicate action `{id}`"),
                    ));
                }
                let def = compile_action(body, &id, &source)?;
                sources.insert(key.clone(), source.clone());
                snapshot.provenance.insert(key, vec![source]);
                snapshot.actions.insert(id, def);
            }
            RawBody::StateMachine(body) => {
                let key = format!("state_machine:{id}");
                if snapshot.state_machines.contains_key(&id) {
                    return Err(err(
                        &source,
                        "semantic_duplicate",
                        format!("duplicate state machine `{id}`"),
                    ));
                }
                let def = compile_state_machine(body, &id, &source)?;
                sources.insert(key.clone(), source.clone());
                snapshot.provenance.insert(key, vec![source]);
                snapshot.state_machines.insert(id, def);
            }
            RawBody::SearchIndex(body) => {
                let key = format!("search_index:{id}");
                if snapshot.search_indexes.contains_key(&id) {
                    return Err(err(
                        &source,
                        "semantic_duplicate",
                        format!("duplicate search index `{id}`"),
                    ));
                }
                let mut def = compile_search_index(body, &id, &source)?;
                def.provenance = vec![source.clone()];
                sources.insert(key.clone(), source.clone());
                snapshot.provenance.insert(key, vec![source]);
                snapshot.search_indexes.insert(id, def);
            }
            RawBody::Package(body) => {
                let key = format!("package:{id}");
                if snapshot.packages.contains_key(&id) {
                    return Err(err(&source, "semantic_duplicate", format!("duplicate package `{id}`")));
                }
                let def = compile_package(body, &id, &source)?;
                sources.insert(key.clone(), source.clone());
                snapshot.provenance.insert(key, vec![source]);
                snapshot.packages.insert(id, def);
            }
        }
    }

    validate_extension_targets(&mut snapshot, &sources)?;
    validate_views(&snapshot, &sources)?;
    validate_aggregates(&snapshot, &sources)?;
    validate_bindings(&mut snapshot, &sources)?;
    validate_extension_expose(&snapshot, &sources)?;
    validate_policies(&snapshot, &sources)?;
    validate_semantic_types(&snapshot, &sources)?;
    validate_packages(&snapshot, &sources)?;
    validate_state_machines(&snapshot, &sources)?;
    validate_search_indexes(&mut snapshot, &sources)?;
    validate_field_constraints(&snapshot, &sources)?;
    crate::expr::validate_catalog_expressions(&snapshot, &sources)?;

    let content_hash = snapshot_content_hash(&snapshot);
    snapshot.snapshot_id = format!("snap_{content_hash}");
    snapshot.content_hash = content_hash;
    Ok(snapshot)
}
