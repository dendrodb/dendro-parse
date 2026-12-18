//! Parser-side query safety governance helpers.
//!
//! Limits and cancellation come from [`RewriteContext`]; parsing fails closed
//! on invalid limits, cancellation, or requests exceeding configured limits.
//! The returned `effective_limit` is the row limit actually lowered into IR.

use dendro_ir::observe::RewriteContext;
use dendro_ir::query_governance::{QueryGovernanceError, QueryLimits};

fn governance_error(error: QueryGovernanceError) -> String {
    format!("{}: {}", error.code(), error.message)
}

pub(crate) fn check_cancelled(context: Option<&RewriteContext<'_>>) -> Result<(), String> {
    if let Some(token) = context.and_then(|context| context.cancel_token) {
        if token.is_cancelled() {
            return Err("query_cancelled: query was cancelled".to_string());
        }
    }
    Ok(())
}

pub(crate) fn limits_from_context(
    context: Option<&RewriteContext<'_>>,
) -> Result<QueryLimits, String> {
    check_cancelled(context)?;
    let limits = context
        .and_then(|context| context.query_limits)
        .cloned()
        .unwrap_or_default();
    limits.validate().map_err(governance_error)?;
    Ok(limits)
}

/// Apply row/page limits to an explicit request limit.
///
/// - `apply_page_cap` enforces `max_page_size` for page-oriented protocols
///   (OData `$top`) and supplies the default cap when no limit was requested.
/// - `max_rows` rejects explicit requests above the cap and supplies a default
///   cap when no limit was requested.
/// - Both caps are combined by taking the minimum when no explicit request is
///   present; explicit requests above either cap fail closed.
pub(crate) fn governed_limit(
    requested: Option<i64>,
    limits: &QueryLimits,
    apply_page_cap: bool,
) -> Result<Option<i64>, String> {
    let mut capped_default: Option<i64> = None;
    if apply_page_cap {
        if let Some(page_max) = limits.max_page_size {
            match requested {
                Some(value) if value > page_max as i64 => {
                    return Err(governance_error(QueryGovernanceError::limit_error(
                        dendro_ir::query_governance::QueryLimitKind::MaxPageSize,
                        page_max as u64,
                        value as u64,
                        format!(
                            "requested page size {value} exceeds max_page_size {page_max}"
                        ),
                    )));
                }
                Some(_) => {}
                None => capped_default = Some(page_max as i64),
            }
        }
    }
    if let Some(rows_max) = limits.max_rows {
        match requested {
            Some(value) if value as u64 > rows_max => {
                return Err(governance_error(QueryGovernanceError::limit_error(
                    dendro_ir::query_governance::QueryLimitKind::MaxRows,
                    rows_max,
                    value as u64,
                    format!(
                        "requested row limit {value} exceeds max_rows {rows_max}"
                    ),
                )));
            }
            Some(_) => {}
            None => {
                let row_cap = i64::try_from(rows_max).unwrap_or(i64::MAX);
                capped_default = Some(match capped_default {
                    Some(existing) => existing.min(row_cap),
                    None => row_cap,
                });
            }
        }
    }
    Ok(requested.or(capped_default))
}
