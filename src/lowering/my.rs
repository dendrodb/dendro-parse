//! MySQL dialect AST → unified `dendro-ir` SSA lowering.
//!
//! The parser stays MySQL/TiDB-specific (`dialect::my`); emission goes through
//! the shared channel machinery: SQL-standard constructs become `std.*` ops
//! (standard channel), MySQL-specific constructs become `mysql.*` ops
//! (dialect channel).  Anything outside this initial lowering subset is an
//! explicit `Unsupported` error with a source position — never a silent
//! translation.

use dendro_ir::observe::RewriteContext;
use dendro_ir::{Attr, Module, Span as IrSpan, ValueId};

use super::trivia::attach_comments;
use super::channel::{
    expr_type, put_bool, put_len, put_str, put_strings, short_str, Attrs, Dialect, IrLowerer,
};
use super::semantic::{
    apply_cost_aware_rewrites, apply_index_selection, apply_large_result_aggregate_pushdown,
    apply_many_to_many_dedup, apply_semantic_field_maps, resolve_scan,
};
use crate::dialect::my::ast::{
    Assignment, BinaryOperationExpr, ByItem, ColumnNameExpr, Expr, FuncCallExpr, InsertStmt,
    IsNullExpr, Join, JoinType, Limit, Op, PatternInExpr, PatternLikeOrIlikeExpr, ResultSetNode,
    SelectStmt, SelectStmtKind, Statement, TableName, TableRefsClause, TableSource, Value,
    ValueExpr,
};
use crate::span::Span;

/// Lower one MySQL `SELECT` statement (or a MySQL-specific
/// `INSERT ... ON DUPLICATE KEY UPDATE`) to a verified SSA module.
///
/// Standard SQL is emitted through the `std.*` channel; `ON DUPLICATE KEY
/// UPDATE` is emitted through the `mysql.*` dialect channel
/// (`mysql.on_duplicate_key_update`).
pub fn parse_my_to_ssa(sql: &str) -> Result<(Module, ValueId), String> {
    lower_my(sql, None, Dialect::Mysql)
}

pub(crate) fn lower_my(
    sql: &str,
    context: Option<RewriteContext<'_>>,
    target_dialect: Dialect,
) -> Result<(Module, ValueId), String> {
    let (tree, comments) = crate::dialect::my::bison_glue::parse_with_trivia(sql)
        .map_err(|err| format!("MySQL parse error: {err}"))?;
    let start = sql.len() - sql.trim_start().len();
    let end = sql.trim_end().len().max(start);
    let stmt_span = crate::span::Span::from_offsets(sql, start, end);
    let stmt = match tree.stmts.as_slice() {
        [stmt] => stmt,
        [] => {
            return Err(format!(
                "unsupported MySQL batch: expected exactly one statement, got none at {stmt_span}"
            ))
        }
        stmts => {
            return Err(format!(
                "unsupported MySQL batch: expected exactly one statement, got {} at {stmt_span}",
                stmts.len()
            ))
        }
    };
    let mut lower = Lowerer {
        sql,
        ir: IrLowerer::new(Dialect::Mysql, "query"),
        input: None,
        context,
        target_dialect,
    };
    let root = match stmt {
        Statement::Select(select) => lower.lower_select(select)?,
        Statement::Insert(insert) => lower.lower_insert_on_duplicate(insert)?,
        other => {
            return Err(lower.unsupported_error(
                0,
                format!(
                    "statement `{}` (unified MySQL lowering subset)",
                    statement_kind(other)
                ),
            ))
        }
    };
    let root = lower.wrap_root_comments(root, &comments)?;
    let context = lower.context;
    apply_semantic_field_maps(&mut lower.ir.module, context.as_ref(), target_dialect)?;
    apply_many_to_many_dedup(&mut lower.ir.module)?;
    apply_large_result_aggregate_pushdown(&mut lower.ir.module, context.as_ref())?;
    apply_index_selection(&mut lower.ir.module, context.as_ref(), target_dialect)?;
    apply_cost_aware_rewrites(&mut lower.ir.module)?;
    lower.ir.finish(root)
}

struct Lowerer<'sql, 'ctx> {
    sql: &'sql str,
    ir: IrLowerer,
    /// Current relation value that `std.field` column references bind to.
    input: Option<ValueId>,
    context: Option<RewriteContext<'ctx>>,
    target_dialect: Dialect,
}

impl<'sql, 'ctx> Lowerer<'sql, 'ctx> {
    fn field_input(&self) -> Result<ValueId, String> {
        self.input.ok_or_else(|| {
            "internal error: MySQL column reference lowered without a relation input".to_string()
        })
    }

    fn wrap_root_comments(
        &mut self,
        root: ValueId,
        comments: &[crate::trivia::Comment],
    ) -> Result<ValueId, String> {
        attach_comments(
            &mut self.ir.module,
            self.ir.block,
            root,
            self.sql,
            comments,
            Some(Dialect::Mysql),
        )
    }

    fn raw_span(&self, offset: usize) -> Span {
        let offset = offset.min(self.sql.len());
        Span::from_offsets(self.sql, offset, offset)
    }

    fn offset_span(&self, offset: usize) -> Span {
        self.raw_span(offset)
    }

    fn ir_span(&self, offset: usize) -> Option<IrSpan> {
        let offset = offset.min(self.sql.len()) as u32;
        Some(IrSpan {
            start: offset,
            end: offset,
        })
    }

    fn unsupported<T>(&self, offset: usize, what: impl AsRef<str>) -> Result<T, String> {
        Err(format!(
            "unsupported MySQL SQL: {} at {}",
            what.as_ref(),
            self.offset_span(offset)
        ))
    }

    fn unsupported_error(&self, offset: usize, what: impl AsRef<str>) -> String {
        format!(
            "unsupported MySQL SQL: {} at {}",
            what.as_ref(),
            self.offset_span(offset)
        )
    }

    fn malformed<T>(&self, offset: usize, what: impl AsRef<str>) -> Result<T, String> {
        Err(format!(
            "malformed MySQL AST: {} at {}",
            what.as_ref(),
            self.offset_span(offset)
        ))
    }

    fn lower_select(&mut self, stmt: &SelectStmt) -> Result<ValueId, String> {
        let loc = select_location(stmt);
        if stmt.with.is_some() {
            return self.unsupported(loc, "WITH clause");
        }
        if stmt.after_set_operator.is_some() {
            return self.unsupported(loc, "set operation (UNION/INTERSECT/EXCEPT)");
        }
        if !matches!(stmt.kind, SelectStmtKind::Select) {
            return self.unsupported(loc, "TABLE/VALUES query");
        }
        if !stmt.window_specs.is_empty() {
            return self.unsupported(loc, "WINDOW clause");
        }
        if stmt.select_into.is_some() {
            return self.unsupported(loc, "SELECT INTO clause");
        }
        if stmt.lock_info.is_some() {
            return self.unsupported(loc, "SELECT locking clause");
        }
        if stmt.select_stmt_opts.sql_small_result
            || stmt.select_stmt_opts.sql_big_result
            || stmt.select_stmt_opts.sql_buffer_result
            || stmt.select_stmt_opts.calc_found_rows
        {
            return self.unsupported(loc, "SELECT result options");
        }
        if stmt.group_by.as_ref().is_some_and(|gb| !gb.items.is_empty() || gb.rollup) || stmt.having.is_some() {
            return self.unsupported(loc, "GROUP BY/HAVING");
        }

        let mut input = match &stmt.from {
            None => self
                .ir
                .standard_plan("std.values", Vec::new(), Attrs::new(), None)?,
            Some(table_refs) => self.lower_table_refs(table_refs)?,
        };

        if let Some(where_clause) = &stmt.where_clause {
            self.input = Some(input);
            let pred = self.lower_expr(where_clause, true)?;
            input = self.ir.standard_plan(
                "std.filter",
                vec![input, pred],
                Attrs::new(),
                self.ir_span(expr_offset(where_clause)),
            )?;
        }

        self.input = Some(input);
        let mut operands = vec![input];
        let mut names: Vec<String> = Vec::new();
        let mut wildcard = false;
        for field in &stmt.fields.fields {
            if let Some(wild) = &field.wild_card {
                if !wild.schema.is_empty() || !wild.table.is_empty() {
                    return self.unsupported(field.offset, "qualified wildcard `table.*`");
                }
                wildcard = true;
                continue;
            }
            let expr = match &field.expr {
                Some(expr) => expr,
                None => return self.malformed(field.offset, "select field without expression"),
            };
            let value = self.lower_expr(expr, false)?;
            let name = if !field.as_name.is_empty() {
                field.as_name.clone()
            } else {
                short_str(&render_expr(expr))
            };
            operands.push(value);
            names.push(name);
        }
        let mut attrs = Attrs::new();
        put_strings(&mut attrs, "names", &names);
        put_bool(&mut attrs, "wildcard", wildcard);
        put_len(&mut attrs, "prefixes_len", 0);
        input = self
            .ir
            .standard_plan("std.project", operands, attrs, None)?;
        self.input = Some(input);

        if stmt.distinct {
            input = self
                .ir
                .standard_plan("std.distinct", vec![input], Attrs::new(), None)?;
        }

        self.apply_order_limit(input, stmt)
    }

    fn lower_table_refs(&mut self, refs: &TableRefsClause) -> Result<ValueId, String> {
        self.lower_join(&refs.table_refs)
    }

    fn lower_join(&mut self, join: &Join) -> Result<ValueId, String> {
        let Some(left_node) = &join.left else {
            return self.malformed(join.offset, "JOIN without a left operand");
        };
        let left = self.lower_result_set_node(left_node)?;
        let Some(right_node) = &join.right else {
            if join.on.is_some() || !join.r#using.is_empty() || join.natural_join || join.straight_join {
                return self.malformed(join.offset, "single table with JOIN qualifiers");
            }
            return Ok(left);
        };
        if join.natural_join || !join.r#using.is_empty() {
            return self.unsupported(join.offset, "NATURAL/USING JOIN");
        }
        if join.straight_join {
            return self.unsupported(join.offset, "STRAIGHT_JOIN");
        }
        let kind = match join.tp {
            JoinType::CrossJoin => "inner",
            JoinType::LeftJoin => "left",
            JoinType::RightJoin | JoinType::FullJoin => {
                return self.unsupported(join.offset, "RIGHT/FULL JOIN")
            }
        };
        // SQLite lowering emits the ON predicate before the right side.
        let saved_input = self.input;
        self.input = Some(left);
        let on = match &join.on {
            Some(on) => self.lower_expr(&on.expr, true)?,
            None => self.ir.bool_const(true, self.ir_span(join.offset))?,
        };
        self.input = saved_input;
        let right = self.lower_result_set_node(right_node)?;
        let mut attrs = Attrs::new();
        put_str(&mut attrs, "kind", kind);
        self.ir.standard_plan(
            "std.join",
            vec![left, right, on],
            attrs,
            self.ir_span(join.offset),
        )
    }

    fn lower_result_set_node(&mut self, node: &ResultSetNode) -> Result<ValueId, String> {
        match node {
            ResultSetNode::TableName(table) => self.lower_table_name(table, None),
            ResultSetNode::TableSource(source) => self.lower_table_source(source),
            ResultSetNode::Join(join) => self.lower_join(join),
            ResultSetNode::Select(select) => self.unsupported(
                select_location(select),
                "subquery/derived table in FROM",
            ),
            ResultSetNode::SetOpr(_) => self.unsupported(0, "set operation in FROM"),
        }
    }

    fn lower_table_source(&mut self, source: &TableSource) -> Result<ValueId, String> {
        match source.source.as_ref() {
            ResultSetNode::TableName(table) => {
                let alias = if source.as_name.is_empty() {
                    None
                } else {
                    Some(source.as_name.as_str())
                };
                self.lower_table_name(table, alias)
            }
            other => self.unsupported(
                source.offset,
                format!(
                    "derived table in FROM ({})",
                    result_set_kind(other)
                ),
            ),
        }
    }

    fn lower_table_name(
        &mut self,
        table: &TableName,
        alias: Option<&str>,
    ) -> Result<ValueId, String> {
        if !table.schema.is_empty() {
            return self.unsupported(0, "schema-qualified table name");
        }
        if !table.partition_names.is_empty() {
            return self.unsupported(0, "PARTITION clause");
        }
        let resolution = resolve_scan(
            self.context.as_ref(),
            self.target_dialect,
            &table.name,
            alias,
        )?;
        let mut attrs = Attrs::new();
        resolution.write_attrs(&mut attrs);
        self.ir.standard_plan("std.scan", Vec::new(), attrs, None)
    }

    fn apply_order_limit(
        &mut self,
        mut input: ValueId,
        stmt: &SelectStmt,
    ) -> Result<ValueId, String> {
        if let Some(order) = &stmt.order_by {
            if !order.items.is_empty() {
                self.input = Some(input);
                let mut operands = vec![input];
                let mut attrs = Attrs::new();
                let mut asc_values = Vec::with_capacity(order.items.len());
                for (index, item) in order.items.iter().enumerate() {
                    operands.push(self.lower_by_item(item)?);
                    put_bool(&mut attrs, &format!("sort_keys.{index}.asc"), !item.desc);
                    asc_values.push(!item.desc);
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
                input = self.ir.standard_plan(
                    "std.sort",
                    operands,
                    attrs,
                    self.ir_span(order.pos),
                )?;
            }
        }
        if let Some(limit) = &stmt.limit {
            input = self.apply_limit(input, limit)?;
        }
        Ok(input)
    }

    fn lower_by_item(&mut self, item: &ByItem) -> Result<ValueId, String> {
        self.lower_expr(&item.expr, false)
    }

    fn apply_limit(&mut self, input: ValueId, limit: &Limit) -> Result<ValueId, String> {
        let count = match &limit.count {
            Some(expr) => Some(self.const_u64(expr, "LIMIT")?),
            None => None,
        };
        let offset = match &limit.offset {
            Some(expr) => self.const_u64(expr, "OFFSET")?,
            None => 0,
        };
        if count.is_none() && offset == 0 {
            return Ok(input);
        }
        let mut attrs = Attrs::new();
        if let Some(count) = count {
            attrs.insert(
                "limit".to_string(),
                Attr::Int(i64::try_from(count).map_err(|_| {
                    "unsupported MySQL SQL: LIMIT larger than i64::MAX".to_string()
                })?),
            );
        }
        let offset = i64::try_from(offset)
            .map_err(|_| "unsupported MySQL SQL: OFFSET larger than i64::MAX".to_string())?;
        attrs.insert("offset".to_string(), Attr::Int(offset));
        self.ir
            .standard_plan("std.limit", vec![input], attrs, self.ir_span(limit.pos))
    }

    fn const_u64(&self, expr: &Expr, what: &str) -> Result<u64, String> {
        let value = match expr {
            Expr::ValueExpr(ValueExpr {
                value: Value::Int(n),
                ..
            }) => *n,
            _ => {
                return self.unsupported(
                    expr_offset(expr),
                    format!("{what} with a non-integer constant"),
                )
            }
        };
        u64::try_from(value).map_err(|_| {
            format!(
                "unsupported MySQL SQL: negative {what} at {}",
                self.offset_span(expr_offset(expr))
            )
        })
    }

    fn lower_insert_on_duplicate(&mut self, insert: &InsertStmt) -> Result<ValueId, String> {
        if insert.is_replace
            || insert.ignore_err
            || !matches!(insert.priority, crate::dialect::my::ast::Priority::NoPriority)
            || !insert.partition_names.is_empty()
            || insert.setlist
            || insert.select.is_some()
            || insert.lists.is_empty()
        {
            return self.unsupported(
                insert.offset,
                "INSERT form outside ON DUPLICATE KEY UPDATE lowering subset",
            );
        }
        if insert.on_duplicate.is_empty() {
            return self.unsupported(
                insert.offset,
                "INSERT without ON DUPLICATE KEY UPDATE (unified MySQL lowering subset)",
            );
        }
        let table = self.insert_target_table(&insert.table, insert.offset)?;
        let mut columns: Vec<String> = Vec::new();
        if let Some(cols) = &insert.columns {
            for column in cols {
                columns.push(column_name_text(column));
            }
        }
        let input = self
            .ir
            .standard_plan("std.values", Vec::new(), Attrs::new(), None)?;
        self.input = Some(input);
        let mut value_values = Vec::new();
        for row in &insert.lists {
            for expr in row {
                value_values.push(self.lower_expr(expr, false)?);
            }
        }
        let mut assignment_columns = Vec::new();
        let mut assignment_values = Vec::new();
        for assignment in &insert.on_duplicate {
            assignment_columns.push(assignment_name_text(assignment));
            assignment_values.push(self.lower_expr(&assignment.expr, false)?);
        }
        let mut operands = Vec::with_capacity(1 + value_values.len() + assignment_values.len());
        operands.push(input);
        operands.extend(value_values.iter().copied());
        operands.extend(assignment_values.iter().copied());
        let mut attrs = Attrs::new();
        put_str(&mut attrs, "table", table.to_ascii_lowercase());
        put_strings(&mut attrs, "columns", &columns);
        put_len(&mut attrs, "values_rows", insert.lists.len());
        put_len(&mut attrs, "values_len", value_values.len());
        put_strings(&mut attrs, "assignment_columns", &assignment_columns);
        put_len(&mut attrs, "assignments_len", assignment_values.len());
        self.ir.dialect_plan(
            "mysql.on_duplicate_key_update",
            operands,
            attrs,
            self.ir_span(insert.offset),
        )
    }

    fn insert_target_table(
        &self,
        refs: &TableRefsClause,
        offset: usize,
    ) -> Result<String, String> {
        let join = &refs.table_refs;
        if join.right.is_some() {
            return self.unsupported(offset, "multi-table INSERT target");
        }
        let Some(left) = &join.left else {
            return self.malformed(offset, "INSERT target missing");
        };
        match left.as_ref() {
            ResultSetNode::TableName(table) => Ok(table.name.clone()),
            ResultSetNode::TableSource(source) => match source.source.as_ref() {
                ResultSetNode::TableName(table) => Ok(table.name.clone()),
                _ => self.malformed(offset, "INSERT target is not a base table"),
            },
            _ => self.malformed(offset, "INSERT target is not a base table"),
        }
    }

    fn lower_expr(&mut self, expr: &Expr, predicate: bool) -> Result<ValueId, String> {
        match expr {
            Expr::ValueExpr(value) => self.lower_value(value, predicate),
            Expr::ColumnNameExpr(column) => self.lower_column(column, predicate),
            Expr::BinaryOperationExpr(binary) => self.lower_binary(binary, predicate),
            Expr::UnaryOperationExpr(unary) => {
                let is_not = matches!(unary.op, Op::Not);
                let inner = self.lower_expr(&unary.v, is_not)?;
                match unary.op {
                    Op::Not => self.ir.not(inner, self.ir_span(unary.offset)),
                    Op::Minus => {
                        self.ir.unary("-", inner, expr_type(predicate), self.ir_span(unary.offset))
                    }
                    Op::Plus => {
                        self.ir.unary("+", inner, expr_type(predicate), self.ir_span(unary.offset))
                    }
                    other => self.unsupported(
                        unary.offset,
                        format!("unary operator `{other:?}`"),
                    ),
                }
            }
            Expr::ParenthesesExpr(paren) => self.lower_expr(&paren.expr, predicate),
            Expr::IsNullExpr(is_null) => self.lower_is_null(is_null),
            Expr::PatternInExpr(in_list) => self.lower_in(in_list),
            Expr::BetweenExpr(between) => {
                let expr_value = self.lower_expr(&between.expr, false)?;
                let low = self.lower_expr(&between.left, false)?;
                let high = self.lower_expr(&between.right, false)?;
                self.ir.between(
                    expr_value,
                    low,
                    high,
                    between.not,
                    self.ir_span(between.offset),
                )
            }
            Expr::PatternLikeOrIlikeExpr(like) => self.lower_like(like),
            Expr::FuncCallExpr(func) => self.lower_funcall(func, predicate),
            other => self.unsupported(
                expr_offset(other),
                format!("expression `{}` (unified MySQL lowering subset)", expr_kind(other)),
            ),
        }
    }

    fn lower_value(&mut self, value: &ValueExpr, predicate: bool) -> Result<ValueId, String> {
        let span = self.ir_span(value.offset);
        match &value.value {
            Value::Int(n) => {
                let text = n.to_string();
                self.number_literal(&text, "int", predicate, span)
            }
            Value::Float(text) | Value::Decimal(text) => {
                self.number_literal(text, "float", predicate, span)
            }
            Value::Str(text) => {
                self.ir.literal("text", Some(text.as_str()), expr_type(predicate), span)
            }
            Value::Bool(value) => self.ir.bool_const(*value, span),
            Value::Null => self.ir.literal("null", None, expr_type(predicate), span),
            Value::BigInt(text) => self.number_literal(text, "int", predicate, span),
            Value::Hex(_) => self.unsupported(value.offset, "hex/binary literal"),
            Value::Introduced { .. } => {
                self.unsupported(value.offset, "character set introducer literal")
            }
        }
    }

    fn number_literal(
        &mut self,
        value: &str,
        kind: &str,
        predicate: bool,
        span: Option<IrSpan>,
    ) -> Result<ValueId, String> {
        self.ir.literal(kind, Some(value), expr_type(predicate), span)
    }

    fn lower_column(
        &mut self,
        column: &ColumnNameExpr,
        predicate: bool,
    ) -> Result<ValueId, String> {
        let parts = column_name_parts(&column.name);
        if parts.is_empty() {
            return self.malformed(column.offset, "empty column reference");
        }
        let input = self.field_input()?;
        self.ir
            .column(input, &parts, predicate, self.ir_span(column.offset))
    }

    fn lower_binary(
        &mut self,
        binary: &BinaryOperationExpr,
        predicate: bool,
    ) -> Result<ValueId, String> {
        let span = self.ir_span(binary.offset);
        if matches!(binary.op, Op::LogicAnd | Op::LogicOr) {
            let mut flat: Vec<&Expr> = Vec::new();
            flatten_logic(&binary.l, binary.op, &mut flat);
            flatten_logic(&binary.r, binary.op, &mut flat);
            if flat.is_empty() {
                return self.malformed(binary.offset, "empty AND/OR expression");
            }
            // Fold right-to-left like the SQLite lowering (`lower_logic_chain`):
            // the rightmost operand's ops are emitted first and each remaining
            // operand wraps the accumulated value as its left.
            let text = if binary.op == Op::LogicAnd { "AND" } else { "OR" };
            let mut iter = flat.iter().rev();
            let last = *iter.next().expect("non-empty AND/OR chain");
            let mut value = self.lower_expr(last, true)?;
            for item in iter {
                let left = self.lower_expr(item, true)?;
                value = self.ir.binary(text, left, value, false, span)?;
            }
            return Ok(value);
        }
        let text = binary_op_text(binary.op).ok_or_else(|| {
            self.unsupported_error(
                binary.offset,
                format!("binary operator `{:?}`", binary.op),
            )
        })?;
        let left = self.lower_expr(&binary.l, false)?;
        let right = self.lower_expr(&binary.r, false)?;
        self.ir.binary(text, left, right, predicate, span)
    }

    fn lower_is_null(&mut self, is_null: &IsNullExpr) -> Result<ValueId, String> {
        let inner = self.lower_expr(&is_null.expr, false)?;
        self.ir
            .is_null(inner, is_null.not, self.ir_span(is_null.offset))
    }

    fn lower_in(&mut self, in_list: &PatternInExpr) -> Result<ValueId, String> {
        if in_list.sel.is_some() {
            return self.unsupported(in_list.offset, "IN (SELECT ...) subquery");
        }
        let inner = self.lower_expr(&in_list.expr, false)?;
        let mut items = Vec::with_capacity(in_list.list.len());
        for item in &in_list.list {
            items.push(self.lower_expr(item, false)?);
        }
        self.ir
            .in_list(inner, items, in_list.not, self.ir_span(in_list.offset))
    }

    fn lower_like(&mut self, like: &PatternLikeOrIlikeExpr) -> Result<ValueId, String> {
        if !like.is_like {
            return self.unsupported(like.offset, "ILIKE");
        }
        let inner = self.lower_expr(&like.expr, false)?;
        let pattern = self.lower_expr(&like.pattern, false)?;
        let escape_text = (like.escape != b'\\').then(|| char::from(like.escape).to_string());
        self.ir.like(
            inner,
            pattern,
            like.not,
            escape_text.as_deref(),
            self.ir_span(like.offset),
        )
    }

    fn lower_funcall(
        &mut self,
        func: &FuncCallExpr,
        predicate: bool,
    ) -> Result<ValueId, String> {
        if !func.schema.is_empty() {
            return self.unsupported(func.offset, "schema-qualified function call");
        }
        if is_aggregate_name(&func.fn_name) {
            return self.unsupported(
                func.offset,
                format!(
                    "aggregate function `{}` (GROUP BY/aggregate lowering not in the unified subset)",
                    func.fn_name
                ),
            );
        }
        let mut args = Vec::with_capacity(func.args.len());
        for arg in &func.args {
            args.push(self.lower_expr(arg, false)?);
        }
        self.ir.function(
            &func.fn_name.clone(),
            args,
            false,
            false,
            predicate,
            self.ir_span(func.offset),
        )
    }
}

fn is_aggregate_name(name: &str) -> bool {
    matches!(
        name.to_ascii_lowercase().as_str(),
        "count" | "sum" | "avg" | "min" | "max"
    )
}

fn flatten_logic<'a>(expr: &'a Expr, op: Op, out: &mut Vec<&'a Expr>) {
    match expr {
        Expr::BinaryOperationExpr(binary) if binary.op == op => {
            flatten_logic(&binary.l, op, out);
            flatten_logic(&binary.r, op, out);
        }
        other => out.push(other),
    }
}

fn binary_op_text(op: Op) -> Option<&'static str> {
    Some(match op {
        Op::Eq => "=",
        Op::Ne => "<>",
        Op::Lt => "<",
        Op::Le => "<=",
        Op::Gt => ">",
        Op::Ge => ">=",
        Op::Plus => "+",
        Op::Minus => "-",
        Op::Mul => "*",
        Op::Div => "/",
        Op::Mod => "%",
        _ => return None,
    })
}

fn column_name_parts(name: &crate::dialect::my::ast::ColumnName) -> Vec<String> {
    let mut parts = Vec::new();
    if !name.schema.is_empty() {
        parts.push(name.schema.clone());
    }
    if !name.table.is_empty() {
        parts.push(name.table.clone());
    }
    if !name.name.is_empty() {
        parts.push(name.name.clone());
    }
    parts
}

fn column_name_text(name: &crate::dialect::my::ast::ColumnName) -> String {
    column_name_parts(name).join(".")
}

fn assignment_name_text(assignment: &Assignment) -> String {
    column_name_text(&assignment.column)
}

fn expr_offset(expr: &Expr) -> usize {
    match expr {
        Expr::ValueExpr(e) => e.offset,
        Expr::ColumnNameExpr(e) => e.offset,
        Expr::BinaryOperationExpr(e) => e.offset,
        Expr::UnaryOperationExpr(e) => e.offset,
        Expr::ParenthesesExpr(e) => e.offset,
        Expr::RowExpr(e) => e.offset,
        Expr::IsNullExpr(e) => e.offset,
        Expr::PatternInExpr(e) => e.offset,
        Expr::BetweenExpr(e) => e.offset,
        Expr::PatternLikeOrIlikeExpr(e) => e.offset,
        Expr::MatchAgainst(e) => e.offset,
        Expr::ExistsSubqueryExpr(e) => e.offset,
        Expr::CompareSubqueryExpr(e) => e.offset,
        Expr::AggregateFuncExpr(e) => e.offset,
        Expr::WindowFuncExpr(e) => e.offset,
        Expr::IsTruthExpr(e) => e.offset,
        Expr::FuncCallExpr(e) => e.offset,
        Expr::CaseExpr(e) => e.offset,
        Expr::FuncCastExpr(e) => e.offset,
        Expr::SubqueryExpr(e) => e.offset,
        Expr::PositionExpr(e) => e.pos,
        Expr::TimeUnitExpr(_) => 0,
        Expr::DefaultExpr(e) => e.offset,
        Expr::ParamMarkerExpr(e) => e.offset,
        Expr::VariableExpr(e) => e.offset,
        Expr::SetCollationExpr(e) => e.offset,
        Expr::UdfExpr(e) => e.offset,
        Expr::ValuesExpr(e) => e.offset,
        Expr::MaxValue => 0,
        Expr::Empty => 0,
    }
}

fn expr_kind(expr: &Expr) -> &'static str {
    match expr {
        Expr::Empty => "Empty",
        Expr::ValueExpr(_) => "ValueExpr",
        Expr::ColumnNameExpr(_) => "ColumnNameExpr",
        Expr::BinaryOperationExpr(_) => "BinaryOperationExpr",
        Expr::UnaryOperationExpr(_) => "UnaryOperationExpr",
        Expr::ParenthesesExpr(_) => "ParenthesesExpr",
        Expr::RowExpr(_) => "RowExpr",
        Expr::IsNullExpr(_) => "IsNullExpr",
        Expr::PatternInExpr(_) => "PatternInExpr",
        Expr::BetweenExpr(_) => "BetweenExpr",
        Expr::PatternLikeOrIlikeExpr(_) => "PatternLikeOrIlikeExpr",
        Expr::MatchAgainst(_) => "MatchAgainst",
        Expr::ExistsSubqueryExpr(_) => "ExistsSubqueryExpr",
        Expr::CompareSubqueryExpr(_) => "CompareSubqueryExpr",
        Expr::AggregateFuncExpr(_) => "AggregateFuncExpr",
        Expr::WindowFuncExpr(_) => "WindowFuncExpr",
        Expr::IsTruthExpr(_) => "IsTruthExpr",
        Expr::FuncCallExpr(_) => "FuncCallExpr",
        Expr::CaseExpr(_) => "CaseExpr",
        Expr::FuncCastExpr(_) => "FuncCastExpr",
        Expr::SubqueryExpr(_) => "SubqueryExpr",
        Expr::PositionExpr(_) => "PositionExpr",
        Expr::TimeUnitExpr(_) => "TimeUnitExpr",
        Expr::DefaultExpr(_) => "DefaultExpr",
        Expr::MaxValue => "MaxValue",
        Expr::ParamMarkerExpr(_) => "ParamMarkerExpr",
        Expr::VariableExpr(_) => "VariableExpr",
        Expr::SetCollationExpr(_) => "SetCollationExpr",
        Expr::UdfExpr(_) => "UdfExpr",
        Expr::ValuesExpr(_) => "ValuesExpr",
    }
}

fn select_location(select: &SelectStmt) -> usize {
    select
        .fields
        .fields
        .first()
        .map(|field| field.offset)
        .unwrap_or(0)
}

fn result_set_kind(node: &ResultSetNode) -> &'static str {
    match node {
        ResultSetNode::TableName(_) => "TableName",
        ResultSetNode::TableSource(_) => "TableSource",
        ResultSetNode::Join(_) => "Join",
        ResultSetNode::Select(_) => "Select",
        ResultSetNode::SetOpr(_) => "SetOpr",
    }
}

fn statement_kind(stmt: &Statement) -> &'static str {
    match stmt {
        Statement::Unsupported => "Unsupported",
        Statement::Empty => "Empty",
        Statement::Select(_) => "SELECT",
        Statement::SetOpr(_) => "UNION/INTERSECT/EXCEPT",
        Statement::Insert(_) => "INSERT",
        Statement::Update(_) => "UPDATE",
        Statement::Delete(_) => "DELETE",
        Statement::CreateTable(_) => "CREATE TABLE",
        Statement::CreateIndex(_) => "CREATE INDEX",
        Statement::DropTable(_) => "DROP TABLE/VIEW",
        Statement::AlterTable(_) => "ALTER TABLE",
        Statement::CreateView(_) => "CREATE VIEW",
        Statement::DropIndex(_) => "DROP INDEX",
        Statement::Set(_) => "SET",
        Statement::Explain(_) => "EXPLAIN",
        Statement::ExplainFor(_) => "EXPLAIN FOR CONNECTION",
        Statement::Show(_) => "SHOW",
        Statement::Prepare(_) => "PREPARE",
        Statement::Execute(_) => "EXECUTE",
        Statement::Deallocate(_) => "DEALLOCATE PREPARE",
        Statement::AnalyzeTable(_) => "ANALYZE TABLE",
        Statement::Flush(_) => "FLUSH",
        Statement::Use(_) => "USE",
        Statement::Call(_) => "CALL",
        Statement::Do(_) => "DO",
        Statement::LoadData(_) => "LOAD DATA",
        Statement::Grant(_) => "GRANT",
        Statement::GrantProxy(_) => "GRANT PROXY",
        Statement::GrantRole(_) => "GRANT ROLE",
        Statement::TruncateTable(_) => "TRUNCATE TABLE",
        Statement::CheckTable(_) => "CHECK TABLES",
        Statement::LockTables(_) => "LOCK TABLES",
        Statement::UnlockTables(_) => "UNLOCK TABLES",
        Statement::Begin(_) => "BEGIN",
        Statement::Commit(_) => "COMMIT",
        Statement::Rollback(_) => "ROLLBACK",
        Statement::Savepoint(_) => "SAVEPOINT",
        Statement::ReleaseSavepoint(_) => "RELEASE SAVEPOINT",
        Statement::CreateDatabase(_) => "CREATE DATABASE",
        Statement::DropDatabase(_) => "DROP DATABASE",
        Statement::CreateUser(_) => "CREATE USER",
        Statement::DropUser(_) => "DROP USER",
        Statement::CreateProcedure(_) => "CREATE PROCEDURE",
        Statement::DropProcedure(_) => "DROP PROCEDURE",
        Statement::CreateFunction(_) => "CREATE FUNCTION",
        Statement::DropFunction(_) => "DROP FUNCTION",
        Statement::CreateTrigger(_) => "CREATE TRIGGER",
    }
}

// ---------------------------------------------------------------------------
// Projection display name rendering (matches SQLite/PG lowering's canonical
// text for the shared subset; used only when no explicit alias is present).
// ---------------------------------------------------------------------------

fn render_expr(expr: &Expr) -> String {
    match expr {
        Expr::ValueExpr(value) => match &value.value {
            Value::Int(n) => n.to_string(),
            Value::Float(text) | Value::Decimal(text) | Value::Hex(text) | Value::BigInt(text) => {
                text.clone()
            }
            Value::Str(text) => format!("'{text}'"),
            Value::Bool(b) => if *b { "TRUE" } else { "FALSE" }.to_string(),
            Value::Null => "NULL".to_string(),
            Value::Introduced { value, .. } => match value.as_ref() {
                Value::Str(text) => format!("'{text}'"),
                other => format!("{other:?}"),
            },
        },
        Expr::ColumnNameExpr(column) => column_name_parts(&column.name).join("."),
        Expr::BinaryOperationExpr(binary) => {
            let op = match binary.op {
                Op::LogicAnd => "AND",
                Op::LogicOr => "OR",
                other => binary_op_text(other).unwrap_or("?"),
            };
            format!(
                "{} {op} {}",
                render_expr(&binary.l),
                render_expr(&binary.r)
            )
        }
        Expr::UnaryOperationExpr(unary) => match unary.op {
            Op::Not => format!("NOT {}", render_expr(&unary.v)),
            Op::Minus => format!("-{}", render_expr(&unary.v)),
            Op::Plus => format!("+{}", render_expr(&unary.v)),
            _ => String::new(),
        },
        Expr::ParenthesesExpr(paren) => render_expr(&paren.expr),
        Expr::IsNullExpr(is_null) => format!(
            "{} IS {}NULL",
            render_expr(&is_null.expr),
            if is_null.not { "NOT " } else { "" }
        ),
        Expr::PatternInExpr(in_list) => {
            let items = in_list
                .list
                .iter()
                .map(render_expr)
                .collect::<Vec<_>>()
                .join(", ");
            format!(
                "{} {}IN ({items})",
                render_expr(&in_list.expr),
                if in_list.not { "NOT " } else { "" }
            )
        }
        Expr::BetweenExpr(between) => format!(
            "{} {}BETWEEN {} AND {}",
            render_expr(&between.expr),
            if between.not { "NOT " } else { "" },
            render_expr(&between.left),
            render_expr(&between.right)
        ),
        Expr::PatternLikeOrIlikeExpr(like) => format!(
            "{} {}LIKE {}",
            render_expr(&like.expr),
            if like.not { "NOT " } else { "" },
            render_expr(&like.pattern)
        ),
        Expr::FuncCallExpr(func) => format!(
            "{}({})",
            func.fn_name,
            func.args
                .iter()
                .map(render_expr)
                .collect::<Vec<_>>()
                .join(", ")
        ),
        Expr::AggregateFuncExpr(agg) => format!(
            "{}({}{})",
            agg.f,
            if agg.distinct { "DISTINCT " } else { "" },
            agg.args
                .iter()
                .map(render_expr)
                .collect::<Vec<_>>()
                .join(", ")
        ),
        _ => String::new(),
    }
}
