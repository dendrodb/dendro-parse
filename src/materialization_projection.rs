//! Explicit materialization/export SQL projection renderer.
//!
//! `dendro-semantic::plan_materialization` produces a structured
//! [`SemanticMaterializationPlan`]; this module renders it into an explicit
//! source query and (for `table` format) idempotent DDL/DML statements.  The
//! renderer is pure: it never touches a database.  Execution is performed by
//! the caller through explicit executor contracts
//! (`dendro_semantic::execute_materialization_sql` or
//! `dendro_semantic::execute_file_export`), never as a compile/sync/activate
//! side effect.

use std::sync::Arc;

use dendro_ir::channel::Dialect;
use dendro_ir::meta::{InMemoryCatalog, MetaResult};
use dendro_ir::observe::RewriteContext;
use dendro_ir::semantic::{
    MaterializationFormat, SemanticAccessContext, SemanticCatalogSnapshot,
    SemanticMaterializationPlan, SemanticProvider, SemanticScopeContext,
    MATERIALIZATION_PLAN_VERSION,
};

use crate::lowering::oql::parse_oql_to_ssa;

/// Rendered, deterministic SQL projection for one materialization plan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderedMaterialization {
    pub plan_id: String,
    pub plan_hash: String,
    pub snapshot_id: String,
    pub content_hash: String,
    pub dialect: Dialect,
    pub format: MaterializationFormat,
    /// Source query producing the projected columns (policies/masks applied).
    pub query_sql: String,
    /// Explicit DDL/DML statements for `table` format; empty for exports.
    pub statements: Vec<String>,
}

struct SnapshotSemanticProvider {
    snapshot: Arc<SemanticCatalogSnapshot>,
}

impl SemanticProvider for SnapshotSemanticProvider {
    fn epoch(&self) -> u64 {
        1
    }

    fn active_snapshot(&self) -> MetaResult<Option<Arc<SemanticCatalogSnapshot>>> {
        Ok(Some(self.snapshot.clone()))
    }

    fn snapshot(&self, snapshot_id: &str) -> MetaResult<Option<Arc<SemanticCatalogSnapshot>>> {
        if snapshot_id == self.snapshot.snapshot_id {
            return Ok(Some(self.snapshot.clone()));
        }
        Ok(None)
    }
}

fn proj_err(message: impl Into<String>) -> String {
    format!("materialization projection: {}", message.into())
}

fn is_oql_identifier(value: &str) -> bool {
    let mut chars = value.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    (first.is_ascii_alphabetic() || first == '_')
        && chars.all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
}

fn oql_identifier_path(value: &str) -> Result<String, String> {
    let value = value.trim();
    if value.is_empty() {
        return Err(proj_err("identifier path must be non-empty"));
    }
    let parts: Vec<&str> = value.split('.').collect();
    if parts.is_empty() || parts.iter().any(|part| !is_oql_identifier(part)) {
        return Err(proj_err(format!(
            "`{value}` is not a valid OQL identifier path"
        )));
    }
    Ok(parts.join("."))
}

fn quote_identifier(dialect: Dialect, value: &str, what: &str) -> Result<String, String> {
    let value = value.trim();
    if value.is_empty() {
        return Err(proj_err(format!("{what} must be non-empty")));
    }
    if value.contains('\0') {
        return Err(proj_err(format!("{what} must not contain NUL bytes")));
    }
    match dialect {
        Dialect::Mysql => Ok(format!("`{}`", value.replace('`', "``"))),
        _ => Ok(format!("\"{}\"", value.replace('"', "\"\""))),
    }
}

fn quote_relation(dialect: Dialect, relation: &str) -> Result<String, String> {
    let relation = relation.trim();
    if relation.is_empty() {
        return Err(proj_err("physical relation must be non-empty"));
    }
    let parts: Vec<&str> = relation.split('.').collect();
    if parts.is_empty() || parts.len() > 2 || parts.iter().any(|part| part.trim().is_empty()) {
        return Err(proj_err(format!(
            "physical relation `{relation}` must be table or schema.table"
        )));
    }
    let mut quoted = Vec::with_capacity(parts.len());
    for part in parts {
        quoted.push(quote_identifier(dialect, part, "relation identifier")?);
    }
    Ok(quoted.join("."))
}

fn sql_string_literal(value: &str) -> String {
    format!("'{}'", value.replace('\'', "''"))
}

fn validate_plan_shape(
    plan: &SemanticMaterializationPlan,
    snapshot: &SemanticCatalogSnapshot,
) -> Result<(), String> {
    if plan.plan_version != MATERIALIZATION_PLAN_VERSION {
        return Err(proj_err(format!(
            "unsupported materialization plan version `{}`",
            plan.plan_version
        )));
    }
    if plan.snapshot_id.trim().is_empty()
        || plan.content_hash.trim().is_empty()
        || plan.plan_hash.trim().is_empty()
    {
        return Err(proj_err(
            "materialization plan requires snapshot id, content hash and plan hash",
        ));
    }
    if plan.snapshot_id != snapshot.snapshot_id || plan.content_hash != snapshot.content_hash {
        return Err(proj_err(format!(
            "plan snapshot `{}`/`{}` does not match compiled snapshot `{}`/`{}`",
            plan.snapshot_id, plan.content_hash, snapshot.snapshot_id, snapshot.content_hash
        )));
    }
    if plan.columns.is_empty() {
        return Err(proj_err(
            "materialization plan requires at least one projected column",
        ));
    }
    if plan.query.fields.len() != plan.columns.len() {
        return Err(proj_err(
            "materialization query fields must match projected columns",
        ));
    }
    if plan.target.query_source() != plan.query.source_object_id {
        return Err(proj_err(format!(
            "plan query source `{}` does not match target `{}`",
            plan.query.source_object_id,
            plan.target.query_source()
        )));
    }
    let mut output_names = std::collections::BTreeSet::new();
    for (index, column) in plan.columns.iter().enumerate() {
        if plan.query.fields[index] != column.field_id {
            return Err(proj_err(format!(
                "plan query field `{}` does not match column field `{}`",
                plan.query.fields[index], column.field_id
            )));
        }
        if !is_oql_identifier(&column.output_name) {
            return Err(proj_err(format!(
                "output column `{}` must be an ASCII identifier",
                column.output_name
            )));
        }
        if !output_names.insert(column.output_name.to_ascii_lowercase()) {
            return Err(proj_err(format!(
                "materialization plan repeats output column `{}`",
                column.output_name
            )));
        }
        if column
            .output_name
            .eq_ignore_ascii_case(&plan.snapshot_marker.snapshot_id_column)
            || column
                .output_name
                .eq_ignore_ascii_case(&plan.snapshot_marker.content_hash_column)
        {
            return Err(proj_err(
                "materialization output column collides with snapshot marker column",
            ));
        }
    }
    if !is_oql_identifier(&plan.snapshot_marker.snapshot_id_column)
        || !is_oql_identifier(&plan.snapshot_marker.content_hash_column)
    {
        return Err(proj_err(format!(
            "materialization snapshot marker column `{}` / `{}` must be an ASCII identifier",
            plan.snapshot_marker.snapshot_id_column, plan.snapshot_marker.content_hash_column
        )));
    }
    match plan.format {
        MaterializationFormat::Table => {
            let relation = plan.physical_relation.as_deref().ok_or_else(|| {
                proj_err("table materialization plan requires a physical relation")
            })?;
            let _ = quote_relation(plan.dialect, relation)?;
        }
        MaterializationFormat::Json | MaterializationFormat::Csv => {
            if plan.physical_relation.is_some() {
                return Err(proj_err(
                    "export materialization plan must not declare a physical relation",
                ));
            }
        }
    }
    Ok(())
}

fn render_semantic_query(
    plan: &SemanticMaterializationPlan,
    snapshot: &SemanticCatalogSnapshot,
) -> Result<String, String> {
    let source = match &plan.target {
        dendro_ir::semantic::MaterializationTarget::Entity { id } => id.clone(),
        dendro_ir::semantic::MaterializationTarget::View { id } => id.clone(),
        dendro_ir::semantic::MaterializationTarget::Field { entity, .. } => entity.clone(),
        dendro_ir::semantic::MaterializationTarget::ExtensionTable { .. } => {
            return Err(proj_err(
                "extension table target uses the structured physical projection path",
            ))
        }
    };
    let source = oql_identifier_path(&source)?;
    let mut projections = Vec::with_capacity(plan.columns.len());
    for column in &plan.columns {
        let field_path = oql_identifier_path(&column.field_id)?;
        projections.push(format!("{field_path} AS {}", column.output_name));
    }
    let oql = format!("SELECT {} FROM {source}", projections.join(", "));
    let provider = SnapshotSemanticProvider {
        snapshot: Arc::new(snapshot.clone()),
    };
    let meta = InMemoryCatalog::new(true);
    let access = SemanticAccessContext::with_roles(plan.audit.roles.iter().cloned());
    let scope = SemanticScopeContext::new(plan.dialect);
    let context = RewriteContext::with_semantic(&meta, &provider)
        .with_scope(&scope)
        .with_access_context(&access);
    let parsed = parse_oql_to_ssa(&oql, plan.dialect, Some(&context))
        .map_err(|error| proj_err(format!("lower OQL query `{oql}`: {error}")))?;
    dendro_ir::verify(&parsed.module)
        .map_err(|errors| proj_err(format!("verify materialization query IR: {errors:?}")))?;
    parsed
        .emit_sql()
        .map_err(|error| proj_err(format!("emit materialization query SQL: {error}")))
}

fn render_extension_table_query(
    plan: &SemanticMaterializationPlan,
    snapshot: &SemanticCatalogSnapshot,
) -> Result<String, String> {
    let id = match &plan.target {
        dendro_ir::semantic::MaterializationTarget::ExtensionTable { id } => id,
        _ => return Err(proj_err("not an extension table target")),
    };
    let resolved = snapshot
        .resolve_extension_table(id, plan.dialect)
        .map_err(|error| proj_err(error.message))?
        .ok_or_else(|| proj_err(format!("extension table `{id}` does not resolve")))?;
    let relation = resolved.physical_relation.as_ref().ok_or_else(|| {
        proj_err(format!(
            "extension table `{id}` has no physical binding for dialect {}",
            plan.dialect.name()
        ))
    })?;
    let relation_sql = quote_relation(plan.dialect, &display_table_name(relation))?;
    let mut projections = Vec::with_capacity(plan.columns.len());
    for column in &plan.columns {
        let resolved_column = resolved
            .columns
            .iter()
            .find(|candidate| candidate.field_id == column.field_id)
            .ok_or_else(|| {
                proj_err(format!(
                    "extension table `{id}` has no column `{}`",
                    column.field_id
                ))
            })?;
        let physical = resolved_column.physical_column.as_deref().ok_or_else(|| {
            proj_err(format!(
                "extension table `{id}` column `{}` has no physical column",
                column.field_id
            ))
        })?;
        let physical_sql =
            quote_identifier(plan.dialect, physical, "extension table physical column")?;
        let alias_sql = quote_identifier(plan.dialect, &column.output_name, "output column")?;
        projections.push(format!("{physical_sql} AS {alias_sql}"));
    }
    Ok(format!(
        "SELECT {} FROM {relation_sql}",
        projections.join(", ")
    ))
}

fn display_table_name(table: &dendro_ir::meta::TableName) -> String {
    match &table.schema {
        Some(schema) if !schema.is_empty() => format!("{schema}.{}", table.name),
        _ => table.name.clone(),
    }
}

fn wrap_snapshot_markers(
    plan: &SemanticMaterializationPlan,
    query_sql: &str,
) -> Result<String, String> {
    let snapshot_column = quote_identifier(
        plan.dialect,
        &plan.snapshot_marker.snapshot_id_column,
        "snapshot marker column",
    )?;
    let hash_column = quote_identifier(
        plan.dialect,
        &plan.snapshot_marker.content_hash_column,
        "snapshot marker column",
    )?;
    let query = query_sql.trim().trim_end_matches(';').trim();
    if query.is_empty() {
        return Err(proj_err("materialization source query must be non-empty"));
    }
    Ok(format!(
        "SELECT __dendro_src.*, {} AS {snapshot_column}, {} AS {hash_column} FROM ({query}) AS __dendro_src",
        sql_string_literal(&plan.snapshot_id),
        sql_string_literal(&plan.content_hash)
    ))
}

/// Render a materialization plan into an explicit query and (for table format)
/// idempotent DDL/DML statements.
pub fn render_materialization_sql(
    plan: &SemanticMaterializationPlan,
    snapshot: &SemanticCatalogSnapshot,
) -> Result<RenderedMaterialization, String> {
    validate_plan_shape(plan, snapshot)?;
    let query_sql = match &plan.target {
        dendro_ir::semantic::MaterializationTarget::ExtensionTable { .. } => {
            render_extension_table_query(plan, snapshot)?
        }
        _ => render_semantic_query(plan, snapshot)?,
    };
    let statements = match plan.format {
        MaterializationFormat::Table => {
            let relation = plan.physical_relation.as_deref().ok_or_else(|| {
                proj_err("table materialization plan requires a physical relation")
            })?;
            let relation_sql = quote_relation(plan.dialect, relation)?;
            let wrapped = wrap_snapshot_markers(plan, &query_sql)?;
            vec![
                format!("DROP TABLE IF EXISTS {relation_sql};"),
                format!("CREATE TABLE {relation_sql} AS {wrapped};"),
            ]
        }
        MaterializationFormat::Json | MaterializationFormat::Csv => Vec::new(),
    };
    Ok(RenderedMaterialization {
        plan_id: plan.plan_id.clone(),
        plan_hash: plan.plan_hash.clone(),
        snapshot_id: plan.snapshot_id.clone(),
        content_hash: plan.content_hash.clone(),
        dialect: plan.dialect,
        format: plan.format,
        query_sql,
        statements,
    })
}
