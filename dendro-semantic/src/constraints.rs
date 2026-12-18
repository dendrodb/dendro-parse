//! Runtime value-constraint validator for dictionary fields, field constraints
//! (enum/range/currency precision + currency coupling/unit) and cross-field
//! constraints.

use std::sync::Arc;

use dendro_aef::semantic::{
    CrossFieldConstraint, DictionaryItemDef, FieldConstraint, SemanticCatalogSnapshot,
    SemanticFieldDef,
};
use serde::{Deserialize, Serialize};
use serde_json::Value as Json;

use crate::draft::evaluate_condition;
use crate::error::{SemanticError, SemanticResult};

fn constraint_err(code: &'static str, message: impl Into<String>) -> SemanticError {
    SemanticError::new(code, message)
}

/// One value-constraint violation with audit-friendly identity.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConstraintViolation {
    pub entity_id: String,
    #[serde(default)]
    pub field_id: Option<String>,
    pub constraint: String,
    pub code: String,
    pub message: String,
}

/// Result of validating a record against value constraints.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct ConstraintReport {
    pub valid: bool,
    #[serde(default)]
    pub violations: Vec<ConstraintViolation>,
}

/// Reference value-constraint validator.
#[derive(Debug, Clone)]
pub struct ValueConstraintValidator {
    snapshot: Arc<SemanticCatalogSnapshot>,
}

impl ValueConstraintValidator {
    pub fn new(snapshot: SemanticCatalogSnapshot) -> Self {
        Self {
            snapshot: Arc::new(snapshot),
        }
    }

    pub fn from_arc(snapshot: Arc<SemanticCatalogSnapshot>) -> Self {
        Self { snapshot }
    }

    pub fn snapshot(&self) -> &SemanticCatalogSnapshot {
        &self.snapshot
    }

    /// Validate all field constraints and cross-field constraints for a record.
    /// Violations are collected deterministically; expression evaluation
    /// failures (malformed condition) fail closed with `semantic_constraint_expr`.
    pub fn validate_record(
        &self,
        entity_id: &str,
        record: &std::collections::BTreeMap<String, Json>,
    ) -> SemanticResult<ConstraintReport> {
        let entity_id = entity_id.strip_prefix("entity:").unwrap_or(entity_id);
        let entity = self
            .snapshot
            .entity(entity_id)
            .ok_or_else(|| {
                constraint_err(
                    "semantic_constraint",
                    format!("entity `{entity_id}` does not exist in snapshot"),
                )
            })?
            .clone();
        let mut violations = Vec::new();
        for (field, _) in self.snapshot.entity_fields(entity_id) {
            let Some(value) = record.get(&field.id) else {
                continue;
            };
            if value.is_null() {
                continue;
            }
            if let Some(dictionary_id) = field.type_name.trim().strip_prefix("dictionary:") {
                let dictionary_id = dictionary_id.trim();
                let dictionary = self.snapshot.dictionary(dictionary_id).ok_or_else(|| {
                    constraint_err(
                        "semantic_constraint",
                        format!(
                            "field `{}` references unknown dictionary `{dictionary_id}`",
                            field.id
                        ),
                    )
                })?;
                match value.as_str().and_then(|code| dictionary.item(code)) {
                    Some(item) if item.enabled => {}
                    Some(item) => violations.push(ConstraintViolation {
                        entity_id: entity_id.to_string(),
                        field_id: Some(field.id.clone()),
                        constraint: format!("dictionary:{dictionary_id}"),
                        code: "dictionary_value".to_string(),
                        message: format!(
                            "field `{}` uses disabled dictionary `{dictionary_id}` item `{}`",
                            field.id, item.code
                        ),
                    }),
                    None => violations.push(ConstraintViolation {
                        entity_id: entity_id.to_string(),
                        field_id: Some(field.id.clone()),
                        constraint: format!("dictionary:{dictionary_id}"),
                        code: "dictionary_value".to_string(),
                        message: format!(
                            "field `{}` value must be an enabled `{dictionary_id}` item code",
                            field.id
                        ),
                    }),
                }
            }
            for constraint in &field.constraints {
                self.validate_field_constraint(
                    entity_id,
                    field,
                    record,
                    value,
                    constraint,
                    &mut violations,
                )?;
            }
        }
        for constraint in &entity.constraints {
            let allowed =
                evaluate_condition(&self.snapshot, entity_id, record, &constraint.condition)
                    .map_err(|error| {
                        constraint_err(
                            "semantic_constraint_expr",
                            format!(
                        "cross-field constraint `{}` on `{entity_id}` failed to evaluate: {}",
                        constraint.id, error.message
                    ),
                        )
                    })?;
            if !allowed {
                violations.push(self.cross_violation(entity_id, constraint));
            }
        }
        Ok(ConstraintReport {
            valid: violations.is_empty(),
            violations,
        })
    }

    /// Strict variant: returns `semantic_constraint_validation` when any
    /// constraint is violated.
    pub fn validate_record_strict(
        &self,
        entity_id: &str,
        record: &std::collections::BTreeMap<String, Json>,
    ) -> SemanticResult<()> {
        let report = self.validate_record(entity_id, record)?;
        if report.valid {
            return Ok(());
        }
        let summary = report
            .violations
            .iter()
            .map(|violation| format!("{}: {}", violation.code, violation.message))
            .collect::<Vec<_>>()
            .join("; ");
        Err(SemanticError::new(
            "semantic_constraint_validation",
            summary,
        ))
    }

    fn cross_violation(
        &self,
        entity_id: &str,
        constraint: &CrossFieldConstraint,
    ) -> ConstraintViolation {
        ConstraintViolation {
            entity_id: entity_id.to_string(),
            field_id: None,
            constraint: format!("cross_field:{}", constraint.id),
            code: constraint
                .code
                .clone()
                .unwrap_or_else(|| "constraint_cross_field".to_string()),
            message: constraint.message.clone().unwrap_or_else(|| {
                format!(
                    "cross-field constraint `{}` failed on `{entity_id}`",
                    constraint.id
                )
            }),
        }
    }

    fn validate_field_constraint(
        &self,
        entity_id: &str,
        field: &SemanticFieldDef,
        record: &std::collections::BTreeMap<String, Json>,
        value: &Json,
        constraint: &FieldConstraint,
        violations: &mut Vec<ConstraintViolation>,
    ) -> SemanticResult<()> {
        let push = |violations: &mut Vec<ConstraintViolation>,
                    suffix: &str,
                    code: &str,
                    message: String| {
            violations.push(ConstraintViolation {
                entity_id: entity_id.to_string(),
                field_id: Some(field.id.clone()),
                constraint: format!("{}{}", constraint.kind(), suffix),
                code: code.to_string(),
                message,
            });
        };
        match constraint {
            FieldConstraint::Enum { values } => match value.as_str() {
                Some(text) if values.iter().any(|candidate| candidate == text) => {}
                _ => push(
                    violations,
                    "",
                    "constraint_enum",
                    format!(
                        "field `{}` value must be one of [{}]",
                        field.id,
                        values.join(", ")
                    ),
                ),
            },
            FieldConstraint::Range {
                min,
                max,
                exclusive_min,
                exclusive_max,
            } => match value.as_f64() {
                None => push(
                    violations,
                    "",
                    "constraint_range",
                    format!("field `{}` value must be numeric", field.id),
                ),
                Some(number) => {
                    if let Some(min) = min {
                        let failed = if *exclusive_min {
                            number <= *min
                        } else {
                            number < *min
                        };
                        if failed {
                            push(
                                violations,
                                "",
                                "constraint_range",
                                format!(
                                    "field `{}` value {number} violates minimum {}{min}",
                                    field.id,
                                    if *exclusive_min { ">" } else { ">=" }
                                ),
                            );
                        }
                    }
                    if let Some(max) = max {
                        let failed = if *exclusive_max {
                            number >= *max
                        } else {
                            number > *max
                        };
                        if failed {
                            push(
                                violations,
                                "",
                                "constraint_range",
                                format!(
                                    "field `{}` value {number} violates maximum {}{max}",
                                    field.id,
                                    if *exclusive_max { "<" } else { "<=" }
                                ),
                            );
                        }
                    }
                }
            },
            FieldConstraint::Currency {
                precision,
                scale,
                currencies,
                currency_field,
            } => {
                match value.as_f64() {
                    None => push(
                        violations,
                        ":numeric",
                        "constraint_currency",
                        format!("field `{}` currency amount must be numeric", field.id),
                    ),
                    Some(number) => {
                        if !decimal_scale_ok(value, *scale) {
                            push(
                                violations,
                                ":scale",
                                "constraint_currency",
                                format!(
                                    "field `{}` value exceeds currency scale {scale}",
                                    field.id
                                ),
                            );
                        }
                        let integer_digits = precision.saturating_sub(*scale);
                        let limit = 10f64.powi(integer_digits as i32);
                        if !number.is_finite() || number.abs() >= limit {
                            push(
                                violations,
                                ":precision",
                                "constraint_currency",
                                format!(
                                    "field `{}` value exceeds currency precision ({precision},{scale})",
                                    field.id
                                ),
                            );
                        }
                    }
                }
                let companion = self.snapshot.entity_field(entity_id, currency_field).ok_or_else(|| {
                    constraint_err(
                        "semantic_constraint",
                        format!(
                            "field `{}` currencyField `{currency_field}` does not resolve on `{entity_id}`",
                            field.id
                        ),
                    )
                })?;
                let companion_value = record.get(&companion.id);
                let Some(currency) = companion_value.and_then(Json::as_str) else {
                    push(
                        violations,
                        ":currency_field",
                        "constraint_currency",
                        format!(
                            "field `{}` requires companion currency field `{}`",
                            field.id, companion.id
                        ),
                    );
                    return Ok(());
                };
                if !currencies.is_empty() {
                    if !currencies.iter().any(|allowed| allowed == currency) {
                        push(
                            violations,
                            ":currency_field",
                            "constraint_currency",
                            format!(
                                "field `{}` currency `{currency}` is not in [{}]",
                                field.id,
                                currencies.join(", ")
                            ),
                        );
                    }
                } else if let Some(dictionary_id) =
                    companion.type_name.trim().strip_prefix("dictionary:")
                {
                    let dictionary_id = dictionary_id.trim();
                    let valid = self
                        .snapshot
                        .dictionary(dictionary_id)
                        .and_then(|dictionary| dictionary.item(currency))
                        .is_some_and(|item| item.enabled);
                    if !valid {
                        push(
                            violations,
                            ":currency_field",
                            "constraint_currency",
                            format!(
                                "field `{}` currency `{currency}` is not an enabled `{dictionary_id}` item",
                                field.id
                            ),
                        );
                    }
                }
            }
            FieldConstraint::Unit {
                allowed_units,
                unit_field,
            } => {
                if value.as_f64().is_none() {
                    push(
                        violations,
                        ":numeric",
                        "constraint_unit",
                        format!("field `{}` quantity must be numeric", field.id),
                    );
                }
                let companion = self
                    .snapshot
                    .entity_field(entity_id, unit_field)
                    .ok_or_else(|| {
                        constraint_err(
                            "semantic_constraint",
                            format!(
                            "field `{}` unitField `{unit_field}` does not resolve on `{entity_id}`",
                            field.id
                        ),
                        )
                    })?;
                match record.get(&companion.id).and_then(Json::as_str) {
                    Some(unit) if allowed_units.iter().any(|allowed| allowed == unit) => {}
                    Some(unit) => push(
                        violations,
                        ":unit_field",
                        "constraint_unit",
                        format!(
                            "field `{}` unit `{unit}` is not in [{}]",
                            field.id,
                            allowed_units.join(", ")
                        ),
                    ),
                    None => push(
                        violations,
                        ":unit_field",
                        "constraint_unit",
                        format!(
                            "field `{}` requires companion unit field `{}` in [{}]",
                            field.id,
                            companion.id,
                            allowed_units.join(", ")
                        ),
                    ),
                }
            }
        }
        Ok(())
    }
}

fn decimal_scale_ok(value: &Json, scale: u32) -> bool {
    let Some(number) = value.as_f64() else {
        return false;
    };
    if !number.is_finite() {
        return false;
    }
    let text = value.to_string();
    if !text.contains(['e', 'E']) {
        if let Some((_, fraction)) = text.split_once('.') {
            return fraction.len() <= scale as usize;
        }
        return true;
    }
    let factor = 10f64.powi(scale as i32);
    (number * factor).fract().abs() < 1e-7
}

/// Re-export lookup helper for callers building audit messages.
pub fn dictionary_item_enabled<'a>(
    snapshot: &'a SemanticCatalogSnapshot,
    dictionary_id: &str,
    code: &str,
) -> Option<&'a DictionaryItemDef> {
    snapshot
        .dictionary(dictionary_id)
        .and_then(|dictionary| dictionary.item(code))
        .filter(|item| item.enabled)
}
