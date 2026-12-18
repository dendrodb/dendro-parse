//! Explicit semantic snapshot migration/upcast executor.
//!
//! Breaking snapshot changes are never applied implicitly.  Callers must
//! supply one explicit [`MigrationAction`] for every breaking step in the
//! computed [`crate::compat::MigrationPlan`], optionally transform records in
//! the reference record shape, and retain the resulting
//! [`MigrationExecutionReceipt`] to authorize activation of the candidate
//! snapshot through the explicit `*_with_migration` APIs.

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};

use dendro_aef::semantic::{SemanticCatalogSnapshot, SemanticExpr};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value as Json};
use sha2::{Digest, Sha256};

use crate::compat::{build_migration_plan, MigrationStep};
use crate::error::{SemanticError, SemanticResult};

fn migration_err(code: &'static str, message: impl Into<String>) -> SemanticError {
    SemanticError::new(code, message)
}

fn bare_entity_id(reference: &str) -> &str {
    reference.strip_prefix("entity:").unwrap_or(reference)
}

/// Explicit action kind matching `MigrationStep.kind`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MigrationActionKind {
    UpcastField,
    BackfillField,
    BackfillNullValues,
    RecomputeField,
    RetireOrAliasField,
    EstablishVersionBaseline,
    RebindPhysicalPlan,
    ReviewPolicyMigration,
    ReviewConstraintOrSecurity,
    UpcastType,
    MigrateSemanticObject,
    RetireSemanticObject,
    ManualMigration,
}

impl MigrationActionKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            MigrationActionKind::UpcastField => "upcast_field",
            MigrationActionKind::BackfillField => "backfill_field",
            MigrationActionKind::BackfillNullValues => "backfill_null_values",
            MigrationActionKind::RecomputeField => "recompute_field",
            MigrationActionKind::RetireOrAliasField => "retire_or_alias_field",
            MigrationActionKind::EstablishVersionBaseline => "establish_version_baseline",
            MigrationActionKind::RebindPhysicalPlan => "rebind_physical_plan",
            MigrationActionKind::ReviewPolicyMigration => "review_policy_migration",
            MigrationActionKind::ReviewConstraintOrSecurity => "review_constraint_or_security",
            MigrationActionKind::UpcastType => "upcast_type",
            MigrationActionKind::MigrateSemanticObject => "migrate_semantic_object",
            MigrationActionKind::RetireSemanticObject => "retire_semantic_object",
            MigrationActionKind::ManualMigration => "manual_migration",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        Some(match value {
            "upcast_field" => MigrationActionKind::UpcastField,
            "backfill_field" => MigrationActionKind::BackfillField,
            "backfill_null_values" => MigrationActionKind::BackfillNullValues,
            "recompute_field" => MigrationActionKind::RecomputeField,
            "retire_or_alias_field" => MigrationActionKind::RetireOrAliasField,
            "establish_version_baseline" => MigrationActionKind::EstablishVersionBaseline,
            "rebind_physical_plan" => MigrationActionKind::RebindPhysicalPlan,
            "review_policy_migration" => MigrationActionKind::ReviewPolicyMigration,
            "review_constraint_or_security" => MigrationActionKind::ReviewConstraintOrSecurity,
            "upcast_type" => MigrationActionKind::UpcastType,
            "migrate_semantic_object" => MigrationActionKind::MigrateSemanticObject,
            "retire_semantic_object" => MigrationActionKind::RetireSemanticObject,
            "manual_migration" => MigrationActionKind::ManualMigration,
            _ => return None,
        })
    }
}

fn kind_requires_expression(kind: MigrationActionKind) -> bool {
    matches!(
        kind,
        MigrationActionKind::UpcastField
            | MigrationActionKind::BackfillField
            | MigrationActionKind::BackfillNullValues
            | MigrationActionKind::RecomputeField
            | MigrationActionKind::UpcastType
    )
}

fn kind_takes_field_target(kind: MigrationActionKind) -> bool {
    matches!(
        kind,
        MigrationActionKind::UpcastField
            | MigrationActionKind::BackfillField
            | MigrationActionKind::BackfillNullValues
            | MigrationActionKind::RecomputeField
            | MigrationActionKind::RetireOrAliasField
    )
}

/// One explicit migration/upcast action corresponding to a breaking plan step.
///
/// The action is matched to a plan step by `(object, code)` and must declare
/// the same `kind`.  `expression` is a structured `SemanticExpr` (never raw
/// SQL) required for upcast/backfill/recompute steps; it is evaluated against
/// each matching record's working field map.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MigrationAction {
    pub kind: MigrationActionKind,
    pub object: String,
    pub code: String,
    #[serde(default)]
    pub target_field: Option<String>,
    #[serde(default)]
    pub expression: Option<SemanticExpr>,
    #[serde(default)]
    pub snapshot_id: Option<String>,
    #[serde(default)]
    pub note: Option<String>,
}

/// One semantic record supplied to the migration executor.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MigrationRecord {
    /// Entity id, with or without the `entity:` prefix.
    pub entity: String,
    pub record_key: String,
    /// Optional record version carrier (`pinned` record snapshot binding).
    #[serde(default)]
    pub snapshot_id: Option<String>,
    /// Field id -> value map in the previous snapshot shape.
    #[serde(default)]
    pub fields: BTreeMap<String, Json>,
}

/// One covered plan step recorded in a migration execution receipt.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MigrationReceiptStep {
    pub kind: String,
    pub object: String,
    pub code: String,
    pub requires_upcast: bool,
    pub affected_records: usize,
}

/// Explicit proof that every breaking step was covered by an explicit action
/// and (when applicable) that records were transformed deterministically.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MigrationExecutionReceipt {
    pub previous_snapshot_id: String,
    pub next_snapshot_id: String,
    pub previous_content_hash: String,
    pub next_content_hash: String,
    pub compatible: bool,
    pub steps: Vec<MigrationReceiptStep>,
    pub record_count: usize,
    pub transformed_record_count: usize,
    pub output_digest: String,
}

/// Result of an explicit migration/upcast execution.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MigrationOutcome {
    pub records: Vec<MigrationRecord>,
    pub receipt: MigrationExecutionReceipt,
}

fn field_id_from_object(object: &str) -> SemanticResult<String> {
    let Some((_, field)) = object.rsplit_once('#') else {
        return Err(migration_err(
            "semantic_migration",
            format!("migration object `{object}` does not identify a `#field`"),
        ));
    };
    if field.trim().is_empty() {
        return Err(migration_err(
            "semantic_migration",
            format!("migration object `{object}` has an empty field id"),
        ));
    }
    Ok(field.to_string())
}

fn owner_entity_from_snapshot(
    snapshot: &SemanticCatalogSnapshot,
    owner: &str,
) -> SemanticResult<Option<String>> {
    let Some((kind, id)) = owner.split_once(':') else {
        return Err(migration_err(
            "semantic_migration",
            format!("migration owner `{owner}` must use `<kind>:<id>`"),
        ));
    };
    match kind {
        "entity" => {
            if snapshot.entities.contains_key(id) {
                Ok(Some(id.to_string()))
            } else {
                Ok(None)
            }
        }
        "extension" => {
            let Some(extension) = snapshot.extensions.get(id) else {
                return Ok(None);
            };
            let Some((target_kind, target_id)) = extension.target.split_once(':') else {
                return Err(migration_err(
                    "semantic_migration",
                    format!(
                        "extension `{id}` target `{}` must use `<kind>:<id>`",
                        extension.target
                    ),
                ));
            };
            match target_kind {
                "entity" => Ok(snapshot
                    .entities
                    .contains_key(target_id)
                    .then(|| target_id.to_string())),
                "aggregate" => {
                    let Some(aggregate) = snapshot.aggregate(target_id) else {
                        return Ok(None);
                    };
                    let root = bare_entity_id(&aggregate.root).to_string();
                    Ok(snapshot.entities.contains_key(&root).then_some(root))
                }
                "view" | "type" | "package" | "extension" => Ok(None),
                other => Err(migration_err(
                    "semantic_migration",
                    format!(
                        "extension `{id}` target kind `{other}` cannot carry stored record data"
                    ),
                )),
            }
        }
        "aggregate" => {
            let Some(aggregate) = snapshot.aggregate(id) else {
                return Ok(None);
            };
            let root = bare_entity_id(&aggregate.root).to_string();
            Ok(snapshot.entities.contains_key(&root).then_some(root))
        }
        "view" | "type" | "binding" | "policy" | "package" | "extension_table" | "rule"
        | "action" | "snapshot" => Ok(None),
        other => Err(migration_err(
            "semantic_migration",
            format!("migration object owner kind `{other}` is unsupported"),
        )),
    }
}

fn resolve_owner_entity(
    previous: &SemanticCatalogSnapshot,
    next: &SemanticCatalogSnapshot,
    object: &str,
) -> SemanticResult<Option<String>> {
    let owner = object.split('#').next().unwrap_or(object);
    if let Some(entity) = owner_entity_from_snapshot(next, owner)? {
        return Ok(Some(entity));
    }
    owner_entity_from_snapshot(previous, owner)
}

fn validate_expr_value(value: &Json, depth: usize) -> SemanticResult<()> {
    if depth > 32 {
        return Err(migration_err(
            "semantic_migration_expr",
            "migration expression exceeds maximum nesting depth",
        ));
    }
    let Some(obj) = value.as_object() else {
        return Err(migration_err(
            "semantic_migration_expr",
            "migration expression node must be an object",
        ));
    };
    let op = obj
        .get("op")
        .and_then(Json::as_str)
        .filter(|op| !op.trim().is_empty())
        .ok_or_else(|| {
            migration_err(
                "semantic_migration_expr",
                "migration expression node requires non-empty `op`",
            )
        })?;
    match op {
        "literal" => Ok(()),
        "field" => {
            let reference = obj.get("ref").and_then(Json::as_str).unwrap_or("");
            if reference.trim().is_empty() {
                return Err(migration_err(
                    "semantic_migration_expr",
                    "field expression requires non-empty `ref`",
                ));
            }
            Ok(())
        }
        "add" | "sub" | "mul" | "div" | "mod" | "concat" | "eq" | "ne" | "lt" | "le" | "gt"
        | "ge" => {
            let args = expr_args(obj, op)?;
            if args.len() != 2 {
                return Err(migration_err(
                    "semantic_migration_expr",
                    format!("migration expression `{op}` expects exactly 2 args"),
                ));
            }
            validate_expr_value(&args[0], depth + 1)?;
            validate_expr_value(&args[1], depth + 1)
        }
        "and" | "or" => {
            let args = expr_args(obj, op)?;
            if args.is_empty() {
                return Err(migration_err(
                    "semantic_migration_expr",
                    format!("migration expression `{op}` requires at least one arg"),
                ));
            }
            for arg in args {
                validate_expr_value(arg, depth + 1)?;
            }
            Ok(())
        }
        "not" | "upper" | "lower" | "abs" => {
            let args = expr_args(obj, op)?;
            if args.len() != 1 {
                return Err(migration_err(
                    "semantic_migration_expr",
                    format!("migration expression `{op}` expects exactly 1 arg"),
                ));
            }
            validate_expr_value(&args[0], depth + 1)
        }
        "coalesce" => {
            let args = expr_args(obj, op)?;
            if args.is_empty() {
                return Err(migration_err(
                    "semantic_migration_expr",
                    "migration expression `coalesce` requires at least one arg",
                ));
            }
            for arg in args {
                validate_expr_value(arg, depth + 1)?;
            }
            Ok(())
        }
        "cast" => {
            let args = expr_args(obj, op)?;
            if args.len() != 1 {
                return Err(migration_err(
                    "semantic_migration_expr",
                    "migration expression `cast` expects exactly 1 arg",
                ));
            }
            let target = obj.get("type").and_then(Json::as_str).unwrap_or("");
            if target.trim().is_empty() {
                return Err(migration_err(
                    "semantic_migration_expr",
                    "migration expression `cast` requires `type`",
                ));
            }
            validate_expr_value(&args[0], depth + 1)
        }
        other => Err(migration_err(
            "semantic_migration_expr",
            format!("unsupported migration expression op `{other}`"),
        )),
    }
}

fn validate_expression(expr: &SemanticExpr) -> SemanticResult<()> {
    validate_expr_value(expr.value(), 0)
}

fn expr_args<'a>(obj: &'a Map<String, Json>, op: &str) -> SemanticResult<&'a [Json]> {
    obj.get("args")
        .and_then(Json::as_array)
        .map(Vec::as_slice)
        .ok_or_else(|| {
            migration_err(
                "semantic_migration_expr",
                format!("migration expression `{op}` requires `args` array"),
            )
        })
}

fn json_equal(left: &Json, right: &Json) -> bool {
    match (left, right) {
        (Json::Number(a), Json::Number(b)) => a.as_f64() == b.as_f64(),
        _ => left == right,
    }
}

fn json_compare(left: &Json, right: &Json) -> Option<Ordering> {
    match (left, right) {
        (Json::Number(a), Json::Number(b)) => a.as_f64()?.partial_cmp(&b.as_f64()?),
        (Json::String(a), Json::String(b)) => Some(a.cmp(b)),
        (Json::Bool(a), Json::Bool(b)) => Some(a.cmp(b)),
        _ => None,
    }
}

fn numeric(value: &Json) -> Option<f64> {
    value.as_f64()
}

fn numeric_result(value: f64, integral: bool) -> SemanticResult<Json> {
    if !value.is_finite() {
        return Err(migration_err(
            "semantic_migration_expr",
            "migration arithmetic produced a non-finite number",
        ));
    }
    if integral {
        if value < i64::MIN as f64 || value > i64::MAX as f64 {
            return Err(migration_err(
                "semantic_migration_expr",
                "migration arithmetic result is out of integer range",
            ));
        }
        Ok(Json::Number(serde_json::Number::from(value as i64)))
    } else {
        serde_json::Number::from_f64(value)
            .map(Json::Number)
            .ok_or_else(|| {
                migration_err(
                    "semantic_migration_expr",
                    "migration arithmetic produced a non-finite number",
                )
            })
    }
}

fn json_to_text(value: &Json) -> SemanticResult<String> {
    match value {
        Json::String(text) => Ok(text.clone()),
        Json::Number(number) => Ok(number.to_string()),
        Json::Bool(flag) => Ok(flag.to_string()),
        Json::Null => Err(migration_err(
            "semantic_migration_expr",
            "migration concat/cast cannot convert null to text",
        )),
        other => Err(migration_err(
            "semantic_migration_expr",
            format!("migration expression cannot convert {other} to text"),
        )),
    }
}

fn cast_value(value: Json, target: &str) -> SemanticResult<Json> {
    let target = target.trim().to_ascii_lowercase();
    let base = target.split('(').next().unwrap_or("").trim();
    if matches!(value, Json::Null) {
        return Ok(Json::Null);
    }
    match base {
        "string" | "text" | "varchar" | "char" => Ok(Json::String(json_to_text(&value)?)),
        "integer" | "int" | "bigint" | "smallint" => match value {
            Json::Number(number) => number
                .as_i64()
                .map(|value| Json::Number(serde_json::Number::from(value)))
                .ok_or_else(|| {
                    migration_err(
                        "semantic_migration_expr",
                        "cast to integer requires an integral number",
                    )
                }),
            Json::String(text) => text
                .trim()
                .parse::<i64>()
                .map(|number| Json::Number(serde_json::Number::from(number)))
                .map_err(|_| {
                    migration_err(
                        "semantic_migration_expr",
                        format!("cast to integer failed for `{text}`"),
                    )
                }),
            Json::Bool(flag) => Ok(Json::Number(serde_json::Number::from(if flag { 1 } else { 0 }))),
            other => Err(migration_err(
                "semantic_migration_expr",
                format!("cast to integer does not support {other}"),
            )),
        },
        "number" | "float" | "double" | "decimal" | "numeric" | "real" => match value {
            Json::Number(number) => number
                .as_f64()
                .map(|value| numeric_result(value, false))
                .transpose()?
                .ok_or_else(|| {
                    migration_err(
                        "semantic_migration_expr",
                        "numeric value cannot be converted to float",
                    )
                }),
            Json::String(text) => {
                let parsed = text.trim().parse::<f64>().map_err(|_| {
                    migration_err(
                        "semantic_migration_expr",
                        format!("cast to number failed for `{text}`"),
                    )
                })?;
                numeric_result(parsed, false)
            }
            other => Err(migration_err(
                "semantic_migration_expr",
                format!("cast to number does not support {other}"),
            )),
        },
        "bool" | "boolean" => match value {
            Json::Bool(flag) => Ok(Json::Bool(flag)),
            Json::String(text) if text.eq_ignore_ascii_case("true") => Ok(Json::Bool(true)),
            Json::String(text) if text.eq_ignore_ascii_case("false") => Ok(Json::Bool(false)),
            Json::Number(number) if number.as_i64() == Some(0) => Ok(Json::Bool(false)),
            Json::Number(number) if number.as_i64() == Some(1) => Ok(Json::Bool(true)),
            other => Err(migration_err(
                "semantic_migration_expr",
                format!("cast to boolean failed for {other}"),
            )),
        },
        other => Err(migration_err(
            "semantic_migration_expr",
            format!("unsupported migration cast target `{other}`"),
        )),
    }
}

fn resolve_field_ref(
    previous: &SemanticCatalogSnapshot,
    entity_id: &str,
    row: &BTreeMap<String, Json>,
    reference: &str,
) -> SemanticResult<Json> {
    let (owner, field_name) = match reference.split_once('#') {
        Some((owner, field)) => (Some(owner), field),
        None => (None, reference),
    };
    if let Some(owner) = owner {
        if let Some((kind, id)) = owner.split_once(':') {
            let matches = match kind {
                "entity" => id == entity_id,
                "extension" => previous
                    .extensions
                    .get(id)
                    .map(|extension| {
                        let Some((target_kind, target_id)) = extension.target.split_once(':') else {
                            return false;
                        };
                        match target_kind {
                            "entity" => target_id == entity_id,
                            "aggregate" => previous
                                .aggregate(target_id)
                                .map(|aggregate| bare_entity_id(&aggregate.root) == entity_id)
                                .unwrap_or(false),
                            _ => false,
                        }
                    })
                    .unwrap_or(false),
                _ => false,
            };
            if !matches {
                return Err(migration_err(
                    "semantic_migration_expr",
                    format!("migration field ref `{reference}` does not target `{entity_id}`"),
                ));
            }
        } else if owner != entity_id {
            return Err(migration_err(
                "semantic_migration_expr",
                format!("migration field ref `{reference}` does not target `{entity_id}`"),
            ));
        }
    }
    let key = previous
        .entity_field(entity_id, field_name)
        .map(|field| field.id.clone())
        .unwrap_or_else(|| field_name.to_string());
    Ok(row
        .get(&key)
        .or_else(|| row.get(field_name))
        .cloned()
        .unwrap_or(Json::Null))
}

fn eval_expr(
    previous: &SemanticCatalogSnapshot,
    entity_id: &str,
    row: &BTreeMap<String, Json>,
    value: &Json,
    depth: usize,
) -> SemanticResult<Json> {
    validate_expr_value(value, depth)?;
    let Some(obj) = value.as_object() else {
        unreachable!("validated expression must be an object")
    };
    let op = obj.get("op").and_then(Json::as_str).unwrap_or("");
    match op {
        "literal" => Ok(obj.get("value").cloned().unwrap_or(Json::Null)),
        "field" => {
            let reference = obj.get("ref").and_then(Json::as_str).unwrap_or("");
            resolve_field_ref(previous, entity_id, row, reference)
        }
        "add" | "sub" | "mul" | "div" | "mod" => {
            let args = expr_args(obj, op)?;
            let left = eval_expr(previous, entity_id, row, &args[0], depth + 1)?;
            let right = eval_expr(previous, entity_id, row, &args[1], depth + 1)?;
            if matches!(left, Json::Null) || matches!(right, Json::Null) {
                return Ok(Json::Null);
            }
            let (Some(a), Some(b)) = (numeric(&left), numeric(&right)) else {
                return Err(migration_err(
                    "semantic_migration_expr",
                    format!("migration op `{op}` expects numeric operands, got {left} and {right}"),
                ));
            };
            let integral = left.as_i64().is_some() && right.as_i64().is_some();
            let computed = match op {
                "add" => a + b,
                "sub" => a - b,
                "mul" => a * b,
                "div" => {
                    if b == 0.0 {
                        return Err(migration_err(
                            "semantic_migration_expr",
                            "migration division by zero",
                        ));
                    }
                    a / b
                }
                "mod" => {
                    if b == 0.0 {
                        return Err(migration_err(
                            "semantic_migration_expr",
                            "migration modulo by zero",
                        ));
                    }
                    a % b
                }
                _ => unreachable!(),
            };
            numeric_result(computed, integral && op != "div")
        }
        "concat" => {
            let args = expr_args(obj, op)?;
            let left = eval_expr(previous, entity_id, row, &args[0], depth + 1)?;
            let right = eval_expr(previous, entity_id, row, &args[1], depth + 1)?;
            if matches!(left, Json::Null) || matches!(right, Json::Null) {
                return Ok(Json::Null);
            }
            Ok(Json::String(format!(
                "{}{}",
                json_to_text(&left)?,
                json_to_text(&right)?
            )))
        }
        "eq" | "ne" | "lt" | "le" | "gt" | "ge" => {
            let args = expr_args(obj, op)?;
            let left = eval_expr(previous, entity_id, row, &args[0], depth + 1)?;
            let right = eval_expr(previous, entity_id, row, &args[1], depth + 1)?;
            let result = match op {
                "eq" => json_equal(&left, &right),
                "ne" => !json_equal(&left, &right),
                _ => {
                    let ordering = json_compare(&left, &right).ok_or_else(|| {
                        migration_err(
                            "semantic_migration_expr",
                            format!("migration op `{op}` cannot compare {left} and {right}"),
                        )
                    })?;
                    match op {
                        "lt" => ordering == Ordering::Less,
                        "le" => ordering != Ordering::Greater,
                        "gt" => ordering == Ordering::Greater,
                        "ge" => ordering != Ordering::Less,
                        _ => unreachable!(),
                    }
                }
            };
            Ok(Json::Bool(result))
        }
        "and" | "or" => {
            let args = expr_args(obj, op)?;
            let mut result = op == "and";
            for arg in args {
                let evaluated = eval_expr(previous, entity_id, row, arg, depth + 1)?;
                let Json::Bool(flag) = evaluated else {
                    return Err(migration_err(
                        "semantic_migration_expr",
                        format!("migration op `{op}` expects boolean operands, got {evaluated}"),
                    ));
                };
                if op == "and" {
                    result &= flag;
                } else {
                    result |= flag;
                }
            }
            Ok(Json::Bool(result))
        }
        "not" => {
            let args = expr_args(obj, op)?;
            let evaluated = eval_expr(previous, entity_id, row, &args[0], depth + 1)?;
            match evaluated {
                Json::Bool(flag) => Ok(Json::Bool(!flag)),
                other => Err(migration_err(
                    "semantic_migration_expr",
                    format!("migration op `not` expects boolean operand, got {other}"),
                )),
            }
        }
        "upper" | "lower" => {
            let args = expr_args(obj, op)?;
            let evaluated = eval_expr(previous, entity_id, row, &args[0], depth + 1)?;
            match evaluated {
                Json::String(text) => Ok(Json::String(if op == "upper" {
                    text.to_uppercase()
                } else {
                    text.to_lowercase()
                })),
                Json::Null => Ok(Json::Null),
                other => Err(migration_err(
                    "semantic_migration_expr",
                    format!("migration op `{op}` expects string operand, got {other}"),
                )),
            }
        }
        "abs" => {
            let args = expr_args(obj, op)?;
            let evaluated = eval_expr(previous, entity_id, row, &args[0], depth + 1)?;
            match evaluated {
                Json::Null => Ok(Json::Null),
                Json::Number(number) => {
                    if let Some(integer) = number.as_i64() {
                        Ok(Json::Number(serde_json::Number::from(integer.abs())))
                    } else if let Some(value) = number.as_f64() {
                        numeric_result(value.abs(), false)
                    } else {
                        Err(migration_err(
                            "semantic_migration_expr",
                            "migration `abs` received invalid number",
                        ))
                    }
                }
                other => Err(migration_err(
                    "semantic_migration_expr",
                    format!("migration op `abs` expects numeric operand, got {other}"),
                )),
            }
        }
        "coalesce" => {
            let args = expr_args(obj, op)?;
            for arg in args {
                let evaluated = eval_expr(previous, entity_id, row, arg, depth + 1)?;
                if !matches!(evaluated, Json::Null) {
                    return Ok(evaluated);
                }
            }
            Ok(Json::Null)
        }
        "cast" => {
            let args = expr_args(obj, op)?;
            let evaluated = eval_expr(previous, entity_id, row, &args[0], depth + 1)?;
            let target = obj.get("type").and_then(Json::as_str).unwrap_or("");
            cast_value(evaluated, target)
        }
        other => Err(migration_err(
            "semantic_migration_expr",
            format!("unsupported migration expression op `{other}`"),
        )),
    }
}

fn step_action_map<'a>(
    plan: &crate::compat::MigrationPlan,
    actions: &'a [MigrationAction],
) -> SemanticResult<BTreeMap<(String, String), &'a MigrationAction>> {
    let mut steps: BTreeMap<(String, String), &MigrationStep> = BTreeMap::new();
    for step in &plan.steps {
        steps.insert((step.object.clone(), step.code.clone()), step);
    }
    let mut map = BTreeMap::new();
    for action in actions {
        if action.object.trim().is_empty() || action.code.trim().is_empty() {
            return Err(migration_err(
                "semantic_migration",
                "migration action requires non-empty `object` and `code`",
            ));
        }
        let key = (action.object.clone(), action.code.clone());
        if map.insert(key.clone(), action).is_some() {
            return Err(migration_err(
                "semantic_migration",
                format!(
                    "duplicate migration action for `{}` / `{}`",
                    action.object, action.code
                ),
            ));
        }
    }
    for (key, action) in &map {
        let Some(step) = steps.get(key) else {
            return Err(migration_err(
                "semantic_migration",
                format!(
                    "migration action for `{}` / `{}` does not match any breaking plan step",
                    action.object, action.code
                ),
            ));
        };
        if action.kind.as_str() != step.kind
            || MigrationActionKind::parse(&step.kind) != Some(action.kind)
        {
            return Err(migration_err(
                "semantic_migration",
                format!(
                    "migration action kind `{}` does not match plan step kind `{}` for `{}` / `{}`",
                    action.kind.as_str(),
                    step.kind,
                    step.object,
                    step.code
                ),
            ));
        }
    }
    let mut missing = Vec::new();
    for (key, step) in &steps {
        if !map.contains_key(key) {
            missing.push(format!("{} ({})", key.0, key.1));
        }
        let action = map.get(key).copied();
        if let Some(action) = action {
            if step.requires_upcast && action.expression.is_none() {
                return Err(migration_err(
                    "semantic_migration",
                    format!(
                        "migration step `{}` / `{}` requires an explicit upcast expression",
                        step.object, step.code
                    ),
                ));
            }
        }
    }
    if !missing.is_empty() {
        return Err(migration_err(
            "semantic_migration",
            format!(
                "explicit migration actions are missing for breaking steps: {}",
                missing.join(", ")
            ),
        ));
    }
    Ok(map)
}

fn validate_action_shape(
    previous: &SemanticCatalogSnapshot,
    next: &SemanticCatalogSnapshot,
    step: &MigrationStep,
    action: &MigrationAction,
) -> SemanticResult<()> {
    if kind_requires_expression(action.kind) && action.expression.is_none() {
        return Err(migration_err(
            "semantic_migration",
            format!(
                "migration action `{}` for `{}` requires an explicit expression",
                action.kind.as_str(),
                action.object
            ),
        ));
    }
    if action.kind == MigrationActionKind::EstablishVersionBaseline {
        if action.expression.is_some() {
            return Err(migration_err(
                "semantic_migration",
                "establish_version_baseline action must not carry an expression",
            ));
        }
        if let Some(snapshot_id) = &action.snapshot_id {
            if snapshot_id != &next.snapshot_id {
                return Err(migration_err(
                    "semantic_migration",
                    format!(
                        "version baseline snapshot `{snapshot_id}` must equal target snapshot `{}`",
                        next.snapshot_id
                    ),
                ));
            }
        }
    }
    if let Some(target_field) = &action.target_field {
        if target_field.trim().is_empty() {
            return Err(migration_err(
                "semantic_migration",
                "migration action target_field must not be empty",
            ));
        }
        if !kind_takes_field_target(action.kind) {
            return Err(migration_err(
                "semantic_migration",
                format!(
                    "migration action `{}` does not accept target_field",
                    action.kind.as_str()
                ),
            ));
        }
    }
    if let Some(expression) = &action.expression {
        validate_expression(expression)?;
    }
    if kind_takes_field_target(action.kind) {
        let _ = field_id_from_object(&action.object)?;
    }
    if step.requires_upcast && action.expression.is_none() {
        return Err(migration_err(
            "semantic_migration",
            format!(
                "migration step `{}` / `{}` requires an explicit upcast expression",
                step.object, step.code
            ),
        ));
    }
    if let Some(owner) = action.object.split('#').next() {
        if action.object.contains('#') || matches!(action.kind, MigrationActionKind::RetireSemanticObject) {
            let _ = resolve_owner_entity(previous, next, owner)?;
        } else if action.object.contains(':') {
            let _ = resolve_owner_entity(previous, next, owner)?;
        }
    }
    Ok(())
}

fn record_field_ids(snapshot: &SemanticCatalogSnapshot, entity_id: &str) -> BTreeSet<String> {
    snapshot
        .entity_fields(entity_id)
        .into_iter()
        .map(|(field, _)| field.id.clone())
        .collect()
}

fn validate_record_against_next(
    next: &SemanticCatalogSnapshot,
    record: &MigrationRecord,
) -> SemanticResult<()> {
    let Some(entity) = next.entity(&format!("entity:{}", record.entity)) else {
        return Ok(());
    };
    let _ = entity;
    let fields: BTreeMap<&str, &dendro_aef::semantic::SemanticFieldDef> = next
        .entity_fields(&record.entity)
        .into_iter()
        .map(|(field, _)| (field.id.as_str(), field))
        .collect();
    for field_id in record.fields.keys() {
        if !fields.contains_key(field_id.as_str()) {
            return Err(migration_err(
                "semantic_migration_validation",
                format!(
                    "record `{}` on `entity:{}` still carries field `{field_id}` not present in target snapshot",
                    record.record_key, record.entity
                ),
            ));
        }
    }
    for (field_id, field) in fields {
        let derived = field.derived.is_some();
        if derived {
            continue;
        }
        match record.fields.get(field_id) {
            Some(Json::Null) if !field.nullable => {
                return Err(migration_err(
                    "semantic_migration_validation",
                    format!(
                        "record `{}` on `entity:{}` field `{field_id}` is null after migration",
                        record.record_key, record.entity
                    ),
                ));
            }
            Some(_) => {}
            None if !field.nullable && field.default.is_none() => {
                return Err(migration_err(
                    "semantic_migration_validation",
                    format!(
                        "record `{}` on `entity:{}` is missing required field `{field_id}` after migration",
                        record.record_key, record.entity
                    ),
                ));
            }
            None => {}
        }
    }
    Ok(())
}

pub(crate) fn migration_digest(records: &[MigrationRecord]) -> SemanticResult<String> {
    let bytes = serde_json::to_vec(records).map_err(|error| {
        migration_err(
            "semantic_migration",
            format!("encode migration output digest: {error}"),
        )
    })?;
    let digest = Sha256::digest(&bytes);
    Ok(digest.iter().map(|byte| format!("{byte:02x}")).collect())
}

/// Normalize and validate migration input records against the previous
/// snapshot (entity identity, duplicate keys and known previous fields).
pub(crate) fn normalize_migration_records(
    previous: &SemanticCatalogSnapshot,
    records: &[MigrationRecord],
) -> SemanticResult<Vec<MigrationRecord>> {
    let mut normalized: Vec<MigrationRecord> = Vec::with_capacity(records.len());
    let mut seen = BTreeSet::new();
    for record in records {
        let entity = bare_entity_id(record.entity.trim()).to_string();
        if entity.is_empty() || record.record_key.trim().is_empty() {
            return Err(migration_err(
                "semantic_migration_record",
                "migration record requires non-empty entity and record_key",
            ));
        }
        if !seen.insert((entity.clone(), record.record_key.clone())) {
            return Err(migration_err(
                "semantic_migration_record",
                format!(
                    "duplicate migration record `{}` on `entity:{entity}`",
                    record.record_key
                ),
            ));
        }
        if !previous.entities.contains_key(&entity) {
            return Err(migration_err(
                "semantic_migration_record",
                format!("migration record targets unknown entity `{entity}`"),
            ));
        }
        let known_fields = record_field_ids(previous, &entity);
        for field_id in record.fields.keys() {
            if !known_fields.contains(field_id) {
                return Err(migration_err(
                    "semantic_migration_record",
                    format!(
                        "migration record `{}` on `entity:{entity}` carries unknown previous field `{field_id}`",
                        record.record_key
                    ),
                ));
            }
        }
        let mut normalized_record = record.clone();
        normalized_record.entity = entity;
        normalized_record.fields = record.fields.clone();
        normalized.push(normalized_record);
    }
    Ok(normalized)
}

/// Execute an explicit migration/upcast against the reference record shape.
///
/// Every breaking step in `build_migration_plan(previous, next)` must be
/// covered by exactly one matching action; unmatched, duplicate, unknown or
/// expression-less upcast actions fail closed.  Records are transformed
/// deterministically in plan order and validated against the target snapshot's
/// field shape before a [`MigrationExecutionReceipt`] is issued.
pub fn execute_migration(
    previous: &SemanticCatalogSnapshot,
    next: &SemanticCatalogSnapshot,
    actions: &[MigrationAction],
    records: &[MigrationRecord],
) -> SemanticResult<MigrationOutcome> {
    let plan = build_migration_plan(previous, next);
    if plan.steps.is_empty() && !actions.is_empty() {
        return Err(migration_err(
            "semantic_migration",
            format!(
                "snapshot `{}` is compatible with `{}` and does not accept migration actions",
                next.snapshot_id, previous.snapshot_id
            ),
        ));
    }
    let action_map = step_action_map(&plan, actions)?;

    let normalized = normalize_migration_records(previous, records)?;
    let original_records = normalized.clone();
    let mut working = normalized;

    let mut affected_by_step: BTreeMap<(String, String), usize> = BTreeMap::new();
    for step in &plan.steps {
        let action = action_map
            .get(&(step.object.clone(), step.code.clone()))
            .copied()
            .ok_or_else(|| {
                migration_err(
                    "semantic_migration",
                    format!("missing migration action for `{}` / `{}`", step.object, step.code),
                )
            })?;
        validate_action_shape(previous, next, step, action)?;
        let owner_entity = resolve_owner_entity(previous, next, &step.object)?;
        let field_id = if kind_takes_field_target(action.kind) {
            Some(
                action
                    .target_field
                    .clone()
                    .unwrap_or(field_id_from_object(&step.object)?),
            )
        } else {
            None
        };
        let source_field = if kind_takes_field_target(action.kind) {
            Some(field_id_from_object(&step.object)?)
        } else {
            None
        };
        let mut affected = 0usize;

        // Extension retirement removes fields owned by the retired extension.
        let mut extension_fields: Option<BTreeSet<String>> = None;
        if action.kind == MigrationActionKind::RetireSemanticObject {
            if let Some(extension_id) = action
                .object
                .strip_prefix("extension:")
                .or_else(|| step.object.strip_prefix("extension:"))
            {
                if let Some(extension) = previous.extensions.get(extension_id) {
                    extension_fields = Some(
                        extension
                            .fields
                            .iter()
                            .map(|field| field.id.clone())
                            .collect(),
                    );
                }
            }
        }

        if let Some(entity) = &owner_entity {
            for record in &mut working {
                if &record.entity != entity {
                    continue;
                }
                let before = record.clone();
                match action.kind {
                    MigrationActionKind::UpcastField => {
                        let expression = action.expression.as_ref().ok_or_else(|| {
                            migration_err(
                                "semantic_migration",
                                "upcast_field requires an expression",
                            )
                        })?;
                        let value = eval_expr(
                            previous,
                            entity,
                            &record.fields,
                            expression.value(),
                            0,
                        )?;
                        let target = field_id.as_ref().expect("field target").clone();
                        record.fields.insert(target, value);
                    }
                    MigrationActionKind::BackfillField
                    | MigrationActionKind::BackfillNullValues => {
                        let expression = action.expression.as_ref().ok_or_else(|| {
                            migration_err(
                                "semantic_migration",
                                "backfill action requires an expression",
                            )
                        })?;
                        let target = field_id.as_ref().expect("field target").clone();
                        let current = record.fields.get(&target);
                        if current.is_none() || matches!(current, Some(Json::Null)) {
                            let value = eval_expr(
                                previous,
                                entity,
                                &record.fields,
                                expression.value(),
                                0,
                            )?;
                            record.fields.insert(target, value);
                        }
                    }
                    MigrationActionKind::RecomputeField => {
                        let expression = action.expression.as_ref().ok_or_else(|| {
                            migration_err(
                                "semantic_migration",
                                "recompute_field requires an expression",
                            )
                        })?;
                        let value = eval_expr(
                            previous,
                            entity,
                            &record.fields,
                            expression.value(),
                            0,
                        )?;
                        let target = field_id.as_ref().expect("field target").clone();
                        record.fields.insert(target, value);
                    }
                    MigrationActionKind::RetireOrAliasField => {
                        let source = source_field.as_ref().expect("source field").clone();
                        let target = field_id.as_ref().expect("field target").clone();
                        if let Some(expression) = &action.expression {
                            let value = eval_expr(
                                previous,
                                entity,
                                &record.fields,
                                expression.value(),
                                0,
                            )?;
                            if target != source {
                                record.fields.remove(&source);
                            }
                            record.fields.insert(target, value);
                        } else if action.target_field.is_some() {
                            if target != source {
                                if let Some(value) = record.fields.remove(&source) {
                                    record.fields.insert(target, value);
                                }
                            }
                        } else if next
                            .entity_field(entity, source_field.as_deref().unwrap_or(""))
                            .is_none()
                        {
                            record.fields.remove(&source);
                        }
                    }
                    MigrationActionKind::EstablishVersionBaseline => {
                        record.snapshot_id = Some(next.snapshot_id.clone());
                    }
                    MigrationActionKind::RetireSemanticObject => {
                        if let Some(fields) = &extension_fields {
                            for field in fields {
                                record.fields.remove(field);
                            }
                        }
                    }
                    MigrationActionKind::RebindPhysicalPlan
                    | MigrationActionKind::ReviewPolicyMigration
                    | MigrationActionKind::ReviewConstraintOrSecurity
                    | MigrationActionKind::UpcastType
                    | MigrationActionKind::MigrateSemanticObject
                    | MigrationActionKind::ManualMigration => {}
                }
                if record != &before {
                    affected += 1;
                }
            }
        }
        affected_by_step.insert((step.object.clone(), step.code.clone()), affected);
    }

    // Deterministic record order and target-shape validation.
    working.sort_by(|a, b| {
        (a.entity.as_str(), a.record_key.as_str()).cmp(&(b.entity.as_str(), b.record_key.as_str()))
    });
    for record in &working {
        validate_record_against_next(next, record)?;
    }
    let original_by_key: BTreeMap<(&str, &str), &MigrationRecord> = original_records
        .iter()
        .map(|record| ((record.entity.as_str(), record.record_key.as_str()), record))
        .collect();
    let transformed_record_count = working
        .iter()
        .filter(|record| {
            original_by_key
                .get(&(record.entity.as_str(), record.record_key.as_str()))
                .is_none_or(|original| {
                    original.fields != record.fields || original.snapshot_id != record.snapshot_id
                })
        })
        .count();
    let output_digest = migration_digest(&working)?;
    let receipt = MigrationExecutionReceipt {
        previous_snapshot_id: previous.snapshot_id.clone(),
        next_snapshot_id: next.snapshot_id.clone(),
        previous_content_hash: previous.content_hash.clone(),
        next_content_hash: next.content_hash.clone(),
        compatible: plan.compatible,
        steps: plan
            .steps
            .iter()
            .map(|step| MigrationReceiptStep {
                kind: step.kind.clone(),
                object: step.object.clone(),
                code: step.code.clone(),
                requires_upcast: step.requires_upcast,
                affected_records: affected_by_step
                    .get(&(step.object.clone(), step.code.clone()))
                    .copied()
                    .unwrap_or(0),
            })
            .collect(),
        record_count: original_records.len(),
        transformed_record_count,
        output_digest,
    };
    Ok(MigrationOutcome {
        records: working,
        receipt,
    })
}

/// Validate that an explicit migration receipt covers exactly the breaking
/// plan steps between `previous` and `next`.
///
/// Activation gates call this before accepting a candidate snapshot whose
/// compatibility report contains breaking changes.
pub fn validate_migration_receipt(
    previous: &SemanticCatalogSnapshot,
    next: &SemanticCatalogSnapshot,
    receipt: &MigrationExecutionReceipt,
) -> SemanticResult<()> {
    let plan = build_migration_plan(previous, next);
    if receipt.previous_snapshot_id != previous.snapshot_id
        || receipt.next_snapshot_id != next.snapshot_id
        || receipt.previous_content_hash != previous.content_hash
        || receipt.next_content_hash != next.content_hash
    {
        return Err(migration_err(
            "semantic_migration",
            format!(
                "migration receipt snapshots `{}` -> `{}` do not match `{}` -> `{}`",
                receipt.previous_snapshot_id,
                receipt.next_snapshot_id,
                previous.snapshot_id,
                next.snapshot_id
            ),
        ));
    }
    if receipt.compatible != plan.compatible {
        return Err(migration_err(
            "semantic_migration",
            "migration receipt compatibility flag does not match snapshots",
        ));
    }
    let expected: BTreeSet<(String, String, String, bool)> = plan
        .steps
        .iter()
        .map(|step| {
            (
                step.kind.clone(),
                step.object.clone(),
                step.code.clone(),
                step.requires_upcast,
            )
        })
        .collect();
    let mut actual = BTreeSet::new();
    for step in &receipt.steps {
        let key = (
            step.kind.clone(),
            step.object.clone(),
            step.code.clone(),
            step.requires_upcast,
        );
        if !actual.insert(key.clone()) {
            return Err(migration_err(
                "semantic_migration",
                format!(
                    "migration receipt contains duplicate step `{}` / `{}` / `{}`",
                    step.kind, step.object, step.code
                ),
            ));
        }
    }
    if actual != expected {
        let missing: Vec<String> = expected
            .difference(&actual)
            .map(|(kind, object, code, _)| format!("{kind} {object} ({code})"))
            .collect();
        let unexpected: Vec<String> = actual
            .difference(&expected)
            .map(|(kind, object, code, _)| format!("{kind} {object} ({code})"))
            .collect();
        return Err(migration_err(
            "semantic_migration",
            format!(
                "migration receipt step mismatch (missing: [{}], unexpected: [{}])",
                missing.join(", "),
                unexpected.join(", ")
            ),
        ));
    }
    if receipt.transformed_record_count > receipt.record_count {
        return Err(migration_err(
            "semantic_migration",
            "migration receipt transformed record count exceeds total records",
        ));
    }
    if receipt.output_digest.len() != 64
        || !receipt
            .output_digest
            .chars()
            .all(|ch| ch.is_ascii_hexdigit())
    {
        return Err(migration_err(
            "semantic_migration",
            "migration receipt output_digest must be a 64-char SHA-256 hex digest",
        ));
    }
    Ok(())
}
