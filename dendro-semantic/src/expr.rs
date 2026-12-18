//! Structured semantic expression schema, reference and coarse type checks.
//!
//! Every semantic expression is a JSON/YAML object carrying an `op`.  Parsing
//! is strict: unknown ops/keys, bad arity and malformed references fail closed
//! with `semantic_expr`; lowering only consumes the validated op shapes.

use std::collections::{BTreeMap, BTreeSet};

use dendro_aef::semantic::{
    BindingDef, BindingWriteOp, BindingWritePlan, BindingWriteStep, PolicyDef,
    SemanticCatalogSnapshot, SemanticExpr, SemanticFieldDef, SemanticTypeForm,
};
use serde_json::{Map, Value};

use crate::error::{SemanticError, SemanticResult};

const MAX_EXPR_DEPTH: usize = 32;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ExprType {
    Bool,
    Numeric,
    Text,
    Other,
    Unknown,
    Collection,
}

impl ExprType {
    fn label(self) -> &'static str {
        match self {
            ExprType::Bool => "boolean",
            ExprType::Numeric => "numeric",
            ExprType::Text => "text",
            ExprType::Other => "other scalar",
            ExprType::Unknown => "unknown scalar",
            ExprType::Collection => "collection",
        }
    }
}

fn err(source: &str, message: impl Into<String>) -> SemanticError {
    SemanticError::at(source, "semantic_expr", message)
}

/// Validate the semantic JSON path grammar shared by Binding `jsonPath` and
/// the `json_get` expression op.  Delegates to the IR contract parser.
pub(crate) fn validate_json_path(path: &str) -> Result<(), String> {
    dendro_aef::semantic::parse_json_path(path)
        .map(|_| ())
        .map_err(|error| error.message)
}

fn member_path_segments(member: &str) -> Result<Vec<&str>, String> {
    if member.is_empty() {
        return Err("composite member path must be non-empty".to_string());
    }
    let segments: Vec<&str> = member.split('.').collect();
    if segments.len() > 32 {
        return Err(format!(
            "composite member path `{member}` exceeds 32 segments"
        ));
    }
    for segment in &segments {
        if segment.is_empty() {
            return Err(format!(
                "composite member path `{member}` contains an empty segment"
            ));
        }
        let mut chars = segment.chars();
        let first = chars.next().expect("non-empty segment");
        if !(first.is_ascii_alphabetic() || first == '_')
            || !chars.all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
        {
            return Err(format!(
                "composite member path `{member}` segment `{segment}` must be a single identifier"
            ));
        }
    }
    Ok(segments)
}

fn struct_type_def<'a>(
    snapshot: &'a SemanticCatalogSnapshot,
    type_name: &str,
) -> Option<&'a dendro_aef::semantic::SemanticTypeDef> {
    let type_id = type_name
        .trim()
        .strip_prefix("type:")
        .unwrap_or(type_name.trim());
    snapshot
        .types
        .get(type_id)
        .filter(|definition| definition.form == SemanticTypeForm::Struct)
}

fn resolve_member_expression_type_name(
    obj: &Map<String, Value>,
    scope: &ExprScope,
    snapshot: &SemanticCatalogSnapshot,
    source: &str,
    what: &str,
) -> SemanticResult<String> {
    let args = require_args(obj, source, what, "member")?;
    check_arity(args, "member", "1", source, what)?;
    let member = require_str(obj, "member", source, what, "member")?;
    let segments = member_path_segments(member).map_err(|message| err(source, format!("{what}: {message}")))?;
    let Some(arg_obj) = args[0].as_object() else {
        return Err(err(
            source,
            format!("{what}: `member` requires a field or member expression operand"),
        ));
    };
    let op = arg_obj.get("op").and_then(Value::as_str).unwrap_or("");
    let mut current_type = match op {
        "field" => {
            let reference = require_str(arg_obj, "ref", source, what, "field")?;
            lookup_field_def(snapshot, scope, reference, source, what)?
                .type_name
                .clone()
        }
        "member" => {
            resolve_member_expression_type_name(arg_obj, scope, snapshot, source, what)?
        }
        _ => {
            return Err(err(
                source,
                format!("{what}: `member` requires a field or member expression operand"),
            ))
        }
    };
    for segment in segments {
        let Some(type_def) = struct_type_def(snapshot, &current_type) else {
            return Err(err(
                source,
                format!(
                    "{what}: `member` base type `{current_type}` is not a declared composite Type"
                ),
            ));
        };
        let Some(member_field) = type_def
            .fields
            .iter()
            .find(|candidate| candidate.id.eq_ignore_ascii_case(segment))
        else {
            return Err(err(
                source,
                format!(
                    "{what}: composite type `{}` has no member `{segment}`",
                    type_def.id
                ),
            ));
        };
        current_type = member_field.type_name.clone();
    }
    Ok(current_type)
}

fn check_keys(
    obj: &Map<String, Value>,
    allowed: &[&str],
    source: &str,
    what: &str,
    op: &str,
) -> SemanticResult<()> {
    for key in obj.keys() {
        if !allowed.iter().any(|candidate| *candidate == key.as_str()) {
            return Err(err(
                source,
                format!("{what}: expression op `{op}` does not allow key `{key}`"),
            ));
        }
    }
    Ok(())
}

fn require_str<'a>(
    obj: &'a Map<String, Value>,
    key: &str,
    source: &str,
    what: &str,
    op: &str,
) -> SemanticResult<&'a str> {
    match obj.get(key) {
        Some(Value::String(text)) if !text.trim().is_empty() => Ok(text.as_str()),
        Some(Value::String(_)) => Err(err(
            source,
            format!("{what}: expression op `{op}` requires non-empty `{key}`"),
        )),
        Some(_) => Err(err(
            source,
            format!("{what}: expression op `{op}` field `{key}` must be a string"),
        )),
        None => Err(err(
            source,
            format!("{what}: expression op `{op}` requires `{key}`"),
        )),
    }
}

fn require_args<'a>(
    obj: &'a Map<String, Value>,
    source: &str,
    what: &str,
    op: &str,
) -> SemanticResult<&'a [Value]> {
    match obj.get("args") {
        Some(Value::Array(args)) => Ok(args.as_slice()),
        Some(_) => Err(err(
            source,
            format!("{what}: expression op `{op}` `args` must be an array"),
        )),
        None => Err(err(
            source,
            format!("{what}: expression op `{op}` requires `args`"),
        )),
    }
}

fn validate_cast_type_name(target: &str, source: &str, what: &str) -> SemanticResult<()> {
    let trimmed = target.trim();
    if trimmed.is_empty() || trimmed.len() > 128 {
        return Err(err(
            source,
            format!("{what}: `cast` target type must be 1..=128 characters"),
        ));
    }
    let mut chars = trimmed.chars();
    let first = chars.next().expect("non-empty after trim");
    if !first.is_ascii_alphabetic()
        || !trimmed.chars().all(|ch| {
            ch.is_ascii_alphanumeric() || matches!(ch, '_' | ' ' | '(' | ')' | ',')
        })
    {
        return Err(err(
            source,
            format!("{what}: `cast` target type `{target}` contains unsupported characters"),
        ));
    }
    Ok(())
}

fn check_arity(
    args: &[Value],
    op: &str,
    expected: &str,
    source: &str,
    what: &str,
) -> SemanticResult<()> {
    let ok = match expected {
        "1" => args.len() == 1,
        "2" => args.len() == 2,
        ">=1" => !args.is_empty(),
        ">=2" => args.len() >= 2,
        _ => false,
    };
    if !ok {
        return Err(err(
            source,
            format!(
                "{what}: expression op `{op}` expects {expected} argument(s), got {}",
                args.len()
            ),
        ));
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Shape {
    Value,
    Collection,
}

fn validate_shape(
    value: &Value,
    source: &str,
    what: &str,
    allow_collection: bool,
    depth: usize,
) -> SemanticResult<Shape> {
    if depth > MAX_EXPR_DEPTH {
        return Err(err(
            source,
            format!("{what}: semantic expression exceeds nesting limit {MAX_EXPR_DEPTH}"),
        ));
    }
    let Some(obj) = value.as_object() else {
        return Err(err(
            source,
            format!("{what} must be a structured semantic expression object, not raw text"),
        ));
    };
    let Some(op) = obj.get("op").and_then(Value::as_str) else {
        return Err(err(
            source,
            format!("{what} expression object requires a non-empty `op` field"),
        ));
    };
    if op.trim().is_empty() {
        return Err(err(
            source,
            format!("{what} expression object requires a non-empty `op` field"),
        ));
    }
    let validate_child = |child: &Value| -> SemanticResult<Shape> {
        let shape = validate_shape(child, source, what, allow_collection, depth + 1)?;
        if shape == Shape::Collection {
            return Err(err(
                source,
                format!("{what}: collection expression is only valid as `count` input"),
            ));
        }
        Ok(shape)
    };
    match op {
        "literal" => {
            check_keys(obj, &["op", "value"], source, what, op)?;
            let Some(literal) = obj.get("value") else {
                return Err(err(source, format!("{what}: `literal` requires `value`")));
            };
            if matches!(literal, Value::Object(_) | Value::Array(_)) {
                return Err(err(
                    source,
                    format!("{what}: `literal` value must be a scalar JSON value"),
                ));
            }
            Ok(Shape::Value)
        }
        "field" => {
            check_keys(obj, &["op", "ref"], source, what, op)?;
            let reference = require_str(obj, "ref", source, what, op)?;
            parse_field_ref(reference, source, what)?;
            Ok(Shape::Value)
        }
        "collection" => {
            check_keys(obj, &["op", "ref"], source, what, op)?;
            if !allow_collection {
                return Err(err(
                    source,
                    format!("{what}: `collection` is only available on aggregate-targeted view fields"),
                ));
            }
            let reference = require_str(obj, "ref", source, what, op)?;
            if reference.chars().any(char::is_whitespace) {
                return Err(err(
                    source,
                    format!("{what}: collection ref `{reference}` must not contain whitespace"),
                ));
            }
            Ok(Shape::Collection)
        }
        "add" | "sub" | "mul" | "div" | "mod" | "concat" | "eq" | "ne" | "lt" | "le" | "gt"
        | "ge" => {
            check_keys(obj, &["op", "args"], source, what, op)?;
            let args = require_args(obj, source, what, op)?;
            check_arity(args, op, "2", source, what)?;
            for arg in args {
                validate_child(arg)?;
            }
            Ok(Shape::Value)
        }
        "and" | "or" => {
            check_keys(obj, &["op", "args"], source, what, op)?;
            let args = require_args(obj, source, what, op)?;
            check_arity(args, op, ">=2", source, what)?;
            for arg in args {
                validate_child(arg)?;
            }
            Ok(Shape::Value)
        }
        "not" | "upper" | "lower" | "abs" => {
            check_keys(obj, &["op", "args"], source, what, op)?;
            let args = require_args(obj, source, what, op)?;
            check_arity(args, op, "1", source, what)?;
            validate_child(&args[0])?;
            Ok(Shape::Value)
        }
        "coalesce" => {
            check_keys(obj, &["op", "args"], source, what, op)?;
            let args = require_args(obj, source, what, op)?;
            check_arity(args, op, ">=1", source, what)?;
            for arg in args {
                validate_child(arg)?;
            }
            Ok(Shape::Value)
        }
        "cast" => {
            check_keys(obj, &["op", "args", "type"], source, what, op)?;
            let args = require_args(obj, source, what, op)?;
            check_arity(args, op, "1", source, what)?;
            validate_child(&args[0])?;
            let target = require_str(obj, "type", source, what, op)?;
            validate_cast_type_name(target, source, what)?;
            Ok(Shape::Value)
        }
        "member" => {
            check_keys(obj, &["op", "args", "member"], source, what, op)?;
            let args = require_args(obj, source, what, op)?;
            check_arity(args, op, "1", source, what)?;
            validate_child(&args[0])?;
            let member = require_str(obj, "member", source, what, op)?;
            member_path_segments(member)
                .map_err(|message| err(source, format!("{what}: {message}")))?;
            Ok(Shape::Value)
        }
        "json_get" => {
            check_keys(obj, &["op", "args"], source, what, op)?;
            let args = require_args(obj, source, what, op)?;
            check_arity(args, op, "2", source, what)?;
            validate_child(&args[0])?;
            let Some(path_obj) = args[1].as_object() else {
                return Err(err(
                    source,
                    format!("{what}: `json_get` path must be a literal string expression"),
                ));
            };
            check_keys(path_obj, &["op", "value"], source, what, "literal")?;
            if path_obj.get("op").and_then(Value::as_str) != Some("literal") {
                return Err(err(
                    source,
                    format!("{what}: `json_get` path must be a literal string expression"),
                ));
            }
            let Some(path) = path_obj.get("value").and_then(Value::as_str) else {
                return Err(err(
                    source,
                    format!("{what}: `json_get` path literal must be a string"),
                ));
            };
            validate_json_path(path).map_err(|message| err(source, format!("{what}: {message}")))?;
            Ok(Shape::Value)
        }
        "count" => {
            check_keys(obj, &["op", "input"], source, what, op)?;
            let Some(input) = obj.get("input") else {
                return Err(err(source, format!("{what}: `count` requires `input`")));
            };
            let shape = validate_shape(input, source, what, allow_collection, depth + 1)?;
            if shape != Shape::Collection {
                return Err(err(
                    source,
                    format!("{what}: `count` input must be a `collection` expression"),
                ));
            }
            Ok(Shape::Value)
        }
        "sum" | "avg" | "min" | "max" | "count_distinct" => {
            let allowed: &[&str] = if op == "count_distinct" {
                &["op", "input", "field"]
            } else {
                &["op", "input", "field", "distinct"]
            };
            check_keys(obj, allowed, source, what, op)?;
            let Some(input) = obj.get("input") else {
                return Err(err(source, format!("{what}: `{op}` requires `input`")));
            };
            let shape = validate_shape(input, source, what, allow_collection, depth + 1)?;
            if shape != Shape::Collection {
                return Err(err(
                    source,
                    format!("{what}: `{op}` input must be a `collection` expression"),
                ));
            }
            let Some(field) = obj.get("field") else {
                return Err(err(source, format!("{what}: `{op}` requires `field`")));
            };
            let field_shape = validate_shape(field, source, what, allow_collection, depth + 1)?;
            if field_shape != Shape::Value
                || field.as_object().and_then(|v| v.get("op")).and_then(Value::as_str)
                    != Some("field")
            {
                return Err(err(
                    source,
                    format!("{what}: `{op}` field must be a structured `field` expression"),
                ));
            }
            if let Some(distinct) = obj.get("distinct") {
                if !distinct.is_boolean() {
                    return Err(err(
                        source,
                        format!("{what}: `{op}` distinct must be a boolean"),
                    ));
                }
            }
            Ok(Shape::Value)
        }
        other => Err(err(
            source,
            format!("{what}: unsupported semantic expression op `{other}`"),
        )),
    }
}

/// Validate and wrap a scalar semantic expression.
pub(crate) fn validate_expr(
    value: &Value,
    source: &str,
    what: &str,
    allow_collection: bool,
) -> SemanticResult<SemanticExpr> {
    let shape = validate_shape(value, source, what, allow_collection, 0)?;
    if shape == Shape::Collection {
        return Err(err(
            source,
            format!("{what}: collection expression cannot be used as a scalar value"),
        ));
    }
    Ok(SemanticExpr(value.clone()))
}

/// Binding write plans are structured relation updates, not scalar exprs.
/// Legacy single-step form `{ op, relation?, keys, ... }` is normalized into
/// a one-step `BindingWritePlan`; multi-relation plans use `{ steps: [...] }`.
pub(crate) fn validate_write_plan(
    value: &Value,
    source: &str,
    what: &str,
) -> SemanticResult<BindingWritePlan> {
    let Some(obj) = value.as_object() else {
        return Err(err(
            source,
            format!("{what} must be a structured write-plan object, not raw text"),
        ));
    };
    if obj.contains_key("steps") {
        check_keys(obj, &["steps"], source, what, "plan")?;
        let Some(Value::Array(items)) = obj.get("steps") else {
            return Err(err(source, format!("{what}: `steps` must be an array")));
        };
        if items.is_empty() {
            return Err(err(
                source,
                format!("{what}: write plan requires at least one step"),
            ));
        }
        if items.len() > 32 {
            return Err(err(
                source,
                format!("{what}: write plan exceeds 32 steps"),
            ));
        }
        let mut steps = Vec::with_capacity(items.len());
        for (index, item) in items.iter().enumerate() {
            steps.push(parse_write_step(
                item,
                source,
                &format!("{what}.steps[{index}]"),
            )?);
        }
        return Ok(BindingWritePlan { steps });
    }
    if obj.contains_key("op") {
        return Ok(BindingWritePlan {
            steps: vec![parse_write_step(value, source, what)?],
        });
    }
    Err(err(
        source,
        format!("{what}: write plan requires `steps` or a single-step `op`"),
    ))
}

fn parse_write_string_list(
    obj: &Map<String, Value>,
    key: &str,
    source: &str,
    what: &str,
) -> SemanticResult<Vec<String>> {
    match obj.get(key) {
        None | Some(Value::Null) => Ok(Vec::new()),
        Some(Value::Array(items)) => {
            let mut out = Vec::with_capacity(items.len());
            for item in items {
                match item {
                    Value::String(text) if !text.trim().is_empty() => {
                        if text.chars().any(char::is_whitespace) {
                            return Err(err(
                                source,
                                format!(
                                    "{what}: write plan `{key}` entries cannot contain whitespace"
                                ),
                            ));
                        }
                        out.push(text.clone());
                    }
                    _ => {
                        return Err(err(
                            source,
                            format!(
                                "{what}: write plan `{key}` entries must be non-empty strings"
                            ),
                        ))
                    }
                }
            }
            Ok(out)
        }
        Some(_) => Err(err(
            source,
            format!("{what}: write plan `{key}` must be an array"),
        )),
    }
}

fn parse_write_step(value: &Value, source: &str, what: &str) -> SemanticResult<BindingWriteStep> {
    let Some(obj) = value.as_object() else {
        return Err(err(
            source,
            format!("{what}: write plan step must be an object"),
        ));
    };
    check_keys(
        obj,
        &[
            "op",
            "relation",
            "keys",
            "conflict",
            "conflict_keys",
            "conflictKeys",
            "assignments",
        ],
        source,
        what,
        "step",
    )?;
    let op_name = require_str(obj, "op", source, what, "step")?;
    let op = match op_name {
        "insert" => BindingWriteOp::Insert,
        "update" => BindingWriteOp::Update,
        "delete" => BindingWriteOp::Delete,
        "upsert" => BindingWriteOp::Upsert,
        "merge" => BindingWriteOp::Merge,
        other => {
            return Err(err(
                source,
                format!(
                    "{what}: unsupported write plan op `{other}` (expected insert|update|delete|upsert|merge)"
                ),
            ))
        }
    };
    let relation = match obj.get("relation") {
        None | Some(Value::Null) => None,
        Some(Value::String(text)) if !text.trim().is_empty() => Some(text.trim().to_string()),
        Some(_) => {
            return Err(err(
                source,
                format!("{what}: write plan `relation` must be a non-empty string"),
            ))
        }
    };
    let keys = parse_write_string_list(obj, "keys", source, what)?;
    let conflict_fields: Vec<&str> = ["conflict", "conflict_keys", "conflictKeys"]
        .into_iter()
        .filter(|key| obj.contains_key(*key))
        .collect();
    if conflict_fields.len() > 1 {
        return Err(err(
            source,
            format!("{what}: specify only one of conflict/conflict_keys/conflictKeys"),
        ));
    }
    let conflict_keys = if let Some(key) = conflict_fields.first() {
        parse_write_string_list(obj, key, source, what)?
    } else {
        Vec::new()
    };
    let assignments = parse_write_string_list(obj, "assignments", source, what)?;
    let mut seen = BTreeSet::new();
    for (label, list) in [
        ("keys", &keys),
        ("conflict", &conflict_keys),
        ("assignments", &assignments),
    ] {
        let mut unique = BTreeSet::new();
        for item in list {
            if !unique.insert(item.to_ascii_lowercase()) {
                return Err(err(
                    source,
                    format!("{what}: write plan `{label}` contains duplicate field `{item}`"),
                ));
            }
        }
        let _ = seen.insert(label);
    }
    match op {
        BindingWriteOp::Insert => {
            if !keys.is_empty() {
                return Err(err(
                    source,
                    format!("{what}: insert write step must not declare `keys`"),
                ));
            }
            if !conflict_keys.is_empty() {
                return Err(err(
                    source,
                    format!("{what}: insert write step must not declare a conflict target"),
                ));
            }
        }
        BindingWriteOp::Update => {
            if keys.is_empty() {
                return Err(err(
                    source,
                    format!("{what}: update write step requires non-empty `keys`"),
                ));
            }
            if !conflict_keys.is_empty() {
                return Err(err(
                    source,
                    format!("{what}: update write step must not declare a conflict target"),
                ));
            }
        }
        BindingWriteOp::Delete => {
            if keys.is_empty() {
                return Err(err(
                    source,
                    format!("{what}: delete write step requires non-empty `keys`"),
                ));
            }
            if !conflict_keys.is_empty() || !assignments.is_empty() {
                return Err(err(
                    source,
                    format!("{what}: delete write step must not declare conflict/assignments"),
                ));
            }
        }
        BindingWriteOp::Upsert | BindingWriteOp::Merge => {
            if keys.is_empty() {
                return Err(err(
                    source,
                    format!("{what}: {} write step requires non-empty `keys`", op.as_str()),
                ));
            }
        }
    }
    Ok(BindingWriteStep {
        op,
        relation,
        keys,
        conflict_keys,
        assignments,
    })
}

fn parse_field_ref<'a>(
    reference: &'a str,
    source: &str,
    what: &str,
) -> SemanticResult<(&'a str, &'a str, &'a str)> {
    let Some((kind, rest)) = reference.split_once(':') else {
        return Err(err(
            source,
            format!("{what}: field ref `{reference}` must use `<kind>:<id>#<field>`"),
        ));
    };
    let Some((owner, field)) = rest.split_once('#') else {
        return Err(err(
            source,
            format!("{what}: field ref `{reference}` must use `<kind>:<id>#<field>`"),
        ));
    };
    if !matches!(kind, "entity" | "extension" | "view") {
        return Err(err(
            source,
            format!("{what}: field ref `{reference}` has unsupported kind `{kind}`"),
        ));
    }
    if owner.is_empty()
        || field.is_empty()
        || field.contains('#')
        || reference.chars().any(char::is_whitespace)
    {
        return Err(err(
            source,
            format!("{what}: field ref `{reference}` is malformed"),
        ));
    }
    Ok((kind, owner, field))
}

#[derive(Debug, Clone, Default)]
struct ExprScope {
    entities: BTreeSet<String>,
    views: BTreeSet<String>,
    aggregate: Option<String>,
}

impl ExprScope {
    fn entity(entity_id: &str) -> Self {
        let mut entities = BTreeSet::new();
        entities.insert(entity_id.to_string());
        Self {
            entities,
            views: BTreeSet::new(),
            aggregate: None,
        }
    }
}

fn find_field<'a>(fields: &'a [SemanticFieldDef], name: &str) -> Option<&'a SemanticFieldDef> {
    fields
        .iter()
        .find(|field| field.names().any(|candidate| candidate.eq_ignore_ascii_case(name)))
}

fn find_entity_field<'a>(
    snapshot: &'a SemanticCatalogSnapshot,
    entity_id: &str,
    name: &str,
) -> Option<&'a SemanticFieldDef> {
    snapshot
        .entity_fields(entity_id)
        .into_iter()
        .find(|(field, _)| field.names().any(|candidate| candidate.eq_ignore_ascii_case(name)))
        .map(|(field, _)| field)
}

fn find_view_field<'a>(
    snapshot: &'a SemanticCatalogSnapshot,
    view_id: &str,
    name: &str,
) -> Option<&'a SemanticFieldDef> {
    let view = snapshot.views.get(view_id)?;
    if let Some(field) = find_field(&view.fields, name) {
        return Some(field);
    }
    for extension in snapshot.extensions.values() {
        if extension.target == format!("view:{view_id}") {
            if let Some(field) = find_field(&extension.fields, name) {
                return Some(field);
            }
        }
    }
    None
}

fn classify_type_name(type_name: &str) -> ExprType {
    let base = type_name
        .trim()
        .split('(')
        .next()
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    let base = base.split_whitespace().next().unwrap_or("");
    if base.starts_with("dictionary:") {
        return ExprType::Text;
    }
    match base {
        "bool" | "boolean" => ExprType::Bool,
        "tinyint" | "smallint" | "mediumint" | "int" | "integer" | "bigint" | "decimal"
        | "numeric" | "number" | "float" | "double" | "real" | "serial" | "bigserial"
        | "smallserial" | "money" => ExprType::Numeric,
        "string" | "varchar" | "nvarchar" | "char" | "nchar" | "text" | "clob" => ExprType::Text,
        "uuid" | "date" | "time" | "timestamp" | "timestamptz" | "datetime" | "blob" | "bytea"
        | "binary" | "varbinary" | "json" | "jsonb" | "enum" => ExprType::Other,
        "" => ExprType::Unknown,
        _ => ExprType::Unknown,
    }
}

fn classify_field(field: &SemanticFieldDef) -> ExprType {
    classify_type_name(&field.type_name)
}

fn view_target_entity(snapshot: &SemanticCatalogSnapshot, view_id: &str) -> Option<String> {
    let view = snapshot.views.get(view_id)?;
    if let Some(entity_id) = view.target.strip_prefix("entity:") {
        return snapshot
            .entities
            .contains_key(entity_id)
            .then(|| entity_id.to_string());
    }
    if let Some(aggregate_id) = view.target.strip_prefix("aggregate:") {
        return snapshot
            .aggregates
            .get(aggregate_id)
            .and_then(|aggregate| aggregate.root.strip_prefix("entity:"))
            .map(str::to_string);
    }
    None
}

fn view_scope(snapshot: &SemanticCatalogSnapshot, view_id: &str) -> SemanticResult<ExprScope> {
    let view = snapshot
        .views
        .get(view_id)
        .ok_or_else(|| SemanticError::new("semantic_expr", format!("unknown view `{view_id}`")))?;
    let entity_id = view_target_entity(snapshot, view_id).ok_or_else(|| {
        SemanticError::new(
            "semantic_expr",
            format!("view `{view_id}` target does not resolve to an entity"),
        )
    })?;
    let mut scope = ExprScope::entity(&entity_id);
    scope.views.insert(view_id.to_string());
    if let Some(aggregate_id) = view.target.strip_prefix("aggregate:") {
        scope.aggregate = Some(aggregate_id.to_string());
    }
    Ok(scope)
}

fn extension_scope(
    snapshot: &SemanticCatalogSnapshot,
    extension_id: &str,
) -> SemanticResult<ExprScope> {
    let extension = snapshot
        .extensions
        .get(extension_id)
        .ok_or_else(|| SemanticError::new("semantic_expr", format!("unknown extension `{extension_id}`")))?;
    if let Some(entity_id) = extension.target.strip_prefix("entity:") {
        let mut scope = ExprScope::entity(entity_id);
        scope.views.clear();
        Ok(scope)
    } else if let Some(view_id) = extension.target.strip_prefix("view:") {
        let mut scope = view_scope(snapshot, view_id)?;
        scope.views.insert(view_id.to_string());
        Ok(scope)
    } else if let Some(aggregate_id) = extension.target.strip_prefix("aggregate:") {
        let aggregate = snapshot.aggregates.get(aggregate_id).ok_or_else(|| {
            SemanticError::new(
                "semantic_expr",
                format!("extension `{extension_id}` targets unknown aggregate `{aggregate_id}`"),
            )
        })?;
        let root = aggregate
            .root
            .strip_prefix("entity:")
            .unwrap_or(&aggregate.root)
            .to_string();
        let mut scope = ExprScope::entity(&root);
        for member in &aggregate.members {
            if let Some(entity_id) = member.entity.strip_prefix("entity:") {
                scope.entities.insert(entity_id.to_string());
            }
        }
        scope.aggregate = Some(aggregate_id.to_string());
        Ok(scope)
    } else {
        Err(SemanticError::new(
            "semantic_expr",
            format!("extension `{extension_id}` has unsupported target `{}`", extension.target),
        ))
    }
}

fn policy_scope(
    snapshot: &SemanticCatalogSnapshot,
    policy: &PolicyDef,
) -> SemanticResult<ExprScope> {
    let Some((kind, id)) = policy.resource.split_once(':') else {
        return Err(SemanticError::new(
            "semantic_expr",
            format!("policy `{}` resource `{}` lacks typed prefix", policy.id, policy.resource),
        ));
    };
    let mut scope = match kind {
        "entity" => ExprScope::entity(id),
        "view" => view_scope(snapshot, id)?,
        "aggregate" => {
            let aggregate = snapshot.aggregates.get(id).ok_or_else(|| {
                SemanticError::new(
                    "semantic_expr",
                    format!("policy `{}` references unknown aggregate `{id}`", policy.id),
                )
            })?;
            let root = aggregate
                .root
                .strip_prefix("entity:")
                .unwrap_or(&aggregate.root)
                .to_string();
            let mut scope = ExprScope::entity(&root);
            for member in &aggregate.members {
                if let Some(entity_id) = member.entity.strip_prefix("entity:") {
                    scope.entities.insert(entity_id.to_string());
                }
            }
            for extension in snapshot.extensions.values() {
                if extension.target == format!("aggregate:{id}") {
                    for member in &extension.members {
                        if let Some(entity_id) = member.entity.strip_prefix("entity:") {
                            scope.entities.insert(entity_id.to_string());
                        }
                    }
                }
            }
            scope.aggregate = Some(id.to_string());
            scope
        }
        other => {
            return Err(SemanticError::new(
                "semantic_expr",
                format!("policy `{}` has unsupported resource kind `{other}`", policy.id),
            ))
        }
    };
    scope.views.clear();
    if kind == "view" {
        scope.views.insert(id.to_string());
    }
    Ok(scope)
}

fn target_scope(snapshot: &SemanticCatalogSnapshot, target: &str) -> SemanticResult<ExprScope> {
    let Some((kind, id)) = target.split_once(':') else {
        return Err(SemanticError::new(
            "semantic_expr",
            format!("target `{target}` must have a typed prefix"),
        ));
    };
    let mut scope = match kind {
        "entity" => {
            if !snapshot.entities.contains_key(id) {
                return Err(SemanticError::new(
                    "semantic_expr",
                    format!("target references unknown entity `{id}`"),
                ));
            }
            ExprScope::entity(id)
        }
        "view" => view_scope(snapshot, id)?,
        "aggregate" => {
            let aggregate = snapshot.aggregates.get(id).ok_or_else(|| {
                SemanticError::new(
                    "semantic_expr",
                    format!("target references unknown aggregate `{id}`"),
                )
            })?;
            let root = aggregate
                .root
                .strip_prefix("entity:")
                .unwrap_or(&aggregate.root)
                .to_string();
            let mut scope = ExprScope::entity(&root);
            for member in &aggregate.members {
                if let Some(entity_id) = member.entity.strip_prefix("entity:") {
                    scope.entities.insert(entity_id.to_string());
                }
            }
            for extension in snapshot.extensions.values() {
                if extension.target == format!("aggregate:{id}") {
                    for member in &extension.members {
                        if let Some(entity_id) = member.entity.strip_prefix("entity:") {
                            scope.entities.insert(entity_id.to_string());
                        }
                    }
                }
            }
            scope.aggregate = Some(id.to_string());
            scope
        }
        other => {
            return Err(SemanticError::new(
                "semantic_expr",
                format!("target has unsupported kind `{other}`"),
            ))
        }
    };
    scope.views.clear();
    if kind == "view" {
        scope.views.insert(id.to_string());
    }
    Ok(scope)
}

fn action_field_def<'a>(
    snapshot: &'a SemanticCatalogSnapshot,
    scope: &ExprScope,
    field: &str,
    source: &str,
    what: &str,
) -> SemanticResult<&'a SemanticFieldDef> {
    if field.contains(':') {
        return lookup_field_def(snapshot, scope, field, source, what);
    }
    let mut matches = Vec::new();
    for entity_id in &scope.entities {
        if let Some(found) = find_entity_field(snapshot, entity_id, field) {
            matches.push(found);
        }
    }
    for view_id in &scope.views {
        if let Some(found) = find_view_field(snapshot, view_id, field) {
            matches.push(found);
        }
    }
    match matches.as_slice() {
        [] => Err(err(
            source,
            format!("{what}: field `{field}` does not resolve in target scope"),
        )),
        [one] => Ok(*one),
        _ => Err(err(
            source,
            format!("{what}: field `{field}` is ambiguous across target entities"),
        )),
    }
}

fn collection_exists(snapshot: &SemanticCatalogSnapshot, aggregate_id: &str, name: &str) -> bool {
    let Some(aggregate) = snapshot.aggregates.get(aggregate_id) else {
        return false;
    };
    if aggregate
        .members
        .iter()
        .any(|member| member.collection.as_deref().is_some_and(|c| c.eq_ignore_ascii_case(name)))
    {
        return true;
    }
    snapshot
        .extensions
        .values()
        .filter(|extension| extension.target == format!("aggregate:{aggregate_id}"))
        .flat_map(|extension| extension.members.iter())
        .any(|member| member.collection.as_deref().is_some_and(|c| c.eq_ignore_ascii_case(name)))
}

fn collection_member_entity(
    snapshot: &SemanticCatalogSnapshot,
    aggregate_id: &str,
    collection: &str,
) -> Option<String> {
    snapshot
        .aggregate_member_defs(aggregate_id)
        .into_iter()
        .find(|member| {
            member
                .collection
                .as_deref()
                .is_some_and(|name| name.eq_ignore_ascii_case(collection))
        })
        .map(|member| {
            member
                .entity
                .strip_prefix("entity:")
                .unwrap_or(&member.entity)
                .to_string()
        })
}

fn lookup_field_def<'a>(
    snapshot: &'a SemanticCatalogSnapshot,
    scope: &ExprScope,
    reference: &str,
    source: &str,
    what: &str,
) -> SemanticResult<&'a SemanticFieldDef> {
    let (kind, owner, field_name) = parse_field_ref(reference, source, what)?;
    let field = match kind {
        "entity" => {
            if !scope.entities.contains(owner) {
                return Err(err(
                    source,
                    format!("{what}: field ref `{reference}` targets an entity outside its scope"),
                ));
            }
            find_entity_field(snapshot, owner, field_name).ok_or_else(|| {
                err(
                    source,
                    format!("{what}: field ref `{reference}` does not resolve to an entity field"),
                )
            })?
        }
        "view" => {
            if !scope.views.contains(owner) {
                return Err(err(
                    source,
                    format!("{what}: field ref `{reference}` targets a view outside its scope"),
                ));
            }
            find_view_field(snapshot, owner, field_name).ok_or_else(|| {
                err(
                    source,
                    format!("{what}: field ref `{reference}` does not resolve to a view field"),
                )
            })?
        }
        "extension" => {
            let extension = snapshot.extensions.get(owner).ok_or_else(|| {
                err(
                    source,
                    format!("{what}: field ref `{reference}` references unknown extension `{owner}`"),
                )
            })?;
            let allowed = if let Some(entity_id) = extension.target.strip_prefix("entity:") {
                scope.entities.contains(entity_id)
            } else if let Some(view_id) = extension.target.strip_prefix("view:") {
                scope.views.contains(view_id)
            } else if let Some(aggregate_id) = extension.target.strip_prefix("aggregate:") {
                scope.aggregate.as_deref() == Some(aggregate_id)
            } else {
                false
            };
            if !allowed {
                return Err(err(
                    source,
                    format!("{what}: field ref `{reference}` targets an extension outside its scope"),
                ));
            }
            find_field(&extension.fields, field_name).ok_or_else(|| {
                err(
                    source,
                    format!("{what}: field ref `{reference}` does not resolve to an extension field"),
                )
            })?
        }
        other => {
            return Err(err(
                source,
                format!("{what}: field ref `{reference}` has unsupported kind `{other}`"),
            ))
        }
    };
    Ok(field)
}

fn lookup_field_type(
    snapshot: &SemanticCatalogSnapshot,
    scope: &ExprScope,
    reference: &str,
    source: &str,
    what: &str,
) -> SemanticResult<ExprType> {
    Ok(classify_field(lookup_field_def(
        snapshot, scope, reference, source, what,
    )?))
}

fn validate_against_scope(
    value: &Value,
    scope: &ExprScope,
    snapshot: &SemanticCatalogSnapshot,
    source: &str,
    what: &str,
) -> SemanticResult<ExprType> {
    let Some(obj) = value.as_object() else {
        return Err(err(source, format!("{what}: expression must be an object")));
    };
    let Some(op) = obj.get("op").and_then(Value::as_str) else {
        return Err(err(source, format!("{what}: expression requires `op`")));
    };
    match op {
        "literal" => match obj.get("value") {
            Some(Value::Bool(_)) => Ok(ExprType::Bool),
            Some(Value::Number(_)) => Ok(ExprType::Numeric),
            Some(Value::String(_)) => Ok(ExprType::Text),
            Some(Value::Null) => Ok(ExprType::Unknown),
            _ => Err(err(source, format!("{what}: invalid literal value"))),
        },
        "field" => {
            let reference = require_str(obj, "ref", source, what, op)?;
            lookup_field_type(snapshot, scope, reference, source, what)
        }
        "collection" => {
            let reference = require_str(obj, "ref", source, what, op)?;
            let Some(aggregate_id) = &scope.aggregate else {
                return Err(err(
                    source,
                    format!("{what}: collection ref `{reference}` requires an aggregate target"),
                ));
            };
            if !collection_exists(snapshot, aggregate_id, reference) {
                return Err(err(
                    source,
                    format!("{what}: collection ref `{reference}` is not a member of aggregate `{aggregate_id}`"),
                ));
            }
            Ok(ExprType::Collection)
        }
        "count" => {
            let Some(input) = obj.get("input") else {
                return Err(err(source, format!("{what}: `count` requires `input`")));
            };
            let ty = validate_against_scope(input, scope, snapshot, source, what)?;
            if ty != ExprType::Collection {
                return Err(err(
                    source,
                    format!("{what}: `count` input must be a collection, got {}", ty.label()),
                ));
            }
            Ok(ExprType::Numeric)
        }
        "sum" | "avg" | "min" | "max" | "count_distinct" => {
            let Some(input) = obj.get("input") else {
                return Err(err(source, format!("{what}: `{op}` requires `input`")));
            };
            let input_ty = validate_against_scope(input, scope, snapshot, source, what)?;
            if input_ty != ExprType::Collection {
                return Err(err(
                    source,
                    format!("{what}: `{op}` input must be a collection, got {}", input_ty.label()),
                ));
            }
            let collection = input
                .as_object()
                .and_then(|value| value.get("ref"))
                .and_then(Value::as_str)
                .ok_or_else(|| err(source, format!("{what}: `{op}` collection ref missing")))?;
            let aggregate_id = scope
                .aggregate
                .as_deref()
                .ok_or_else(|| err(source, format!("{what}: `{op}` requires an aggregate target")))?;
            let member_entity = collection_member_entity(snapshot, aggregate_id, collection)
                .ok_or_else(|| {
                    err(
                        source,
                        format!("{what}: collection `{collection}` member entity is unresolved"),
                    )
                })?;
            let Some(field) = obj.get("field").and_then(Value::as_object) else {
                return Err(err(source, format!("{what}: `{op}` requires `field`")));
            };
            if field.get("op").and_then(Value::as_str) != Some("field") {
                return Err(err(
                    source,
                    format!("{what}: `{op}` field must be a `field` expression"),
                ));
            }
            let reference = field
                .get("ref")
                .and_then(Value::as_str)
                .ok_or_else(|| err(source, format!("{what}: `{op}` field ref missing")))?;
            let member_scope = ExprScope::entity(&member_entity);
            let field_ty =
                lookup_field_type(snapshot, &member_scope, reference, source, what)?;
            match op {
                "sum" | "avg" => {
                    if !matches!(field_ty, ExprType::Numeric | ExprType::Unknown) {
                        return Err(err(
                            source,
                            format!(
                                "{what}: `{op}` expects a numeric member field, got {}",
                                field_ty.label()
                            ),
                        ));
                    }
                    Ok(ExprType::Numeric)
                }
                "min" | "max" => match field_ty {
                    ExprType::Numeric | ExprType::Text | ExprType::Unknown => Ok(field_ty),
                    other => Err(err(
                        source,
                        format!(
                            "{what}: `{op}` expects a numeric or text member field, got {}",
                            other.label()
                        ),
                    )),
                },
                "count_distinct" => {
                    if field_ty == ExprType::Collection {
                        return Err(err(
                            source,
                            format!("{what}: `count_distinct` cannot aggregate a collection"),
                        ));
                    }
                    Ok(ExprType::Numeric)
                }
                _ => unreachable!(),
            }
        }
        "add" | "sub" | "mul" | "div" | "mod" => {
            let args = require_args(obj, source, what, op)?;
            for arg in args {
                let ty = validate_against_scope(arg, scope, snapshot, source, what)?;
                if !matches!(ty, ExprType::Numeric | ExprType::Unknown) {
                    return Err(err(
                        source,
                        format!(
                            "{what}: arithmetic op `{op}` expects numeric operands, got {}",
                            ty.label()
                        ),
                    ));
                }
            }
            Ok(ExprType::Numeric)
        }
        "concat" => {
            let args = require_args(obj, source, what, op)?;
            for arg in args {
                let ty = validate_against_scope(arg, scope, snapshot, source, what)?;
                if matches!(ty, ExprType::Bool | ExprType::Collection) {
                    return Err(err(
                        source,
                        format!("{what}: concat expects scalar text/other operands, got {}", ty.label()),
                    ));
                }
            }
            Ok(ExprType::Text)
        }
        "upper" | "lower" => {
            let args = require_args(obj, source, what, op)?;
            let ty = validate_against_scope(&args[0], scope, snapshot, source, what)?;
            if matches!(ty, ExprType::Bool | ExprType::Collection) {
                return Err(err(
                    source,
                    format!("{what}: `{op}` expects a scalar operand, got {}", ty.label()),
                ));
            }
            Ok(ExprType::Text)
        }
        "abs" => {
            let args = require_args(obj, source, what, op)?;
            let ty = validate_against_scope(&args[0], scope, snapshot, source, what)?;
            if !matches!(ty, ExprType::Numeric | ExprType::Unknown) {
                return Err(err(
                    source,
                    format!("{what}: `abs` expects a numeric operand, got {}", ty.label()),
                ));
            }
            Ok(ExprType::Numeric)
        }
        "eq" | "ne" | "lt" | "le" | "gt" | "ge" => {
            let args = require_args(obj, source, what, op)?;
            for arg in args {
                let ty = validate_against_scope(arg, scope, snapshot, source, what)?;
                if matches!(ty, ExprType::Collection) {
                    return Err(err(
                        source,
                        format!("{what}: comparison op `{op}` cannot compare collections"),
                    ));
                }
            }
            Ok(ExprType::Bool)
        }
        "and" | "or" => {
            let args = require_args(obj, source, what, op)?;
            for arg in args {
                let ty = validate_against_scope(arg, scope, snapshot, source, what)?;
                if ty != ExprType::Bool {
                    return Err(err(
                        source,
                        format!(
                            "{what}: logical op `{op}` expects boolean operands, got {}",
                            ty.label()
                        ),
                    ));
                }
            }
            Ok(ExprType::Bool)
        }
        "not" => {
            let args = require_args(obj, source, what, op)?;
            let ty = validate_against_scope(&args[0], scope, snapshot, source, what)?;
            if ty != ExprType::Bool {
                return Err(err(
                    source,
                    format!("{what}: `not` expects a boolean operand, got {}", ty.label()),
                ));
            }
            Ok(ExprType::Bool)
        }
        "coalesce" => {
            let args = require_args(obj, source, what, op)?;
            let mut result = ExprType::Unknown;
            for arg in args {
                let ty = validate_against_scope(arg, scope, snapshot, source, what)?;
                if ty == ExprType::Collection {
                    return Err(err(
                        source,
                        format!("{what}: `coalesce` cannot take a collection operand"),
                    ));
                }
                if ty == ExprType::Unknown {
                    continue;
                }
                if result == ExprType::Unknown {
                    result = ty;
                } else if result != ty {
                    return Err(err(
                        source,
                        format!(
                            "{what}: `coalesce` operands have incompatible types {} and {}",
                            result.label(),
                            ty.label()
                        ),
                    ));
                }
            }
            Ok(result)
        }
        "member" => {
            let final_type =
                resolve_member_expression_type_name(obj, scope, snapshot, source, what)?;
            if struct_type_def(snapshot, &final_type).is_some() {
                return Err(err(
                    source,
                    format!(
                        "{what}: `member` expression resolves to composite Type `{final_type}`; select a scalar member"
                    ),
                ));
            }
            Ok(classify_type_name(&final_type))
        }
        "json_get" => {
            let args = require_args(obj, source, what, op)?;
            let document_ty = validate_against_scope(&args[0], scope, snapshot, source, what)?;
            if document_ty == ExprType::Collection {
                return Err(err(
                    source,
                    format!("{what}: `json_get` cannot take a collection document"),
                ));
            }
            let path = args[1]
                .as_object()
                .and_then(|path_obj| path_obj.get("value"))
                .and_then(Value::as_str)
                .ok_or_else(|| {
                    err(
                        source,
                        format!("{what}: `json_get` path must be a literal string expression"),
                    )
                })?;
            validate_json_path(path).map_err(|message| err(source, format!("{what}: {message}")))?;
            Ok(ExprType::Unknown)
        }
        "cast" => {
            let args = require_args(obj, source, what, op)?;
            let input_ty = validate_against_scope(&args[0], scope, snapshot, source, what)?;
            if input_ty == ExprType::Collection {
                return Err(err(source, format!("{what}: `cast` cannot take a collection operand")));
            }
            let target = require_str(obj, "type", source, what, op)?;
            Ok(classify_type_name(target))
        }
        other => Err(err(
            source,
            format!("{what}: unsupported semantic expression op `{other}`"),
        )),
    }
}

fn check_assignable(
    source: &str,
    what: &str,
    expected: ExprType,
    actual: ExprType,
) -> SemanticResult<()> {
    let ok = match expected {
        ExprType::Bool => actual == ExprType::Bool,
        ExprType::Numeric => matches!(actual, ExprType::Numeric | ExprType::Unknown),
        ExprType::Text => matches!(actual, ExprType::Text | ExprType::Unknown),
        ExprType::Other => !matches!(actual, ExprType::Bool | ExprType::Collection),
        ExprType::Unknown => actual != ExprType::Collection,
        ExprType::Collection => actual == ExprType::Collection,
    };
    if !ok {
        return Err(err(
            source,
            format!(
                "{what}: expression type {} is not assignable to {}",
                actual.label(),
                expected.label()
            ),
        ));
    }
    Ok(())
}

fn collect_field_refs(value: &Value, out: &mut Vec<String>) {
    let Some(obj) = value.as_object() else {
        return;
    };
    if obj.get("op").and_then(Value::as_str) == Some("field") {
        if let Some(Value::String(reference)) = obj.get("ref") {
            out.push(reference.clone());
        }
    }
    if let Some(Value::Array(args)) = obj.get("args") {
        for arg in args {
            collect_field_refs(arg, out);
        }
    }
    if let Some(input) = obj.get("input") {
        collect_field_refs(input, out);
    }
}

fn check_cycle_graph(
    graph: &BTreeMap<String, Vec<String>>,
    source: &str,
    what: &str,
) -> SemanticResult<()> {
    fn visit(
        node: &str,
        graph: &BTreeMap<String, Vec<String>>,
        state: &mut BTreeMap<String, u8>,
        stack: &mut Vec<String>,
        source: &str,
        what: &str,
    ) -> SemanticResult<()> {
        match state.get(node).copied().unwrap_or(0) {
            1 => {
                let closing = node.to_string();
                let cycle = stack
                    .iter()
                    .skip_while(|item| item.as_str() != node)
                    .chain(std::iter::once(&closing))
                    .cloned()
                    .collect::<Vec<_>>()
                    .join(" -> ");
                return Err(err(
                    source,
                    format!("{what}: cyclic derived/expression reference: {cycle}"),
                ));
            }
            2 => return Ok(()),
            _ => {}
        }
        state.insert(node.to_string(), 1);
        stack.push(node.to_string());
        if let Some(edges) = graph.get(node) {
            for edge in edges {
                if graph.contains_key(edge) {
                    visit(edge, graph, state, stack, source, what)?;
                }
            }
        }
        stack.pop();
        state.insert(node.to_string(), 2);
        Ok(())
    }

    let mut state = BTreeMap::new();
    for node in graph.keys() {
        let mut stack = Vec::new();
        visit(node, graph, &mut state, &mut stack, source, what)?;
    }
    Ok(())
}

fn field_node_key(field: &SemanticFieldDef, entity_id: &str) -> String {
    if let Some(extension_id) = &field.extension_id {
        format!("extension:{extension_id}#{}", field.id)
    } else {
        format!("entity:{entity_id}#{}", field.id)
    }
}

fn entity_graph_for_binding(
    snapshot: &SemanticCatalogSnapshot,
    entity_id: &str,
    binding: Option<&BindingDef>,
) -> BTreeMap<String, Vec<String>> {
    let fields = snapshot.entity_fields(entity_id);
    let mut key_by_field_id: BTreeMap<String, String> = BTreeMap::new();
    for (field, _) in &fields {
        key_by_field_id.insert(field.id.clone(), field_node_key(field, entity_id));
    }
    let mut graph = BTreeMap::new();
    for (field, _) in &fields {
        let expr = if field.derived.is_some() {
            field.derived.as_ref()
        } else {
            binding
                .and_then(|binding| binding.fields.get(&field.id))
                .and_then(|mapping| mapping.expr.as_ref())
        };
        let Some(expr) = expr else {
            continue;
        };
        let mut refs = Vec::new();
        collect_field_refs(expr.value(), &mut refs);
        let mut edges = Vec::new();
        for reference in refs {
            let Ok((kind, owner, field_name)) = parse_field_ref(&reference, "<expr>", "expression")
            else {
                continue;
            };
            let target_key = match kind {
                "entity" if owner == entity_id => fields
                    .iter()
                    .find(|(candidate, _)| {
                        candidate
                            .names()
                            .any(|name| name.eq_ignore_ascii_case(field_name))
                    })
                    .map(|(candidate, _)| field_node_key(candidate, entity_id)),
                "extension" => snapshot.extensions.get(owner).and_then(|extension| {
                    if extension.target != format!("entity:{entity_id}") {
                        return None;
                    }
                    extension
                        .fields
                        .iter()
                        .find(|candidate| {
                            candidate
                                .names()
                                .any(|name| name.eq_ignore_ascii_case(field_name))
                        })
                        .map(|candidate| format!("extension:{owner}#{}", candidate.id))
                }),
                _ => None,
            };
            if let Some(target) = target_key {
                if key_by_field_id.values().any(|key| key == &target) {
                    edges.push(target);
                }
            }
        }
        graph.insert(field_node_key(field, entity_id), edges);
    }
    graph
}

fn view_graph(snapshot: &SemanticCatalogSnapshot, view_id: &str) -> BTreeMap<String, Vec<String>> {
    let Some(view) = snapshot.views.get(view_id) else {
        return BTreeMap::new();
    };
    let mut nodes: Vec<(String, &SemanticFieldDef)> = Vec::new();
    let mut key_by_name: BTreeMap<String, String> = BTreeMap::new();
    for field in &view.fields {
        let key = format!("view:{view_id}#{}", field.id);
        for name in field.names() {
            key_by_name.insert(name.to_ascii_lowercase(), key.clone());
        }
        nodes.push((key, field));
    }
    for extension in snapshot.extensions.values() {
        if extension.target != format!("view:{view_id}") {
            continue;
        }
        for field in &extension.fields {
            let key = format!("extension:{}#{}", extension.id, field.id);
            for name in field.names() {
                key_by_name.insert(name.to_ascii_lowercase(), key.clone());
            }
            nodes.push((key, field));
        }
    }
    let mut graph = BTreeMap::new();
    for (key, field) in nodes {
        let Some(expr) = field.derived.as_ref() else {
            continue;
        };
        let mut refs = Vec::new();
        collect_field_refs(expr.value(), &mut refs);
        let mut edges = Vec::new();
        for reference in refs {
            let Ok((kind, owner, field_name)) = parse_field_ref(&reference, "<expr>", "expression")
            else {
                continue;
            };
            let target = if kind == "view" && owner == view_id {
                key_by_name.get(&field_name.to_ascii_lowercase()).cloned()
            } else if kind == "extension" {
                snapshot.extensions.get(owner).and_then(|extension| {
                    if extension.target != format!("view:{view_id}") {
                        return None;
                    }
                    extension
                        .fields
                        .iter()
                        .find(|candidate| {
                            candidate
                                .names()
                                .any(|name| name.eq_ignore_ascii_case(field_name))
                        })
                        .map(|candidate| format!("extension:{owner}#{}", candidate.id))
                })
            } else {
                None
            };
            if let Some(target) = target {
                edges.push(target);
            }
        }
        graph.insert(key, edges);
    }
    graph
}

fn source_for<'a>(
    sources: &'a BTreeMap<String, String>,
    key: &str,
) -> &'a str {
    sources.get(key).map(String::as_str).unwrap_or("<semantic>")
}

fn validate_field_expression(
    snapshot: &SemanticCatalogSnapshot,
    scope: &ExprScope,
    field: &SemanticFieldDef,
    expr: &SemanticExpr,
    source: &str,
    what: &str,
    allow_collection: bool,
) -> SemanticResult<()> {
    // Structural validation is repeated for consumers constructing IR directly
    // from non-YAML sources; CLI/YAML paths already passed compile-time checks.
    validate_expr(expr.value(), source, what, allow_collection)?;
    let actual = validate_against_scope(expr.value(), scope, snapshot, source, what)?;
    if actual == ExprType::Collection {
        return Err(err(
            source,
            format!("{what}: collection expression cannot be a field value"),
        ));
    }
    check_assignable(source, what, classify_field(field), actual)
}

/// Validate all expression references/types and detect derived/binding cycles.
pub(crate) fn validate_catalog_expressions(
    snapshot: &SemanticCatalogSnapshot,
    sources: &BTreeMap<String, String>,
) -> SemanticResult<()> {
    for (entity_id, entity) in &snapshot.entities {
        let source = source_for(sources, &format!("entity:{entity_id}"));
        let scope = ExprScope::entity(entity_id);
        for field in &entity.fields {
            let what = format!("entity `{entity_id}` field `{}`", field.id);
            if let Some(expr) = &field.default {
                let actual = {
                    validate_expr(expr.value(), source, &format!("{what} default"), false)?;
                    validate_against_scope(expr.value(), &scope, snapshot, source, &format!("{what} default"))?
                };
                check_assignable(source, &format!("{what} default"), classify_field(field), actual)?;
            }
            if let Some(expr) = &field.derived {
                validate_field_expression(
                    snapshot,
                    &scope,
                    field,
                    expr,
                    source,
                    &format!("{what} derived"),
                    false,
                )?;
            }
        }
    }

    for (extension_id, extension) in &snapshot.extensions {
        let source = source_for(sources, &format!("extension:{extension_id}"));
        let scope = extension_scope(snapshot, extension_id)?;
        let allow_collection = extension.target.starts_with("view:");
        for field in &extension.fields {
            let what = format!("extension `{extension_id}` field `{}`", field.id);
            if let Some(expr) = &field.default {
                validate_expr(expr.value(), source, &format!("{what} default"), allow_collection)?;
            }
            if let Some(expr) = &field.derived {
                validate_field_expression(
                    snapshot,
                    &scope,
                    field,
                    expr,
                    source,
                    &format!("{what} derived"),
                    allow_collection,
                )?;
            }
        }
    }

    for (view_id, view) in &snapshot.views {
        let source = source_for(sources, &format!("view:{view_id}"));
        let scope = view_scope(snapshot, view_id)?;
        for field in &view.fields {
            let what = format!("view `{view_id}` field `{}`", field.id);
            if let Some(expr) = &field.derived {
                validate_field_expression(
                    snapshot,
                    &scope,
                    field,
                    expr,
                    source,
                    &format!("{what} derived"),
                    true,
                )?;
            }
        }
    }

    for (binding_id, binding) in &snapshot.bindings {
        let source = source_for(sources, &format!("binding:{binding_id}"));
        let Some(entity_id) = binding.target.strip_prefix("entity:") else {
            continue;
        };
        let scope = ExprScope::entity(entity_id);
        let fields: BTreeMap<String, &SemanticFieldDef> = snapshot
            .entity_fields(entity_id)
            .into_iter()
            .map(|(field, _)| (field.id.clone(), field))
            .collect();
        for (field_id, mapping) in &binding.fields {
            if let Some(expr) = &mapping.expr {
                let field = fields.get(field_id).ok_or_else(|| {
                    SemanticError::new(
                        "semantic_expr",
                        format!("binding `{binding_id}` maps unknown field `{field_id}`"),
                    )
                })?;
                validate_field_expression(
                    snapshot,
                    &scope,
                    field,
                    expr,
                    source,
                    &format!("binding `{binding_id}` field `{field_id}` expr"),
                    false,
                )?;
            }
        }
    }

    for (policy_id, policy) in &snapshot.policies {
        let source = source_for(sources, &format!("policy:{policy_id}"));
        let scope = policy_scope(snapshot, policy)?;
        if let Some(condition) = &policy.condition {
            let what = format!("policy `{policy_id}` condition");
            validate_expr(condition.value(), source, &what, false)?;
            let actual = validate_against_scope(condition.value(), &scope, snapshot, source, &what)?;
            if actual != ExprType::Bool {
                return Err(err(
                    source,
                    format!("{what}: condition must be boolean, got {}", actual.label()),
                ));
            }
        }
    }

    for (rule_id, rule) in &snapshot.rules {
        let source = source_for(sources, &format!("rule:{rule_id}"));
        let scope = target_scope(snapshot, &rule.target)?;
        if let Some(when) = &rule.when {
            let what = format!("rule `{rule_id}` when");
            validate_expr(when.value(), source, &what, false)?;
            let actual = validate_against_scope(when.value(), &scope, snapshot, source, &what)?;
            if actual != ExprType::Bool {
                return Err(err(
                    source,
                    format!("{what}: condition must be boolean, got {}", actual.label()),
                ));
            }
        }
        let what = format!("rule `{rule_id}` condition");
        validate_expr(rule.condition.value(), source, &what, false)?;
        let actual = validate_against_scope(rule.condition.value(), &scope, snapshot, source, &what)?;
        if actual != ExprType::Bool {
            return Err(err(
                source,
                format!("{what}: condition must be boolean, got {}", actual.label()),
            ));
        }
    }

    for (entity_id, entity) in &snapshot.entities {
        let source = source_for(sources, &format!("entity:{entity_id}"));
        let scope = target_scope(snapshot, &format!("entity:{entity_id}"))?;
        for constraint in &entity.constraints {
            let what = format!(
                "entity `{entity_id}` cross-field constraint `{}` condition",
                constraint.id
            );
            validate_expr(constraint.condition.value(), source, &what, false)?;
            let actual = validate_against_scope(
                constraint.condition.value(),
                &scope,
                snapshot,
                source,
                &what,
            )?;
            if actual != ExprType::Bool {
                return Err(err(
                    source,
                    format!("{what}: condition must be boolean, got {}", actual.label()),
                ));
            }
        }
    }

    for (action_id, action) in &snapshot.actions {
        let source = source_for(sources, &format!("action:{action_id}"));
        let scope = target_scope(snapshot, &action.target)?;
        if let Some(when) = &action.when {
            let what = format!("action `{action_id}` when");
            validate_expr(when.value(), source, &what, false)?;
            let actual = validate_against_scope(when.value(), &scope, snapshot, source, &what)?;
            if actual != ExprType::Bool {
                return Err(err(
                    source,
                    format!("{what}: condition must be boolean, got {}", actual.label()),
                ));
            }
        }
        match &action.effect {
            dendro_aef::semantic::ActionEffect::Reject { .. } => {}
            dendro_aef::semantic::ActionEffect::SetField { field, value } => {
                let what = format!("action `{action_id}` set_field `{field}`");
                let field_def = action_field_def(snapshot, &scope, field, source, &what)?;
                validate_expr(value.value(), source, &what, false)?;
                let actual = validate_against_scope(value.value(), &scope, snapshot, source, &what)?;
                check_assignable(source, &what, classify_field(field_def), actual)?;
            }
            dendro_aef::semantic::ActionEffect::EmitEvent { event, payload } => {
                for (key, expr) in payload {
                    let what = format!("action `{action_id}` emit_event `{event}` payload `{key}`");
                    validate_expr(expr.value(), source, &what, false)?;
                    let _ = validate_against_scope(expr.value(), &scope, snapshot, source, &what)?;
                }
            }
            dendro_aef::semantic::ActionEffect::InvokeHandler { handler, input } => {
                for (key, expr) in input {
                    let what = format!(
                        "action `{action_id}` invoke_handler `{handler}` input `{key}`"
                    );
                    validate_expr(expr.value(), source, &what, false)?;
                    let _ = validate_against_scope(expr.value(), &scope, snapshot, source, &what)?;
                }
            }
        }
    }

    for (machine_id, machine) in &snapshot.state_machines {
        let source = source_for(sources, &format!("state_machine:{machine_id}"));
        let scope = target_scope(snapshot, &machine.target)?;
        for transition in &machine.transitions {
            if let Some(guard) = &transition.guard {
                let what = format!(
                    "state machine `{machine_id}` transition `{}` guard",
                    transition.id
                );
                validate_expr(guard.value(), source, &what, false)?;
                let actual = validate_against_scope(guard.value(), &scope, snapshot, source, &what)?;
                if actual != ExprType::Bool {
                    return Err(err(
                        source,
                        format!("{what}: condition must be boolean, got {}", actual.label()),
                    ));
                }
            }
        }
    }

    // Entity derived/binding cycles: one graph per binding plus derived-only
    // entities; view cycles cover view fields and view extensions.
    for (entity_id, _) in &snapshot.entities {
        let bindings: Vec<&BindingDef> = snapshot
            .bindings
            .values()
            .filter(|binding| binding.target == format!("entity:{entity_id}"))
            .collect();
        if bindings.is_empty() {
            let source = source_for(sources, &format!("entity:{entity_id}"));
            let graph = entity_graph_for_binding(snapshot, entity_id, None);
            check_cycle_graph(&graph, source, &format!("entity `{entity_id}`"))?;
        } else {
            for binding in bindings {
                let source = source_for(sources, &format!("binding:{}", binding.id));
                let graph = entity_graph_for_binding(snapshot, entity_id, Some(binding));
                check_cycle_graph(
                    &graph,
                    source,
                    &format!("binding `{}` for entity `{entity_id}`", binding.id),
                )?;
            }
        }
    }
    for view_id in snapshot.views.keys() {
        let source = source_for(sources, &format!("view:{view_id}"));
        let graph = view_graph(snapshot, view_id);
        check_cycle_graph(&graph, source, &format!("view `{view_id}`"))?;
    }
    Ok(())
}
