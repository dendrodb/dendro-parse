//! Structured Binding write-plan lowering.
//!
//! Lowers a compiled `BindingWritePlan` plus a runtime `BindingWriteRequest`
//! into verified per-step IR DML modules (`std.insert` / `std.update` /
//! `std.delete` / `std.upsert`).  Multi-relation plans produce an ordered list
//! of steps that an explicit transaction executor runs atomically.  Unsupported
//! forms (derived/expression/JSON/member mappings, unknown relations/fields,
//! nested JSON values, non-literal defaults) fail closed with diagnostics.

use std::collections::{BTreeMap, BTreeSet};

use dendro_ir::channel::Dialect;
use dendro_ir::observe::RewriteContext;
use dendro_ir::semantic::{
    BindingDef, BindingWriteOp, BindingWriteRequest, ResolvedSemanticColumn,
    ResolvedSemanticRelation, SemanticCatalogSnapshot, SemanticFieldDef, SemanticObjectKind,
    SemanticScopeContext,
};
use dendro_ir::{Attr, BlockId, Module, Type, ValueId};
use serde_json::Value as Json;

use crate::lowering::channel::{put_bool, put_len, put_str, put_strings};
use crate::lowering::semantic::{
    copy_native_rls_attrs, dml_row_policy_filter, write_plan_field, ResolvedScan,
};

fn wp_err(message: impl Into<String>) -> String {
    format!("binding write plan: {}", message.into())
}

fn wp_unsupported(message: impl Into<String>) -> String {
    format!("unsupported binding write plan: {}", message.into())
}

fn plan_type() -> Type {
    Type::Other("plan".to_string())
}

fn expr_type() -> Type {
    Type::Other("expr".to_string())
}

fn bare_entity_id(reference: &str) -> &str {
    reference.strip_prefix("entity:").unwrap_or(reference)
}

fn add_expr_op(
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

fn add_plan_op(
    module: &mut Module,
    block: BlockId,
    name: &str,
    operands: Vec<ValueId>,
    attrs: BTreeMap<String, Attr>,
) -> ValueId {
    let (_op, mut results) =
        module.add_op(block, name, operands, vec![plan_type()], attrs, Vec::new());
    results.remove(0)
}

fn add_table_token(module: &mut Module, block: BlockId, relation: &str) -> ValueId {
    let mut attrs = BTreeMap::new();
    put_str(&mut attrs, "name", relation);
    let (_op, mut results) = module.add_op(
        block,
        "std.table",
        Vec::new(),
        vec![Type::Table(relation.to_string())],
        attrs,
        Vec::new(),
    );
    results.remove(0)
}

fn add_scan_op(module: &mut Module, block: BlockId, scan: &ResolvedScan) -> (ValueId, usize) {
    let mut attrs = BTreeMap::new();
    scan.write_attrs(&mut attrs);
    if scan.semantic.is_some() {
        put_bool(&mut attrs, "semantic.dml_target", true);
    }
    let index = module.ops.len();
    let value = add_plan_op(module, block, "std.scan", Vec::new(), attrs);
    (value, index)
}

fn add_literal(module: &mut Module, block: BlockId, value: &Json) -> Result<ValueId, String> {
    match value {
        Json::Null => Ok(add_expr_op(
            module,
            block,
            "std.literal",
            Vec::new(),
            {
                let mut attrs = BTreeMap::new();
                put_str(&mut attrs, "kind", "null");
                put_str(&mut attrs, "value", "");
                attrs
            },
            expr_type(),
        )),
        Json::Bool(truthy) => {
            let mut attrs = BTreeMap::new();
            put_bool(&mut attrs, "value", *truthy);
            Ok(add_expr_op(
                module,
                block,
                "std.bool_literal",
                Vec::new(),
                attrs,
                Type::Bool,
            ))
        }
        Json::Number(number) => {
            let kind = if number.is_i64() || number.is_u64() {
                "int"
            } else if number.is_f64() && number.as_f64().is_some_and(f64::is_finite) {
                "number"
            } else {
                return Err(wp_unsupported("non-finite numeric value"));
            };
            let mut attrs = BTreeMap::new();
            put_str(&mut attrs, "kind", kind);
            put_str(&mut attrs, "value", number.to_string());
            Ok(add_expr_op(
                module,
                block,
                "std.literal",
                Vec::new(),
                attrs,
                expr_type(),
            ))
        }
        Json::String(text) => {
            let mut attrs = BTreeMap::new();
            put_str(&mut attrs, "kind", "text");
            put_str(&mut attrs, "value", text);
            Ok(add_expr_op(
                module,
                block,
                "std.literal",
                Vec::new(),
                attrs,
                expr_type(),
            ))
        }
        Json::Array(_) | Json::Object(_) => Err(wp_unsupported(
            "nested JSON array/object write values are not supported by scalar write-plan lowering",
        )),
    }
}

fn add_field_ref(module: &mut Module, block: BlockId, scan: ValueId, column: &str) -> ValueId {
    let mut attrs = BTreeMap::new();
    put_len(&mut attrs, "part_len", 1);
    put_str(&mut attrs, "part.0.value", column);
    put_str(&mut attrs, "name", column);
    attrs.insert("col_id".to_string(), Attr::Int(0));
    add_expr_op(module, block, "std.field", vec![scan], attrs, expr_type())
}

fn combine_predicates(
    module: &mut Module,
    block: BlockId,
    left: Option<ValueId>,
    right: Option<ValueId>,
) -> Option<ValueId> {
    match (left, right) {
        (None, None) => None,
        (Some(value), None) | (None, Some(value)) => Some(value),
        (Some(left), Some(right)) => {
            let mut attrs = BTreeMap::new();
            put_str(&mut attrs, "op", "AND");
            Some(add_expr_op(
                module,
                block,
                "std.logic",
                vec![left, right],
                attrs,
                Type::Bool,
            ))
        }
    }
}

fn build_key_predicate(
    module: &mut Module,
    block: BlockId,
    scan: ValueId,
    keys: &[(String, Json)],
) -> Result<ValueId, String> {
    if keys.is_empty() {
        return Err(wp_err("key predicate requires at least one key field"));
    }
    let mut combined: Option<ValueId> = None;
    for (column, value) in keys {
        let field = add_field_ref(module, block, scan, column);
        let literal = add_literal(module, block, value)?;
        let mut attrs = BTreeMap::new();
        put_str(&mut attrs, "op", "=");
        let compare = add_expr_op(
            module,
            block,
            "std.compare",
            vec![field, literal],
            attrs,
            Type::Bool,
        );
        combined = Some(match combined {
            None => compare,
            Some(previous) => {
                let mut attrs = BTreeMap::new();
                put_str(&mut attrs, "op", "AND");
                add_expr_op(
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
    combined.ok_or_else(|| wp_err("key predicate requires at least one key field"))
}

fn binding_field_column(binding: &BindingDef, field_id: &str) -> Result<(String, String), String> {
    let mapping = binding.fields.get(field_id).ok_or_else(|| {
        wp_err(format!(
            "field `{field_id}` is not mapped by binding `{}`",
            binding.id
        ))
    })?;
    if mapping.expr.is_some() || mapping.json_path.is_some() || !mapping.members.is_empty() {
        return Err(wp_unsupported(format!(
            "field `{field_id}` uses expression/json/member mapping and cannot be lowered by a write plan"
        )));
    }
    let column = mapping
        .column
        .as_deref()
        .map(str::trim)
        .filter(|column| !column.is_empty())
        .ok_or_else(|| {
            wp_err(format!(
                "field `{field_id}` has no direct physical column on binding `{}`",
                binding.id
            ))
        })?;
    let relation = match &mapping.join {
        Some(join_id) => binding
            .joins
            .get(join_id)
            .ok_or_else(|| {
                wp_err(format!(
                    "field `{field_id}` references unknown join `{join_id}` on binding `{}`",
                    binding.id
                ))
            })?
            .relation
            .trim()
            .to_string(),
        None => binding.relation.trim().to_string(),
    };
    Ok((relation, column.to_string()))
}

fn step_relation(binding: &BindingDef, requested: Option<&str>) -> Result<String, String> {
    let relation = requested
        .map(str::trim)
        .filter(|relation| !relation.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| binding.relation.trim().to_string());
    if relation.is_empty() {
        return Err(wp_err(format!(
            "binding `{}` has no physical relation for write step",
            binding.id
        )));
    }
    let base = binding.relation.trim();
    if relation == base
        || binding
            .joins
            .values()
            .any(|join| join.relation.trim() == relation)
    {
        return Ok(relation);
    }
    Err(wp_err(format!(
        "step relation `{relation}` is not the binding relation `{base}` or a declared join relation"
    )))
}

fn step_resolution(
    base: &ResolvedSemanticRelation,
    binding: &BindingDef,
    target_relation: &str,
) -> Result<ResolvedSemanticRelation, String> {
    let mut resolved = base.clone();
    resolved.columns.clear();
    for column in &base.columns {
        let Some(mapping) = binding.fields.get(&column.field_id) else {
            continue;
        };
        if mapping.expr.is_some() || mapping.json_path.is_some() || !mapping.members.is_empty() {
            continue;
        }
        let Some(physical) = mapping.column.as_deref() else {
            continue;
        };
        let (relation, _) = binding_field_column(binding, &column.field_id)?;
        if relation != target_relation {
            continue;
        }
        let mut step_column: ResolvedSemanticColumn = column.clone();
        step_column.physical_column = Some(physical.trim().to_string());
        step_column.join = None;
        step_column.join_chain.clear();
        step_column.expr = None;
        step_column.json_path = None;
        step_column.members.clear();
        resolved.columns.push(step_column);
    }
    Ok(resolved)
}

fn resolve_entity_field(
    snapshot: &SemanticCatalogSnapshot,
    entity_id: &str,
    raw: &str,
    what: &str,
) -> Result<SemanticFieldDef, String> {
    let name = raw.rsplit_once('#').map(|(_, field)| field).unwrap_or(raw);
    snapshot
        .entity_field(entity_id, name)
        .cloned()
        .ok_or_else(|| {
            wp_err(format!(
                "{what}: unknown field `{raw}` on entity `{entity_id}`"
            ))
        })
}

fn normalize_request_map(
    snapshot: &SemanticCatalogSnapshot,
    entity_id: &str,
    map: &BTreeMap<String, Json>,
    what: &str,
) -> Result<BTreeMap<String, (SemanticFieldDef, Json)>, String> {
    let mut out = BTreeMap::new();
    for (raw, value) in map {
        let field = resolve_entity_field(snapshot, entity_id, raw, what)?;
        if out
            .insert(field.id.clone(), (field.clone(), value.clone()))
            .is_some()
        {
            return Err(wp_err(format!(
                "{what}: field `{}` supplied more than once through aliases",
                field.id
            )));
        }
    }
    Ok(out)
}

fn validate_scalar_value(field: &SemanticFieldDef, value: &Json) -> Result<(), String> {
    if value.is_null() {
        if !field.nullable {
            return Err(wp_err(format!(
                "field `{}` is non-nullable and cannot be null",
                field.id
            )));
        }
        return Ok(());
    }
    let type_name = field
        .type_name
        .split('(')
        .next()
        .unwrap_or(&field.type_name)
        .trim()
        .to_ascii_lowercase();
    let valid = match type_name.as_str() {
        "string" | "text" | "varchar" | "char" | "uuid" | "date" | "datetime" | "timestamp" => {
            value.is_string()
        }
        "integer" | "int" | "bigint" | "smallint" | "tinyint" => value.is_i64() || value.is_u64(),
        "number" | "decimal" | "numeric" | "float" | "double" | "real" => value.is_number(),
        "boolean" | "bool" => value.is_boolean(),
        _ => value.is_string() || value.is_number() || value.is_boolean(),
    };
    if !valid {
        return Err(wp_err(format!(
            "field `{}` value does not match declared type `{}`",
            field.id, field.type_name
        )));
    }
    Ok(())
}

fn literal_default(field: &SemanticFieldDef) -> Result<Option<Json>, String> {
    let Some(default) = &field.default else {
        return Ok(None);
    };
    let Some(obj) = default.value().as_object() else {
        return Err(wp_unsupported(format!(
            "non-literal default expression for field `{}`; supply an explicit value",
            field.id
        )));
    };
    match obj.get("op").and_then(Json::as_str) {
        Some("literal") => {
            let value = obj.get("value").cloned().unwrap_or(Json::Null);
            if value.is_array() || value.is_object() {
                return Err(wp_unsupported(format!(
                    "non-scalar default value for field `{}`; supply an explicit scalar value",
                    field.id
                )));
            }
            Ok(Some(value))
        }
        _ => Err(wp_unsupported(format!(
            "non-literal default expression for field `{}`; supply an explicit value",
            field.id
        ))),
    }
}

fn sanitized_alias(relation: &str) -> String {
    let last = relation.rsplit('.').next().unwrap_or(relation);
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
    if sanitized.is_empty() || sanitized.chars().next().is_some_and(|c| c.is_ascii_digit()) {
        sanitized = format!("wp_{sanitized}");
    }
    sanitized
}

fn attach_step_semantic_attrs(
    attrs: &mut BTreeMap<String, Attr>,
    resolution: &ResolvedSemanticRelation,
    binding_id: &str,
    op: BindingWriteOp,
    step_index: usize,
    row_filtered: bool,
) {
    put_str(attrs, "semantic.object_id", &resolution.object_id);
    put_str(attrs, "semantic.snapshot_id", &resolution.snapshot_id);
    put_str(attrs, "semantic.object_kind", "entity");
    put_str(attrs, "semantic.binding_id", binding_id);
    put_bool(attrs, "semantic.policy.row_filtered", row_filtered);
    put_bool(attrs, "semantic.policy.write_policy_checked", true);
    put_str(attrs, "semantic.write.plan.op", op.as_str());
    attrs.insert(
        "semantic.write.step_index".to_string(),
        Attr::Int(step_index as i64),
    );
}

fn step_accepts_key(step: &dendro_ir::semantic::BindingWriteStep, fid: &str) -> bool {
    step.keys.iter().any(|key| key == fid)
}

fn step_accepts_value(step: &dendro_ir::semantic::BindingWriteStep, fid: &str) -> bool {
    let assignment_allowed =
        step.assignments.is_empty() || step.assignments.iter().any(|field| field == fid);
    match step.op {
        BindingWriteOp::Delete => step.keys.iter().any(|key| key == fid),
        BindingWriteOp::Insert => assignment_allowed,
        BindingWriteOp::Update => step.keys.iter().any(|key| key == fid) || assignment_allowed,
        BindingWriteOp::Upsert | BindingWriteOp::Merge => {
            step.keys.iter().any(|key| key == fid) || assignment_allowed
        }
    }
}

fn validate_request_relevance(
    binding: &BindingDef,
    plan: &dendro_ir::semantic::BindingWritePlan,
    request_keys: &BTreeMap<String, (SemanticFieldDef, Json)>,
    request_values: &BTreeMap<String, (SemanticFieldDef, Json)>,
) -> Result<(), String> {
    let step_relations: Vec<(String, &dendro_ir::semantic::BindingWriteStep)> = plan
        .steps
        .iter()
        .map(|step| Ok((step_relation(binding, step.relation.as_deref())?, step)))
        .collect::<Result<_, String>>()?;
    for (fid, (field, _)) in request_keys {
        let (relation, _) = binding_field_column(binding, fid)
            .map_err(|error| wp_err(format!("request key field `{}`: {error}", field.id)))?;
        let used = step_relations
            .iter()
            .any(|(step_relation, step)| *step_relation == relation && step_accepts_key(step, fid));
        if !used {
            return Err(wp_err(format!(
                "request key field `{}` is not used as a key by any write-plan step",
                field.id
            )));
        }
    }
    for (fid, (field, _)) in request_values {
        let (relation, _) = binding_field_column(binding, fid)
            .map_err(|error| wp_err(format!("request value field `{}`: {error}", field.id)))?;
        let used = step_relations.iter().any(|(step_relation, step)| {
            *step_relation == relation && step_accepts_value(step, fid)
        });
        if !used {
            return Err(wp_err(format!(
                "request value field `{}` is not accepted by any write-plan step",
                field.id
            )));
        }
    }
    Ok(())
}

/// One verified DML step of a lowered Binding write plan.
#[derive(Debug, Clone)]
pub struct ParsedWritePlanStep {
    pub op: BindingWriteOp,
    pub ir_op: String,
    pub entity_id: String,
    pub binding_id: String,
    pub relation: String,
    pub module: Module,
    pub root: ValueId,
    pub output_dialect: Dialect,
}

impl ParsedWritePlanStep {
    pub fn emit_sql(&self) -> Result<String, String> {
        crate::emit_ir::emit_sql(&self.module, self.root, self.output_dialect)
    }
}

/// Lowered multi-step Binding write plan.  Steps are ordered and execute in a
/// single caller-managed transaction.
#[derive(Debug, Clone)]
pub struct ParsedWritePlan {
    pub target: String,
    pub binding_id: String,
    pub output_dialect: Dialect,
    pub steps: Vec<ParsedWritePlanStep>,
}

impl ParsedWritePlan {
    pub fn emit_sqls(&self) -> Result<Vec<String>, String> {
        self.steps
            .iter()
            .map(ParsedWritePlanStep::emit_sql)
            .collect()
    }

    pub fn emit_sql(&self) -> Result<String, String> {
        Ok(self.emit_sqls()?.join(";\n"))
    }

    pub fn verify(&self) -> Result<(), String> {
        for step in &self.steps {
            if let Err(errors) = dendro_ir::verify(&step.module) {
                let messages: Vec<String> = errors.into_iter().map(|error| error.message).collect();
                return Err(wp_err(format!(
                    "step `{}` module failed verification: {}",
                    step.ir_op,
                    messages.join("; ")
                )));
            }
        }
        Ok(())
    }
}

/// Lower a structured Binding write request into ordered IR DML step modules.
///
/// `context` must carry a `SemanticProvider`; binding selection uses
/// `context.scope` when present, otherwise the output dialect scope.  All
/// write-plan steps are lowered before returning, so any validation/policy
/// failure fails closed without yielding a partial plan for execution.
pub fn lower_binding_write_plan(
    request: &BindingWriteRequest,
    output_dialect: Dialect,
    context: Option<&RewriteContext<'_>>,
) -> Result<ParsedWritePlan, String> {
    let context =
        context.ok_or_else(|| wp_err("requires RewriteContext carrying a SemanticProvider"))?;
    let provider = context
        .semantic
        .ok_or_else(|| wp_err("requires RewriteContext carrying a SemanticProvider"))?;
    let scope = context
        .scope
        .cloned()
        .unwrap_or_else(|| SemanticScopeContext::new(output_dialect));
    if let Some(explicit_scope) = context.scope {
        if explicit_scope.dialect != output_dialect {
            return Err(wp_err(format!(
                "scope dialect `{}` does not match output dialect `{}`",
                explicit_scope.dialect.name(),
                output_dialect.name()
            )));
        }
    }
    let entity_id = bare_entity_id(request.target.trim()).to_string();
    if entity_id.is_empty() {
        return Err(wp_err("target entity id must be non-empty"));
    }
    let snapshot = provider
        .active_snapshot()
        .map_err(|error| wp_err(format!("load active snapshot: {}", error.message)))?
        .ok_or_else(|| wp_err("active semantic snapshot is unavailable"))?;
    let base_resolution = provider
        .resolve_relation_in_scope(&entity_id, &scope)
        .map_err(|error| wp_err(format!("resolve target `{entity_id}`: {}", error.message)))?
        .ok_or_else(|| wp_err(format!("target entity `{entity_id}` is not available")))?;
    if base_resolution.object_kind != SemanticObjectKind::Entity {
        return Err(wp_unsupported(format!(
            "target `{entity_id}` is not an entity; semantic views are read-only for write plans"
        )));
    }
    if base_resolution.object_id != format!("entity:{entity_id}") {
        return Err(wp_err(format!(
            "target `{entity_id}` resolved to `{}`",
            base_resolution.object_id
        )));
    }
    let binding: &BindingDef = if let Some(binding_id) = &request.binding_id {
        let binding = snapshot
            .bindings
            .get(binding_id)
            .ok_or_else(|| wp_err(format!("binding `{binding_id}` does not exist in snapshot")))?;
        if binding.target != format!("entity:{entity_id}") {
            return Err(wp_err(format!(
                "binding `{binding_id}` targets `{}`, not `entity:{entity_id}`",
                binding.target
            )));
        }
        if !binding.scope.matches_scope(&scope) {
            return Err(wp_err(format!(
                "binding `{binding_id}` does not match runtime scope {}",
                scope.describe()
            )));
        }
        binding
    } else {
        let binding_id = base_resolution
            .binding_id
            .as_deref()
            .ok_or_else(|| wp_err(format!("entity `{entity_id}` has no resolved binding")))?;
        snapshot.bindings.get(binding_id).ok_or_else(|| {
            wp_err(format!(
                "resolved binding `{binding_id}` does not exist in snapshot"
            ))
        })?
    };
    if let Some(resolved_binding) = &base_resolution.binding_id {
        if resolved_binding != &binding.id {
            return Err(wp_err(format!(
                "explicit binding `{}` does not match resolved binding `{resolved_binding}`",
                binding.id
            )));
        }
    }
    let plan = binding
        .write
        .as_ref()
        .ok_or_else(|| wp_err(format!("binding `{}` has no write plan", binding.id)))?;
    if plan.steps.is_empty() {
        return Err(wp_err(format!(
            "binding `{}` write plan has no steps",
            binding.id
        )));
    }

    let request_keys = normalize_request_map(&snapshot, &entity_id, &request.key, "request key")?;
    let request_values =
        normalize_request_map(&snapshot, &entity_id, &request.values, "request values")?;
    validate_request_relevance(binding, plan, &request_keys, &request_values)?;

    let mut steps = Vec::with_capacity(plan.steps.len());
    for (step_index, step) in plan.steps.iter().enumerate() {
        steps.push(lower_step(
            &snapshot,
            &base_resolution,
            binding,
            &entity_id,
            step_index,
            step,
            &request_keys,
            &request_values,
            output_dialect,
            context,
        )?);
    }
    Ok(ParsedWritePlan {
        target: format!("entity:{entity_id}"),
        binding_id: binding.id.clone(),
        output_dialect,
        steps,
    })
}

#[allow(clippy::too_many_arguments)]
fn lower_step(
    snapshot: &SemanticCatalogSnapshot,
    base_resolution: &ResolvedSemanticRelation,
    binding: &BindingDef,
    entity_id: &str,
    step_index: usize,
    step: &dendro_ir::semantic::BindingWriteStep,
    request_keys: &BTreeMap<String, (SemanticFieldDef, Json)>,
    request_values: &BTreeMap<String, (SemanticFieldDef, Json)>,
    output_dialect: Dialect,
    context: &RewriteContext<'_>,
) -> Result<ParsedWritePlanStep, String> {
    let target_relation = step_relation(binding, step.relation.as_deref())?;
    let step_res = step_resolution(base_resolution, binding, &target_relation)?;
    if step_res.columns.is_empty() {
        return Err(wp_err(format!(
            "step {step_index} relation `{target_relation}` has no writable direct-column semantic fields"
        )));
    }
    let key_ids: BTreeSet<String> = step.keys.iter().cloned().collect();
    let conflict_ids: BTreeSet<String> = step.conflict_keys.iter().cloned().collect();
    let assignment_ids: BTreeSet<String> = step.assignments.iter().cloned().collect();

    // Validate plan keys/mapping before building module ops.
    let mut key_fields: BTreeMap<String, SemanticFieldDef> = BTreeMap::new();
    for key in &step.keys {
        let field = snapshot
            .entity_field(entity_id, key)
            .cloned()
            .ok_or_else(|| {
                wp_err(format!(
                    "step {step_index}: write plan key `{key}` is not a field on `{entity_id}`"
                ))
            })?;
        let (relation, _) = binding_field_column(binding, &field.id)?;
        if relation != target_relation {
            return Err(wp_err(format!(
                "step {step_index}: key field `{}` maps to relation `{relation}`, not `{target_relation}`",
                field.id
            )));
        }
        key_fields.insert(field.id.clone(), field);
    }

    // Filter global request inputs to fields belonging to this step's relation.
    let mut step_request_keys: BTreeMap<String, (SemanticFieldDef, Json)> = BTreeMap::new();
    for (fid, (field, value)) in request_keys {
        let (relation, _) = binding_field_column(binding, fid)?;
        if relation == target_relation && key_ids.contains(fid) {
            validate_scalar_value(field, value)?;
            step_request_keys.insert(fid.clone(), (field.clone(), value.clone()));
        }
    }
    // Key values may be supplied through `values` as well (common for shared
    // multi-step requests); explicit `key` and `values` must agree.
    for fid in &step.keys {
        let (relation, _) = binding_field_column(binding, fid)?;
        if relation != target_relation {
            continue;
        }
        let Some((field, value)) = request_values.get(fid) else {
            continue;
        };
        validate_scalar_value(field, value)?;
        if let Some((_, key_value)) = step_request_keys.get(fid) {
            if key_value != value {
                return Err(wp_err(format!(
                    "step {step_index}: key field `{}` has conflicting values in `key` and `values`",
                    field.id
                )));
            }
        } else {
            step_request_keys.insert(fid.clone(), (field.clone(), value.clone()));
        }
    }
    if step.op == BindingWriteOp::Insert && !step_request_keys.is_empty() {
        return Err(wp_err(format!(
            "step {step_index}: insert step must not receive `request.key` (supply values)"
        )));
    }
    let mut step_request_values: BTreeMap<String, (SemanticFieldDef, Json)> = BTreeMap::new();
    if step.op != BindingWriteOp::Delete {
        for (fid, (field, value)) in request_values {
            let (relation, _) = binding_field_column(binding, fid)?;
            if relation != target_relation {
                continue;
            }
            let accepted = match step.op {
                BindingWriteOp::Insert => assignment_ids.is_empty() || assignment_ids.contains(fid),
                BindingWriteOp::Update => {
                    !key_ids.contains(fid)
                        && (assignment_ids.is_empty() || assignment_ids.contains(fid))
                }
                BindingWriteOp::Upsert | BindingWriteOp::Merge => {
                    key_ids.contains(fid)
                        || assignment_ids.is_empty()
                        || assignment_ids.contains(fid)
                }
                BindingWriteOp::Delete => false,
            };
            if accepted {
                step_request_values.insert(fid.clone(), (field.clone(), value.clone()));
            }
        }
    }

    let alias = if matches!(step.op, BindingWriteOp::Update | BindingWriteOp::Delete) {
        Some(sanitized_alias(&target_relation))
    } else {
        None
    };
    let result_type = match step.op {
        BindingWriteOp::Upsert | BindingWriteOp::Merge => plan_type(),
        _ => Type::Token,
    };
    let mut module = Module::new();
    let (_func, block) = module.add_function("write_plan", Vec::new(), result_type);
    let step_scan = ResolvedScan {
        table: target_relation.clone(),
        alias: alias.clone(),
        logical_table: entity_id.to_string(),
        semantic: Some(step_res.clone()),
        statistics: None,
    };
    let (scan_value, scan_index) = add_scan_op(&mut module, block, &step_scan);

    // Authorize/read each plan key through the synthetic relation scan.
    let mut key_columns: BTreeMap<String, (String, Json)> = BTreeMap::new();
    for (fid, field_def) in &key_fields {
        let resolved = write_plan_field(&module, scan_index, fid, true, Some(context))?
            .ok_or_else(|| {
                wp_err(format!(
                    "step {step_index}: key field `{fid}` is unavailable"
                ))
            })?;
        let (_, column) = binding_field_column(binding, &resolved.field_id)?;
        let value = step_request_keys.get(fid).map(|(_, value)| value.clone());
        let _ = field_def;
        if let Some(value) = value {
            key_columns.insert(fid.clone(), (column, value));
        }
    }
    if matches!(step.op, BindingWriteOp::Update | BindingWriteOp::Delete) {
        for fid in &key_ids {
            if !key_columns.contains_key(fid) {
                return Err(wp_err(format!(
                    "step {step_index}: missing request key value for field `{fid}`"
                )));
            }
        }
    }

    // Normalize request/effective values and validate field mappings/policies.
    let mut effective_values: BTreeMap<String, (SemanticFieldDef, Json)> = BTreeMap::new();
    match step.op {
        BindingWriteOp::Delete => {}
        BindingWriteOp::Insert | BindingWriteOp::Update => {
            effective_values = step_request_values.clone();
        }
        BindingWriteOp::Upsert | BindingWriteOp::Merge => {
            for (fid, (field, value)) in &step_request_values {
                if let Some((_, key_value)) = step_request_keys.get(fid) {
                    if key_value != value {
                        return Err(wp_err(format!(
                            "step {step_index}: key field `{}` has conflicting values in `key` and `values`",
                            field.id
                        )));
                    }
                }
                effective_values.insert(fid.clone(), (field.clone(), value.clone()));
            }
            for (fid, (field, value)) in &step_request_keys {
                if let Some((existing_field, existing_value)) = effective_values.get(fid) {
                    if existing_value != value {
                        return Err(wp_err(format!(
                            "step {step_index}: key field `{}` has conflicting values in `key` and `values`",
                            existing_field.id
                        )));
                    }
                    continue;
                }
                effective_values.insert(fid.clone(), (field.clone(), value.clone()));
            }
            for fid in &key_ids {
                if !effective_values.contains_key(fid) {
                    return Err(wp_err(format!(
                        "step {step_index}: upsert/merge key field `{fid}` requires a value in `key` or `values`"
                    )));
                }
            }
            for fid in &conflict_ids {
                if !effective_values.contains_key(fid) {
                    return Err(wp_err(format!(
                        "step {step_index}: conflict target field `{fid}` requires a value in `key` or `values`"
                    )));
                }
            }
        }
    }

    // Validate supplied/effective fields (mapping relation, writability, field
    // policies, scalar types) and build physical column ordering.
    let mut value_columns: Vec<(String, String, Json)> = Vec::new();
    for (fid, (field, value)) in &effective_values {
        let (relation, _) = binding_field_column(binding, fid)?;
        if relation != target_relation {
            return Err(wp_err(format!(
                "step {step_index}: field `{fid}` maps to relation `{relation}`, not `{target_relation}`"
            )));
        }
        validate_scalar_value(field, value)?;
        if step.op == BindingWriteOp::Update {
            if key_ids.contains(fid) {
                return Err(wp_err(format!(
                    "step {step_index}: update step cannot assign key field `{fid}`; use it in `key`"
                )));
            }
            if !assignment_ids.is_empty() && !assignment_ids.contains(fid) {
                return Err(wp_err(format!(
                    "step {step_index}: field `{fid}` is not allowed by step assignments"
                )));
            }
        } else if !assignment_ids.is_empty()
            && !assignment_ids.contains(fid)
            && !(matches!(step.op, BindingWriteOp::Upsert | BindingWriteOp::Merge)
                && key_ids.contains(fid))
        {
            return Err(wp_err(format!(
                "step {step_index}: field `{fid}` is not allowed by step assignments"
            )));
        }
        if step.op == BindingWriteOp::Insert
            && !assignment_ids.is_empty()
            && !assignment_ids.contains(fid)
        {
            return Err(wp_err(format!(
                "step {step_index}: field `{fid}` is not allowed by step assignments"
            )));
        }
        let resolved = write_plan_field(&module, scan_index, fid, false, Some(context))?
            .ok_or_else(|| wp_err(format!("step {step_index}: field `{fid}` is unavailable")))?;
        value_columns.push((fid.clone(), resolved.physical_column, value.clone()));
    }

    // For insert/upsert/merge apply literal defaults and enforce required/null.
    if matches!(
        step.op,
        BindingWriteOp::Insert | BindingWriteOp::Upsert | BindingWriteOp::Merge
    ) {
        let relation_fields: Vec<String> = step_res
            .columns
            .iter()
            .map(|column| column.field_id.clone())
            .collect();
        for fid in relation_fields {
            let Some(field) = snapshot.entity_field(entity_id, &fid).cloned() else {
                continue;
            };
            if field.derived.is_some() {
                continue;
            }
            if effective_values.contains_key(&fid) {
                continue;
            }
            if let Some(default_value) = literal_default(&field)? {
                validate_scalar_value(&field, &default_value)?;
                let resolved = write_plan_field(&module, scan_index, &fid, false, Some(context))?
                    .ok_or_else(|| {
                    wp_err(format!(
                        "step {step_index}: defaulted field `{fid}` is unavailable"
                    ))
                })?;
                value_columns.push((fid.clone(), resolved.physical_column, default_value.clone()));
                continue;
            }
            if !field.nullable {
                return Err(wp_err(format!(
                    "step {step_index}: required field `{}` is missing",
                    field.id
                )));
            }
        }
        if value_columns.is_empty() {
            return Err(wp_err(format!(
                "step {step_index}: {} step has no columns to write",
                step.op.as_str()
            )));
        }
        value_columns.sort_by(|left, right| left.0.cmp(&right.0));
    } else if step.op == BindingWriteOp::Update {
        if value_columns.is_empty() {
            return Err(wp_err(format!(
                "step {step_index}: update step requires at least one assignment value"
            )));
        }
        value_columns.sort_by(|left, right| left.0.cmp(&right.0));
    }

    let update_columns: Vec<(String, String)> =
        if matches!(step.op, BindingWriteOp::Upsert | BindingWriteOp::Merge) {
            let update: Vec<(String, String)> = value_columns
                .iter()
                .filter(|(fid, _, _)| !key_ids.contains(fid) && !conflict_ids.contains(fid))
                .map(|(fid, column, _)| (fid.clone(), column.clone()))
                .collect();
            if update.is_empty() {
                return Err(wp_err(format!(
                    "step {step_index}: {} step requires at least one non-key assignment value",
                    step.op.as_str()
                )));
            }
            update
        } else {
            Vec::new()
        };

    let key_predicate_columns: Vec<(String, Json)> =
        if matches!(step.op, BindingWriteOp::Update | BindingWriteOp::Delete) {
            step.keys
                .iter()
                .map(|fid| {
                    key_columns
                        .get(fid)
                        .map(|(column, value)| (column.clone(), value.clone()))
                        .ok_or_else(|| {
                            wp_err(format!("step {step_index}: missing key column for `{fid}`"))
                        })
                })
                .collect::<Result<Vec<_>, _>>()?
        } else {
            Vec::new()
        };

    // Build the DML op and optional row-policy filter.
    let (root, row_filtered) = match step.op {
        BindingWriteOp::Insert | BindingWriteOp::Upsert | BindingWriteOp::Merge => {
            let values_plan = add_plan_op(
                &mut module,
                block,
                "std.values",
                Vec::new(),
                BTreeMap::new(),
            );
            let mut project_operands = Vec::with_capacity(1 + value_columns.len());
            project_operands.push(values_plan);
            let mut literal_values = Vec::with_capacity(value_columns.len());
            for (_, _, value) in &value_columns {
                literal_values.push(add_literal(&mut module, block, value)?);
            }
            project_operands.extend(literal_values);
            let columns: Vec<String> = value_columns
                .iter()
                .map(|(_, column, _)| column.clone())
                .collect();
            let mut project_attrs = BTreeMap::new();
            put_strings(&mut project_attrs, "names", &columns);
            put_bool(&mut project_attrs, "wildcard", false);
            put_bool(&mut project_attrs, "semantic.dml_projection", true);
            let project_plan = add_plan_op(
                &mut module,
                block,
                "std.project",
                project_operands,
                project_attrs,
            );
            let row_filter = dml_row_policy_filter(
                &mut module,
                block,
                scan_index,
                project_plan,
                Some(context),
                output_dialect,
                true,
            )?;
            let input_plan = match row_filter {
                Some(predicate) => add_plan_op(
                    &mut module,
                    block,
                    "std.filter",
                    vec![project_plan, predicate],
                    BTreeMap::new(),
                ),
                None => project_plan,
            };
            let mut attrs = BTreeMap::new();
            if matches!(step.op, BindingWriteOp::Insert) {
                let table_token = add_table_token(&mut module, block, &target_relation);
                put_len(&mut attrs, "columns_len", columns.len());
                for (index, column) in columns.iter().enumerate() {
                    put_str(&mut attrs, &format!("columns.{index}"), column);
                }
                attach_step_semantic_attrs(
                    &mut attrs,
                    &step_res,
                    &binding.id,
                    step.op,
                    step_index,
                    row_filter.is_some(),
                );
                copy_native_rls_attrs(&module, scan_index, &mut attrs);
                let (_op, mut results) = module.add_op(
                    block,
                    "std.insert",
                    vec![table_token, input_plan],
                    vec![Type::Token],
                    attrs,
                    Vec::new(),
                );
                (results.remove(0), row_filter.is_some())
            } else {
                put_str(&mut attrs, "table", &target_relation);
                put_len(&mut attrs, "columns_len", columns.len());
                for (index, column) in columns.iter().enumerate() {
                    put_str(&mut attrs, &format!("columns.{index}"), column);
                }
                let conflict_columns: Vec<String> = step
                    .conflict_keys
                    .iter()
                    .map(|fid| {
                        key_columns
                            .get(fid)
                            .map(|(column, _)| column.clone())
                            .or_else(|| {
                                value_columns
                                    .iter()
                                    .find(|(value_fid, _, _)| value_fid == fid)
                                    .map(|(_, column, _)| column.clone())
                            })
                            .ok_or_else(|| {
                                wp_err(format!(
                                    "step {step_index}: missing physical conflict column for `{fid}`"
                                ))
                            })
                    })
                    .collect::<Result<Vec<_>, _>>()?;
                put_len(&mut attrs, "conflict_len", conflict_columns.len());
                for (index, column) in conflict_columns.iter().enumerate() {
                    put_str(&mut attrs, &format!("conflict.{index}"), column);
                }
                put_len(&mut attrs, "update_columns_len", update_columns.len());
                for (index, (_, column)) in update_columns.iter().enumerate() {
                    put_str(&mut attrs, &format!("update_columns.{index}"), column);
                }
                attach_step_semantic_attrs(
                    &mut attrs,
                    &step_res,
                    &binding.id,
                    step.op,
                    step_index,
                    row_filter.is_some(),
                );
                copy_native_rls_attrs(&module, scan_index, &mut attrs);
                let (_op, mut results) = module.add_op(
                    block,
                    "std.upsert",
                    vec![input_plan],
                    vec![plan_type()],
                    attrs,
                    Vec::new(),
                );
                (results.remove(0), row_filter.is_some())
            }
        }
        BindingWriteOp::Update => {
            let table_token = add_table_token(&mut module, block, &target_relation);
            let mut project_operands = Vec::with_capacity(1 + value_columns.len());
            project_operands.push(scan_value);
            let mut literal_values = Vec::with_capacity(value_columns.len());
            for (_, _, value) in &value_columns {
                literal_values.push(add_literal(&mut module, block, value)?);
            }
            project_operands.extend(literal_values);
            let columns: Vec<String> = value_columns
                .iter()
                .map(|(_, column, _)| column.clone())
                .collect();
            let mut project_attrs = BTreeMap::new();
            put_strings(&mut project_attrs, "names", &columns);
            put_bool(&mut project_attrs, "wildcard", false);
            put_bool(&mut project_attrs, "semantic.dml_projection", true);
            let assignment_plan = add_plan_op(
                &mut module,
                block,
                "std.project",
                project_operands,
                project_attrs,
            );
            let user_predicate =
                build_key_predicate(&mut module, block, scan_value, &key_predicate_columns)?;
            let row_filter = dml_row_policy_filter(
                &mut module,
                block,
                scan_index,
                scan_value,
                Some(context),
                output_dialect,
                false,
            )?;
            let predicate =
                combine_predicates(&mut module, block, Some(user_predicate), row_filter)
                    .expect("key predicate is always present");
            let mut attrs = BTreeMap::new();
            if let Some(alias) = &alias {
                put_str(&mut attrs, "alias", alias);
            }
            attach_step_semantic_attrs(
                &mut attrs,
                &step_res,
                &binding.id,
                step.op,
                step_index,
                row_filter.is_some(),
            );
            copy_native_rls_attrs(&module, scan_index, &mut attrs);
            let (_op, mut results) = module.add_op(
                block,
                "std.update",
                vec![table_token, assignment_plan, predicate],
                vec![Type::Token],
                attrs,
                Vec::new(),
            );
            (results.remove(0), row_filter.is_some())
        }
        BindingWriteOp::Delete => {
            let table_token = add_table_token(&mut module, block, &target_relation);
            let user_predicate =
                build_key_predicate(&mut module, block, scan_value, &key_predicate_columns)?;
            let row_filter = dml_row_policy_filter(
                &mut module,
                block,
                scan_index,
                scan_value,
                Some(context),
                output_dialect,
                false,
            )?;
            let predicate =
                combine_predicates(&mut module, block, Some(user_predicate), row_filter)
                    .expect("key predicate is always present");
            let mut attrs = BTreeMap::new();
            if let Some(alias) = &alias {
                put_str(&mut attrs, "alias", alias);
            }
            attach_step_semantic_attrs(
                &mut attrs,
                &step_res,
                &binding.id,
                step.op,
                step_index,
                row_filter.is_some(),
            );
            copy_native_rls_attrs(&module, scan_index, &mut attrs);
            let (_op, mut results) = module.add_op(
                block,
                "std.delete",
                vec![table_token, predicate],
                vec![Type::Token],
                attrs,
                Vec::new(),
            );
            (results.remove(0), row_filter.is_some())
        }
    };
    let _ = root;
    // Attach `std.return` and verify this step module.
    module.add_op(
        block,
        "std.return",
        vec![root],
        Vec::new(),
        BTreeMap::new(),
        Vec::new(),
    );
    if let Err(errors) = dendro_ir::verify(&module) {
        let messages: Vec<String> = errors.into_iter().map(|error| error.message).collect();
        return Err(wp_err(format!(
            "step {step_index} lowered module does not verify: {}",
            messages.join("; ")
        )));
    }
    let _ = row_filtered;
    Ok(ParsedWritePlanStep {
        op: step.op,
        ir_op: step.op.ir_op().to_string(),
        entity_id: entity_id.to_string(),
        binding_id: binding.id.clone(),
        relation: target_relation,
        module,
        root,
        output_dialect,
    })
}
