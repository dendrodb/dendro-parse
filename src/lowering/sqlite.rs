//! SQLite frontend lowering: `dendro-parse` sltAST → `dendro-ir` SSA.
//!
//! This is IR v2 P3a/P3b (see `docs/PLAN-ir-v2-p1b-p4.md`): a **direct**
//! lowering of the grammar-owned SQLite AST into SSA.  It deliberately does not
//! go through `sqlparser`; the legacy `parse_batch` + [`crate::plan::build_plan`]
//! path stays the default and is only used by differential tests.
//!
//! Supported subset (single `SELECT` statement):
//!
//! - one or more `FROM` items (name and/or alias) combined left-deep into
//!   `std.join`; comma / `CROSS` / `INNER` / bare `JOIN` and `LEFT [OUTER]`
//!   are supported.  `ON` lowers through the expression subset below; joins
//!   without an `ON` constraint (comma, `CROSS`, plain `JOIN`) use a
//!   `std.bool_literal true : !bool` predicate.  No subqueries, table-valued
//!   functions, `INDEXED BY` / `NOT INDEXED` or database qualifiers;
//! - `SELECT [DISTINCT]` (`ALL` is the same as no quantifier) lowering to
//!   `std.distinct` above the projection, matching the v1 `build_plan` order;
//! - `SELECT *`, plain columns, `AS` aliases and simple expression
//!   projections;
//! - `GROUP BY` keys and aggregate calls (`count` / `sum` / `avg` / `min` /
//!   `max`, including `count(*)` and `DISTINCT` arguments) from the projection
//!   and `HAVING`; `HAVING` lowers to `std.filter` above `std.aggregate`.
//!   Aggregate keys/arguments are SSA operands (`expr_layout = "ssa"`);
//! - `WHERE` with columns (optionally table-qualified), integer/float/string/
//!   `NULL`/`TRUE`/`FALSE` literals, comparisons, `AND`/`OR`/`NOT`,
//!   arithmetic, `IS [NOT] NULL`, `IN` lists, `BETWEEN` and simple scalar
//!   function calls;
//! - `ORDER BY … [ASC|DESC]` and integer `LIMIT`/`OFFSET`;
//! - `SELECT` without `FROM` (constant query) lowers to `std.values`.
//!
//! Non-recursive `WITH` lowers each CTE body into a `std.cte` body region;
//! compound SELECT (`UNION`/`EXCEPT`/`INTERSECT`) lowers to `std.setop`; `CASE`
//! and `CAST` are supported.  Everything else (`RIGHT`/`FULL`/`NATURAL` joins,
//! `JOIN … USING`, window functions, `WINDOW`, aggregate `FILTER`/`WITHIN GROUP`,
//! `GROUP BY ALL`, recursive CTEs, subqueries, DML/DDL, bind parameters,
//! `GLOB`/…, `NULLS FIRST/LAST`) is an explicit `Unsupported` error with source
//! position — never a silent approximation.
//! Aggregate functions outside the v1 set (`total`, `group_concat`,
//! `string_agg`) are rejected explicitly instead of being lowered as scalar
//! calls.
//!
//! Note on `FROM` items: `sltAST` stores `jointype` on the *left* item of each
//! join edge (`items[k].jointype` describes how `k` joins to `k + 1`), while
//! the `ON` / `USING` constraint is attached to the right item.  The lowering
//! below follows that layout; see `crates/dendro-parse/tests/roundtrip.rs`.
//!
//! Known AST limitations (inherited from sltAST, not introduced here):
//! identifier quote style is not represented (tokens carry dequoted text), so
//! `"name"` and `name` lower identically; an unqualified `TRUE`/`FALSE`
//! identifier is treated as the SQLite boolean literal.

use std::collections::{BTreeMap, HashSet};

use dendro_ir::meta::{MetaProvider, TableName};
use dendro_ir::observe::RewriteContext;
use dendro_ir::semantic::SemanticObjectKind;
use dendro_ir::{Attr, BlockId, Module, Type, ValueId};
use crate::dialect::slt;
use crate::dialect::slt::ast::{
    CompoundOp, Delete, EOp, Expr, ExprList, Insert, JoinFlags, Select, SltCmd, SortDir,
    SrcItem, SrcList, Update,
};
use super::channel::{binary_std_op, Dialect};
use super::semantic::{
    apply_cost_aware_rewrites, apply_index_selection, apply_large_result_aggregate_pushdown,
    apply_many_to_many_dedup, apply_semantic_field_maps, copy_native_rls_attrs,
    dml_row_policy_filter, dml_write_field, resolve_scan, ResolvedScan,
};
use super::trivia::attach_comments;
use crate::span::Span;

type Attrs = BTreeMap<String, Attr>;

fn plan_type() -> Type {
    Type::Other("plan".to_string())
}

fn expr_type(predicate: bool) -> Type {
    if predicate {
        Type::Bool
    } else {
        Type::Other("expr".to_string())
    }
}

fn unsupported(span: Span, what: impl AsRef<str>) -> String {
    format!("unsupported SQLite SQL: {} at {span}", what.as_ref())
}

fn malformed(expr: &Expr, what: &str) -> String {
    format!("malformed SQLite AST: {what} at {}", expr.span)
}

/// Lower one SQLite `SELECT` statement to a verified SSA module.
///
/// The returned [`ValueId`] is the `!plan` root of the query.  The module
/// contains one function (`@query`) terminated by `std.return`; `dendro_ir`
/// verification runs before returning, so callers can rely on a well-formed
/// module.  Any unsupported construct returns `Err` with the reason and the
/// source span.
pub fn parse_sqlite_to_ssa(sql: &str) -> Result<(Module, ValueId), String> {
    lower_sqlite(sql, None, Dialect::Sqlite)
}

/// 元数据驱动版本（C2=B / C4）：在 lowering 阶段据 `MetaProvider` 的
/// **物理表结构 + 唯一索引** 做保守改写（当前：唯一键被投影覆盖时消除 `DISTINCT`）。
/// 未知/join/表达式一律不消除（绝不改变语义）。
pub fn parse_sqlite_to_ssa_with_meta(
    sql: &str,
    meta: &dyn MetaProvider,
) -> Result<(Module, ValueId), String> {
    let context = RewriteContext::new(meta);
    lower_sqlite(sql, Some(&context), Dialect::Sqlite)
}

/// Crate-internal context lowering: semantic lookup uses `target_dialect`
/// (the backend database dialect), while the input parser stays SQLite.
pub(crate) fn lower_sqlite_with_context(
    sql: &str,
    context: &RewriteContext<'_>,
    target_dialect: Dialect,
) -> Result<(Module, ValueId), String> {
    lower_sqlite(sql, Some(context), target_dialect)
}

pub(crate) fn lower_sqlite(
    sql: &str,
    context: Option<&RewriteContext<'_>>,
    target_dialect: Dialect,
) -> Result<(Module, ValueId), String> {
    let (batch, comments) = slt::parse_with_trivia(sql).map_err(|err| {
        // sltAST has no `GROUP BY ALL` node: the grammar rejects it before
        // lowering.  Surface the intended construct (with the parse span)
        // instead of a bare "near ALL" syntax error.
        if mentions_group_by_all(sql) {
            return unsupported(err.span(), "GROUP BY ALL");
        }
        format!("SQLite parse error: {err}")
    })?;
    let start = sql.len() - sql.trim_start().len();
    let end = sql.trim_end().len().max(start);
    let stmt_span = Span::from_offsets(sql, start, end);
    let stmt = match batch.stmts.len() {
        1 => &batch.stmts[0],
        0 => {
            return Err(unsupported(
                stmt_span,
                "batch: expected exactly one statement, got none",
            ))
        }
        n => {
            return Err(unsupported(
                stmt_span,
                format!("batch: expected exactly one statement, got {n}"),
            ))
        }
    };
    let select = match stmt {
        SltCmd::Select(select) => select,
        SltCmd::Insert(insert) => {
            return lower_sqlite_insert(sql, &comments, insert, context, target_dialect)
        }
        SltCmd::Update(update) => {
            return lower_sqlite_update(sql, &comments, update, context, target_dialect)
        }
        SltCmd::Delete(delete) => {
            return lower_sqlite_delete(sql, &comments, delete, context, target_dialect)
        }
        other => {
            return Err(unsupported(
                stmt_span,
                format!(
                    "statement `{}`: the SQLite frontend only lowers SELECT/INSERT/UPDATE/DELETE",
                    command_kind(other)
                ),
            ))
        }
    };

    let mut module = Module::new();
    let (_func, block) = module.add_function("query", Vec::new(), plan_type());
    let root = lower_select(&mut module, block, select, context, target_dialect)?;
    let root = wrap_root_comments(&mut module, block, sql, &comments, root)?;
    apply_semantic_field_maps(&mut module, context, target_dialect)?;
    apply_many_to_many_dedup(&mut module)?;
    apply_large_result_aggregate_pushdown(&mut module, context)?;
    apply_index_selection(&mut module, context, target_dialect)?;
    apply_cost_aware_rewrites(&mut module)?;
    module.add_op(
        block,
        "std.return",
        vec![root],
        Vec::new(),
        Attrs::new(),
        Vec::new(),
    );
    if let Err(errors) = dendro_ir::verify(&module) {
        let messages: Vec<String> = errors.into_iter().map(|error| error.message).collect();
        return Err(format!(
            "internal error: lowered SSA module does not verify: {}",
            messages.join("; ")
        ));
    }
    Ok((module, root))
}

/// True when the SQL text contains the three words `GROUP BY ALL`.
///
/// Only consulted after `slt::parse` failed, because `GROUP BY ALL` has no
/// sltAST representation.  Comments/strings could contain the phrase, but the
/// statement is already unparseable at that point; the diagnostic only names
/// the construct more precisely.
fn mentions_group_by_all(sql: &str) -> bool {
    let lower = sql.to_ascii_lowercase();
    let words: Vec<&str> = lower
        .split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
        .filter(|word| !word.is_empty())
        .collect();
    words.windows(3).any(|window| window == ["group", "by", "all"])
}

fn command_kind(cmd: &SltCmd) -> &'static str {
    match cmd {
        SltCmd::Select(_) => "SELECT",
        SltCmd::Insert(_) => "INSERT",
        SltCmd::Update(_) => "UPDATE",
        SltCmd::Delete(_) => "DELETE",
        SltCmd::CreateTable(_) | SltCmd::CreateIndex(_) => "CREATE",
        SltCmd::CreateView(_) | SltCmd::CreateTrigger(_) => "CREATE",
        SltCmd::Drop(_) => "DROP",
        SltCmd::Pragma(_) => "PRAGMA",
        SltCmd::Begin { .. } => "BEGIN",
        SltCmd::Commit { .. } => "COMMIT",
        SltCmd::Rollback { .. } => "ROLLBACK",
        SltCmd::Savepoint(_) => "SAVEPOINT",
        SltCmd::Release { .. } => "RELEASE",
        SltCmd::Attach { .. } => "ATTACH",
        SltCmd::Detach { .. } => "DETACH",
        SltCmd::Analyze { .. } => "ANALYZE",
        SltCmd::Vacuum { .. } => "VACUUM",
        SltCmd::Reindex { .. } => "REINDEX",
        SltCmd::Explain { .. } => "EXPLAIN",
        SltCmd::AlterRenameTable { .. } => "ALTER",
        SltCmd::AlterAddColumn { .. } => "ALTER",
        SltCmd::AlterDropColumn { .. } => "ALTER",
        SltCmd::AlterRenameColumn { .. } => "ALTER",
        SltCmd::Nop => "empty statement",
    }
}

// ---------------------------------------------------------------------------
// DML lowering (INSERT / UPDATE / DELETE)
// ---------------------------------------------------------------------------

fn new_dml_module() -> (Module, BlockId) {
    let mut module = Module::new();
    let (_func, block) = module.add_function("query", Vec::new(), Type::Token);
    (module, block)
}

fn add_dml_table(module: &mut Module, block: BlockId, name: &str) -> ValueId {
    let mut attrs = Attrs::new();
    put_str(&mut attrs, "name", name);
    let (_op, mut results) = module.add_op(
        block,
        "std.table",
        Vec::new(),
        vec![Type::Table(name.to_string())],
        attrs,
        Vec::new(),
    );
    results.remove(0)
}

fn add_dml_scan(module: &mut Module, block: BlockId, resolution: &ResolvedScan) -> (ValueId, usize) {
    let mut attrs = Attrs::new();
    resolution.write_attrs(&mut attrs);
    if resolution.semantic.is_some() {
        put_bool(&mut attrs, "semantic.dml_target", true);
    }
    let scan_op_index = module.ops.len();
    let scan = add_plan_op(module, block, "std.scan", Vec::new(), attrs);
    (scan, scan_op_index)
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
            let mut attrs = Attrs::new();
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

fn attach_dml_semantic_attrs(attrs: &mut Attrs, resolution: &ResolvedScan, row_filtered: bool) {
    if let Some(semantic) = &resolution.semantic {
        put_str(attrs, "semantic.object_id", &semantic.object_id);
        put_str(attrs, "semantic.snapshot_id", &semantic.snapshot_id);
        put_str(
            attrs,
            "semantic.object_kind",
            match semantic.object_kind {
                SemanticObjectKind::Entity => "entity",
                SemanticObjectKind::View => "view",
            },
        );
        if let Some(binding) = &semantic.binding_id {
            put_str(attrs, "semantic.binding_id", binding);
        }
        put_bool(attrs, "semantic.policy.row_filtered", row_filtered);
        put_bool(attrs, "semantic.policy.write_policy_checked", true);
    }
}

fn ensure_writable_dml_target(resolution: &ResolvedScan, target: &str) -> Result<(), String> {
    if let Some(semantic) = &resolution.semantic {
        if semantic.object_kind == SemanticObjectKind::View {
            return Err(format!(
                "semantic view `{}` is read-only; DML target `{target}` must be an entity",
                semantic.object_id
            ));
        }
    }
    Ok(())
}

fn reject_dml_comments(comments: &[crate::trivia::Comment]) -> Result<(), String> {
    if comments.is_empty() {
        return Ok(());
    }
    Err("unsupported SQLite SQL: comments/trivia around INSERT/UPDATE/DELETE are not preserved by minimal DML lowering".to_string())
}

fn finish_sqlite_dml(
    mut module: Module,
    block: BlockId,
    root: ValueId,
    context: Option<&RewriteContext<'_>>,
    target_dialect: Dialect,
) -> Result<(Module, ValueId), String> {
    apply_semantic_field_maps(&mut module, context, target_dialect)?;
    apply_many_to_many_dedup(&mut module)?;
    apply_large_result_aggregate_pushdown(&mut module, context)?;
    apply_index_selection(&mut module, context, target_dialect)?;
    apply_cost_aware_rewrites(&mut module)?;
    module.add_op(
        block,
        "std.return",
        vec![root],
        Vec::new(),
        Attrs::new(),
        Vec::new(),
    );
    if let Err(errors) = dendro_ir::verify(&module) {
        let messages: Vec<String> = errors.into_iter().map(|error| error.message).collect();
        return Err(format!(
            "internal error: lowered SSA module does not verify: {}",
            messages.join("; ")
        ));
    }
    Ok((module, root))
}

fn lower_sqlite_insert(
    sql: &str,
    comments: &[crate::trivia::Comment],
    insert: &Insert,
    context: Option<&RewriteContext<'_>>,
    target_dialect: Dialect,
) -> Result<(Module, ValueId), String> {
    let _ = sql;
    reject_dml_comments(comments)?;
    if insert.with.is_some() {
        return Err(unsupported(insert.span, "WITH before INSERT"));
    }
    if insert.replace_or.is_some() {
        return Err(unsupported(insert.span, "INSERT OR ... conflict clause"));
    }
    if insert.db.is_some() {
        return Err(unsupported(insert.span, "database-qualified INSERT target"));
    }
    if insert.alias.is_some() {
        return Err(unsupported(insert.span, "INSERT target alias"));
    }
    if insert.default_values {
        return Err(unsupported(insert.span, "INSERT ... DEFAULT VALUES"));
    }
    if insert.upsert.is_some() {
        return Err(unsupported(insert.span, "INSERT ... ON CONFLICT/UPSERT"));
    }
    if insert.returning.is_some() {
        return Err(unsupported(insert.span, "INSERT ... RETURNING"));
    }
    let Some(source) = &insert.source else {
        return Err(unsupported(insert.span, "INSERT without VALUES"));
    };
    if source.with.is_some()
        || source.prior.is_some()
        || source.from.is_some()
        || source.where_.is_some()
        || source.group_by.is_some()
        || source.having.is_some()
        || source.order_by.is_some()
        || source.limit.is_some()
        || source.offset.is_some()
        || !source.window_defs.is_empty()
    {
        return Err(unsupported(insert.span, "INSERT ... SELECT form"));
    }
    let Some(rows) = &source.values else {
        return Err(unsupported(insert.span, "INSERT ... SELECT form"));
    };
    if rows.len() != 1 {
        return Err(unsupported(insert.span, "multi-row INSERT VALUES"));
    }
    let row = &rows[0];
    let resolution = resolve_scan(context, target_dialect, &insert.table.text, None)?;
    ensure_writable_dml_target(&resolution, &insert.table.text)?;
    let semantic_target = resolution.semantic.is_some();
    let columns_raw: Vec<String> = match &insert.columns {
        Some(columns) => columns.items.iter().map(|c| c.text.clone()).collect(),
        None => {
            if semantic_target {
                return Err(unsupported(
                    insert.span,
                    "semantic INSERT requires an explicit column list",
                ));
            }
            Vec::new()
        }
    };
    if let Some(columns) = &insert.columns {
        if columns.items.is_empty() {
            return Err(unsupported(insert.span, "empty INSERT column list"));
        }
    }
    if semantic_target {
        if row.items.len() != columns_raw.len() {
            return Err(unsupported(
                insert.span,
                "INSERT column/value count mismatch",
            ));
        }
    } else if !columns_raw.is_empty() && row.items.len() != columns_raw.len() {
        return Err(unsupported(
            insert.span,
            "INSERT column/value count mismatch",
        ));
    }

    let (mut module, block) = new_dml_module();
    let table_token = add_dml_table(&mut module, block, &resolution.table);
    let (scan_value, scan_index) = add_dml_scan(&mut module, block, &resolution);

    let mut physical_columns = Vec::with_capacity(columns_raw.len());
    for (index, raw_column) in columns_raw.iter().enumerate() {
        if let Some(target) = dml_write_field(&module, scan_index, raw_column, context)? {
            physical_columns.push(target.physical_column);
        } else {
            physical_columns.push(raw_column.clone());
        }
        let _ = index;
    }
    // Values are lowered against a synthetic values plan; field references in
    // INSERT VALUES are not part of the supported subset.
    let values_plan = add_plan_op(&mut module, block, "std.values", Vec::new(), Attrs::new());
    let mut value_values = Vec::with_capacity(row.items.len());
    for item in &row.items {
        value_values.push(lower_expr(&mut module, block, values_plan, &item.expr, false)?);
    }
    let mut project_operands = Vec::with_capacity(1 + value_values.len());
    project_operands.push(values_plan);
    project_operands.extend(value_values);
    let mut project_attrs = Attrs::new();
    put_strings(&mut project_attrs, "names", &physical_columns);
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
        context,
        target_dialect,
        true,
    )?;
    let input_plan = match row_filter {
        Some(predicate) => add_plan_op(
            &mut module,
            block,
            "std.filter",
            vec![project_plan, predicate],
            Attrs::new(),
        ),
        None => project_plan,
    };
    let mut attrs = Attrs::new();
    put_len(&mut attrs, "columns_len", physical_columns.len());
    for (index, column) in physical_columns.iter().enumerate() {
        put_str(&mut attrs, &format!("columns.{index}"), column);
    }
    attach_dml_semantic_attrs(&mut attrs, &resolution, row_filter.is_some());
    copy_native_rls_attrs(&module, scan_index, &mut attrs);
    let (_op, mut results) = module.add_op(
        block,
        "std.insert",
        vec![table_token, input_plan],
        vec![Type::Token],
        attrs,
        Vec::new(),
    );
    let token = results.remove(0);
    let _ = scan_value;
    finish_sqlite_dml(module, block, token, context, target_dialect)
}

fn lower_sqlite_update(
    sql: &str,
    comments: &[crate::trivia::Comment],
    update: &Update,
    context: Option<&RewriteContext<'_>>,
    target_dialect: Dialect,
) -> Result<(Module, ValueId), String> {
    let _ = sql;
    reject_dml_comments(comments)?;
    if update.with.is_some() {
        return Err(unsupported(update.span, "WITH before UPDATE"));
    }
    if update.replace_or.is_some() {
        return Err(unsupported(update.span, "UPDATE OR ... conflict clause"));
    }
    if update.db.is_some() {
        return Err(unsupported(update.span, "database-qualified UPDATE target"));
    }
    if update.indexed_by.is_some() || update.not_indexed {
        return Err(unsupported(update.span, "INDEXED BY / NOT INDEXED"));
    }
    if update.from.is_some() {
        return Err(unsupported(update.span, "UPDATE ... FROM"));
    }
    if update.returning.is_some() {
        return Err(unsupported(update.span, "UPDATE ... RETURNING"));
    }
    if update.sets.items.is_empty() {
        return Err(unsupported(update.span, "UPDATE without SET assignments"));
    }
    let resolution = resolve_scan(
        context,
        target_dialect,
        &update.table.text,
        update.alias.as_ref().map(|alias| alias.text.as_str()),
    )?;
    ensure_writable_dml_target(&resolution, &update.table.text)?;
    let (mut module, block) = new_dml_module();
    let table_token = add_dml_table(&mut module, block, &resolution.table);
    let (scan_value, scan_index) = add_dml_scan(&mut module, block, &resolution);

    let mut assignment_columns = Vec::new();
    let mut assignment_values = Vec::new();
    let mut seen_columns = std::collections::BTreeSet::new();
    for item in &update.sets.items {
        let Some(name) = &item.name else {
            return Err(unsupported(update.span, "UPDATE SET without column name"));
        };
        let physical = match dml_write_field(&module, scan_index, &name.text, context)? {
            Some(target) => target.physical_column,
            None => name.text.clone(),
        };
        if !seen_columns.insert(physical.to_ascii_lowercase()) {
            return Err(unsupported(
                update.span,
                format!("duplicate UPDATE assignment column `{}`", name.text),
            ));
        }
        assignment_columns.push(physical);
        assignment_values.push(lower_expr(&mut module, block, scan_value, &item.expr, false)?);
    }
    let mut project_operands = Vec::with_capacity(1 + assignment_values.len());
    project_operands.push(scan_value);
    project_operands.extend(assignment_values);
    let mut project_attrs = Attrs::new();
    put_strings(&mut project_attrs, "names", &assignment_columns);
    put_bool(&mut project_attrs, "wildcard", false);
    put_bool(&mut project_attrs, "semantic.dml_projection", true);
    let assignment_plan = add_plan_op(
        &mut module,
        block,
        "std.project",
        project_operands,
        project_attrs,
    );
    let user_predicate = match &update.where_ {
        Some(expr) => Some(lower_expr(&mut module, block, scan_value, expr, true)?),
        None => None,
    };
    let row_filter = dml_row_policy_filter(
        &mut module,
        block,
        scan_index,
        scan_value,
        context,
        target_dialect,
        false,
    )?;
    let predicate = combine_predicates(&mut module, block, user_predicate, row_filter)
        .unwrap_or_else(|| add_bool_const(&mut module, block, true));
    let mut attrs = Attrs::new();
    if let Some(alias) = &resolution.alias {
        put_str(&mut attrs, "alias", alias);
    }
    attach_dml_semantic_attrs(&mut attrs, &resolution, row_filter.is_some());
    copy_native_rls_attrs(&module, scan_index, &mut attrs);
    let (_op, mut results) = module.add_op(
        block,
        "std.update",
        vec![table_token, assignment_plan, predicate],
        vec![Type::Token],
        attrs,
        Vec::new(),
    );
    let token = results.remove(0);
    finish_sqlite_dml(module, block, token, context, target_dialect)
}

fn lower_sqlite_delete(
    sql: &str,
    comments: &[crate::trivia::Comment],
    delete: &Delete,
    context: Option<&RewriteContext<'_>>,
    target_dialect: Dialect,
) -> Result<(Module, ValueId), String> {
    let _ = sql;
    reject_dml_comments(comments)?;
    if delete.with.is_some() {
        return Err(unsupported(delete.span, "WITH before DELETE"));
    }
    if delete.replace_or.is_some() {
        return Err(unsupported(delete.span, "DELETE OR ... conflict clause"));
    }
    if delete.db.is_some() {
        return Err(unsupported(delete.span, "database-qualified DELETE target"));
    }
    if delete.indexed_by.is_some() || delete.not_indexed {
        return Err(unsupported(delete.span, "INDEXED BY / NOT INDEXED"));
    }
    if delete.returning.is_some() {
        return Err(unsupported(delete.span, "DELETE ... RETURNING"));
    }
    let resolution = resolve_scan(
        context,
        target_dialect,
        &delete.table.text,
        delete.alias.as_ref().map(|alias| alias.text.as_str()),
    )?;
    ensure_writable_dml_target(&resolution, &delete.table.text)?;
    let (mut module, block) = new_dml_module();
    let table_token = add_dml_table(&mut module, block, &resolution.table);
    let (scan_value, scan_index) = add_dml_scan(&mut module, block, &resolution);
    let user_predicate = match &delete.where_ {
        Some(expr) => Some(lower_expr(&mut module, block, scan_value, expr, true)?),
        None => None,
    };
    let row_filter = dml_row_policy_filter(
        &mut module,
        block,
        scan_index,
        scan_value,
        context,
        target_dialect,
        false,
    )?;
    let predicate = combine_predicates(&mut module, block, user_predicate, row_filter)
        .unwrap_or_else(|| add_bool_const(&mut module, block, true));
    let mut attrs = Attrs::new();
    if let Some(alias) = &resolution.alias {
        put_str(&mut attrs, "alias", alias);
    }
    attach_dml_semantic_attrs(&mut attrs, &resolution, row_filter.is_some());
    copy_native_rls_attrs(&module, scan_index, &mut attrs);
    let (_op, mut results) = module.add_op(
        block,
        "std.delete",
        vec![table_token, predicate],
        vec![Type::Token],
        attrs,
        Vec::new(),
    );
    let token = results.remove(0);
    finish_sqlite_dml(module, block, token, context, target_dialect)
}

// ---------------------------------------------------------------------------
// SELECT lowering
// ---------------------------------------------------------------------------

fn lower_select(
    module: &mut Module,
    block: BlockId,
    select: &Select,
    context: Option<&RewriteContext<'_>>,
    target_dialect: Dialect,
) -> Result<ValueId, String> {
    reject_unsupported_clauses(select)?;

    // 非递归 CTE：std.cte 采用 region 形态（body region 产出一个 relation），
    // 每个 CTE 在独立 body block 中 lowering 并以 std.return 结束，随后在
    // 外层 block 继续 lowering 主查询。
    if let Some(with) = &select.with {
        if with.recursive {
            return Err(unsupported(select.span, "recursive WITH/CTE"));
        }
        if with.ctes.is_empty() {
            return Err(unsupported(select.span, "WITH without CTE definitions"));
        }
        let func = module.blocks[block.0 as usize].func;
        for cte in &with.ctes {
            let region = module.add_region();
            let body_block = module.add_block(region, func, Vec::new());
            let plan = lower_select(module, body_block, &cte.select, context, target_dialect)?;
            module.add_op(
                body_block,
                "std.return",
                vec![plan],
                Vec::new(),
                Attrs::new(),
                Vec::new(),
            );
            let mut attrs = Attrs::new();
            put_str(&mut attrs, "name", &cte.name.text);
            if let Some(cols) = &cte.columns {
                let names: Vec<String> = cols.items.iter().map(|c| c.text.clone()).collect();
                put_strings(&mut attrs, "names", &names);
            }
            module.add_op(
                block,
                "std.cte",
                Vec::new(),
                vec![plan_type()],
                attrs,
                vec![region],
            );
        }
        let mut inner = select.clone();
        inner.with = None;
        return lower_select(module, block, &inner, context, target_dialect);
    }

    // 复合 SELECT（UNION/EXCEPT/INTERSECT）：prior 是左侧，当前节点是右侧；
    // 外层 ORDER BY/LIMIT 作用于整体（先 setop 再修饰）。
    if let (Some(prior), Some(op)) = (&select.prior, select.op) {
        let mut body = select.clone();
        body.prior = None;
        body.op = None;
        body.order_by = None;
        body.limit = None;
        body.offset = None;
        let right = lower_select(module, block, &body, context, target_dialect)?;
        let left = lower_select(module, block, prior, context, target_dialect)?;
        let (op_name, all) = match op {
            CompoundOp::Union => ("union", false),
            CompoundOp::UnionAll => ("union", true),
            CompoundOp::Except => ("except", false),
            CompoundOp::Intersect => ("intersect", false),
        };
        let mut attrs = Attrs::new();
        put_str(&mut attrs, "kind", op_name);
        put_bool(&mut attrs, "all", all);
        let input = add_plan_op(module, block, "std.setop", vec![left, right], attrs);
        return apply_order_limit(module, block, input, select);
    }

    let mut input = match &select.from {
        None => add_plan_op(module, block, "std.values", Vec::new(), Attrs::new()),
        Some(src) if left_join_eliminable(select, src, context) => {
            // 右表按唯一键至多匹配一行且其列在连接外未被引用：LEFT JOIN 可删。
            lower_scan(module, block, &src.items[0], context, target_dialect)?
        }
        Some(src) => lower_from(module, block, src, context, target_dialect)?,
    };

    if let Some(pred) = &select.where_ {
        // 生成式 SQL 常见的 `WHERE 1=1` / `AND TRUE`：安全化简（去掉恒真合取）。
        let mut pred = (**pred).clone();
        if !simplify_always_true(&mut pred) {
            let pred = lower_expr(module, block, input, &pred, true)?;
            input = add_plan_op(module, block, "std.filter", vec![input, pred], Attrs::new());
        }
    }

    // GROUP BY / HAVING / aggregate calls.  Order matches `build_plan`:
    // Aggregate (GROUP BY keys + aggregate args) → HAVING filter → Project.
    let keys = lower_group_keys(module, block, input, select)?;
    let aggs = collect_aggregate_calls(module, block, input, select)?;
    if let Some(having) = &select.having {
        // `build_plan` silently drops HAVING when there is no aggregation
        // context; that is not a plan shape we reproduce.
        if keys.is_empty() && aggs.is_empty() {
            return Err(unsupported(
                having.span,
                "HAVING without GROUP BY or aggregate",
            ));
        }
    }
    if !keys.is_empty() || !aggs.is_empty() {
        input = add_aggregate_op(module, block, input, &keys, &aggs);
        if let Some(having) = &select.having {
            let pred = lower_expr(module, block, input, having, true)?;
            input = add_plan_op(module, block, "std.filter", vec![input, pred], Attrs::new());
        }
    }

    // Projection.  `SELECT *` keeps the v1 representation: wildcard = true
    // and no explicit expressions; mixed `SELECT *, a` keeps `a` only.
    let mut operands = vec![input];
    let mut names: Vec<String> = Vec::new();
    let mut wildcard = false;
    for elem in &select.cols.items {
        if is_plain_wildcard(&elem.expr) {
            wildcard = true;
            continue;
        }
        if is_qualified_wildcard(&elem.expr) {
            return Err(unsupported(
                elem.expr.span,
                "qualified wildcard `table.*` (P3a)",
            ));
        }
        let value = lower_expr(module, block, input, &elem.expr, false)?;
        let name = match &elem.name {
            Some(name) => name.text.clone(),
            None => short_str(&render_expr(&elem.expr)),
        };
        operands.push(value);
        names.push(name);
    }
    let mut attrs = Attrs::new();
    put_strings(&mut attrs, "names", &names);
    put_bool(&mut attrs, "wildcard", wildcard);
    put_len(&mut attrs, "prefixes_len", 0);
    input = add_plan_op(module, block, "std.project", operands, attrs);

    // SELECT DISTINCT sits above the projection in the v1 plan
    // (`build_plan`); `ALL` carries no quantifier in the plan.
    // 元数据驱动：若单表来源且某唯一键/PK 已被投影覆盖，则行本就唯一，
    // DISTINCT 可安全消除（未知/连接/表达式形态一律保留）。
    if select.distinct == Some(true) {
        let redundant = match context {
            Some(context) => distinct_redundant(select, wildcard, context),
            None => false,
        };
        if !redundant {
            input = add_plan_op(module, block, "std.distinct", vec![input], Attrs::new());
        }
    }

    apply_order_limit(module, block, input, select)
}

fn apply_order_limit(
    module: &mut Module,
    block: BlockId,
    mut input: ValueId,
    select: &Select,
) -> Result<ValueId, String> {
    // ORDER BY.  `NULLS FIRST/LAST` is rejected instead of silently dropped
    // (the v1 `Plan::Sort` shape has no slot for it).
    if let Some(order) = &select.order_by {
        if !order.items.is_empty() {
            let mut operands = vec![input];
            let mut attrs = Attrs::new();
            let mut asc_values: Vec<bool> = Vec::new();
            for (index, item) in order.items.iter().enumerate() {
                if item.sorter_ref {
                    return Err(unsupported(
                        item.expr.span,
                        "ORDER BY inside a function call",
                    ));
                }
                if item.sort_nulls.is_some() {
                    return Err(unsupported(
                        item.expr.span,
                        "ORDER BY NULLS FIRST/LAST (not representable in the v1 plan)",
                    ));
                }
                let asc = !matches!(item.sort_order, Some(SortDir::Desc));
                operands.push(lower_expr(module, block, input, &item.expr, false)?);
                put_bool(&mut attrs, &format!("sort_keys.{index}.asc"), asc);
                asc_values.push(asc);
            }
            put_str(
                &mut attrs,
                "asc",
                asc_values
                    .iter()
                    .map(|ascending| if *ascending { "1" } else { "0" })
                    .collect::<Vec<_>>()
                    .join(","),
            );
            input = add_plan_op(module, block, "std.sort", operands, attrs);
        }
    }

    // LIMIT/OFFSET (integer constants only).
    let limit = match &select.limit {
        Some(expr) => Some(non_negative_constant(expr, "LIMIT")?),
        None => None,
    };
    let offset = match &select.offset {
        Some(expr) => non_negative_constant(expr, "OFFSET")?,
        None => 0,
    };
    if limit.is_some() || offset > 0 {
        let mut attrs = Attrs::new();
        let limit = match limit {
            Some(limit) => Some(i64::try_from(limit).map_err(|_| {
                unsupported(
                    select.limit.as_ref().map(|e| e.span).unwrap_or(select.span),
                    "LIMIT larger than i64::MAX",
                )
            })?),
            None => None,
        };
        if let Some(limit) = limit {
            attrs.insert("limit".to_string(), Attr::Int(limit));
        }
        let offset = i64::try_from(offset).map_err(|_| {
            unsupported(
                select
                    .offset
                    .as_ref()
                    .map(|e| e.span)
                    .unwrap_or(select.span),
                "OFFSET larger than i64::MAX",
            )
        })?;
        attrs.insert("offset".to_string(), Attr::Int(offset));
        input = add_plan_op(module, block, "std.limit", vec![input], attrs);
    }

    Ok(input)
}


fn reject_unsupported_clauses(select: &Select) -> Result<(), String> {
    if select.values.is_some() {
        return Err(unsupported(select.span, "VALUES query"));
    }
    if !select.window_defs.is_empty() {
        return Err(unsupported(select.span, "WINDOW clause"));
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// GROUP BY / aggregate calls
// ---------------------------------------------------------------------------

/// One aggregate call (display shape only; the SSA operand carries the argument).
#[derive(Debug, Clone, PartialEq)]
struct AggCall {
    func: String,
    distinct: bool,
    is_star: bool,
    display: String,
}

/// One aggregate call plus the SSA value of its argument (if any).
///
/// The SSA value is reused when building `std.aggregate` so the argument is
/// lowered once and stays a first-class operand.
struct AggSpec {
    call: AggCall,
    arg_value: Option<ValueId>,
}

/// SQLite aggregate functions the v1 aggregate plan models
/// (`scan::has_agg_expr` / `plan::collect_agg_calls_plan`).
fn is_supported_aggregate(name: &str) -> bool {
    matches!(name, "count" | "sum" | "avg" | "min" | "max")
}

/// Aggregate names SQLite knows but the v1 plan does not model.  Falling back
/// to a scalar `std.function` would silently change the query, so they are an
/// explicit `Unsupported`.
fn is_unmodelled_aggregate(name: &str) -> bool {
    matches!(name, "total" | "group_concat" | "string_agg")
}

/// Lower `GROUP BY` keys to SSA operands, resolving projection aliases the way
/// `build_plan` does (bare identifier matching a projection alias by
/// case-insensitive name).
fn lower_group_keys(
    module: &mut Module,
    block: BlockId,
    input: ValueId,
    select: &Select,
) -> Result<Vec<ValueId>, String> {
    let Some(group) = &select.group_by else {
        return Ok(Vec::new());
    };
    let aliases: Vec<(String, &Expr)> = select
        .cols
        .items
        .iter()
        .filter_map(|elem| {
            elem.name
                .as_ref()
                .map(|name| (name.text.to_ascii_lowercase(), &elem.expr))
        })
        .collect();
    let mut keys = Vec::with_capacity(group.items.len());
    for elem in &group.items {
        if elem.sorter_ref {
            return Err(unsupported(
                elem.expr.span,
                "ORDER BY inside GROUP BY",
            ));
        }
        let expr = resolve_group_alias(&elem.expr, &aliases);
        keys.push(lower_expr(module, block, input, expr, false)?);
    }
    Ok(keys)
}

fn resolve_group_alias<'a>(expr: &'a Expr, aliases: &[(String, &'a Expr)]) -> &'a Expr {
    if expr.op != EOp::Id || expr.table.is_some() {
        return expr;
    }
    let Some(tok) = &expr.tok else {
        return expr;
    };
    let key = tok.text.to_ascii_lowercase();
    aliases
        .iter()
        .find(|(alias, _)| *alias == key)
        .map(|(_, projected)| *projected)
        .unwrap_or(expr)
}

/// Collect aggregate calls from the projection and `HAVING` in `build_plan`'s
/// traversal order, deduplicated by display text.
fn collect_aggregate_calls(
    module: &mut Module,
    block: BlockId,
    input: ValueId,
    select: &Select,
) -> Result<Vec<AggSpec>, String> {
    let mut out: Vec<AggSpec> = Vec::new();
    for elem in &select.cols.items {
        if is_plain_wildcard(&elem.expr) || is_qualified_wildcard(&elem.expr) {
            continue;
        }
        collect_aggregates(module, block, input, &elem.expr, &mut out)?;
    }
    if let Some(having) = &select.having {
        collect_aggregates(module, block, input, having, &mut out)?;
    }
    Ok(out)
}

fn collect_aggregates(
    module: &mut Module,
    block: BlockId,
    input: ValueId,
    expr: &Expr,
    out: &mut Vec<AggSpec>,
) -> Result<(), String> {
    if expr.op == EOp::Function {
        let name = expr
            .tok
            .as_ref()
            .ok_or_else(|| malformed(expr, "function call without a name"))?;
        let lower = name.text.to_ascii_lowercase();
        if is_supported_aggregate(&lower) {
            let spec = build_aggregate_call(module, block, input, expr, name)?;
            if !out.iter().any(|existing| existing.call.display == spec.call.display) {
                out.push(spec);
            }
        } else if is_unmodelled_aggregate(&lower) {
            return Err(unsupported(
                expr.span,
                format!(
                    "aggregate function `{}` (not modelled by the v1 aggregate plan)",
                    name.text
                ),
            ));
        }
        // `collect_agg_calls_plan` also descends into function arguments.
        if let Some(args) = &expr.args {
            for arg in &args.items {
                collect_aggregates(module, block, input, &arg.expr, out)?;
            }
        }
        return Ok(());
    }
    if is_binary_expr(expr.op) {
        for side in [&expr.left, &expr.right].into_iter().flatten() {
            collect_aggregates(module, block, input, side, out)?;
        }
        return Ok(());
    }
    if expr.op == EOp::Cast {
        if let Some(inner) = &expr.left {
            collect_aggregates(module, block, input, inner, out)?;
        }
    }
    Ok(())
}

/// Binary nodes traversed by `plan::collect_agg_calls_plan` (`Expr::BinaryOp`).
fn is_binary_expr(op: EOp) -> bool {
    matches!(
        op,
        EOp::And
            | EOp::Or
            | EOp::Is
            | EOp::Isnot
            | EOp::Eq
            | EOp::Ne
            | EOp::Gt
            | EOp::Ge
            | EOp::Lt
            | EOp::Le
            | EOp::Bitand
            | EOp::Bitor
            | EOp::Lshift
            | EOp::Rshift
            | EOp::Plus
            | EOp::Minus
            | EOp::Star
            | EOp::Slash
            | EOp::Rem
            | EOp::Concat
            | EOp::Ptr
    )
}

fn build_aggregate_call(
    module: &mut Module,
    block: BlockId,
    input: ValueId,
    expr: &Expr,
    name: &crate::dialect::slt::ast::SStr,
) -> Result<AggSpec, String> {
    if expr.window.is_some() {
        return Err(unsupported(expr.span, "window function (OVER)"));
    }
    if expr.filter.is_some() {
        return Err(unsupported(expr.span, "aggregate FILTER (WHERE ...)"));
    }
    let empty = ExprList::default();
    let items = expr
        .args
        .as_ref()
        .unwrap_or(&empty)
        .items
        .as_slice();
    if items.iter().any(|arg| arg.sorter_ref) {
        return Err(unsupported(expr.span, "aggregate ORDER BY / WITHIN GROUP"));
    }
    // sltAST records `f(*)` as an empty argument list plus the star flag; the
    // `*` argument shape is also accepted defensively.
    let star = expr.num == Some(1)
        || (items.len() == 1 && items[0].expr.op == EOp::Asterisk);
    if star {
        if expr.distinct {
            return Err(unsupported(expr.span, "DISTINCT with `*` aggregate argument"));
        }
        if items.iter().any(|arg| arg.expr.op != EOp::Asterisk) {
            return Err(unsupported(expr.span, "`*` mixed with other aggregate arguments"));
        }
    }
    let mut arg_value = None;
    let mut rendered = Vec::with_capacity(items.len());
    if !star {
        for (index, item) in items.iter().enumerate() {
            let value = lower_expr(module, block, input, &item.expr, false)?;
            if index == 0 {
                arg_value = Some(value);
            }
            rendered.push(render_expr(&item.expr));
        }
    }
    let args = if star {
        "*".to_string()
    } else {
        rendered.join(", ")
    };
    let display = format!(
        "{}({}{})",
        name.text,
        if expr.distinct { "DISTINCT " } else { "" },
        args
    );
    Ok(AggSpec {
        call: AggCall {
            func: name.text.to_ascii_lowercase(),
            distinct: expr.distinct,
            is_star: star,
            display,
        },
        arg_value,
    })
}

/// Build `std.aggregate` with the P1c-3 typed layout: input, GROUP BY keys,
/// then aggregate arguments as SSA operands (`expr_layout = "ssa"`).
fn add_aggregate_op(
    module: &mut Module,
    block: BlockId,
    input: ValueId,
    keys: &[ValueId],
    aggs: &[AggSpec],
) -> ValueId {
    let arg_count = aggs.iter().filter(|agg| agg.arg_value.is_some()).count();
    let mut operands = Vec::with_capacity(1 + keys.len() + arg_count);
    operands.push(input);
    operands.extend_from_slice(keys);
    let mut attrs = Attrs::new();
    put_str(&mut attrs, "expr_layout", "ssa");
    put_len(&mut attrs, "keys_len", keys.len());
    put_len(&mut attrs, "aggs_len", aggs.len());
    let mut agg_specs: Vec<String> = Vec::with_capacity(aggs.len());
    let mut expr_index = keys.len();
    for (index, agg) in aggs.iter().enumerate() {
        let prefix = format!("aggs.{index}");
        put_str(&mut attrs, &format!("{prefix}.func"), &agg.call.func);
        if let Some(arg) = agg.arg_value {
            let arg_index = operands.len() - 1;
            operands.push(arg);
            attrs.insert(format!("{prefix}.arg_index"), Attr::Int(arg_index as i64));
            agg_specs.push(format!("{}:{}", agg.call.func, expr_index));
            expr_index += 1;
        } else {
            agg_specs.push(format!("{}:*", agg.call.func));
        }
        put_bool(&mut attrs, &format!("{prefix}.distinct"), agg.call.distinct);
        put_bool(&mut attrs, &format!("{prefix}.is_star"), agg.call.is_star);
        put_str(&mut attrs, &format!("{prefix}.display"), &agg.call.display);
    }
    put_str(&mut attrs, "aggs", agg_specs.join(","));
    add_plan_op(module, block, "std.aggregate", operands, attrs)
}


/// Build the `FROM` subtree as a left-deep join chain.
///
/// `sltAST` stores the join kind on the left item of each edge and the
/// `ON`/`USING` constraint on the right item, so edge `k -> k + 1` is
/// described by `items[k].jointype` and `items[k + 1].on/using`.
fn lower_from(
    module: &mut Module,
    block: BlockId,
    src: &SrcList,
    context: Option<&RewriteContext<'_>>,
    target_dialect: Dialect,
) -> Result<ValueId, String> {
    let mut items = src.items.iter();
    let first = items
        .next()
        .ok_or_else(|| "malformed SQLite AST: empty FROM list".to_string())?;
    let mut input = lower_scan(module, block, first, context, target_dialect)?;
    let mut previous = first;
    for item in items {
        let (kind, on) = lower_join(module, block, input, previous, item)?;
        let right = lower_scan(module, block, item, context, target_dialect)?;
        let mut attrs = Attrs::new();
        put_str(&mut attrs, "kind", kind);
        input = add_plan_op(
            module,
            block,
            "std.join",
            vec![input, right, on],
            attrs,
        );
        previous = item;
    }
    Ok(input)
}

/// Lower one join edge. Returns the v1 `Plan::Join` kind (`inner`/`left`) and
/// the `ON` predicate value.
fn lower_join(
    module: &mut Module,
    block: BlockId,
    input: ValueId,
    left: &SrcItem,
    right: &SrcItem,
) -> Result<(&'static str, ValueId), String> {
    let flags = left.jointype.0;
    let span = right
        .table
        .as_ref()
        .map(|table| table.span)
        .unwrap_or(Span::START);

    if flags & JoinFlags::NATURAL != 0 {
        return Err(unsupported(span, "NATURAL JOIN"));
    }
    if flags & JoinFlags::RIGHT != 0 {
        return Err(unsupported(span, "RIGHT/FULL OUTER JOIN"));
    }
    if flags & JoinFlags::OUTER != 0 && flags & JoinFlags::LEFT == 0 {
        return Err(unsupported(span, "OUTER JOIN without LEFT"));
    }
    let known = JoinFlags::INNER | JoinFlags::CROSS | JoinFlags::LEFT | JoinFlags::OUTER;
    if flags & !known != 0 {
        return Err(unsupported(
            span,
            format!("unrecognized JOIN flags 0x{flags:x}"),
        ));
    }
    if right.on.is_some() && right.using.is_some() {
        return Err(format!(
            "malformed SQLite AST: join with both ON and USING at {span}"
        ));
    }
    if let Some(using) = &right.using {
        let span = using.items.first().map(|id| id.span).unwrap_or(span);
        return Err(unsupported(
            span,
            "JOIN ... USING (not aligned with the v1 Plan shape)",
        ));
    }

    let kind = if flags & JoinFlags::LEFT != 0 {
        "left"
    } else {
        "inner"
    };
    let on = match &right.on {
        Some(expr) => lower_expr(module, block, input, expr, true)?,
        // Comma / CROSS / bare JOIN: every row pair matches.
        None => add_bool_const(module, block, true),
    };
    Ok((kind, on))
}

fn lower_scan(
    module: &mut Module,
    block: BlockId,
    item: &SrcItem,
    context: Option<&RewriteContext<'_>>,
    target_dialect: Dialect,
) -> Result<ValueId, String> {
    if item.select.is_some() {
        let span = item
            .select
            .as_ref()
            .map(|select| select.span)
            .unwrap_or(Span::START);
        return Err(unsupported(span, "subquery in FROM"));
    }
    if item.func_args.is_some() {
        return Err(unsupported(
            item.table
                .as_ref()
                .map(|table| table.span)
                .unwrap_or(Span::START),
            "table-valued function in FROM",
        ));
    }
    if item.not_indexed || item.indexed_by.is_some() {
        return Err(unsupported(
            item.table
                .as_ref()
                .map(|table| table.span)
                .unwrap_or(Span::START),
            "INDEXED BY / NOT INDEXED",
        ));
    }
    if item.db.is_some() {
        return Err(unsupported(
            item.db.as_ref().map(|db| db.span).unwrap_or(Span::START),
            "database-qualified table name",
        ));
    }
    let table = item
        .table
        .as_ref()
        .ok_or_else(|| "malformed SQLite AST: FROM item without a table".to_string())?;
    let resolution = resolve_scan(
        context,
        target_dialect,
        &table.text,
        item.alias.as_ref().map(|alias| alias.text.as_str()),
    )?;
    let mut attrs = Attrs::new();
    resolution.write_attrs(&mut attrs);
    let scan = add_plan_op(module, block, "std.scan", Vec::new(), attrs);
    set_result_span(module, scan, table.span);
    Ok(scan)
}

fn is_plain_wildcard(expr: &Expr) -> bool {
    expr.op == EOp::Asterisk
        && expr.left.is_none()
        && expr.right.is_none()
        && expr.args.is_none()
        && expr.select.is_none()
}

fn is_qualified_wildcard(expr: &Expr) -> bool {
    if expr.op != EOp::Dot {
        return false;
    }
    expr.left
        .as_deref()
        .is_some_and(|left| left.op == EOp::Asterisk)
        || expr
            .right
            .as_deref()
            .is_some_and(|right| right.op == EOp::Asterisk)
}

fn non_negative_constant(expr: &Expr, what: &str) -> Result<usize, String> {
    if expr.op != EOp::Integer {
        return Err(unsupported(
            expr.span,
            format!("{what} with a non-integer constant (P3a requires an integer literal)"),
        ));
    }
    let text = expr
        .tok
        .as_ref()
        .ok_or_else(|| malformed(expr, "integer literal without a token"))?;
    text.text.parse::<usize>().map_err(|_| {
        unsupported(
            expr.span,
            format!(
                "{what} integer `{}` is not a non-negative machine integer",
                text.text
            ),
        )
    })
}

// ---------------------------------------------------------------------------
// 谓词化简：恒真合取（1=1 / TRUE）去除
// ---------------------------------------------------------------------------

/// 原地化简；返回 `true` 表示整个表达式恒真（调用方应删除 filter）。
fn simplify_always_true(e: &mut Expr) -> bool {
    match e.op {
        EOp::TrueFalse => e
            .tok
            .as_ref()
            .map(|t| t.text.eq_ignore_ascii_case("true"))
            .unwrap_or(false),
        // sltAST 把无引号 TRUE 归一为 ID（lower_expr 同样按布尔字面量处理）。
        EOp::Id if e.table.is_none() => e
            .tok
            .as_ref()
            .map(|t| t.text.eq_ignore_ascii_case("true"))
            .unwrap_or(false),
        EOp::Eq => match (e.left.as_deref(), e.right.as_deref()) {
            (Some(l), Some(r)) if l.op == EOp::Integer && r.op == EOp::Integer => {
                match (l.tok.as_ref(), r.tok.as_ref()) {
                    (Some(a), Some(b)) => a.text == b.text,
                    _ => false,
                }
            }
            _ => false,
        },
        EOp::And => {
            let lt = e.left.as_mut().map(|x| simplify_always_true(x)).unwrap_or(false);
            let rt = e.right.as_mut().map(|x| simplify_always_true(x)).unwrap_or(false);
            match (lt, rt) {
                (true, true) => true,
                (true, false) => {
                    let r = e.right.take().expect("right operand checked");
                    *e = *r;
                    false
                }
                (false, true) => {
                    let l = e.left.take().expect("left operand checked");
                    *e = *l;
                    false
                }
                (false, false) => false,
            }
        }
        _ => false,
    }
}

// ---------------------------------------------------------------------------
// 元数据驱动改写：唯一键覆盖 → DISTINCT 消除
// ---------------------------------------------------------------------------

// ---------------------------------------------------------------------------
// 元数据驱动改写：LEFT JOIN 消除（右表唯一匹配且列未被外部引用）
// ---------------------------------------------------------------------------

/// `LEFT JOIN` 可安全删除的条件（保守）：
/// 1) 恰好两项、left 边标志为 LEFT（非 RIGHT/NATURAL/CROSS/OUTER 变体）；
/// 2) 右表是普通表（无子查询/表值函数/库限定/USING）；
/// 3) ON 谓词是若干 `left_col = right_col` 的 AND 合取（右列可唯一覆盖）；
/// 4) 右表在右列上存在**唯一键/主键**（至多匹配一行）；
/// 5) 右表列（限定名或可能歧义的非限定名）在投影/WHERE/GROUP/HAVING/ORDER/
///    LIMIT/OFFSET 中**均未被引用**（`*` 视为引用）。
fn left_join_eliminable(
    select: &Select,
    src: &SrcList,
    context: Option<&RewriteContext<'_>>,
) -> bool {
    let Some(context) = context else {
        return false;
    };
    let meta = context.meta;
    if src.items.len() != 2 {
        return false;
    }
    let flags = src.items[0].jointype.0;
    if flags & JoinFlags::LEFT == 0
        || flags & (JoinFlags::RIGHT | JoinFlags::NATURAL | JoinFlags::CROSS) != 0
    {
        return false;
    }
    let right = &src.items[1];
    if right.select.is_some()
        || right.func_args.is_some()
        || right.db.is_some()
        || right.using.is_some()
    {
        return false;
    }
    let Some(table) = &right.table else {
        return false;
    };
    let Some(on) = &right.on else {
        return false;
    };
    let right_name = right
        .alias
        .as_ref()
        .map(|a| a.text.clone())
        .unwrap_or_else(|| table.text.clone());
    let mut eq_cols = Vec::new();
    if !collect_join_eq_cols(on, &right_name, &mut eq_cols) || eq_cols.is_empty() {
        return false;
    }
    let def = match meta.table(&TableName::simple(table.text.clone())) {
        Ok(Some(def)) => def,
        _ => return false,
    };
    // Stage-4 provenance gate: only physically enforced, local, verified
    // unique keys may eliminate a LEFT JOIN.  File/semantic declarations,
    // inherited constraints and partial/expression indexes fail closed.
    if !def.has_rewrite_safe_unique_key(&eq_cols) {
        return false;
    }
    // 右表列不得在连接之外被引用（含可能歧义的非限定名）。
    !select_references_right(select, &right_name, &def)
}

fn collect_join_eq_cols(e: &Expr, right: &str, out: &mut Vec<String>) -> bool {
    match e.op {
        EOp::And => {
            let (Some(l), Some(r)) = (e.left.as_deref(), e.right.as_deref()) else {
                return false;
            };
            collect_join_eq_cols(l, right, out) && collect_join_eq_cols(r, right, out)
        }
        EOp::Eq => {
            let (Some(l), Some(r)) = (e.left.as_deref(), e.right.as_deref()) else {
                return false;
            };
            let (Some((lt, lc)), Some((rt, rc))) = (col_ref(l), col_ref(r)) else {
                return false;
            };
            let l_is = lt.as_deref().map(|t| t.eq_ignore_ascii_case(right)).unwrap_or(false);
            let r_is = rt.as_deref().map(|t| t.eq_ignore_ascii_case(right)).unwrap_or(false);
            match (l_is, r_is) {
                (true, false) => out.push(lc),
                (false, true) => out.push(rc),
                _ => return false,
            }
            true
        }
        _ => false,
    }
}

fn col_ref(e: &Expr) -> Option<(Option<String>, String)> {
    match e.op {
        EOp::Id | EOp::Column => e
            .tok
            .as_ref()
            .map(|t| (e.table.as_ref().map(|x| x.text.clone()), t.text.clone())),
        EOp::Dot => {
            let parts = column_parts(e).ok()?;
            match parts.as_slice() {
                [t, c] => Some((Some(t.clone()), c.clone())),
                [_, t, c] => Some((Some(t.clone()), c.clone())),
                [c] => Some((None, c.clone())),
                _ => None,
            }
        }
        _ => None,
    }
}

fn select_references_right(select: &Select, right: &str, def: &dendro_ir::meta::TableDef) -> bool {
    let cols: Vec<String> = def.columns.iter().map(|c| c.name.clone()).collect();
    let mut exprs: Vec<&Expr> = select.cols.items.iter().map(|i| &i.expr).collect();
    if let Some(w) = &select.where_ {
        exprs.push(w);
    }
    if let Some(g) = &select.group_by {
        exprs.extend(g.items.iter().map(|i| &i.expr));
    }
    if let Some(h) = &select.having {
        exprs.push(h);
    }
    if let Some(o) = &select.order_by {
        exprs.extend(o.items.iter().map(|i| &i.expr));
    }
    if let Some(l) = &select.limit {
        exprs.push(l);
    }
    if let Some(o) = &select.offset {
        exprs.push(o);
    }
    if select.prior.is_some() {
        return true; // 复合查询保守不消
    }
    exprs
        .into_iter()
        .any(|e| expr_references(e, right, &cols))
}

fn expr_references(e: &Expr, right: &str, right_cols: &[String]) -> bool {
    if e.op == EOp::Asterisk {
        return true; // `*` 覆盖右表列
    }
    if e.op == EOp::Select || e.op == EOp::Exists {
        return true; // 子查询保守不消
    }
    if let Some((t, c)) = col_ref(e) {
        if let Some(t) = t {
            return t.eq_ignore_ascii_case(right);
        }
        // 非限定名：若与右表列同名则无法排除歧义 → 保守视为引用。
        if right_cols.iter().any(|rc| rc.eq_ignore_ascii_case(&c)) {
            return true;
        }
    }
    let mut hit = false;
    if let Some(l) = &e.left {
        hit |= expr_references(l, right, right_cols);
    }
    if let Some(r) = &e.right {
        hit |= expr_references(r, right, right_cols);
    }
    if let Some(args) = &e.args {
        for i in &args.items {
            hit |= expr_references(&i.expr, right, right_cols);
        }
    }
    hit
}

/// 单表来源、且投影包含某唯一键（主键或唯一索引）全部列 → 行已唯一。
fn distinct_redundant(
    select: &Select,
    wildcard: bool,
    context: &RewriteContext<'_>,
) -> bool {
    let meta = context.meta;
    let Some(from) = &select.from else {
        return false;
    };
    if from.items.len() != 1 {
        return false;
    }
    let item = &from.items[0];
    if item.select.is_some() || item.func_args.is_some() || item.db.is_some() {
        return false;
    }
    let Some(table) = &item.table else {
        return false;
    };
    let def = match meta.table(&TableName::simple(table.text.clone())) {
        Ok(Some(def)) => def,
        _ => return false, // 未知/不可用 → 保守保留 DISTINCT
    };
    let keys = def.rewrite_safe_unique_keys();
    if keys.is_empty() {
        return false;
    }
    if wildcard {
        return true; // SELECT DISTINCT * 覆盖全部列（含任一已强制唯一键）
    }
    let projected = projection_columns(select);
    keys.iter().any(|key| {
        key.iter()
            .all(|column| projected.contains(&column.to_ascii_lowercase()))
    })
}

/// 投影中**纯列引用**的列名（小写）。表达式/别名不贡献（保守）。
fn projection_columns(select: &Select) -> HashSet<String> {
    let mut out = HashSet::new();
    for elem in &select.cols.items {
        if let Some(name) = plain_column(&elem.expr) {
            out.insert(name.to_ascii_lowercase());
        }
    }
    out
}

fn plain_column(e: &Expr) -> Option<String> {
    match e.op {
        EOp::Id | EOp::Column => e.tok.as_ref().map(|t| t.text.clone()),
        EOp::Dot => column_parts(e).ok().and_then(|p| p.last().cloned()),
        _ => None,
    }
}

// ---------------------------------------------------------------------------
// Expression lowering
// ---------------------------------------------------------------------------

fn set_result_span(module: &mut Module, value: ValueId, span: Span) {
    if let dendro_ir::ValueDef::Op { op, .. } = module.values[value.0 as usize].def {
        module.ops[op.0 as usize].span = Some(dendro_ir::Span {
            start: span.start.offset as u32,
            end: span.end.offset as u32,
        });
    }
}

fn lower_expr(
    module: &mut Module,
    block: BlockId,
    input: ValueId,
    expr: &Expr,
    predicate: bool,
) -> Result<ValueId, String> {
    let value = lower_expr_inner(module, block, input, expr, predicate)?;
    set_result_span(module, value, expr.span);
    Ok(value)
}

fn lower_expr_inner(
    module: &mut Module,
    block: BlockId,
    input: ValueId,
    expr: &Expr,
    predicate: bool,
) -> Result<ValueId, String> {
    match expr.op {
        EOp::Id => {
            let tok = expr
                .tok
                .as_ref()
                .ok_or_else(|| malformed(expr, "identifier without a token"))?;
            // SQLite resolves unquoted TRUE/FALSE identifiers as boolean
            // literals when no column shadows them; sltAST does not record
            // quoting, so this is the documented P3a approximation.
            if expr.table.is_none() {
                if tok.text.eq_ignore_ascii_case("true") {
                    return Ok(add_bool_const(module, block, true));
                }
                if tok.text.eq_ignore_ascii_case("false") {
                    return Ok(add_bool_const(module, block, false));
                }
            }
            lower_column(module, block, input, std::slice::from_ref(&tok.text), predicate)
        }
        EOp::Column => {
            let tok = expr
                .tok
                .as_ref()
                .ok_or_else(|| malformed(expr, "column reference without a token"))?;
            let mut parts = Vec::with_capacity(2);
            if let Some(table) = &expr.table {
                parts.push(table.text.clone());
            }
            parts.push(tok.text.clone());
            lower_column(module, block, input, &parts, predicate)
        }
        EOp::Dot => {
            let parts = column_parts(expr)?;
            lower_column(module, block, input, &parts, predicate)
        }
        EOp::Integer | EOp::Float => {
            let tok = expr
                .tok
                .as_ref()
                .ok_or_else(|| malformed(expr, "numeric literal without a token"))?;
            let kind = if expr.op == EOp::Integer { "int" } else { "float" };
            Ok(add_literal(
                module,
                block,
                kind,
                Some(&tok.text),
                expr_type(predicate),
            ))
        }
        EOp::String => {
            let tok = expr
                .tok
                .as_ref()
                .ok_or_else(|| malformed(expr, "string literal without a token"))?;
            Ok(add_literal(
                module,
                block,
                "text",
                Some(&tok.text),
                expr_type(predicate),
            ))
        }
        EOp::Null => Ok(add_literal(
            module,
            block,
            "null",
            None,
            expr_type(predicate),
        )),
        EOp::TrueFalse => {
            let tok = expr
                .tok
                .as_ref()
                .ok_or_else(|| malformed(expr, "boolean literal without a token"))?;
            let value = if tok.text.eq_ignore_ascii_case("true") {
                true
            } else if tok.text.eq_ignore_ascii_case("false") {
                false
            } else {
                return Err(unsupported(
                    expr.span,
                    format!("boolean literal `{}`", tok.text),
                ));
            };
            Ok(add_bool_const(module, block, value))
        }
        EOp::Uminus | EOp::Uplus => {
            let inner = expr
                .left
                .as_deref()
                .ok_or_else(|| malformed(expr, "unary operator without an operand"))?;
            let inner = lower_expr(module, block, input, inner, false)?;
            let name = if expr.op == EOp::Uminus { "std.neg" } else { "std.pos" };
            Ok(add_expr_op(
                module,
                block,
                name,
                vec![inner],
                Attrs::new(),
                expr_type(predicate),
            ))
        }
        EOp::Not => lower_not(module, block, input, expr),
        EOp::Isnull | EOp::Notnull => {
            let inner = expr
                .left
                .as_deref()
                .ok_or_else(|| malformed(expr, "IS NULL without an operand"))?;
            let inner = lower_expr(module, block, input, inner, false)?;
            let mut attrs = Attrs::new();
            put_bool(&mut attrs, "negated", expr.op == EOp::Notnull);
            Ok(add_expr_op(
                module,
                block,
                "std.is_null",
                vec![inner],
                attrs,
                Type::Bool,
            ))
        }
        EOp::Eq | EOp::Ne | EOp::Gt | EOp::Ge | EOp::Lt | EOp::Le => {
            lower_binary(module, block, input, expr, predicate)
        }
        EOp::Plus | EOp::Minus | EOp::Star | EOp::Slash | EOp::Rem | EOp::Concat => {
            lower_binary(module, block, input, expr, predicate)
        }
        EOp::And | EOp::Or => lower_binary(module, block, input, expr, predicate),
        EOp::In => lower_in(module, block, input, expr, false),
        EOp::Between => lower_between(module, block, input, expr, false),
        EOp::LikeKw => lower_like(module, block, input, expr, false),
        EOp::Function => lower_function(module, block, input, expr, predicate),
        EOp::Case => lower_case(module, block, input, expr, predicate),
        EOp::Cast => lower_cast(module, block, input, expr, predicate),
        other => Err(unsupported(
            expr.span,
            format!("expression operator {} in P3a", other.name()),
        )),
    }
}

/// `CAST(expr AS type)` → `std.cast`（attrs `kind`/`data_type`；与 ssa_bridge 对齐）。
/// 类型名统一大写（sqlparser DataType 对常见拼写可原样回写；不可回写时发射端显式报错）。
fn lower_cast(
    module: &mut Module,
    block: BlockId,
    input: ValueId,
    expr: &Expr,
    predicate: bool,
) -> Result<ValueId, String> {
    let inner = expr
        .left
        .as_deref()
        .ok_or_else(|| malformed(expr, "CAST without an operand"))?;
    let ty = expr
        .tok
        .as_ref()
        .ok_or_else(|| malformed(expr, "CAST without a target type"))?;
    let inner = lower_expr(module, block, input, inner, false)?;
    let mut attrs = Attrs::new();
    let target_type = ty.text.trim().to_ascii_uppercase();
    put_str(&mut attrs, "kind", "cast");
    put_str(&mut attrs, "target_type", &target_type);
    // Compatibility: dendro-ir's execution lowering currently reads `data_type`.
    put_str(&mut attrs, "data_type", &target_type);
    Ok(add_expr_op(
        module,
        block,
        "std.cast",
        vec![inner],
        attrs,
        expr_type(predicate),
    ))
}

/// `CASE [operand] WHEN c THEN r … [ELSE e] END`
/// sltAST：`left` = operand（可空），`args` = [when, then, …, else?]；
/// 长度为奇数 ⇔ 有 ELSE。
fn lower_case(
    module: &mut Module,
    block: BlockId,
    input: ValueId,
    expr: &Expr,
    predicate: bool,
) -> Result<ValueId, String> {
    let empty = ExprList::default();
    let items = expr.args.as_ref().unwrap_or(&empty).items.as_slice();
    if items.is_empty() {
        return Err(malformed(expr, "CASE without WHEN branches"));
    }
    let has_operand = expr.left.is_some();
    let has_else = items.len() % 2 == 1;
    let pairs = items.len() / 2;
    if pairs == 0 || (has_else && items.len() < 3) {
        return Err(malformed(expr, "CASE shape"));
    }
    let mut operands = Vec::with_capacity(usize::from(has_operand) + items.len());
    if let Some(op) = &expr.left {
        operands.push(lower_expr(module, block, input, op, false)?);
    }
    for item in items {
        operands.push(lower_expr(module, block, input, &item.expr, false)?);
    }
    let mut attrs = Attrs::new();
    put_bool(&mut attrs, "operand", has_operand);
    put_len(&mut attrs, "when_count", pairs);
    put_bool(&mut attrs, "has_else", has_else);
    Ok(add_expr_op(
        module,
        block,
        "std.case",
        operands,
        attrs,
        expr_type(predicate),
    ))
}

fn lower_column(
    module: &mut Module,
    block: BlockId,
    input: ValueId,
    parts: &[String],
    predicate: bool,
) -> Result<ValueId, String> {
    if parts.is_empty() {
        return Err("malformed SQLite AST: empty column reference".to_string());
    }
    let mut attrs = Attrs::new();
    put_len(&mut attrs, "part_len", parts.len());
    for (index, part) in parts.iter().enumerate() {
        put_str(&mut attrs, &format!("part.{index}.value"), part);
    }
    put_str(
        &mut attrs,
        "name",
        parts.last().cloned().unwrap_or_default(),
    );
    attrs.insert("col_id".to_string(), Attr::Int(0));
    Ok(add_expr_op(
        module,
        block,
        "std.field",
        vec![input],
        attrs,
        expr_type(predicate),
    ))
}

fn column_parts(expr: &Expr) -> Result<Vec<String>, String> {
    match expr.op {
        EOp::Id => {
            let tok = expr
                .tok
                .as_ref()
                .ok_or_else(|| malformed(expr, "identifier without a token"))?;
            Ok(vec![tok.text.clone()])
        }
        EOp::Column => {
            let tok = expr
                .tok
                .as_ref()
                .ok_or_else(|| malformed(expr, "column reference without a token"))?;
            let mut parts = Vec::with_capacity(2);
            if let Some(table) = &expr.table {
                parts.push(table.text.clone());
            }
            parts.push(tok.text.clone());
            Ok(parts)
        }
        EOp::Dot => {
            if is_qualified_wildcard(expr) {
                return Err(unsupported(expr.span, "qualified wildcard `table.*` (P3a)"));
            }
            let left = expr
                .left
                .as_deref()
                .ok_or_else(|| malformed(expr, "qualified name without a left part"))?;
            let right = expr
                .right
                .as_deref()
                .ok_or_else(|| malformed(expr, "qualified name without a right part"))?;
            let mut parts = column_parts(left)?;
            parts.extend(column_parts(right)?);
            Ok(parts)
        }
        other => Err(unsupported(
            expr.span,
            format!("{} is not a column reference", other.name()),
        )),
    }
}

fn lower_not(module: &mut Module, block: BlockId, input: ValueId, expr: &Expr) -> Result<ValueId, String> {
    let inner = expr
        .left
        .as_deref()
        .ok_or_else(|| malformed(expr, "NOT without an operand"))?;
    // The SQLite grammar wraps `NOT IN`, `NOT BETWEEN` and `NOT LIKE` in a
    // `NOT` node.  Fold it into the operator's `negated` attribute so the
    // lowered expression matches the v1 AST node shape (`InList{negated}` …).
    match inner.op {
        EOp::In => return lower_in(module, block, input, inner, true),
        EOp::Between => return lower_between(module, block, input, inner, true),
        EOp::LikeKw => return lower_like(module, block, input, inner, true),
        _ => {}
    }
    let inner = lower_expr(module, block, input, inner, true)?;
    Ok(add_expr_op(
        module,
        block,
        "std.not",
        vec![inner],
        Attrs::new(),
        Type::Bool,
    ))
}

fn lower_binary(
    module: &mut Module,
    block: BlockId,
    input: ValueId,
    expr: &Expr,
    predicate: bool,
) -> Result<ValueId, String> {
    if matches!(expr.op, EOp::And | EOp::Or) {
        // SQL `AND`/`OR` are associative.  Fold the chain to the right so the
        // lowered SSA matches the v1 plan shape (and stays deterministic)
        // regardless of how the left-recursive SQLite grammar grouped it.
        let mut chain = Vec::new();
        flatten_logic(expr, expr.op, &mut chain);
        return lower_logic_chain(module, block, input, expr.op, &chain);
    }
    let op = binary_op(expr.op)
        .ok_or_else(|| unsupported(expr.span, format!("binary operator {}", expr.op.name())))?;
    let left = expr
        .left
        .as_deref()
        .ok_or_else(|| malformed(expr, "binary operator without a left operand"))?;
    let right = expr
        .right
        .as_deref()
        .ok_or_else(|| malformed(expr, "binary operator without a right operand"))?;
    let left = lower_expr(module, block, input, left, false)?;
    let right = lower_expr(module, block, input, right, false)?;
    let name = binary_std_op(op);
    let mut attrs = Attrs::new();
    if name != "std.concat" {
        put_str(&mut attrs, "op", op);
    }
    let ty = if matches!(name, "std.compare" | "std.logic") {
        Type::Bool
    } else {
        expr_type(predicate || is_predicate_binary(expr.op))
    };
    Ok(add_expr_op(module, block, name, vec![left, right], attrs, ty))
}

fn flatten_logic<'a>(expr: &'a Expr, op: EOp, out: &mut Vec<&'a Expr>) {
    if expr.op == op {
        if let Some(left) = expr.left.as_deref() {
            flatten_logic(left, op, out);
        }
        if let Some(right) = expr.right.as_deref() {
            flatten_logic(right, op, out);
        }
        return;
    }
    out.push(expr);
}

fn lower_logic_chain(
    module: &mut Module,
    block: BlockId,
    input: ValueId,
    op: EOp,
    chain: &[&Expr],
) -> Result<ValueId, String> {
    let text = binary_op(op).expect("AND/OR have registered operator text");
    let mut iter = chain.iter().rev();
    let first = iter
        .next()
        .ok_or_else(|| "malformed SQLite AST: empty boolean chain".to_string())?;
    let mut value = lower_expr(module, block, input, first, true)?;
    for expr in iter {
        let left = lower_expr(module, block, input, expr, true)?;
        let mut attrs = Attrs::new();
        put_str(&mut attrs, "op", text);
        value = add_expr_op(
            module,
            block,
            "std.logic",
            vec![left, value],
            attrs,
            Type::Bool,
        );
    }
    Ok(value)
}

fn lower_in(
    module: &mut Module,
    block: BlockId,
    input: ValueId,
    expr: &Expr,
    negated: bool,
) -> Result<ValueId, String> {
    if expr.select.is_some() {
        return Err(unsupported(expr.span, "IN (SELECT ...) subquery"));
    }
    let inner = expr
        .left
        .as_deref()
        .ok_or_else(|| malformed(expr, "IN without a left operand"))?;
    let list = expr
        .args
        .as_ref()
        .ok_or_else(|| malformed(expr, "IN without a value list"))?;
    if list.items.is_empty() {
        return Err(unsupported(expr.span, "empty IN () list"));
    }
    let mut operands = Vec::with_capacity(list.items.len() + 1);
    operands.push(lower_expr(module, block, input, inner, false)?);
    for item in &list.items {
        operands.push(lower_expr(module, block, input, &item.expr, false)?);
    }
    let mut attrs = Attrs::new();
    put_bool(&mut attrs, "negated", negated);
    Ok(add_expr_op(
        module,
        block,
        "std.in_list",
        operands,
        attrs,
        Type::Bool,
    ))
}

fn lower_between(
    module: &mut Module,
    block: BlockId,
    input: ValueId,
    expr: &Expr,
    negated: bool,
) -> Result<ValueId, String> {
    let inner = expr
        .left
        .as_deref()
        .ok_or_else(|| malformed(expr, "BETWEEN without a left operand"))?;
    let list = expr
        .args
        .as_ref()
        .ok_or_else(|| malformed(expr, "BETWEEN without bounds"))?;
    if list.items.len() != 2 {
        return Err(malformed(expr, "BETWEEN needs exactly two bounds"));
    }
    let inner = lower_expr(module, block, input, inner, false)?;
    let low = lower_expr(module, block, input, &list.items[0].expr, false)?;
    let high = lower_expr(module, block, input, &list.items[1].expr, false)?;
    let mut attrs = Attrs::new();
    put_bool(&mut attrs, "negated", negated);
    Ok(add_expr_op(
        module,
        block,
        "std.between",
        vec![inner, low, high],
        attrs,
        Type::Bool,
    ))
}

fn lower_like(
    module: &mut Module,
    block: BlockId,
    input: ValueId,
    expr: &Expr,
    negated: bool,
) -> Result<ValueId, String> {
    // SQLite stores LIKE as an infix function with args [pattern, expr, escape?].
    let list = expr
        .args
        .as_ref()
        .ok_or_else(|| malformed(expr, "LIKE without arguments"))?;
    if list.items.len() != 2 && list.items.len() != 3 {
        return Err(malformed(expr, "LIKE needs a pattern and an expression"));
    }
    let inner = lower_expr(module, block, input, &list.items[1].expr, false)?;
    let pattern = lower_expr(module, block, input, &list.items[0].expr, false)?;
    let mut attrs = Attrs::new();
    put_bool(&mut attrs, "negated", negated);
    put_bool(&mut attrs, "any", false);
    if let Some(escape) = list.items.get(2) {
        let tok = escape
            .expr
            .tok
            .as_ref()
            .ok_or_else(|| malformed(&escape.expr, "LIKE ESCAPE without a token"))?;
        if escape.expr.op != EOp::String {
            return Err(unsupported(
                escape.expr.span,
                "LIKE ESCAPE with a non-string constant",
            ));
        }
        put_str(&mut attrs, "escape", &tok.text);
    }
    Ok(add_expr_op(
        module,
        block,
        "std.like",
        vec![inner, pattern],
        attrs,
        Type::Bool,
    ))
}

fn lower_function(
    module: &mut Module,
    block: BlockId,
    input: ValueId,
    expr: &Expr,
    predicate: bool,
) -> Result<ValueId, String> {
    if expr.window.is_some() {
        return Err(unsupported(expr.span, "window function (OVER)"));
    }
    if expr.filter.is_some() {
        return Err(unsupported(expr.span, "aggregate FILTER (WHERE ...)"));
    }
    let name = expr
        .tok
        .as_ref()
        .ok_or_else(|| malformed(expr, "function call without a name"))?;
    let lower = name.text.to_ascii_lowercase();
    let aggregate = is_supported_aggregate(&lower);
    if !aggregate {
        if is_unmodelled_aggregate(&lower) {
            return Err(unsupported(
                expr.span,
                format!(
                    "aggregate function `{}` (not modelled by the v1 aggregate plan)",
                    name.text
                ),
            ));
        }
        if expr.distinct {
            return Err(unsupported(expr.span, "DISTINCT function arguments"));
        }
    }
    let empty = ExprList::default();
    let args = expr.args.as_ref().unwrap_or(&empty);

    let mut attrs = Attrs::new();
    put_len(&mut attrs, "name_len", 1);
    put_str(&mut attrs, "name.0.value", &name.text);
    put_str(&mut attrs, "name", &name.text);
    put_str(&mut attrs, "args_style", "list");
    if expr.distinct {
        put_str(&mut attrs, "duplicate_treatment", "distinct");
    }
    // `f(*)` is an empty argument list in sltAST; the marker lowers to the
    // typed `wildcard` argument kind that `ssa_bridge` decodes back to
    // `FunctionArgExpr::Wildcard` (so the projection keeps `count(*)`).
    let star = aggregate
        && (expr.num == Some(1)
            || (args.items.len() == 1 && args.items[0].expr.op == EOp::Asterisk));
    put_len(&mut attrs, "args_len", if star { 1 } else { args.items.len() });
    let mut operands = Vec::with_capacity(args.items.len());
    if star {
        if expr.distinct {
            return Err(unsupported(expr.span, "DISTINCT with `*` aggregate argument"));
        }
        put_str(&mut attrs, "args.0.kind", "wildcard");
    } else {
        for (index, arg) in args.items.iter().enumerate() {
            if arg.sorter_ref {
                return Err(unsupported(
                    arg.expr.span,
                    "ORDER BY inside a function call",
                ));
            }
            if arg.expr.op == EOp::Asterisk {
                return Err(unsupported(
                    arg.expr.span,
                    format!("`*` argument to function `{}`", name.text),
                ));
            }
            put_str(&mut attrs, &format!("args.{index}.kind"), "expr");
            operands.push(lower_expr(module, block, input, &arg.expr, false)?);
        }
    }
    Ok(add_expr_op(
        module,
        block,
        "std.function",
        operands,
        attrs,
        expr_type(predicate),
    ))
}

fn binary_op(op: EOp) -> Option<&'static str> {
    Some(match op {
        EOp::Eq => "=",
        EOp::Ne => "<>",
        EOp::Gt => ">",
        EOp::Ge => ">=",
        EOp::Lt => "<",
        EOp::Le => "<=",
        EOp::Plus => "+",
        EOp::Minus => "-",
        EOp::Star => "*",
        EOp::Slash => "/",
        EOp::Rem => "%",
        EOp::Concat => "||",
        EOp::And => "AND",
        EOp::Or => "OR",
        _ => return None,
    })
}

fn is_predicate_binary(op: EOp) -> bool {
    matches!(
        op,
        EOp::Eq | EOp::Ne | EOp::Gt | EOp::Ge | EOp::Lt | EOp::Le | EOp::And | EOp::Or
    )
}

// ---------------------------------------------------------------------------
// SSA construction helpers
// ---------------------------------------------------------------------------

fn add_plan_op(
    module: &mut Module,
    block: BlockId,
    name: &str,
    operands: Vec<ValueId>,
    attrs: Attrs,
) -> ValueId {
    let (_op, mut results) =
        module.add_op(block, name, operands, vec![plan_type()], attrs, Vec::new());
    results.remove(0)
}

fn add_expr_op(
    module: &mut Module,
    block: BlockId,
    name: &str,
    operands: Vec<ValueId>,
    attrs: Attrs,
    ty: Type,
) -> ValueId {
    let (_op, mut results) = module.add_op(block, name, operands, vec![ty], attrs, Vec::new());
    results.remove(0)
}

fn wrap_root_comments(
    module: &mut Module,
    block: BlockId,
    sql: &str,
    comments: &[crate::trivia::Comment],
    root: ValueId,
) -> Result<ValueId, String> {
    attach_comments(module, block, root, sql, comments, Some(Dialect::Sqlite))
}

fn add_literal(
    module: &mut Module,
    block: BlockId,
    kind: &str,
    value: Option<&str>,
    ty: Type,
) -> ValueId {
    let mut attrs = Attrs::new();
    put_str(&mut attrs, "kind", kind);
    put_str(&mut attrs, "value", value.unwrap_or(""));
    add_expr_op(module, block, "std.literal", Vec::new(), attrs, ty)
}

/// Boolean literal (`std.bool_literal`), also used as the `ON` predicate of
/// unconstrained joins (comma, `CROSS JOIN`, bare `JOIN`).
fn add_bool_const(module: &mut Module, block: BlockId, value: bool) -> ValueId {
    let mut attrs = Attrs::new();
    put_bool(&mut attrs, "value", value);
    add_expr_op(module, block, "std.bool_literal", Vec::new(), attrs, Type::Bool)
}

fn put_len(attrs: &mut Attrs, key: &str, len: usize) {
    attrs.insert(key.to_string(), Attr::Int(len as i64));
}

fn put_str(attrs: &mut Attrs, key: &str, value: impl AsRef<str>) {
    attrs.insert(key.to_string(), Attr::Str(value.as_ref().to_string()));
}

fn put_bool(attrs: &mut Attrs, key: &str, value: bool) {
    attrs.insert(key.to_string(), Attr::Bool(value));
}

fn put_strings(attrs: &mut Attrs, prefix: &str, values: &[String]) {
    put_len(attrs, &format!("{prefix}_len"), values.len());
    for (index, value) in values.iter().enumerate() {
        put_str(attrs, &format!("{prefix}.{index}"), value);
    }
}

// ---------------------------------------------------------------------------
// Display rendering (sqlparser-free replacement for `ssa_bridge::expr_from_ssa`
// used only for projection names / aggregate `display` attributes).
//
// The former dendro-sql path decoded the SSA value back to a `sqlparser::ast::Expr`
// and used its `Display`.  dendro-parse must not depend on sqlparser, so this
// renders the **sltAST** shape directly.  It only needs to cover the subset that
// `lower_expr` accepts; anything else already failed before reaching here.
// ---------------------------------------------------------------------------

fn short_str(s: &str) -> String {
    s.chars().take(40).collect()
}

fn render_expr(e: &Expr) -> String {
    use EOp::*;
    let tok = |e: &Expr| e.tok.as_ref().map(|t| t.text.clone()).unwrap_or_default();
    let un = |e: &Expr| e.left.as_deref().map(render_expr).unwrap_or_default();
    let bin = |e: &Expr, op: &str| {
        let l = e.left.as_deref().map(render_expr).unwrap_or_default();
        let r = e.right.as_deref().map(render_expr).unwrap_or_default();
        format!("{l} {op} {r}")
    };
    match e.op {
        Id | Column => match &e.table {
            Some(t) if !tok(e).is_empty() => format!("{}.{}", t.text, tok(e)),
            _ => tok(e),
        },
        Dot => column_parts(e).unwrap_or_default().join("."),
        Integer | Float | QNumber | Variable => tok(e),
        String => format!("'{}'", tok(e)),
        Blob => tok(e),
        Null => "NULL".to_string(),
        TrueFalse => tok(e).to_ascii_uppercase(),
        Asterisk => "*".to_string(),
        Uminus => format!("-{}", un(e)),
        Uplus => format!("+{}", un(e)),
        Bitnot => format!("~{}", un(e)),
        Not => format!("NOT {}", un(e)),
        Isnull => format!("{} IS NULL", un(e)),
        Notnull => format!("{} IS NOT NULL", un(e)),
        Eq => bin(e, "="),
        Ne => bin(e, "<>"),
        Gt => bin(e, ">"),
        Ge => bin(e, ">="),
        Lt => bin(e, "<"),
        Le => bin(e, "<="),
        Plus => bin(e, "+"),
        Minus => bin(e, "-"),
        Star => bin(e, "*"),
        Slash => bin(e, "/"),
        Rem => bin(e, "%"),
        Concat => bin(e, "||"),
        And => bin(e, "AND"),
        Or => bin(e, "OR"),
        Is => bin(e, "IS"),
        Isnot => bin(e, "IS NOT"),
        Bitand => bin(e, "&"),
        Bitor => bin(e, "|"),
        Lshift => bin(e, "<<"),
        Rshift => bin(e, ">>"),
        Function => {
            let name = tok(e);
            let empty = ExprList::default();
            let args = e.args.as_ref().unwrap_or(&empty);
            let star = e.num == Some(1)
                || (args.items.len() == 1 && args.items[0].expr.op == EOp::Asterisk);
            let rendered = if star {
                "*".to_string()
            } else {
                args.items
                    .iter()
                    .map(|a| render_expr(&a.expr))
                    .collect::<Vec<_>>()
                    .join(", ")
            };
            let distinct = if e.distinct { "DISTINCT " } else { "" };
            format!("{name}({distinct}{rendered})")
        }
        In => {
            let left = un(e);
            let empty = ExprList::default();
            let list = e.args.as_ref().unwrap_or(&empty);
            let items = list
                .items
                .iter()
                .map(|a| render_expr(&a.expr))
                .collect::<Vec<_>>()
                .join(", ");
            format!("{left} IN ({items})")
        }
        Between => {
            let left = un(e);
            let empty = ExprList::default();
            let list = e.args.as_ref().unwrap_or(&empty);
            let low = list.items.first().map(|a| render_expr(&a.expr)).unwrap_or_default();
            let high = list.items.get(1).map(|a| render_expr(&a.expr)).unwrap_or_default();
            format!("{left} BETWEEN {low} AND {high}")
        }
        LikeKw | Glob | Regexp | Match => {
            let op = match e.op {
                LikeKw => "LIKE",
                Glob => "GLOB",
                Regexp => "REGEXP",
                _ => "MATCH",
            };
            let empty = ExprList::default();
            let list = e.args.as_ref().unwrap_or(&empty);
            let pat = list.items.first().map(|a| render_expr(&a.expr)).unwrap_or_default();
            let inner = list.items.get(1).map(|a| render_expr(&a.expr)).unwrap_or_default();
            format!("{inner} {op} {pat}")
        }
        other => other.name().to_string(),
    }
}
