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
use dendro_ir::search::{resolve_search_lane, SearchLane, SearchRequest};
use dendro_ir::semantic::{
    ResolvedColumnKind, ResolvedSemanticRelation, SemanticCatalogSnapshot,
};
use dendro_ir::{Module, ValueId};

use super::oql::{lower_count_query, lower_query, Expr, Literal, Query, SelectItem};
use super::semantic::{
    authorize_search_index_fields, resolve_semantic_scan, semantic_scope_for_context,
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
    let resolution =
        resolve_semantic_scan(context, output_dialect, &target, None).map_err(map_lower_error)?;
    let semantic = resolution
        .semantic
        .as_ref()
        .ok_or_else(|| odata_err(format!("target `{target}` did not resolve semantically")))?;
    let columns = semantic.columns.clone();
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
                        |existing: &&dendro_ir::semantic::ResolvedSemanticColumn| {
                            existing.field_id == found.field_id
                        },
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
                expand.collection,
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
        expanded_collections.push(ODataExpandedCollection {
            collection: expand.collection.clone(),
            fields: expanded_fields,
        });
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
        where_clause: combined_filter.clone(),
        order_by,
        limit: request.top,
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

    Ok(ParsedOdata {
        module: lowered.module,
        root: lowered.root,
        output_dialect,
        projected_fields,
        expanded_collections,
        count,
    })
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

fn percent_decode(input: &str) -> Result<String, String> {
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
}

#[derive(Debug, Clone)]
struct OrderTerm {
    expr: Expr,
    ascending: bool,
}

#[derive(Debug, Clone)]
struct ODataRequest {
    filter: Option<Expr>,
    search: Option<String>,
    select: Option<Vec<Vec<String>>>,
    select_is_star: bool,
    expand: Vec<ExpandSpec>,
    orderby: Vec<OrderTerm>,
    top: Option<i64>,
    skip: i64,
    count: bool,
}

fn parse_query_options(query: &str) -> Result<ODataRequest, String> {
    let mut request = ODataRequest {
        filter: None,
        search: None,
        select: None,
        select_is_star: false,
        expand: Vec::new(),
        orderby: Vec::new(),
        top: None,
        skip: 0,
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
                request.filter = Some(parse_filter_expression(&value)?);
            }
            "$search" => {
                let trimmed = value.trim();
                if trimmed.is_empty() {
                    return Err(odata_err("`$search` must not be empty"));
                }
                request.search = Some(trimmed.to_string());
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
                    "unsupported query option `{other}` (supported: $filter, $search, $select, $expand, $orderby, $top, $skip, $count)"
                )))
            }
        }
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
        let fields = match options {
            None => None,
            Some(inner) => {
                let inner = inner.trim();
                if inner.is_empty() {
                    return Err(odata_err(format!(
                        "`$expand={collection}` options must not be empty"
                    )));
                }
                let mut selected: Option<Option<Vec<String>>> = None;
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
                                            "nested `$expand` options are not supported: `{trimmed}`"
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
                        other => return Err(odata_err(format!(
                            "unsupported `$expand` option `{other}` (only `$select` is supported)"
                        ))),
                    }
                }
                selected.flatten()
            }
        };
        expands.push(ExpandSpec { collection, fields });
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

#[derive(Debug, Clone, PartialEq)]
enum FilterTokenKind {
    Ident(String),
    Number(String),
    Str(String),
    LParen,
    RParen,
    Comma,
    Slash,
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
