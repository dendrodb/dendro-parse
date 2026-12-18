//! OData v4 query-option parser and lowering entry.
//!
//! Supported query options: `$filter`, `$select`, `$expand` (flat projection
//! of collection-exposed View columns), `$orderby`, `$top`, `$skip`, `$count`.
//! All expressions/options lower through the same semantic scan, policy,
//! masking, collection-join, index-selection and cost postpasses as OQL/SQL;
//! raw SQL replay is never produced and unsupported OData constructs fail
//! closed with an explicit diagnostic.

use dendro_ir::channel::Dialect;
use dendro_ir::observe::RewriteContext;
use dendro_ir::query_governance::{
    decode_keyset_cursor, encode_keyset_cursor, query_filter_fingerprint, validate_number_literal,
    KeysetCursorBinding, KeysetCursorPayload, KeysetCursorValue, KeysetOrderKey, QueryLimits,
    SortDirection,
};
use dendro_ir::search::{resolve_search_lane, SearchLane, SearchRequest};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use dendro_ir::semantic::{
    PolicyEffect, ResolvedColumnKind, ResolvedSemanticCollection, ResolvedSemanticColumn,
    ResolvedSemanticRelation, SemanticCatalogSnapshot, SemanticFieldDef, SemanticTypeForm,
};
use dendro_ir::{Attr, Module, ValueId};

use super::channel::{expr_type, put_bool, put_len, put_str, put_strings, Attrs, IrLowerer};
use super::governance::{check_cancelled, governed_limit, limits_from_context};
use super::oql::{
    lower_count_query, lower_expr, lower_query, CollectionPredicateSpec, Expr, Literal, Query,
    SelectItem,
};
use super::semantic::{
    apply_cost_aware_rewrites, apply_index_selection, apply_semantic_field_maps,
    authorize_search_index_fields, resolve_semantic_scan, semantic_scope_for_context,
    ResolvedScan,
};

/// Parsed/lowered OData `$count=true` companion query.
#[derive(Clone, Debug)]
pub struct ParsedOdataCount {
    pub module: Module,
    pub root: ValueId,
}

/// Expanded collection projection metadata (flat output aliases).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ODataExpandedCollection {
    pub collection: String,
    pub fields: Vec<String>,
    /// Nested expansions (`parent($expand=child(...))`) flattened with
    /// `<parent>_<child>_<field>` aliases.
    pub children: Vec<ODataExpandedCollection>,
}

/// Keyset/cursor metadata exposed by an OData query lowering.
///
/// The caller can issue the continuation token for the last returned row with
/// [`ParsedOdataKeyset::encode_next_cursor`] using typed values in `order`
/// order, then pass it back as OData `$skiptoken` on the next page.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParsedOdataKeyset {
    pub object_id: String,
    pub snapshot_id: String,
    pub content_hash: String,
    pub order: Vec<KeysetOrderKey>,
    pub filter_fingerprint: String,
    pub scope: String,
    /// Values decoded from the incoming `$skiptoken`, when this is a
    /// continuation page.
    pub current_values: Option<Vec<KeysetCursorValue>>,
}

impl ParsedOdataKeyset {
    /// Encode an opaque continuation cursor bound to this query shape.
    pub fn encode_next_cursor(&self, values: Vec<KeysetCursorValue>) -> Result<String, String> {
        let payload = KeysetCursorPayload::new(
            self.snapshot_id.clone(),
            self.content_hash.clone(),
            self.object_id.clone(),
            self.order.clone(),
            self.filter_fingerprint.clone(),
            self.scope.clone(),
            values,
        );
        encode_keyset_cursor(&payload).map_err(|error| format!("OData next cursor: {error}"))
    }
}

/// Result of lowering one OData target/query-options request to verified IR.
#[derive(Clone, Debug)]
pub struct ParsedOdata {
    pub module: Module,
    pub root: ValueId,
    pub output_dialect: Dialect,
    pub projected_fields: Vec<String>,
    pub expanded_collections: Vec<ODataExpandedCollection>,
    pub count: Option<ParsedOdataCount>,
    /// Safety limits active while lowering this query.
    pub limits: QueryLimits,
    /// Effective row/page limit lowered into IR (`$top`, governance caps or both).
    pub effective_limit: Option<u64>,
    /// Keyset metadata when the request has a deterministic stable `$orderby`.
    pub keyset: Option<ParsedOdataKeyset>,
}

impl ParsedOdata {
    pub fn emit_sql(&self) -> Result<String, String> {
        crate::emit_ir::emit_sql(&self.module, self.root, self.output_dialect)
    }

    pub fn emit_exact_sql(&self) -> Result<String, String> {
        crate::emit_ir::emit_sql_exact(&self.module, self.root, self.output_dialect)
    }

    pub fn emit_count_sql(&self) -> Result<Option<String>, String> {
        self.count
            .as_ref()
            .map(|count| crate::emit_ir::emit_sql(&count.module, count.root, self.output_dialect))
            .transpose()
    }
}

fn odata_err(message: impl Into<String>) -> String {
    format!("OData {}", message.into())
}

fn map_lower_error(error: String) -> String {
    error.replace("OQL", "OData")
}

fn normalize_target(raw: &str) -> Result<String, String> {
    let raw = raw.trim();
    if raw.is_empty() {
        return Err(odata_err("target must be non-empty"));
    }
    let target = raw
        .strip_prefix("entity:")
        .or_else(|| raw.strip_prefix("view:"))
        .unwrap_or(raw)
        .trim();
    if target.is_empty() {
        return Err(odata_err("target must be non-empty"));
    }
    Ok(target.to_string())
}

/// Public dialect-neutral OData lowering entry.
///
/// `target` names a semantic Entity or View; `query` is the URI query string
/// (with or without a leading `?`).  `output_dialect` selects the semantic
/// binding scope and SQL emit target.
pub fn parse_odata_to_ssa(
    target: &str,
    query: &str,
    output_dialect: Dialect,
    context: Option<&RewriteContext<'_>>,
) -> Result<ParsedOdata, String> {
    let target = normalize_target(target)?;
    let request = parse_query_options(query)?;
    let limits = limits_from_context(context)?;
    let governed_top = governed_limit(request.top, &limits, true)?;
    let resolution =
        resolve_semantic_scan(context, output_dialect, &target, None).map_err(map_lower_error)?;
    let semantic = resolution
        .semantic
        .as_ref()
        .ok_or_else(|| odata_err(format!("target `{target}` did not resolve semantically")))?;
    let columns = semantic.columns.clone();
    let mut request = request;
    let lambda_snapshot = context
        .and_then(|context| context.semantic)
        .and_then(|provider| provider.active_snapshot().ok().flatten());
    let lambda_roles: BTreeSet<String> = context
        .and_then(|context| context.access)
        .map(|access| access.roles.iter().cloned().collect())
        .unwrap_or_default();
    let mut lambda_resolver = LambdaResolver {
        semantic,
        snapshot: lambda_snapshot,
        roles: lambda_roles,
        counter: 0,
    };
    if let Some(filter) = request.filter.take() {
        request.filter = Some(lambda_resolver.resolve_expr(filter)?);
    }
    if let Some(transforms) = request.apply.take() {
        let mut resolved = Vec::with_capacity(transforms.len());
        for transform in transforms {
            match transform {
                ApplyTransform::Filter(expr) => {
                    resolved.push(ApplyTransform::Filter(lambda_resolver.resolve_expr(expr)?));
                }
                other => resolved.push(other),
            }
        }
        request.apply = Some(resolved);
    }
    if request.skiptoken.is_some() && request.apply_text.is_some() {
        return Err(odata_err(
            "`$skiptoken` cannot be combined with `$apply`",
        ));
    }
    let mut apply_filters: Vec<Expr> = Vec::new();
    let mut apply_group: Option<(Vec<ApplyKey>, Vec<ApplyAggregate>)> = None;
    if let Some(transforms) = request.apply.take() {
        for transform in transforms {
            match transform {
                ApplyTransform::Filter(expr) => apply_filters.push(expr),
                ApplyTransform::GroupBy { keys, aggregates } => {
                    apply_group = Some((keys, aggregates));
                }
            }
        }
    }
    if apply_group.is_none() && !apply_filters.is_empty() {
        let mut combined = request.filter.take();
        for expr in apply_filters.drain(..) {
            combined = Some(match combined {
                Some(existing) => Expr::And(Box::new(existing), Box::new(expr)),
                None => expr,
            });
        }
        request.filter = combined;
    }
    let search_predicate = match &request.search {
        Some(query) => Some(build_search_predicate(
            semantic,
            query,
            output_dialect,
            context,
        )?),
        None => None,
    };
    let combined_filter = match (request.filter.clone(), search_predicate) {
        (Some(filter), Some(search)) => Some(Expr::And(Box::new(filter), Box::new(search))),
        (Some(filter), None) => Some(filter),
        (None, Some(search)) => Some(search),
        (None, None) => None,
    };
    if let Some((keys, aggregates)) = apply_group {
        if request.select.is_some() || request.select_is_star {
            return Err(odata_err(
                "`$apply` groupby/aggregate cannot be combined with `$select`",
            ));
        }
        if !request.expand.is_empty() {
            return Err(odata_err(
                "`$apply` groupby/aggregate cannot be combined with `$expand`",
            ));
        }
        if !request.orderby.is_empty() {
            return Err(odata_err(
                "`$apply` groupby/aggregate cannot be combined with `$orderby`",
            ));
        }
        if request.count {
            return Err(odata_err(
                "`$apply` groupby/aggregate cannot be combined with `$count=true`",
            ));
        }
        return lower_odata_apply(
            &target,
            &request,
            &resolution,
            semantic,
            output_dialect,
            context,
            limits,
            governed_top,
            combined_filter,
            &apply_filters,
            &keys,
            &aggregates,
        );
    }
    let (keyset, keyset_predicate) = build_keyset(
        &target,
        &request,
        semantic,
        resolution.alias.as_deref(),
        output_dialect,
        context,
    )?;
    let query_filter = match (combined_filter.clone(), keyset_predicate) {
        (Some(filter), Some(keyset)) => Some(Expr::And(Box::new(filter), Box::new(keyset))),
        (Some(filter), None) => Some(filter),
        (None, Some(keyset)) => Some(keyset),
        (None, None) => None,
    };

    let mut items: Vec<SelectItem> = Vec::new();
    let mut projected_fields = Vec::new();
    let mut output_names = std::collections::BTreeSet::new();
    let mut expanded_collections = Vec::new();

    match &request.select {
        Some(select_items) => {
            if request.select_is_star {
                if !request.expand.is_empty() {
                    return Err(odata_err(
                        "`$expand` cannot be combined with `$select=*`; select explicit root fields",
                    ));
                }
                items.push(SelectItem::Star);
                projected_fields.push("*".to_string());
            } else {
                for segments in select_items {
                    let alias = output_alias(segments)?;
                    if !output_names.insert(alias.to_ascii_lowercase()) {
                        return Err(odata_err(format!(
                            "duplicate projected output name `{alias}`"
                        )));
                    }
                    items.push(SelectItem::Expr {
                        expr: Expr::Path(segments.clone()),
                        alias: Some(alias.clone()),
                    });
                    projected_fields.push(alias);
                }
            }
        }
        None => {
            if request.expand.is_empty() {
                items.push(SelectItem::Star);
                projected_fields.push("*".to_string());
            } else {
                // Default projection with expand: explicit root-level columns
                // (collection columns require explicit `$expand`/`$select`).
                for column in &columns {
                    if column.kind == ResolvedColumnKind::Collection {
                        continue;
                    }
                    validate_output_alias(&column.logical_name)?;
                    if !output_names.insert(column.logical_name.to_ascii_lowercase()) {
                        return Err(odata_err(format!(
                            "duplicate root output name `{}`",
                            column.logical_name
                        )));
                    }
                    let path = column
                        .field_id
                        .split('.')
                        .map(str::to_string)
                        .collect::<Vec<_>>();
                    items.push(SelectItem::Expr {
                        expr: Expr::Path(path),
                        alias: Some(column.logical_name.clone()),
                    });
                    projected_fields.push(column.logical_name.clone());
                }
            }
        }
    }

    for expand in &request.expand {
        let expanded = append_expand_spec(
            expand,
            None,
            &expand.collection,
            &target,
            semantic,
            &columns,
            &mut output_names,
            &mut items,
            &mut projected_fields,
        )?;
        expanded_collections.push(expanded);
    }

    let mut order_by = Vec::new();
    for term in &request.orderby {
        order_by.push((term.expr.clone(), term.ascending));
    }
    let query = Query {
        distinct: false,
        items,
        from: target.clone(),
        alias: None,
        where_clause: query_filter,
        order_by,
        limit: governed_top,
        offset: request.skip,
    };
    let lowered = lower_query(&query, output_dialect, context).map_err(map_lower_error)?;

    let count = if request.count {
        let count_query = lower_count_query(
            &target,
            None,
            combined_filter.as_ref(),
            output_dialect,
            context,
        )
        .map_err(map_lower_error)?;
        if count_query
            .module
            .ops
            .iter()
            .any(|op| op.name == "std.join")
        {
            return Err(odata_err(
                "`$count=true` with a filter requiring collection joins is not supported",
            ));
        }
        Some(ParsedOdataCount {
            module: count_query.module,
            root: count_query.root,
        })
    } else {
        None
    };

    check_cancelled(context)?;
    Ok(ParsedOdata {
        module: lowered.module,
        root: lowered.root,
        output_dialect,
        projected_fields,
        expanded_collections,
        count,
        limits,
        effective_limit: governed_top.map(|limit| limit as u64),
        keyset,
    })
}

fn validate_apply_column(
    path: &[String],
    columns: &[ResolvedSemanticColumn],
    target: &str,
    scan_alias: &str,
    what: &str,
) -> Result<(), String> {
    let joined = path.join("/");
    let Some(column) = resolve_keyset_column(path, columns, target, scan_alias) else {
        return Err(odata_err(format!(
            "`$apply` {what} field `{joined}` does not exist on `{target}`"
        )));
    };
    if column.kind == ResolvedColumnKind::Collection {
        return Err(odata_err(format!(
            "`$apply` {what} field `{joined}` is a collection projection and is not supported"
        )));
    }
    let base = column
        .type_name
        .trim()
        .split('(')
        .next()
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    if matches!(
        base.as_str(),
        "json" | "jsonb" | "bytea" | "binary" | "blob" | "varbinary"
    ) {
        return Err(odata_err(format!(
            "`$apply` {what} field `{joined}` type `{}` is not supported",
            column.type_name
        )));
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn lower_odata_apply(
    target: &str,
    request: &ODataRequest,
    resolution: &ResolvedScan,
    semantic: &ResolvedSemanticRelation,
    output_dialect: Dialect,
    context: Option<&RewriteContext<'_>>,
    limits: QueryLimits,
    governed_top: Option<i64>,
    base_filter: Option<Expr>,
    apply_filters: &[Expr],
    keys: &[ApplyKey],
    aggregates: &[ApplyAggregate],
) -> Result<ParsedOdata, String> {
    let columns = semantic.columns.clone();
    let scan_alias = resolution.alias.clone().unwrap_or_default();
    let mut qualifiers = vec![target.to_ascii_lowercase(), scan_alias.to_ascii_lowercase()];
    if let Some(last) = target.rsplit('.').next() {
        qualifiers.push(last.to_ascii_lowercase());
    }
    qualifiers.sort();
    qualifiers.dedup();

    let mut ir = IrLowerer::new(output_dialect, "odata_apply");
    let mut scan_attrs = Attrs::new();
    resolution.write_attrs(&mut scan_attrs);
    let scan = ir.standard_plan("std.scan", Vec::new(), scan_attrs, None)?;
    let mut input = scan;
    let mut predicates = Vec::new();
    if let Some(filter) = base_filter {
        predicates.push(filter);
    }
    predicates.extend(apply_filters.iter().cloned());
    for predicate in &predicates {
        let (value, is_bool) = lower_expr(
            &mut ir,
            scan,
            &columns,
            &qualifiers,
            target,
            &scan_alias,
            predicate,
        )?;
        if !is_bool {
            return Err(odata_err("`$apply` filter must be a boolean expression"));
        }
        input = ir.standard_plan("std.filter", vec![input, value], Attrs::new(), None)?;
    }

    let mut key_values = Vec::with_capacity(keys.len());
    let mut output_names = Vec::with_capacity(keys.len() + aggregates.len());
    for key in keys {
        validate_apply_column(&key.path, &columns, target, &scan_alias, "groupby key")?;
        let expr = Expr::Path(key.path.clone());
        let (value, _) = lower_expr(
            &mut ir,
            scan,
            &columns,
            &qualifiers,
            target,
            &scan_alias,
            &expr,
        )?;
        key_values.push(value);
        output_names.push(key.alias.clone());
    }

    let mut agg_attrs = Attrs::new();
    put_str(&mut agg_attrs, "expr_layout", "ssa");
    put_len(&mut agg_attrs, "keys_len", key_values.len());
    put_len(&mut agg_attrs, "aggs_len", aggregates.len());
    let mut agg_operands = vec![input];
    agg_operands.extend(key_values.iter().copied());
    let mut agg_values = Vec::with_capacity(aggregates.len());
    let mut agg_specs = Vec::with_capacity(aggregates.len());
    let mut expr_index = key_values.len();
    for (index, aggregate) in aggregates.iter().enumerate() {
        let (spec_func, sql_name, distinct, is_star, display, arg_value) =
            match aggregate.function.as_str() {
                "count" => (
                    "count".to_string(),
                    "COUNT".to_string(),
                    false,
                    true,
                    "COUNT(*)".to_string(),
                    None,
                ),
                "count_distinct" => {
                    let path = aggregate.source.as_ref().ok_or_else(|| {
                        odata_err("countdistinct aggregate requires a source field")
                    })?;
                    validate_apply_column(path, &columns, target, &scan_alias, "aggregate source")?;
                    let expr = Expr::Path(path.clone());
                    let (value, _) = lower_expr(
                        &mut ir,
                        scan,
                        &columns,
                        &qualifiers,
                        target,
                        &scan_alias,
                        &expr,
                    )?;
                    (
                        "count".to_string(),
                        "COUNT".to_string(),
                        true,
                        false,
                        format!("COUNT(DISTINCT {})", path.join("/")),
                        Some(value),
                    )
                }
                function @ ("sum" | "min" | "max" | "avg") => {
                    let path = aggregate.source.as_ref().ok_or_else(|| {
                        odata_err(format!("{function} aggregate requires a source field"))
                    })?;
                    validate_apply_column(path, &columns, target, &scan_alias, "aggregate source")?;
                    let expr = Expr::Path(path.clone());
                    let (value, is_bool) = lower_expr(
                        &mut ir,
                        scan,
                        &columns,
                        &qualifiers,
                        target,
                        &scan_alias,
                        &expr,
                    )?;
                    if is_bool {
                        return Err(odata_err(format!(
                            "`$apply` {function} aggregate requires a scalar non-boolean field"
                        )));
                    }
                    let sql_name = match function {
                        "sum" => "SUM",
                        "min" => "MIN",
                        "max" => "MAX",
                        _ => "AVG",
                    };
                    (
                        function.to_string(),
                        sql_name.to_string(),
                        false,
                        false,
                        format!("{sql_name}({})", path.join("/")),
                        Some(value),
                    )
                }
                other => {
                    return Err(odata_err(format!(
                        "unsupported `$apply` aggregate function `{other}`"
                    )))
                }
            };
        let mut fn_attrs = Attrs::new();
        put_len(&mut fn_attrs, "name_len", 1);
        put_str(&mut fn_attrs, "name.0.value", sql_name.clone());
        put_str(&mut fn_attrs, "name", sql_name.clone());
        put_str(&mut fn_attrs, "args_style", "list");
        put_len(&mut fn_attrs, "args_len", 1);
        let operands = if let Some(value) = arg_value {
            put_str(&mut fn_attrs, "args.0.kind", "expr");
            if distinct {
                put_str(&mut fn_attrs, "duplicate_treatment", "distinct");
            }
            vec![value]
        } else {
            put_str(&mut fn_attrs, "args.0.kind", "wildcard");
            Vec::new()
        };
        let function_value =
            ir.standard_expr("std.function", operands, fn_attrs, expr_type(false), None)?;
        let prefix = format!("aggs.{index}");
        put_str(&mut agg_attrs, &format!("{prefix}.func"), spec_func.clone());
        put_bool(&mut agg_attrs, &format!("{prefix}.distinct"), distinct);
        put_bool(&mut agg_attrs, &format!("{prefix}.is_star"), is_star);
        put_str(&mut agg_attrs, &format!("{prefix}.display"), display);
        if let Some(arg) = arg_value {
            agg_operands.push(arg);
            put_len(&mut agg_attrs, &format!("{prefix}.arg_index"), expr_index);
            agg_specs.push(format!("{spec_func}:{expr_index}"));
            expr_index += 1;
        } else {
            agg_specs.push(format!("{spec_func}:*"));
        }
        agg_values.push(function_value);
        output_names.push(aggregate.alias.clone());
    }
    put_str(&mut agg_attrs, "aggs", agg_specs.join(","));
    let aggregate = ir.standard_plan("std.aggregate", agg_operands, agg_attrs, None)?;
    let mut project_attrs = Attrs::new();
    put_strings(&mut project_attrs, "names", &output_names);
    put_bool(&mut project_attrs, "wildcard", false);
    put_len(&mut project_attrs, "prefixes_len", 0);
    let mut project_operands = vec![aggregate];
    project_operands.extend(key_values.iter().copied());
    project_operands.extend(agg_values.iter().copied());
    let projected = ir.standard_plan("std.project", project_operands, project_attrs, None)?;
    let mut final_input = projected;
    if governed_top.is_some() || request.skip > 0 {
        let mut attrs = Attrs::new();
        if let Some(limit) = governed_top {
            attrs.insert("limit".to_string(), Attr::Int(limit));
        }
        attrs.insert("offset".to_string(), Attr::Int(request.skip));
        final_input = ir.standard_plan("std.limit", vec![final_input], attrs, None)?;
    }
    apply_semantic_field_maps(&mut ir.module, context, output_dialect)?;
    apply_index_selection(&mut ir.module, context, output_dialect)?;
    apply_cost_aware_rewrites(&mut ir.module)?;
    check_cancelled(context)?;
    let (module, root) = ir.finish(final_input)?;
    Ok(ParsedOdata {
        module,
        root,
        output_dialect,
        projected_fields: output_names,
        expanded_collections: Vec::new(),
        count: None,
        limits,
        effective_limit: governed_top.map(|limit| limit as u64),
        keyset: None,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum KeysetFieldKind {
    Bool,
    Int,
    Number,
    Text,
}

fn keyset_field_kind(
    snapshot: &SemanticCatalogSnapshot,
    type_name: &str,
) -> Option<KeysetFieldKind> {
    let trimmed = type_name.trim();
    if trimmed.is_empty() {
        return None;
    }
    if trimmed.starts_with("dictionary:") {
        return Some(KeysetFieldKind::Text);
    }
    let type_id = trimmed.strip_prefix("type:").unwrap_or(trimmed);
    if let Some(definition) = snapshot.types.get(type_id) {
        return match definition.form {
            SemanticTypeForm::Enum => Some(KeysetFieldKind::Text),
            SemanticTypeForm::Struct | SemanticTypeForm::Scalar => None,
        };
    }
    let base = trimmed
        .split('(')
        .next()
        .unwrap_or(trimmed)
        .trim()
        .to_ascii_lowercase();
    match base.as_str() {
        "bool" | "boolean" => Some(KeysetFieldKind::Bool),
        "int" | "integer" | "tinyint" | "smallint" | "mediumint" | "bigint" | "serial"
        | "bigserial" | "smallserial" => Some(KeysetFieldKind::Int),
        "decimal" | "numeric" | "number" | "float" | "double" | "real" => {
            Some(KeysetFieldKind::Number)
        }
        "text" | "string" | "varchar" | "nvarchar" | "char" | "nchar" | "clob" | "uuid"
        | "date" | "time" | "timestamp" | "timestamptz" | "datetime" | "enum" => {
            Some(KeysetFieldKind::Text)
        }
        _ => None,
    }
}

fn keyset_column_names_match(field: &SemanticFieldDef, column: &ResolvedSemanticColumn) -> bool {
    field.id.eq_ignore_ascii_case(&column.field_id)
        || field.names().any(|name| {
            name.eq_ignore_ascii_case(&column.field_id)
                || name.eq_ignore_ascii_case(&column.logical_name)
                || column
                    .aliases
                    .iter()
                    .any(|alias| alias.eq_ignore_ascii_case(name))
        })
}

fn find_keyset_field_def<'a>(
    snapshot: &'a SemanticCatalogSnapshot,
    object_id: &str,
    column: &ResolvedSemanticColumn,
) -> Option<&'a SemanticFieldDef> {
    if let Some(entity_id) = object_id.strip_prefix("entity:") {
        return snapshot
            .entity_fields(entity_id)
            .into_iter()
            .map(|(field, _)| field)
            .find(|field| keyset_column_names_match(field, column));
    }
    let view_id = object_id.strip_prefix("view:")?;
    let view = snapshot.views.get(view_id)?;
    if let Some(field) = view
        .fields
        .iter()
        .find(|field| keyset_column_names_match(field, column))
    {
        return Some(field);
    }
    if let Some(root) = keyset_root_entity_id(snapshot, &view.target) {
        if let Some(field) = snapshot
            .entity_fields(&root)
            .into_iter()
            .map(|(field, _)| field)
            .find(|field| keyset_column_names_match(field, column))
        {
            return Some(field);
        }
    }
    for extension in snapshot.extensions.values() {
        if extension.is_tombstoned() || extension.target != view.view_ref() {
            continue;
        }
        if let Some(field) = extension
            .fields
            .iter()
            .find(|field| keyset_column_names_match(field, column))
        {
            return Some(field);
        }
    }
    None
}

fn keyset_root_entity_id(snapshot: &SemanticCatalogSnapshot, target: &str) -> Option<String> {
    if let Some(entity_id) = target.strip_prefix("entity:") {
        return snapshot
            .entities
            .contains_key(entity_id)
            .then(|| entity_id.to_string());
    }
    let aggregate_id = target.strip_prefix("aggregate:")?;
    let aggregate = snapshot.aggregates.get(aggregate_id)?;
    let root = aggregate.root.strip_prefix("entity:").unwrap_or(&aggregate.root);
    snapshot
        .entities
        .contains_key(root)
        .then(|| root.to_string())
}

fn keyset_primary_key_fields(
    snapshot: &SemanticCatalogSnapshot,
    object_id: &str,
) -> Option<Vec<String>> {
    let entity_id = if let Some(entity_id) = object_id.strip_prefix("entity:") {
        entity_id.to_string()
    } else if let Some(view_id) = object_id.strip_prefix("view:") {
        let view = snapshot.views.get(view_id)?;
        keyset_root_entity_id(snapshot, &view.target)?
    } else {
        return None;
    };
    let entity = snapshot.entities.get(&entity_id)?;
    let primary = entity.keys.iter().find(|key| key.primary)?;
    if primary.fields.is_empty() {
        return None;
    }
    Some(primary.fields.clone())
}

fn resolve_keyset_column<'a>(
    path: &[String],
    columns: &'a [ResolvedSemanticColumn],
    target: &str,
    scan_alias: &str,
) -> Option<&'a ResolvedSemanticColumn> {
    if path.is_empty() {
        return None;
    }
    if path.len() == 1 {
        return columns.iter().find(|column| column.matches_name(&path[0]));
    }
    let joined = path.join(".");
    if let Some(column) = columns
        .iter()
        .find(|column| column.field_id.eq_ignore_ascii_case(&joined))
    {
        return Some(column);
    }
    if path.len() == 2 {
        let qualifier = &path[0];
        let field = &path[1];
        let qualifier_matches = qualifier.eq_ignore_ascii_case(target)
            || target
                .rsplit('.')
                .next()
                .is_some_and(|last| qualifier.eq_ignore_ascii_case(last))
            || qualifier.eq_ignore_ascii_case(scan_alias);
        if qualifier_matches {
            return columns.iter().find(|column| column.matches_name(field));
        }
    }
    None
}

fn keyset_field_path(field: &str) -> Expr {
    Expr::Path(
        field
            .split('.')
            .filter(|part| !part.is_empty())
            .map(str::to_string)
            .collect(),
    )
}

fn keyset_literal(value: &KeysetCursorValue) -> Result<Expr, String> {
    match value {
        KeysetCursorValue::Bool(value) => Ok(Expr::Literal(Literal::Bool(*value))),
        KeysetCursorValue::Int(value) => Ok(Expr::Literal(Literal::Int(value.to_string()))),
        KeysetCursorValue::Number(value) => {
            validate_number_literal(value)?;
            Ok(Expr::Literal(Literal::Float(value.clone())))
        }
        KeysetCursorValue::Text(value) => Ok(Expr::Literal(Literal::Str(value.clone()))),
        KeysetCursorValue::Null => Err("keyset cursor value cannot be NULL".to_string()),
    }
}

fn and_predicates(parts: Vec<Expr>) -> Expr {
    let mut iter = parts.into_iter();
    let mut current = iter.next().expect("and predicate requires a part");
    for part in iter {
        current = Expr::And(Box::new(current), Box::new(part));
    }
    current
}

fn or_predicates(parts: Vec<Expr>) -> Expr {
    let mut iter = parts.into_iter();
    let mut current = iter.next().expect("or predicate requires a part");
    for part in iter {
        current = Expr::Or(Box::new(current), Box::new(part));
    }
    current
}

fn build_keyset_predicate(
    order: &[KeysetOrderKey],
    values: &[KeysetCursorValue],
) -> Result<Expr, String> {
    if order.is_empty() || order.len() != values.len() {
        return Err("keyset predicate requires matching non-empty order and values".to_string());
    }
    let mut literals = Vec::with_capacity(values.len());
    for value in values {
        literals.push(keyset_literal(value)?);
    }
    let mut alternatives = Vec::with_capacity(order.len());
    for index in 0..order.len() {
        let mut parts = Vec::with_capacity(index + 1);
        for prefix in 0..index {
            parts.push(Expr::Compare {
                op: "=".to_string(),
                left: Box::new(keyset_field_path(&order[prefix].field)),
                right: Box::new(literals[prefix].clone()),
            });
        }
        parts.push(Expr::Compare {
            op: order[index].direction.comparison_op().to_string(),
            left: Box::new(keyset_field_path(&order[index].field)),
            right: Box::new(literals[index].clone()),
        });
        alternatives.push(and_predicates(parts));
    }
    Ok(or_predicates(alternatives))
}

fn build_keyset(
    target: &str,
    request: &ODataRequest,
    semantic: &ResolvedSemanticRelation,
    scan_alias: Option<&str>,
    output_dialect: Dialect,
    context: Option<&RewriteContext<'_>>,
) -> Result<(Option<ParsedOdataKeyset>, Option<Expr>), String> {
    let has_token = request.skiptoken.is_some();
    if request.orderby.is_empty() {
        if has_token {
            return Err(odata_err(
                "`$skiptoken` requires deterministic `$orderby` including primary key fields",
            ));
        }
        return Ok((None, None));
    }
    let Some(context) = context else {
        if has_token {
            return Err(odata_err(
                "`$skiptoken` requires a RewriteContext with a SemanticProvider",
            ));
        }
        return Ok((None, None));
    };
    let provider = context.semantic.ok_or_else(|| {
        odata_err("`$skiptoken` requires a RewriteContext with a SemanticProvider")
    })?;
    let snapshot = provider
        .active_snapshot()
        .map_err(|error| {
            odata_err(format!(
                "load semantic snapshot for `$skiptoken`: {}",
                error.message
            ))
        })?
        .ok_or_else(|| {
            odata_err("`$skiptoken` requires an active semantic snapshot")
        })?;
    let alias = scan_alias.unwrap_or("");
    let columns = &semantic.columns;
    let mut order = Vec::new();
    let mut kinds = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    let mut invalid_reason: Option<String> = None;
    for term in &request.orderby {
        let path = match &term.expr {
            Expr::Path(path) if !path.is_empty() => path,
            _ => {
                invalid_reason = Some(
                    "`$orderby` keyset terms must be direct scalar field paths".to_string(),
                );
                break;
            }
        };
        let Some(column) = resolve_keyset_column(path, columns, target, alias) else {
            invalid_reason = Some(format!(
                "`$orderby` field `{}` does not resolve",
                path.join(".")
            ));
            break;
        };
        if column.kind == ResolvedColumnKind::Collection {
            invalid_reason = Some(format!(
                "`$orderby` field `{}` is a collection projection and is not stable for keyset pagination",
                path.join(".")
            ));
            break;
        }
        let Some(field_def) = find_keyset_field_def(&snapshot, &semantic.object_id, column) else {
            invalid_reason = Some(format!(
                "`$orderby` field `{}` metadata is unavailable for keyset pagination",
                path.join(".")
            ));
            break;
        };
        if field_def.nullable {
            invalid_reason = Some(format!(
                "`$orderby` field `{}` is nullable and is not stable for keyset pagination",
                field_def.id
            ));
            break;
        }
        let Some(kind) = keyset_field_kind(&snapshot, &field_def.type_name) else {
            invalid_reason = Some(format!(
                "`$orderby` field `{}` type `{}` is not supported for keyset pagination",
                field_def.id, field_def.type_name
            ));
            break;
        };
        let canonical = column.field_id.clone();
        if !seen.insert(canonical.to_ascii_lowercase()) {
            invalid_reason = Some(format!(
                "`$orderby` repeats field `{canonical}`"
            ));
            break;
        }
        order.push(KeysetOrderKey {
            field: canonical,
            direction: if term.ascending {
                SortDirection::Asc
            } else {
                SortDirection::Desc
            },
        });
        kinds.push(kind);
    }
    if let Some(reason) = invalid_reason {
        if has_token {
            return Err(odata_err(format!(
                "`$skiptoken` requires deterministic `$orderby`: {reason}"
            )));
        }
        return Ok((None, None));
    }
    let Some(primary_keys) = keyset_primary_key_fields(&snapshot, &semantic.object_id) else {
        if has_token {
            return Err(odata_err(
                "`$skiptoken` requires a target entity with a declared primary key",
            ));
        }
        return Ok((None, None));
    };
    for primary in &primary_keys {
        let present = order.iter().any(|key| {
            key.field.eq_ignore_ascii_case(primary)
                || columns.iter().any(|column| {
                    column.field_id.eq_ignore_ascii_case(&key.field)
                        && column.matches_name(primary)
                })
        });
        if !present {
            if has_token {
                return Err(odata_err(format!(
                    "`$skiptoken` requires deterministic `$orderby` including primary key field `{primary}`"
                )));
            }
            return Ok((None, None));
        }
    }
    let filter_fingerprint = query_filter_fingerprint(
        request.filter_text.as_deref(),
        request.search_text.as_deref(),
    );
    let scope = semantic_scope_for_context(Some(context), output_dialect)?;
    let scope_fingerprint = format!(
        "{}|{}|{}",
        output_dialect.name(),
        scope.deployment.as_deref().unwrap_or(""),
        scope.tenant.as_deref().unwrap_or("")
    );
    let binding = KeysetCursorBinding {
        snapshot_id: snapshot.snapshot_id.clone(),
        content_hash: snapshot.content_hash.clone(),
        object_id: semantic.object_id.clone(),
        order: order.clone(),
        filter_fingerprint: filter_fingerprint.clone(),
        scope: scope_fingerprint.clone(),
    };
    let mut current_values = None;
    let mut predicate = None;
    if let Some(token) = &request.skiptoken {
        let payload = decode_keyset_cursor(token)
            .map_err(|error| odata_err(format!("`$skiptoken` {error}")))?;
        payload
            .validate_binding(&binding)
            .map_err(|error| odata_err(format!("`$skiptoken` {error}")))?;
        for (index, (value, kind)) in payload.values.iter().zip(kinds.iter()).enumerate() {
            let compatible = matches!(
                (kind, value),
                (KeysetFieldKind::Bool, KeysetCursorValue::Bool(_))
                    | (KeysetFieldKind::Int, KeysetCursorValue::Int(_))
                    | (KeysetFieldKind::Number, KeysetCursorValue::Number(_))
                    | (KeysetFieldKind::Text, KeysetCursorValue::Text(_))
            );
            if !compatible {
                return Err(odata_err(format!(
                    "`$skiptoken` value[{index}] does not match order field `{}`",
                    order[index].field
                )));
            }
        }
        predicate = Some(
            build_keyset_predicate(&order, &payload.values)
                .map_err(|error| odata_err(format!("`$skiptoken` {error}")))?,
        );
        current_values = Some(payload.values);
    }
    Ok((
        Some(ParsedOdataKeyset {
            object_id: semantic.object_id.clone(),
            snapshot_id: snapshot.snapshot_id.clone(),
            content_hash: snapshot.content_hash.clone(),
            order,
            filter_fingerprint,
            scope: scope_fingerprint,
            current_values,
        }),
        predicate,
    ))
}

fn odata_table_name(table: &dendro_ir::meta::TableName) -> String {
    match &table.schema {
        Some(schema) if !schema.is_empty() => format!("{schema}.{}", table.name),
        _ => table.name.clone(),
    }
}

fn authorize_lambda_member(
    semantic: &ResolvedSemanticRelation,
    roles: &BTreeSet<String>,
    column: &dendro_ir::semantic::ResolvedSemanticCollectionColumn,
) -> Result<(), String> {
    let names = [column.field_id.as_str(), column.logical_name.as_str()];
    let mut allow = false;
    for policy in &semantic.policies {
        let action_ok = policy.actions.is_empty()
            || policy
                .actions
                .iter()
                .any(|action| action.eq_ignore_ascii_case("read"));
        if !action_ok {
            continue;
        }
        let role_ok = policy.roles.is_empty()
            || policy
                .roles
                .iter()
                .any(|role| roles.iter().any(|candidate| candidate.eq_ignore_ascii_case(role)));
        if !role_ok {
            continue;
        }
        if policy.fields.is_empty() && policy.condition.is_some() {
            continue;
        }
        let field_matches = policy.fields.is_empty()
            || policy.fields.iter().any(|reference| {
                let field = reference
                    .rsplit_once('#')
                    .map(|(_, field)| field)
                    .unwrap_or(reference);
                names.iter().any(|candidate| candidate.eq_ignore_ascii_case(field))
            });
        if !field_matches {
            continue;
        }
        if policy.effect == PolicyEffect::Deny {
            return Err(format!(
                "semantic policy denied lambda field `{}` on `{}` by policy `{}`",
                column.field_id, semantic.object_id, policy.id
            ));
        }
        allow = true;
    }
    if column.sensitive && !allow {
        return Err(format!(
            "semantic policy denied sensitive lambda field `{}` on `{}`: no matching allow policy",
            column.field_id, semantic.object_id
        ));
    }
    Ok(())
}

fn lambda_collection_attrs(
    collection: &ResolvedSemanticCollection,
    counter: usize,
) -> Result<(Vec<Vec<String>>, BTreeMap<String, Attr>), String> {
    if collection.member_columns.is_empty()
        || collection.member_columns.len() != collection.parent_fields.len()
    {
        return Err(odata_err(format!(
            "lambda collection `{}` has malformed join columns",
            collection.name
        )));
    }
    let hops: Vec<_> = if collection.hops.is_empty() {
        return Err(odata_err(format!(
            "lambda collection `{}` has no resolved hop metadata",
            collection.name
        )));
    } else {
        collection.hops.clone()
    };
    let root_parent_fields = hops[0].parent_fields.clone();
    let mut parent_paths = Vec::with_capacity(root_parent_fields.len());
    for reference in &root_parent_fields {
        let field = reference
            .rsplit_once('#')
            .map(|(_, field)| field)
            .unwrap_or(reference);
        if field.trim().is_empty() {
            return Err(odata_err(format!(
                "lambda collection `{}` parent field reference `{reference}` is malformed",
                collection.name
            )));
        }
        parent_paths.push(vec![field.to_string()]);
    }
    let mut attrs = BTreeMap::new();
    let alias = format!("__dendro_lambda_{counter}");
    attrs.insert(
        "relation".to_string(),
        Attr::Str(odata_table_name(&collection.physical_relation)),
    );
    attrs.insert("alias".to_string(), Attr::Str(alias));
    attrs.insert(
        "member_len".to_string(),
        Attr::Int(collection.member_columns.len() as i64),
    );
    for (index, column) in collection.member_columns.iter().enumerate() {
        attrs.insert(format!("member.{index}"), Attr::Str(column.clone()));
    }
    if hops.len() > 1 {
        attrs.insert("hop_len".to_string(), Attr::Int(hops.len() as i64));
        for (hop_index, hop) in hops.iter().enumerate() {
            let base = format!("hop.{hop_index}");
            attrs.insert(
                format!("{base}.collection"),
                Attr::Str(hop.collection.clone()),
            );
            attrs.insert(
                format!("{base}.relation"),
                Attr::Str(odata_table_name(&hop.physical_relation)),
            );
            attrs.insert(
                format!("{base}.alias"),
                Attr::Str(format!("__dendro_lambda_{counter}_{hop_index}")),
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
            if hop_index > 0 {
                attrs.insert(
                    format!("{base}.parent_len"),
                    Attr::Int(hop.parent_columns.len() as i64),
                );
                for (parent_index, column) in hop.parent_columns.iter().enumerate() {
                    attrs.insert(
                        format!("{base}.parent.{parent_index}"),
                        Attr::Str(column.clone()),
                    );
                }
            }
        }
    }
    Ok((parent_paths, attrs))
}

struct LambdaResolver<'a> {
    semantic: &'a ResolvedSemanticRelation,
    snapshot: Option<Arc<SemanticCatalogSnapshot>>,
    roles: BTreeSet<String>,
    counter: usize,
}

impl<'a> LambdaResolver<'a> {
    fn resolve_expr(&mut self, expr: Expr) -> Result<Expr, String> {
        match expr {
            Expr::Literal(_) | Expr::Path(_) | Expr::CollectionPredicate(_) => Ok(expr),
            Expr::Lambda {
                collection,
                quantifier,
                variable,
                predicate,
            } => self.resolve_lambda(collection, quantifier, variable, *predicate),
            Expr::Compare { op, left, right } => Ok(Expr::Compare {
                op,
                left: Box::new(self.resolve_expr(*left)?),
                right: Box::new(self.resolve_expr(*right)?),
            }),
            Expr::And(left, right) => Ok(Expr::And(
                Box::new(self.resolve_expr(*left)?),
                Box::new(self.resolve_expr(*right)?),
            )),
            Expr::Or(left, right) => Ok(Expr::Or(
                Box::new(self.resolve_expr(*left)?),
                Box::new(self.resolve_expr(*right)?),
            )),
            Expr::Not(inner) => Ok(Expr::Not(Box::new(self.resolve_expr(*inner)?))),
            Expr::IsNull { expr, negated } => Ok(Expr::IsNull {
                expr: Box::new(self.resolve_expr(*expr)?),
                negated,
            }),
            Expr::In {
                expr,
                values,
                negated,
            } => Ok(Expr::In {
                expr: Box::new(self.resolve_expr(*expr)?),
                values: values
                    .into_iter()
                    .map(|value| self.resolve_expr(value))
                    .collect::<Result<Vec<_>, _>>()?,
                negated,
            }),
            Expr::Between {
                expr,
                low,
                high,
                negated,
            } => Ok(Expr::Between {
                expr: Box::new(self.resolve_expr(*expr)?),
                low: Box::new(self.resolve_expr(*low)?),
                high: Box::new(self.resolve_expr(*high)?),
                negated,
            }),
            Expr::Arith { op, left, right } => Ok(Expr::Arith {
                op,
                left: Box::new(self.resolve_expr(*left)?),
                right: Box::new(self.resolve_expr(*right)?),
            }),
            Expr::Neg(inner) => Ok(Expr::Neg(Box::new(self.resolve_expr(*inner)?))),
            Expr::Func { name, args } => Ok(Expr::Func {
                name,
                args: args
                    .into_iter()
                    .map(|arg| self.resolve_expr(arg))
                    .collect::<Result<Vec<_>, _>>()?,
            }),
            Expr::Search {
                fields,
                query,
                language,
            } => Ok(Expr::Search {
                fields: fields
                    .into_iter()
                    .map(|field| self.resolve_expr(field))
                    .collect::<Result<Vec<_>, _>>()?,
                query,
                language,
            }),
        }
    }

    fn resolve_lambda(
        &mut self,
        collection_path: Vec<String>,
        quantifier: String,
        variable: String,
        predicate: Expr,
    ) -> Result<Expr, String> {
        let path_lower: Vec<String> = collection_path
            .iter()
            .map(|segment| segment.to_ascii_lowercase())
            .collect();
        let Some(collection) = self.semantic.collections.iter().find(|collection| {
            let hops: Vec<String> = if collection.hops.is_empty() {
                vec![collection.name.to_ascii_lowercase()]
            } else {
                collection
                    .hops
                    .iter()
                    .map(|hop| hop.collection.to_ascii_lowercase())
                    .collect()
            };
            hops == path_lower || collection.name.eq_ignore_ascii_case(&collection_path.join("/"))
        }) else {
            return Err(odata_err(format!(
                "lambda collection `{}` is not exposed by target `{}` (select the collection on the view or derive a collection projection)",
                collection_path.join("/"),
                self.semantic.object_id
            )));
        };
        let (member_path, op, literal_kind, literal_value) =
            parse_lambda_predicate(&predicate, &variable, collection)?;
        let field_name = member_path.join(".");
        let column = collection
            .columns
            .iter()
            .find(|column| {
                column.field_id.eq_ignore_ascii_case(&field_name)
                    || column.logical_name.eq_ignore_ascii_case(&field_name)
                    || (member_path.len() == 1
                        && (column.field_id.eq_ignore_ascii_case(&field_name)
                            || column.logical_name.eq_ignore_ascii_case(&field_name)))
            })
            .ok_or_else(|| {
                odata_err(format!(
                    "lambda field `{field_name}` does not exist on collection `{}`",
                    collection.name
                ))
            })?;
        authorize_lambda_member(self.semantic, &self.roles, column)?;
        let (parent_paths, attrs) = lambda_collection_attrs(collection, self.counter)?;
        self.counter += 1;
        let _ = self.snapshot.as_ref();
        Ok(Expr::CollectionPredicate(Box::new(CollectionPredicateSpec {
            quantifier,
            parent_paths,
            attrs,
            field: column.physical_column.clone(),
            operator: op,
            literal_kind,
            literal_value,
        })))
    }
}

fn parse_lambda_predicate(
    predicate: &Expr,
    variable: &str,
    collection: &ResolvedSemanticCollection,
) -> Result<(Vec<String>, String, String, Option<String>), String> {
    let extract_path = |expr: &Expr| -> Option<Vec<String>> {
        let Expr::Path(parts) = expr else {
            return None;
        };
        if parts.len() < 2 || !parts[0].eq_ignore_ascii_case(variable) {
            return None;
        }
        Some(parts[1..].to_vec())
    };
    match predicate {
        Expr::Compare { op, left, right } => {
            let (member_path, actual_op, literal) = if let Some(path) = extract_path(left) {
                (path, op.as_str(), right.as_ref())
            } else if let Some(path) = extract_path(right) {
                let flipped = match op.as_str() {
                    "=" => "=",
                    "<>" => "<>",
                    "<" => ">",
                    "<=" => ">=",
                    ">" => "<",
                    ">=" => "<=",
                    other => other,
                };
                (path, flipped, left.as_ref())
            } else {
                return Err(odata_err(format!(
                    "lambda predicate on collection `{}` must compare `{variable}/field` with a literal",
                    collection.name
                )));
            };
            if !matches!(actual_op, "=" | "<>" | "<" | "<=" | ">" | ">=") {
                return Err(odata_err(format!(
                    "lambda predicate operator `{actual_op}` is not supported"
                )));
            }
            let Expr::Literal(literal) = literal else {
                return Err(odata_err(
                    "lambda predicate must compare a member field with a literal value",
                ));
            };
            let (kind, value) = match literal {
                Literal::Int(value) => ("int", Some(value.clone())),
                Literal::Float(value) => ("float", Some(value.clone())),
                Literal::Str(value) => ("text", Some(value.clone())),
                Literal::Bool(value) => ("bool", Some(if *value { "true" } else { "false" }.to_string())),
                Literal::Null => {
                    if !matches!(actual_op, "=" | "<>") {
                        return Err(odata_err(
                            "lambda null comparison supports only eq/ne",
                        ));
                    }
                    ("null", None)
                }
            };
            Ok((member_path, actual_op.to_string(), kind.to_string(), value))
        }
        Expr::IsNull { expr, negated } => {
            let Some(member_path) = extract_path(expr) else {
                return Err(odata_err(format!(
                    "lambda null predicate must reference `{variable}/field`"
                )));
            };
            Ok((
                member_path,
                if *negated { "<>" } else { "=" }.to_string(),
                "null".to_string(),
                None,
            ))
        }
        _ => Err(odata_err(format!(
            "lambda `{}` predicate on collection `{}` must be a single comparison or null test",
            variable, collection.name
        ))),
    }
}

fn search_root_entity<'a>(
    snapshot: &'a SemanticCatalogSnapshot,
    object_id: &str,
) -> Option<&'a dendro_ir::semantic::EntityDef> {
    if let Some(entity_id) = object_id.strip_prefix("entity:") {
        return snapshot.entities.get(entity_id);
    }
    if let Some(view_id) = object_id.strip_prefix("view:") {
        let view = snapshot.views.get(view_id)?;
        return search_root_entity(snapshot, &view.target);
    }
    if let Some(aggregate_id) = object_id.strip_prefix("aggregate:") {
        let aggregate = snapshot.aggregates.get(aggregate_id)?;
        return search_root_entity(snapshot, &aggregate.root);
    }
    None
}

fn search_primary_key_field(
    snapshot: &SemanticCatalogSnapshot,
    object_id: &str,
    resolution: &ResolvedSemanticRelation,
) -> Result<(String, String), String> {
    let entity = search_root_entity(snapshot, object_id).ok_or_else(|| {
        odata_err(format!(
            "`$search` target `{object_id}` has no root semantic entity for primary-key filtering"
        ))
    })?;
    let primary = entity
        .keys
        .iter()
        .find(|key| key.primary)
        .ok_or_else(|| {
            odata_err(format!(
                "`$search` external lane requires a primary key on entity `{}`",
                entity.id
            ))
        })?;
    if primary.fields.len() != 1 {
        return Err(odata_err(format!(
            "`$search` external lane requires a single-column primary key on entity `{}`",
            entity.id
        )));
    }
    let key_field = primary.fields[0].clone();
    let column = resolution
        .columns
        .iter()
        .find(|column| {
            column.field_id.eq_ignore_ascii_case(&key_field)
                || column.logical_name.eq_ignore_ascii_case(&key_field)
                || column
                    .aliases
                    .iter()
                    .any(|alias| alias.eq_ignore_ascii_case(&key_field))
        })
        .ok_or_else(|| {
            odata_err(format!(
                "`$search` target `{object_id}` does not expose primary key field `{key_field}`"
            ))
        })?;
    Ok((column.field_id.clone(), column.type_name.clone()))
}

fn search_key_literal(
    record_key: &str,
    type_name: &str,
    object_id: &str,
) -> Result<Literal, String> {
    let trimmed = record_key.trim();
    if trimmed.is_empty() {
        return Err(odata_err(format!(
            "search provider returned an empty record key for `{object_id}`"
        )));
    }
    let base = type_name
        .trim()
        .split('(')
        .next()
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    match base.as_str() {
        "int" | "integer" | "bigint" | "smallint" | "tinyint" | "mediumint" | "int2"
        | "int4" | "int8" | "serial" | "bigserial" => trimmed
            .parse::<i64>()
            .map(|value| Literal::Int(value.to_string()))
            .map_err(|_| {
                odata_err(format!(
                    "search provider returned non-integer record key `{record_key}` for `{object_id}`"
                ))
            }),
        "bool" | "boolean" => match trimmed {
            "true" | "TRUE" | "True" => Ok(Literal::Bool(true)),
            "false" | "FALSE" | "False" => Ok(Literal::Bool(false)),
            _ => Err(odata_err(format!(
                "search provider returned non-boolean record key `{record_key}` for `{object_id}`"
            ))),
        },
        _ => Ok(Literal::Str(trimmed.to_string())),
    }
}

fn build_search_predicate(
    semantic: &ResolvedSemanticRelation,
    query: &str,
    output_dialect: Dialect,
    context: Option<&RewriteContext<'_>>,
) -> Result<Expr, String> {
    let context = context
        .ok_or_else(|| odata_err("`$search` requires a RewriteContext with a SemanticProvider"))?;
    let provider = context.semantic.ok_or_else(|| {
        odata_err("`$search` requires a RewriteContext with a SemanticProvider")
    })?;
    let snapshot = provider
        .active_snapshot()
        .map_err(|error| odata_err(format!("load semantic snapshot for `$search`: {}", error.message)))?
        .ok_or_else(|| {
            odata_err("`$search` requires an active semantic snapshot exposing search indexes")
        })?;
    let indexes = snapshot.search_indexes_for_target(&semantic.object_id);
    let index = match indexes.as_slice() {
        [] => {
            return Err(odata_err(format!(
                "no search index is declared for target `{}`",
                semantic.object_id
            )))
        }
        [single] => *single,
        many => {
            return Err(odata_err(format!(
                "multiple search indexes are declared for target `{}` ({}); `$search` requires a single index",
                semantic.object_id,
                many.iter()
                    .map(|index| index.id.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            )))
        }
    };
    let roles: std::collections::BTreeSet<String> = context
        .access
        .map(|access| access.roles.iter().cloned().collect())
        .unwrap_or_default();
    authorize_search_index_fields(semantic, &roles, &index.fields)?;
    match index.lane {
        SearchLane::DbNative => {
            resolve_search_lane(
                output_dialect,
                Some(SearchLane::DbNative),
                context.search_provider.is_some(),
            )
            .map_err(|error| odata_err(format!("`$search` {}", error.message)))?;
            let fields = index
                .fields
                .iter()
                .map(|field| {
                    Expr::Path(
                        field
                            .split('.')
                            .filter(|part| !part.is_empty())
                            .map(str::to_string)
                            .collect(),
                    )
                })
                .collect();
            Ok(Expr::Search {
                fields,
                query: query.to_string(),
                language: Some(index.language.clone()),
            })
        }
        SearchLane::External => {
            let expected = index.provider.as_deref().ok_or_else(|| {
                odata_err(format!(
                    "external search index `{}` has no provider configured",
                    index.id
                ))
            })?;
            let search_provider = context.search_provider.ok_or_else(|| {
                odata_err(format!(
                    "external search index `{}` requires an injected SearchProvider `{expected}`",
                    index.id
                ))
            })?;
            if !search_provider
                .provider_name()
                .eq_ignore_ascii_case(expected)
            {
                return Err(odata_err(format!(
                    "search provider mismatch for index `{}`: expected `{expected}`, got `{}`",
                    index.id,
                    search_provider.provider_name()
                )));
            }
            resolve_search_lane(
                output_dialect,
                Some(SearchLane::External),
                true,
            )
            .map_err(|error| odata_err(format!("`$search` {}", error.message)))?;
            let capabilities = search_provider.capabilities();
            let scope = semantic_scope_for_context(Some(context), output_dialect)?;
            if scope.tenant.is_some() && !capabilities.supports_tenant_isolation {
                return Err(odata_err(format!(
                    "search provider `{expected}` does not support tenant isolation required by scope"
                )));
            }
            if scope.deployment.is_some() && !capabilities.supports_deployment_isolation {
                return Err(odata_err(format!(
                    "search provider `{expected}` does not support deployment isolation required by scope"
                )));
            }
            let request = SearchRequest {
                index_id: index.id.clone(),
                target: semantic.object_id.clone(),
                query: query.to_string(),
                fields: index.fields.clone(),
                language: index.language.clone(),
                limit: None,
                offset: 0,
                roles: roles.iter().cloned().collect(),
                tenant: scope.tenant.clone(),
                deployment: scope.deployment.clone(),
                provider: Some(expected.to_string()),
            };
            let response = search_provider.search(&request).map_err(|error| {
                odata_err(format!(
                    "search provider `{expected}` failed for index `{}`: {}",
                    index.id, error.message
                ))
            })?;
            if response.provider.trim().is_empty()
                || !response.provider.eq_ignore_ascii_case(expected)
            {
                return Err(odata_err(format!(
                    "search provider response names `{}`, expected `{expected}`",
                    response.provider
                )));
            }
            let (key_field, key_type) =
                search_primary_key_field(&snapshot, &semantic.object_id, semantic)?;
            let mut seen = std::collections::BTreeSet::new();
            let mut values = Vec::with_capacity(response.hits.len());
            for hit in &response.hits {
                if !hit.score.is_finite() || hit.score < 0.0 {
                    return Err(odata_err(format!(
                        "search provider `{expected}` returned an invalid score for key `{}`",
                        hit.record_key
                    )));
                }
                let key = hit.record_key.trim();
                if key.is_empty() {
                    return Err(odata_err(format!(
                        "search provider `{expected}` returned an empty record key for `{}`",
                        semantic.object_id
                    )));
                }
                if !seen.insert(key.to_string()) {
                    return Err(odata_err(format!(
                        "search provider `{expected}` returned duplicate record key `{key}`"
                    )));
                }
                values.push(Expr::Literal(search_key_literal(
                    key,
                    &key_type,
                    &semantic.object_id,
                )?));
            }
            if values.is_empty() {
                return Ok(Expr::Literal(Literal::Bool(false)));
            }
            Ok(Expr::In {
                expr: Box::new(Expr::Path(vec![key_field])),
                values,
                negated: false,
            })
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn append_expand_spec(
    expand: &ExpandSpec,
    parent_collection: Option<&str>,
    output_prefix: &str,
    target: &str,
    semantic: &ResolvedSemanticRelation,
    columns: &[ResolvedSemanticColumn],
    output_names: &mut BTreeSet<String>,
    items: &mut Vec<SelectItem>,
    projected_fields: &mut Vec<String>,
) -> Result<ODataExpandedCollection, String> {
    if let Some(parent) = parent_collection {
        let Some(definition) = semantic
            .collections
            .iter()
            .find(|collection| collection.name.eq_ignore_ascii_case(&expand.collection))
        else {
            return Err(odata_err(format!(
                "nested `$expand` collection `{}` is not exposed by target view `{target}`",
                expand.collection
            )));
        };
        let hops: Vec<String> = if definition.hops.is_empty() {
            vec![definition.name.clone()]
        } else {
            definition
                .hops
                .iter()
                .map(|hop| hop.collection.clone())
                .collect()
        };
        let parent_matches = hops.len() >= 2
            && hops[hops.len() - 2].eq_ignore_ascii_case(parent);
        if !parent_matches {
            return Err(odata_err(format!(
                "nested `$expand` collection `{}` is not a child collection of `{parent}`",
                expand.collection
            )));
        }
    }
    let prefix = format!("{}.", expand.collection);
    let collection_columns: Vec<_> = columns
        .iter()
        .filter(|column| {
            column
                .field_id
                .to_ascii_lowercase()
                .starts_with(&prefix.to_ascii_lowercase())
        })
        .collect();
    if collection_columns.is_empty() {
        return Err(odata_err(format!(
            "`$expand` collection `{}` is not exposed by target view `{target}`",
            expand.collection
        )));
    }
    let mut selected_columns = Vec::new();
    match &expand.fields {
        None => selected_columns.extend(collection_columns.iter().copied()),
        Some(fields) => {
            for field in fields {
                let normalized = field
                    .split('/')
                    .map(str::trim)
                    .filter(|part| !part.is_empty())
                    .collect::<Vec<_>>()
                    .join(".");
                let full_field = if normalized
                    .to_ascii_lowercase()
                    .starts_with(&prefix.to_ascii_lowercase())
                {
                    normalized.clone()
                } else {
                    format!("{}.{}", expand.collection, normalized)
                };
                let found = collection_columns
                    .iter()
                    .find(|column| {
                        column.field_id.eq_ignore_ascii_case(&full_field)
                            || column.logical_name.eq_ignore_ascii_case(&normalized)
                    })
                    .copied()
                    .ok_or_else(|| {
                        odata_err(format!(
                            "`$expand` field `{}` is not exposed on collection `{}`",
                            field, expand.collection
                        ))
                    })?;
                if !selected_columns.iter().any(
                    |existing: &&ResolvedSemanticColumn| existing.field_id == found.field_id,
                ) {
                    selected_columns.push(found);
                }
            }
        }
    }
    let mut expanded_fields = Vec::new();
    for column in selected_columns {
        let suffix = column
            .field_id
            .strip_prefix(&prefix)
            .or_else(|| {
                column
                    .field_id
                    .to_ascii_lowercase()
                    .starts_with(&prefix.to_ascii_lowercase())
                    .then(|| &column.field_id[prefix.len()..])
            })
            .unwrap_or(&column.field_id);
        let alias = format!(
            "{}_{}",
            output_prefix,
            suffix.replace(['.', '/', '-'], "_")
        );
        validate_output_alias(&alias)?;
        if !output_names.insert(alias.to_ascii_lowercase()) {
            return Err(odata_err(format!(
                "duplicate projected output name `{alias}` from `$expand={}`",
                expand.collection
            )));
        }
        let path = column
            .field_id
            .split('.')
            .map(str::to_string)
            .collect::<Vec<_>>();
        items.push(SelectItem::Expr {
            expr: Expr::Path(path),
            alias: Some(alias.clone()),
        });
        projected_fields.push(alias.clone());
        expanded_fields.push(alias);
    }
    let mut children = Vec::new();
    for child in &expand.children {
        let nested_prefix = format!("{}_{}", output_prefix, child.collection);
        children.push(append_expand_spec(
            child,
            Some(&expand.collection),
            &nested_prefix,
            target,
            semantic,
            columns,
            output_names,
            items,
            projected_fields,
        )?);
    }
    Ok(ODataExpandedCollection {
        collection: expand.collection.clone(),
        fields: expanded_fields,
        children,
    })
}

fn validate_output_alias(alias: &str) -> Result<(), String> {
    let mut chars = alias.chars();
    let Some(first) = chars.next() else {
        return Err(odata_err("projected output name must be non-empty"));
    };
    if !(first.is_ascii_alphabetic() || first == '_')
        || !chars.all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
    {
        return Err(odata_err(format!(
            "projected output name `{alias}` is not an ASCII identifier"
        )));
    }
    Ok(())
}

fn output_alias(segments: &[String]) -> Result<String, String> {
    let alias = segments
        .iter()
        .map(|segment| segment.replace('.', "_"))
        .collect::<Vec<_>>()
        .join("_");
    validate_output_alias(&alias)?;
    Ok(alias)
}

pub(crate) fn percent_decode(input: &str) -> Result<String, String> {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0usize;
    while index < bytes.len() {
        match bytes[index] {
            b'%' => {
                if index + 2 >= bytes.len() {
                    return Err(odata_err(format!("invalid percent-encoding in `{input}`")));
                }
                let hex = std::str::from_utf8(&bytes[index + 1..index + 3])
                    .map_err(|_| odata_err(format!("invalid percent-encoding in `{input}`")))?;
                let value = u8::from_str_radix(hex, 16)
                    .map_err(|_| odata_err(format!("invalid percent-encoding `%{hex}`")))?;
                out.push(value);
                index += 3;
            }
            b'+' => {
                out.push(b' ');
                index += 1;
            }
            byte => {
                out.push(byte);
                index += 1;
            }
        }
    }
    String::from_utf8(out).map_err(|_| odata_err("percent-decoded query option is not valid UTF-8"))
}

#[derive(Debug, Clone)]
struct ExpandSpec {
    collection: String,
    fields: Option<Vec<String>>,
    children: Vec<ExpandSpec>,
}

#[derive(Debug, Clone)]
struct OrderTerm {
    expr: Expr,
    ascending: bool,
}

#[derive(Debug, Clone)]
struct ApplyKey {
    path: Vec<String>,
    alias: String,
}

#[derive(Debug, Clone)]
struct ApplyAggregate {
    source: Option<Vec<String>>,
    function: String,
    alias: String,
}

#[derive(Debug, Clone)]
enum ApplyTransform {
    Filter(Expr),
    GroupBy {
        keys: Vec<ApplyKey>,
        aggregates: Vec<ApplyAggregate>,
    },
}

#[derive(Debug, Clone)]
struct ODataRequest {
    filter: Option<Expr>,
    filter_text: Option<String>,
    search: Option<String>,
    search_text: Option<String>,
    select: Option<Vec<Vec<String>>>,
    select_is_star: bool,
    expand: Vec<ExpandSpec>,
    orderby: Vec<OrderTerm>,
    top: Option<i64>,
    skip: i64,
    skiptoken: Option<String>,
    apply: Option<Vec<ApplyTransform>>,
    apply_text: Option<String>,
    count: bool,
}

fn parse_query_options(query: &str) -> Result<ODataRequest, String> {
    let mut request = ODataRequest {
        filter: None,
        filter_text: None,
        search: None,
        search_text: None,
        select: None,
        select_is_star: false,
        expand: Vec::new(),
        orderby: Vec::new(),
        top: None,
        skip: 0,
        skiptoken: None,
        apply: None,
        apply_text: None,
        count: false,
    };
    let trimmed = query.trim();
    let trimmed = trimmed.strip_prefix('?').unwrap_or(trimmed);
    if trimmed.is_empty() {
        return Ok(request);
    }
    let mut seen = std::collections::BTreeSet::new();
    for part in trimmed.split('&') {
        if part.is_empty() {
            return Err(odata_err("empty query option"));
        }
        let (raw_key, raw_value) = part
            .split_once('=')
            .ok_or_else(|| odata_err(format!("query option `{part}` is missing `=`")))?;
        let key = percent_decode(raw_key)?;
        if !seen.insert(key.clone()) {
            return Err(odata_err(format!("duplicate query option `{key}`")));
        }
        let value = percent_decode(raw_value)?;
        match key.as_str() {
            "$filter" => {
                if value.trim().is_empty() {
                    return Err(odata_err("`$filter` must not be empty"));
                }
                request.filter_text = Some(value.trim().to_string());
                request.filter = Some(parse_filter_expression(&value)?);
            }
            "$search" => {
                let trimmed = value.trim();
                if trimmed.is_empty() {
                    return Err(odata_err("`$search` must not be empty"));
                }
                request.search_text = Some(trimmed.to_string());
                request.search = Some(trimmed.to_string());
            }
            "$skiptoken" => {
                let trimmed = value.trim();
                if trimmed.is_empty() {
                    return Err(odata_err("`$skiptoken` must not be empty"));
                }
                request.skiptoken = Some(trimmed.to_string());
            }
            "$apply" => {
                let trimmed = value.trim();
                if trimmed.is_empty() {
                    return Err(odata_err("`$apply` must not be empty"));
                }
                request.apply_text = Some(trimmed.to_string());
                request.apply = Some(parse_apply(trimmed)?);
            }
            "$select" => {
                let (is_star, items) = parse_select_list(&value)?;
                request.select_is_star = is_star;
                request.select = Some(if is_star { Vec::new() } else { items });
            }
            "$expand" => {
                request.expand = parse_expand_list(&value)?;
            }
            "$orderby" => {
                request.orderby = parse_orderby_list(&value)?;
            }
            "$top" => {
                request.top = Some(parse_non_negative_integer(&value, "$top")?);
            }
            "$skip" => {
                request.skip = parse_non_negative_integer(&value, "$skip")?;
            }
            "$count" => match value.trim().to_ascii_lowercase().as_str() {
                "true" => request.count = true,
                "false" => request.count = false,
                _ => {
                    return Err(odata_err(format!(
                        "`$count` must be `true` or `false`, got `{value}`"
                    )))
                }
            },
            other => {
                return Err(odata_err(format!(
                    "unsupported query option `{other}` (supported: $filter, $search, $select, $expand, $orderby, $top, $skip, $count, $skiptoken, $apply)"
                )))
            }
        }
    }
    if request.skiptoken.is_some() && request.skip > 0 {
        return Err(odata_err(
            "`$skiptoken` cannot be combined with `$skip`; use one pagination mechanism",
        ));
    }
    Ok(request)
}

fn parse_non_negative_integer(value: &str, option: &str) -> Result<i64, String> {
    let text = value.trim();
    if text.is_empty() || !text.chars().all(|ch| ch.is_ascii_digit()) {
        return Err(odata_err(format!(
            "`{option}` requires a non-negative integer, got `{value}`"
        )));
    }
    text.parse::<i64>()
        .map_err(|_| odata_err(format!("`{option}` value `{value}` is out of range")))
}

fn split_top_level(input: &str, delimiter: char) -> Result<Vec<&str>, String> {
    let mut parts = Vec::new();
    let mut start = 0usize;
    let mut depth = 0i32;
    let mut in_quote = false;
    let mut chars = input.char_indices().peekable();
    while let Some((index, ch)) = chars.next() {
        if in_quote {
            if ch == '\'' {
                if chars.peek().is_some_and(|(_, next)| *next == '\'') {
                    chars.next();
                } else {
                    in_quote = false;
                }
            }
            continue;
        }
        match ch {
            '\'' => in_quote = true,
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth < 0 {
                    return Err(odata_err("unbalanced `)` in query option"));
                }
            }
            c if c == delimiter && depth == 0 => {
                parts.push(&input[start..index]);
                start = index + ch.len_utf8();
            }
            _ => {}
        }
    }
    if in_quote {
        return Err(odata_err("unterminated string literal in query option"));
    }
    if depth != 0 {
        return Err(odata_err("unbalanced parentheses in query option"));
    }
    parts.push(&input[start..]);
    Ok(parts)
}

fn validate_path_segment(segment: &str, what: &str) -> Result<String, String> {
    let segment = segment.trim();
    if segment.is_empty() {
        return Err(odata_err(format!("{what} contains an empty path segment")));
    }
    if !segment
        .chars()
        .all(|ch| ch.is_ascii_alphanumeric() || ch == '_' || ch == '.')
    {
        return Err(odata_err(format!(
            "{what} path segment `{segment}` contains unsupported characters"
        )));
    }
    Ok(segment.to_string())
}

fn parse_select_path(raw: &str) -> Result<Vec<String>, String> {
    let segments = raw
        .split('/')
        .map(|segment| validate_path_segment(segment, "$select"))
        .collect::<Result<Vec<_>, _>>()?;
    if segments.is_empty() {
        return Err(odata_err("`$select` path must not be empty"));
    }
    Ok(segments)
}

fn parse_select_list(value: &str) -> Result<(bool, Vec<Vec<String>>), String> {
    let text = value.trim();
    if text.is_empty() {
        return Err(odata_err("`$select` must not be empty"));
    }
    let parts = split_top_level(text, ',')?;
    if parts.len() == 1 && parts[0].trim() == "*" {
        return Ok((true, Vec::new()));
    }
    let mut items = Vec::new();
    for part in parts {
        let trimmed = part.trim();
        if trimmed == "*" {
            return Err(odata_err("`$select=*` cannot be combined with fields"));
        }
        items.push(parse_select_path(trimmed)?);
    }
    if items.is_empty() {
        return Err(odata_err("`$select` requires at least one field"));
    }
    Ok((false, items))
}

fn parse_expand_list(value: &str) -> Result<Vec<ExpandSpec>, String> {
    parse_expand_list_depth(value, 0)
}

fn parse_expand_list_depth(value: &str, depth: usize) -> Result<Vec<ExpandSpec>, String> {
    if depth > 4 {
        return Err(odata_err("`$expand` nesting exceeds maximum depth 4"));
    }
    let text = value.trim();
    if text.is_empty() {
        return Err(odata_err("`$expand` must not be empty"));
    }
    let mut expands = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    for item in split_top_level(text, ',')? {
        let trimmed = item.trim();
        if trimmed.is_empty() {
            return Err(odata_err("`$expand` contains an empty item"));
        }
        let (collection, options) = if let Some(open) = trimmed.find('(') {
            if !trimmed.ends_with(')') {
                return Err(odata_err(format!(
                    "`$expand` item `{trimmed}` has unterminated options"
                )));
            }
            let name = trimmed[..open].trim();
            let inner = &trimmed[open + 1..trimmed.len() - 1];
            (name, Some(inner))
        } else {
            (trimmed, None)
        };
        let collection = validate_path_segment(collection, "$expand")?;
        if collection.contains('.') {
            return Err(odata_err(format!(
                "`$expand` collection `{collection}` must be a single segment"
            )));
        }
        if !seen.insert(collection.to_ascii_lowercase()) {
            return Err(odata_err(format!(
                "duplicate `$expand` collection `{collection}`"
            )));
        }
        let (fields, children) = match options {
            None => (None, Vec::new()),
            Some(inner) => {
                let inner = inner.trim();
                if inner.is_empty() {
                    return Err(odata_err(format!(
                        "`$expand={collection}` options must not be empty"
                    )));
                }
                let mut selected: Option<Option<Vec<String>>> = None;
                let mut children = Vec::new();
                let mut nested_seen = false;
                for option in split_top_level(inner, ';')? {
                    let option = option.trim();
                    if option.is_empty() {
                        return Err(odata_err(format!(
                            "`$expand={collection}` contains an empty option"
                        )));
                    }
                    let (key, raw_value) = option.split_once('=').ok_or_else(|| {
                        odata_err(format!("`$expand` option `{option}` is missing `=`"))
                    })?;
                    match key.trim() {
                        "$select" => {
                            if selected.is_some() {
                                return Err(odata_err(format!(
                                    "`$expand={collection}` repeats `$select`"
                                )));
                            }
                            let value = raw_value.trim();
                            if value == "*" {
                                selected = Some(None);
                            } else {
                                let parts = split_top_level(value, ',')?;
                                let mut fields = Vec::new();
                                for part in parts {
                                    let trimmed = part.trim();
                                    if trimmed.is_empty() {
                                        return Err(odata_err(format!(
                                            "`$expand={collection}` `$select` contains an empty field"
                                        )));
                                    }
                                    if trimmed.contains('(') || trimmed.contains(')') {
                                        return Err(odata_err(format!(
                                            "`$expand` `$select` field `{trimmed}` contains unsupported function/options"
                                        )));
                                    }
                                    fields.push(trimmed.to_string());
                                }
                                if fields.is_empty() {
                                    return Err(odata_err(format!(
                                        "`$expand={collection}` `$select` requires fields"
                                    )));
                                }
                                selected = Some(Some(fields));
                            }
                        }
                        "$expand" => {
                            if nested_seen {
                                return Err(odata_err(format!(
                                    "`$expand={collection}` repeats `$expand`"
                                )));
                            }
                            nested_seen = true;
                            children = parse_expand_list_depth(raw_value.trim(), depth + 1)?;
                        }
                        other => return Err(odata_err(format!(
                            "unsupported `$expand` option `{other}` (supported: $select, $expand)"
                        ))),
                    }
                }
                (selected.flatten(), children)
            }
        };
        expands.push(ExpandSpec {
            collection,
            fields,
            children,
        });
    }
    Ok(expands)
}

fn parse_orderby_list(value: &str) -> Result<Vec<OrderTerm>, String> {
    let text = value.trim();
    if text.is_empty() {
        return Err(odata_err("`$orderby` must not be empty"));
    }
    let mut terms = Vec::new();
    for part in split_top_level(text, ',')? {
        let trimmed = part.trim();
        if trimmed.is_empty() {
            return Err(odata_err("`$orderby` contains an empty term"));
        }
        let tokens = tokenize_filter(trimmed)?;
        let mut tokens = tokens;
        let mut ascending = true;
        if let Some(last) = tokens.last() {
            if let FilterTokenKind::Ident(word) = &last.kind {
                if word.eq_ignore_ascii_case("desc") {
                    ascending = false;
                    tokens.pop();
                } else if word.eq_ignore_ascii_case("asc") {
                    tokens.pop();
                }
            }
        }
        if tokens.is_empty() {
            return Err(odata_err(format!(
                "`$orderby` term `{trimmed}` lacks a property expression"
            )));
        }
        let expr = FilterParser::new(tokens).parse_full()?;
        terms.push(OrderTerm { expr, ascending });
    }
    if terms.is_empty() {
        return Err(odata_err("`$orderby` requires at least one term"));
    }
    Ok(terms)
}

fn split_ci_once<'a>(text: &'a str, needle: &str) -> Option<(&'a str, &'a str)> {
    let lower = text.to_ascii_lowercase();
    let position = lower.find(needle)?;
    Some((&text[..position], &text[position + needle.len()..]))
}

fn strip_apply_call<'a>(part: &'a str, name: &str) -> Option<&'a str> {
    let trimmed = part.trim();
    if trimmed.len() <= name.len() + 1 {
        return None;
    }
    if !trimmed[..name.len()].eq_ignore_ascii_case(name) {
        return None;
    }
    let remainder = &trimmed[name.len()..];
    if !remainder.starts_with('(') || !remainder.ends_with(')') {
        return None;
    }
    Some(&remainder[1..remainder.len() - 1])
}

fn parse_apply_path(raw: &str, what: &str) -> Result<Vec<String>, String> {
    let text = raw.trim();
    if text.is_empty() {
        return Err(odata_err(format!("{what} path must not be empty")));
    }
    if text.contains('(') || text.contains(')') {
        return Err(odata_err(format!(
            "{what} path `{text}` must be a direct property path"
        )));
    }
    parse_select_path(text)
}

fn parse_apply_key(raw: &str, used_names: &mut BTreeSet<String>) -> Result<ApplyKey, String> {
    let text = raw.trim();
    if text.is_empty() {
        return Err(odata_err("`groupby` contains an empty key"));
    }
    let (path_text, alias) = if let Some((path, alias)) = split_ci_once(text, " as ") {
        let alias = alias.trim();
        validate_output_alias(alias)?;
        (path.trim(), Some(alias.to_string()))
    } else {
        (text, None)
    };
    let path = parse_apply_path(path_text, "`groupby` key")?;
    let alias = alias.unwrap_or_else(|| {
        path.last()
            .cloned()
            .unwrap_or_else(|| "key".to_string())
    });
    validate_output_alias(&alias)?;
    if !used_names.insert(alias.to_ascii_lowercase()) {
        return Err(odata_err(format!(
            "`$apply` repeats output name `{alias}`"
        )));
    }
    Ok(ApplyKey { path, alias })
}

fn parse_apply_aggregates(
    inner: &str,
    used_names: &mut BTreeSet<String>,
) -> Result<Vec<ApplyAggregate>, String> {
    let text = inner.trim();
    if text.is_empty() {
        return Err(odata_err("`aggregate` must not be empty"));
    }
    let mut aggregates = Vec::new();
    for raw in split_top_level(text, ',')? {
        let item = raw.trim();
        if item.is_empty() {
            return Err(odata_err("`aggregate` contains an empty item"));
        }
        let (source, function, alias) = if item
            .get(.."$count".len())
            .is_some_and(|prefix| prefix.eq_ignore_ascii_case("$count"))
        {
            let rest = item["$count".len()..].trim();
            let mut pieces = rest.splitn(2, char::is_whitespace);
            let keyword = pieces.next().unwrap_or("");
            let alias = pieces.next().unwrap_or("").trim();
            if !keyword.eq_ignore_ascii_case("as") || alias.is_empty() {
                return Err(odata_err(
                    "`$count` aggregate requires `as <alias>`",
                ));
            }
            (None, "count".to_string(), alias)
        } else {
            let Some((path, rhs)) = split_ci_once(item, " with ") else {
                return Err(odata_err(format!(
                    "aggregate item `{item}` must use `<path> with <function> as <alias>`"
                )));
            };
            let Some((function, alias)) = split_ci_once(rhs, " as ") else {
                return Err(odata_err(format!(
                    "aggregate item `{item}` requires `as <alias>`"
                )));
            };
            let source = parse_apply_path(path, "aggregate source")?;
            let function = match function.trim().to_ascii_lowercase().as_str() {
                "sum" => "sum",
                "min" => "min",
                "max" => "max",
                "average" | "avg" => "avg",
                "countdistinct" => "count_distinct",
                other => {
                    return Err(odata_err(format!(
                        "unsupported aggregate function `{other}` (supported: sum, min, max, average/avg, countdistinct, $count)"
                    )))
                }
            };
            (Some(source), function.to_string(), alias.trim())
        };
        let alias = alias.trim();
        validate_output_alias(alias)?;
        if !used_names.insert(alias.to_ascii_lowercase()) {
            return Err(odata_err(format!(
                "`$apply` repeats output name `{alias}`"
            )));
        }
        aggregates.push(ApplyAggregate {
            source,
            function,
            alias: alias.to_string(),
        });
    }
    if aggregates.is_empty() {
        return Err(odata_err("`aggregate` requires at least one item"));
    }
    Ok(aggregates)
}

fn parse_apply_groupby(inner: &str) -> Result<ApplyTransform, String> {
    let text = inner.trim();
    if !text.starts_with('(') {
        return Err(odata_err(
            "`groupby` expects `((key1, key2), aggregate(...))`",
        ));
    }
    let parts = split_top_level(text, ',')?;
    if parts.is_empty() || parts.len() > 2 {
        return Err(odata_err(
            "`groupby` expects key list and optional aggregate(...)",
        ));
    }
    let keys_text = parts[0].trim();
    if !keys_text.starts_with('(') || !keys_text.ends_with(')') {
        return Err(odata_err("`groupby` key list must be parenthesized"));
    }
    let keys_inner = &keys_text[1..keys_text.len() - 1];
    if keys_inner.trim().is_empty() {
        return Err(odata_err("`groupby` requires at least one key"));
    }
    let mut used_names = BTreeSet::new();
    let mut keys = Vec::new();
    for raw in split_top_level(keys_inner, ',')? {
        keys.push(parse_apply_key(raw, &mut used_names)?);
    }
    let aggregates = if let Some(aggregate_part) = parts.get(1) {
        let part = aggregate_part.trim();
        let Some(aggregate_inner) = strip_apply_call(part, "aggregate") else {
            return Err(odata_err(format!(
                "`groupby` second argument `{part}` must be `aggregate(...)`"
            )));
        };
        parse_apply_aggregates(aggregate_inner, &mut used_names)?
    } else {
        Vec::new()
    };
    Ok(ApplyTransform::GroupBy { keys, aggregates })
}

fn parse_apply(value: &str) -> Result<Vec<ApplyTransform>, String> {
    let text = value.trim();
    if text.is_empty() {
        return Err(odata_err("`$apply` must not be empty"));
    }
    let mut transforms = Vec::new();
    let mut group_seen = false;
    for raw in split_top_level(text, '/')? {
        let part = raw.trim();
        if part.is_empty() {
            return Err(odata_err("`$apply` contains an empty transformation"));
        }
        if let Some(inner) = strip_apply_call(part, "filter") {
            if group_seen {
                return Err(odata_err(
                    "`$apply` transformations after groupby/aggregate are not supported",
                ));
            }
            let inner = inner.trim();
            if inner.is_empty() {
                return Err(odata_err("`$apply` filter transformation must not be empty"));
            }
            transforms.push(ApplyTransform::Filter(parse_filter_expression(inner)?));
        } else if let Some(inner) = strip_apply_call(part, "groupby") {
            if group_seen {
                return Err(odata_err(
                    "`$apply` supports at most one groupby/aggregate transformation",
                ));
            }
            group_seen = true;
            transforms.push(parse_apply_groupby(inner)?);
        } else if let Some(inner) = strip_apply_call(part, "aggregate") {
            if group_seen {
                return Err(odata_err(
                    "`$apply` supports at most one groupby/aggregate transformation",
                ));
            }
            group_seen = true;
            let mut used_names = BTreeSet::new();
            let aggregates = parse_apply_aggregates(inner, &mut used_names)?;
            transforms.push(ApplyTransform::GroupBy {
                keys: Vec::new(),
                aggregates,
            });
        } else {
            return Err(odata_err(format!(
                "unsupported `$apply` transformation `{part}` (supported: filter, groupby, aggregate)"
            )));
        }
    }
    if transforms.is_empty() {
        return Err(odata_err("`$apply` requires at least one transformation"));
    }
    Ok(transforms)
}

#[derive(Debug, Clone, PartialEq)]
enum FilterTokenKind {
    Ident(String),
    Number(String),
    Str(String),
    LParen,
    RParen,
    Comma,
    Slash,
    Colon,
    Minus,
}

#[derive(Debug, Clone)]
struct FilterToken {
    kind: FilterTokenKind,
    offset: usize,
}

fn tokenize_filter(input: &str) -> Result<Vec<FilterToken>, String> {
    let chars: Vec<char> = input.chars().collect();
    let mut offsets = Vec::with_capacity(chars.len() + 1);
    let mut byte = 0usize;
    for ch in &chars {
        offsets.push(byte);
        byte += ch.len_utf8();
    }
    offsets.push(byte);
    let mut tokens = Vec::new();
    let mut index = 0usize;
    while index < chars.len() {
        let ch = chars[index];
        if ch.is_whitespace() {
            index += 1;
            continue;
        }
        let offset = offsets[index];
        match ch {
            '\'' => {
                let mut value = String::new();
                let mut cursor = index + 1;
                let mut terminated = false;
                while cursor < chars.len() {
                    if chars[cursor] == '\'' {
                        if chars.get(cursor + 1) == Some(&'\'') {
                            value.push('\'');
                            cursor += 2;
                            continue;
                        }
                        cursor += 1;
                        terminated = true;
                        break;
                    }
                    value.push(chars[cursor]);
                    cursor += 1;
                }
                if !terminated {
                    return Err(odata_err(format!(
                        "unterminated string literal at byte {offset}"
                    )));
                }
                tokens.push(FilterToken {
                    kind: FilterTokenKind::Str(value),
                    offset,
                });
                index = cursor;
            }
            '(' => {
                tokens.push(FilterToken {
                    kind: FilterTokenKind::LParen,
                    offset,
                });
                index += 1;
            }
            ')' => {
                tokens.push(FilterToken {
                    kind: FilterTokenKind::RParen,
                    offset,
                });
                index += 1;
            }
            ',' => {
                tokens.push(FilterToken {
                    kind: FilterTokenKind::Comma,
                    offset,
                });
                index += 1;
            }
            '/' => {
                tokens.push(FilterToken {
                    kind: FilterTokenKind::Slash,
                    offset,
                });
                index += 1;
            }
            ':' => {
                tokens.push(FilterToken {
                    kind: FilterTokenKind::Colon,
                    offset,
                });
                index += 1;
            }
            '-' => {
                tokens.push(FilterToken {
                    kind: FilterTokenKind::Minus,
                    offset,
                });
                index += 1;
            }
            '0'..='9' => {
                let start = index;
                let mut dots = 0usize;
                while index < chars.len() && (chars[index].is_ascii_digit() || chars[index] == '.')
                {
                    if chars[index] == '.' {
                        dots += 1;
                    }
                    index += 1;
                }
                if dots > 1 || chars.get(index - 1) == Some(&'.') {
                    return Err(odata_err(format!(
                        "malformed numeric literal at byte {offset}"
                    )));
                }
                let text: String = chars[start..index].iter().collect();
                tokens.push(FilterToken {
                    kind: FilterTokenKind::Number(text),
                    offset,
                });
            }
            ch if ch.is_ascii_alphabetic() || ch == '_' => {
                let start = index;
                index += 1;
                while index < chars.len()
                    && (chars[index].is_ascii_alphanumeric()
                        || chars[index] == '_'
                        || chars[index] == '.')
                {
                    index += 1;
                }
                let text: String = chars[start..index].iter().collect();
                tokens.push(FilterToken {
                    kind: FilterTokenKind::Ident(text),
                    offset,
                });
            }
            other => {
                return Err(odata_err(format!(
                    "unsupported character `{other}` in filter at byte {offset}"
                )))
            }
        }
    }
    Ok(tokens)
}

fn parse_filter_expression(input: &str) -> Result<Expr, String> {
    let tokens = tokenize_filter(input)?;
    if tokens.is_empty() {
        return Err(odata_err("`$filter` must not be empty"));
    }
    FilterParser::new(tokens).parse_full()
}

struct FilterParser {
    tokens: Vec<FilterToken>,
    pos: usize,
}

impl FilterParser {
    fn new(tokens: Vec<FilterToken>) -> Self {
        Self { tokens, pos: 0 }
    }

    fn peek(&self) -> Option<&FilterToken> {
        self.tokens.get(self.pos)
    }

    fn peek_ident(&self) -> Option<&str> {
        match self.peek().map(|token| &token.kind) {
            Some(FilterTokenKind::Ident(value)) => Some(value.as_str()),
            _ => None,
        }
    }

    fn peek_keyword(&self, keyword: &str) -> bool {
        self.peek_ident()
            .is_some_and(|value| value.eq_ignore_ascii_case(keyword))
    }

    fn eat_keyword(&mut self, keyword: &str) -> bool {
        if self.peek_keyword(keyword) {
            self.pos += 1;
            true
        } else {
            false
        }
    }

    fn eat_kind(&mut self, kind: &FilterTokenKind) -> bool {
        if self.peek().map(|token| &token.kind) == Some(kind) {
            self.pos += 1;
            true
        } else {
            false
        }
    }

    fn parse_full(mut self) -> Result<Expr, String> {
        let expr = self.parse_or()?;
        if self.pos != self.tokens.len() {
            let offset = self.peek().map(|token| token.offset).unwrap_or(0);
            return Err(odata_err(format!(
                "unsupported or unexpected token at byte {offset}"
            )));
        }
        Ok(expr)
    }

    fn parse_or(&mut self) -> Result<Expr, String> {
        let mut left = self.parse_and()?;
        while self.eat_keyword("or") {
            let right = self.parse_and()?;
            left = Expr::Or(Box::new(left), Box::new(right));
        }
        Ok(left)
    }

    fn parse_and(&mut self) -> Result<Expr, String> {
        let mut left = self.parse_not()?;
        while self.eat_keyword("and") {
            let right = self.parse_not()?;
            left = Expr::And(Box::new(left), Box::new(right));
        }
        Ok(left)
    }

    fn parse_not(&mut self) -> Result<Expr, String> {
        if self.eat_keyword("not") {
            let inner = self.parse_not()?;
            return Ok(Expr::Not(Box::new(inner)));
        }
        self.parse_comparison()
    }

    fn parse_comparison(&mut self) -> Result<Expr, String> {
        let left = self.parse_additive()?;
        if let Some(word) = self.peek_ident().map(str::to_string) {
            let lower = word.to_ascii_lowercase();
            if matches!(lower.as_str(), "eq" | "ne" | "gt" | "ge" | "lt" | "le") {
                self.pos += 1;
                let right = self.parse_additive()?;
                let op = match lower.as_str() {
                    "eq" => "=",
                    "ne" => "<>",
                    "gt" => ">",
                    "ge" => ">=",
                    "lt" => "<",
                    _ => "<=",
                };
                return make_compare(op, left, right);
            }
            if lower == "in" {
                self.pos += 1;
                if !self.eat_kind(&FilterTokenKind::LParen) {
                    return Err(odata_err("`in` requires `(`"));
                }
                if self.eat_kind(&FilterTokenKind::RParen) {
                    return Err(odata_err("`in` requires at least one value"));
                }
                let mut values = Vec::new();
                loop {
                    values.push(self.parse_additive()?);
                    if self.eat_kind(&FilterTokenKind::RParen) {
                        break;
                    }
                    if !self.eat_kind(&FilterTokenKind::Comma) {
                        return Err(odata_err("`in` expects `,` or `)`"));
                    }
                }
                return Ok(Expr::In {
                    expr: Box::new(left),
                    values,
                    negated: false,
                });
            }
            if lower == "has" {
                return Err(odata_err("`has` operator is not supported"));
            }
        }
        Ok(left)
    }

    fn parse_additive(&mut self) -> Result<Expr, String> {
        let mut left = self.parse_multiplicative()?;
        loop {
            let op = if self.eat_keyword("add") {
                "+"
            } else if self.eat_keyword("sub") {
                "-"
            } else {
                break;
            };
            let right = self.parse_multiplicative()?;
            left = Expr::Arith {
                op: op.to_string(),
                left: Box::new(left),
                right: Box::new(right),
            };
        }
        Ok(left)
    }

    fn parse_multiplicative(&mut self) -> Result<Expr, String> {
        let mut left = self.parse_unary()?;
        loop {
            let op = if self.eat_keyword("mul") {
                "*"
            } else if self.eat_keyword("div") {
                "/"
            } else if self.eat_keyword("mod") {
                "%"
            } else {
                break;
            };
            let right = self.parse_unary()?;
            left = Expr::Arith {
                op: op.to_string(),
                left: Box::new(left),
                right: Box::new(right),
            };
        }
        Ok(left)
    }

    fn parse_unary(&mut self) -> Result<Expr, String> {
        if self.eat_kind(&FilterTokenKind::Minus) {
            return Ok(Expr::Neg(Box::new(self.parse_unary()?)));
        }
        self.parse_primary()
    }

    fn parse_primary(&mut self) -> Result<Expr, String> {
        let Some(token) = self.peek().cloned() else {
            return Err(odata_err("unexpected end of filter expression"));
        };
        match token.kind {
            FilterTokenKind::Number(value) => {
                self.pos += 1;
                if value.contains('.') {
                    Ok(Expr::Literal(Literal::Float(value)))
                } else {
                    value.parse::<i64>().map_err(|_| {
                        odata_err(format!("numeric literal `{value}` is out of range"))
                    })?;
                    Ok(Expr::Literal(Literal::Int(value)))
                }
            }
            FilterTokenKind::Str(value) => {
                self.pos += 1;
                Ok(Expr::Literal(Literal::Str(value)))
            }
            FilterTokenKind::LParen => {
                self.pos += 1;
                let inner = self.parse_or()?;
                if !self.eat_kind(&FilterTokenKind::RParen) {
                    return Err(odata_err("expected `)`"));
                }
                Ok(inner)
            }
            FilterTokenKind::Ident(value) => {
                if value.eq_ignore_ascii_case("true") {
                    self.pos += 1;
                    return Ok(Expr::Literal(Literal::Bool(true)));
                }
                if value.eq_ignore_ascii_case("false") {
                    self.pos += 1;
                    return Ok(Expr::Literal(Literal::Bool(false)));
                }
                if value.eq_ignore_ascii_case("null") {
                    self.pos += 1;
                    return Ok(Expr::Literal(Literal::Null));
                }
                self.pos += 1;
                if self.eat_kind(&FilterTokenKind::LParen) {
                    let mut args = Vec::new();
                    if !self.eat_kind(&FilterTokenKind::RParen) {
                        loop {
                            args.push(self.parse_additive()?);
                            if self.eat_kind(&FilterTokenKind::RParen) {
                                break;
                            }
                            if !self.eat_kind(&FilterTokenKind::Comma) {
                                return Err(odata_err(format!(
                                    "function `{value}` expects `,` or `)`"
                                )));
                            }
                        }
                    }
                    return Ok(Expr::Func { name: value, args });
                }
                let mut segments = vec![value];
                while self.eat_kind(&FilterTokenKind::Slash) {
                    let Some(next) = self.peek().cloned() else {
                        return Err(odata_err("expected path segment after `/`"));
                    };
                    let FilterTokenKind::Ident(segment) = next.kind else {
                        return Err(odata_err("expected property name after `/`"));
                    };
                    self.pos += 1;
                    if (segment.eq_ignore_ascii_case("any") || segment.eq_ignore_ascii_case("all"))
                        && self.eat_kind(&FilterTokenKind::LParen)
                    {
                        if self.eat_kind(&FilterTokenKind::RParen) {
                            return Err(odata_err(format!(
                                "lambda `{segment}` requires a variable and predicate"
                            )));
                        }
                        let Some(FilterToken {
                            kind: FilterTokenKind::Ident(variable),
                            ..
                        }) = self.peek().cloned()
                        else {
                            return Err(odata_err(format!(
                                "lambda `{segment}` expects a variable name"
                            )));
                        };
                        self.pos += 1;
                        if !self.eat_kind(&FilterTokenKind::Colon) {
                            return Err(odata_err(format!(
                                "lambda `{segment}` expects `:` after variable `{variable}`"
                            )));
                        }
                        let predicate = self.parse_or()?;
                        if !self.eat_kind(&FilterTokenKind::RParen) {
                            return Err(odata_err(format!(
                                "lambda `{segment}` expects `)` after predicate"
                            )));
                        }
                        return Ok(Expr::Lambda {
                            collection: segments,
                            quantifier: segment.to_ascii_lowercase(),
                            variable,
                            predicate: Box::new(predicate),
                        });
                    }
                    segments.push(segment);
                }
                Ok(Expr::Path(segments))
            }
            _ => Err(odata_err(format!(
                "expected filter expression at byte {}",
                token.offset
            ))),
        }
    }
}

fn make_compare(op: &str, left: Expr, right: Expr) -> Result<Expr, String> {
    let left_null = matches!(left, Expr::Literal(Literal::Null));
    let right_null = matches!(right, Expr::Literal(Literal::Null));
    if left_null || right_null {
        if !matches!(op, "=" | "<>") {
            return Err(odata_err(format!(
                "comparison `{op}` with null is not supported; use eq/ne null"
            )));
        }
        if left_null && right_null {
            return Err(odata_err(
                "comparison between two null literals is not supported",
            ));
        }
        let expr = if right_null {
            Box::new(left)
        } else {
            Box::new(right)
        };
        return Ok(Expr::IsNull {
            expr,
            negated: op == "<>",
        });
    }
    Ok(Expr::Compare {
        op: op.to_string(),
        left: Box::new(left),
        right: Box::new(right),
    })
}
