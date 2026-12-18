//! PostgreSQL dialect AST → unified `dendro-ir` SSA lowering.
//!
//! The parser stays PG-specific (`dialect::pg`); emission goes through the
//! shared channel machinery: SQL-standard constructs become `std.*` ops
//! (standard channel), PG-specific constructs become `pg.*` ops (dialect
//! channel).  Anything outside this initial lowering subset is an explicit
//! `Unsupported` error with a source position — never a silent translation.

use dendro_ir::observe::RewriteContext;
use dendro_ir::{Module, Span as IrSpan, ValueId};

use super::channel::{
    expr_type, put_bool, put_len, put_str, put_strings, short_str, Attrs, Dialect, IrLowerer,
};
use super::semantic::{
    apply_cost_aware_rewrites, apply_index_selection, apply_large_result_aggregate_pushdown,
    apply_many_to_many_dedup, apply_semantic_field_maps, resolve_scan,
};
use super::trivia::attach_comments;
use crate::dialect::pg::ast::{
    AConst, AExpr, AExprKind, BoolExpr, BoolExprOp, ColumnRef, FuncCall, JoinExpr, JoinType,
    Node, NullTest, NullTestType, RangeVar, SelectStmt, SetOperation, SortByDir, SortByNulls,
};
use crate::span::Span;

/// Lower one PostgreSQL `SELECT` statement to a verified SSA module.
///
/// The returned [`ValueId`] is the `!plan` root.  Standard SQL is emitted
/// through the `std.*` channel; `SELECT DISTINCT ON (...)` is emitted through
/// the `pg.*` dialect channel (`pg.distinct_on`).
pub fn parse_pg_to_ssa(sql: &str) -> Result<(Module, ValueId), String> {
    lower_pg(sql, None, Dialect::Pg)
}

pub(crate) fn lower_pg(
    sql: &str,
    context: Option<RewriteContext<'_>>,
    target_dialect: Dialect,
) -> Result<(Module, ValueId), String> {
    let (tree, comments) = crate::dialect::pg::bison_glue::parse_with_trivia(sql)
        .map_err(|err| format!("PG parse error: {err}"))?;
    let start = sql.len() - sql.trim_start().len();
    let end = sql.trim_end().len().max(start);
    let stmt_span = crate::span::Span::from_offsets(sql, start, end);
    let stmt_node = match tree.stmts.as_slice() {
        [Node::RawStmt(raw)] => raw.stmt.as_ref(),
        [node] => node,
        [] => {
            return Err(format!(
                "unsupported PG batch: expected exactly one statement, got none at {stmt_span}"
            ))
        }
        nodes => {
            return Err(format!(
                "unsupported PG batch: expected exactly one statement, got {} at {stmt_span}",
                nodes.len()
            ))
        }
    };
    let stmt = match stmt_node {
        Node::SelectStmt(stmt) => stmt,
        other => {
            return Err(format!(
                "unsupported PG statement: the unified PG lowering currently lowers a single SELECT, got {} at {stmt_span}",
                node_kind(other)
            ))
        }
    };
    let mut lower = Lowerer {
        sql,
        ir: IrLowerer::new(Dialect::Pg, "query"),
        input: None,
        context,
        target_dialect,
    };
    let root = lower.lower_select(stmt)?;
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
            "internal error: PG column reference lowered without a relation input".to_string()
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
            Some(Dialect::Pg),
        )
    }

    fn raw_span(&self, offset: usize) -> Span {
        let offset = offset.min(self.sql.len());
        Span::from_offsets(self.sql, offset, offset)
    }

    fn span_at(&self, location: i32) -> Span {
        let offset = if location >= 0 { location as usize } else { 0 };
        self.raw_span(offset)
    }

    fn ir_span(&self, location: i32) -> Option<IrSpan> {
        let offset = if location >= 0 {
            (location as usize).min(self.sql.len()) as u32
        } else {
            0
        };
        Some(IrSpan {
            start: offset,
            end: offset,
        })
    }

    fn unsupported<T>(&self, location: i32, what: impl AsRef<str>) -> Result<T, String> {
        Err(format!(
            "unsupported PG SQL: {} at {}",
            what.as_ref(),
            self.span_at(location)
        ))
    }

    fn malformed<T>(&self, location: i32, what: impl AsRef<str>) -> Result<T, String> {
        Err(format!(
            "malformed PG AST: {} at {}",
            what.as_ref(),
            self.span_at(location)
        ))
    }

    fn lower_select(&mut self, stmt: &SelectStmt) -> Result<ValueId, String> {
        let select_loc = stmt
            .target_list
            .first()
            .map(node_location)
            .unwrap_or(0);
        if !is_empty(&stmt.with_clause) {
            return self.unsupported(select_loc, "WITH clause");
        }
        if stmt.op != SetOperation::None || stmt.larg.is_some() || stmt.rarg.is_some() {
            return self.unsupported(select_loc, "set operation (UNION/INTERSECT/EXCEPT)");
        }
        if !stmt.values_lists.is_empty() {
            return self.unsupported(select_loc, "VALUES query");
        }
        if !is_empty(&stmt.into_clause) {
            return self.unsupported(select_loc, "SELECT INTO");
        }
        if !stmt.window_clause.is_empty() {
            return self.unsupported(select_loc, "WINDOW clause");
        }
        if !stmt.locking_clause.is_empty() {
            return self.unsupported(select_loc, "locking clause");
        }
        if !stmt.group_clause.is_empty() || stmt.group_distinct {
            return self.unsupported(select_loc, "GROUP BY");
        }
        if !is_empty(&stmt.having_clause) {
            return self.unsupported(select_loc, "HAVING");
        }

        // FROM: empty → std.values (constant query); otherwise scans/joins.
        let mut input = if stmt.from_clause.is_empty() {
            self.ir
                .standard_plan("std.values", Vec::new(), Attrs::new(), None)?
        } else {
            self.lower_from(&stmt.from_clause)?
        };

        if !is_empty(&stmt.where_clause) {
            self.input = Some(input);
            let pred = self.lower_expr(&stmt.where_clause, true)?;
            let span = self.ir_span(node_location(&stmt.where_clause));
            input = self.ir.standard_plan(
                "std.filter",
                vec![input, pred],
                Attrs::new(),
                span,
            )?;
        }

        // Projection: `SELECT *` keeps wildcard=true and no explicit exprs;
        // mixed `SELECT *, a` keeps `a` only (matches SQLite lowering).
        self.input = Some(input);
        let mut operands = vec![input];
        let mut names: Vec<String> = Vec::new();
        let mut wildcard = false;
        for target in &stmt.target_list {
            let rt = match target {
                Node::ResTarget(rt) => rt,
                other => return self.malformed(node_location(other), "target list item is not ResTarget"),
            };
            if !rt.indirection.is_empty() {
                return self.unsupported(rt.location, "column indirection in target list");
            }
            if is_plain_wildcard(&rt.val) {
                wildcard = true;
                continue;
            }
            if is_qualified_wildcard(&rt.val) {
                return self.unsupported(rt.location, "qualified wildcard `table.*`");
            }
            let value = self.lower_expr(&rt.val, false)?;
            let name = match &rt.name {
                Some(name) => name.clone(),
                None => short_str(&render_expr(&rt.val)),
            };
            operands.push(value);
            names.push(name);
        }
        let mut attrs = Attrs::new();
        put_strings(&mut attrs, "names", &names);
        put_bool(&mut attrs, "wildcard", wildcard);
        put_len(&mut attrs, "prefixes_len", 0);
        input = self.ir.standard_plan("std.project", operands, attrs, None)?;

        // DISTINCT (standard) vs DISTINCT ON (PG dialect channel).
        if stmt.distinct_clause.len() == 1 && matches!(stmt.distinct_clause[0], Node::Empty) {
            input = self.ir.standard_plan("std.distinct", vec![input], Attrs::new(), None)?;
        } else if !stmt.distinct_clause.is_empty() {
            self.input = Some(input);
            let mut operands = vec![input];
            for key in &stmt.distinct_clause {
                operands.push(self.lower_expr(key, false)?);
            }
            let mut attrs = Attrs::new();
            put_len(&mut attrs, "keys_len", stmt.distinct_clause.len());
            let key_loc = stmt.distinct_clause.first().map(node_location).unwrap_or(0);
            let span = self.ir_span(key_loc);
            input = self.ir.dialect_plan("pg.distinct_on", operands, attrs, span)?;
        }

        self.apply_order_limit(input, stmt)
    }

    fn lower_from(&mut self, items: &[Node]) -> Result<ValueId, String> {
        let mut iter = items.iter();
        let first = iter
            .next()
            .ok_or_else(|| "malformed PG AST: empty FROM list".to_string())?;
        let mut input = self.lower_from_item(first)?;
        for item in iter {
            // Match the SQLite lowering's emission order: left plan, join
            // predicate, right plan, then `std.join`.
            let on = self.ir.bool_const(true, self.ir_span(node_location(item)))?;
            let right = self.lower_from_item(item)?;
            let mut attrs = Attrs::new();
            put_str(&mut attrs, "kind", "inner");
            let span = self.ir_span(node_location(item));
            input = self.ir.standard_plan(
                "std.join",
                vec![input, right, on],
                attrs,
                span,
            )?;
        }
        Ok(input)
    }

    fn lower_from_item(&mut self, node: &Node) -> Result<ValueId, String> {
        match node {
            Node::RangeVar(range) => self.lower_range_var(range),
            Node::JoinExpr(join) => self.lower_join(join),
            other => self.unsupported(
                node_location(other),
                format!("FROM item `{}`", node_kind(other)),
            ),
        }
    }

    fn lower_range_var(&mut self, range: &RangeVar) -> Result<ValueId, String> {
        if range.catalogname.is_some() || range.schemaname.is_some() {
            return self.unsupported(range.location, "schema/catalog-qualified table name");
        }
        if !range.inh {
            return self.unsupported(range.location, "ONLY table inheritance modifier");
        }
        let alias = match &range.alias {
            Some(alias) => {
                if !alias.colnames.is_empty() {
                    return self
                        .unsupported(range.location, "column alias list on table alias");
                }
                Some(alias.aliasname.as_str())
            }
            None => None,
        };
        let resolution = resolve_scan(
            self.context.as_ref(),
            self.target_dialect,
            &range.relname,
            alias,
        )?;
        let mut attrs = Attrs::new();
        resolution.write_attrs(&mut attrs);
        self.ir
            .standard_plan("std.scan", Vec::new(), attrs, self.ir_span(range.location))
    }

    fn lower_join(&mut self, join: &JoinExpr) -> Result<ValueId, String> {
        let loc = node_location(&join.larg);
        if join.is_natural || !join.using_clause.is_empty() {
            return self.unsupported(loc, "NATURAL/USING JOIN");
        }
        if join.alias.is_some() {
            return self.unsupported(loc, "JOIN alias");
        }
        let kind = match join.jointype {
            JoinType::Inner | JoinType::Cross => "inner",
            JoinType::Left => "left",
            JoinType::Right | JoinType::Full => return self.unsupported(loc, "RIGHT/FULL JOIN"),
        };
        let left = self.lower_from_item(&join.larg)?;
        // SQLite lowering emits the ON predicate before the right side.
        let saved_input = self.input;
        self.input = Some(left);
        let on = if is_empty(&join.quals) {
            self.ir.bool_const(true, self.ir_span(loc))?
        } else {
            self.lower_expr(&join.quals, true)?
        };
        self.input = saved_input;
        let right = self.lower_from_item(&join.rarg)?;
        let mut attrs = Attrs::new();
        put_str(&mut attrs, "kind", kind);
        self.ir.standard_plan(
            "std.join",
            vec![left, right, on],
            attrs,
            self.ir_span(node_location(&join.quals)),
        )
    }

    fn apply_order_limit(
        &mut self,
        mut input: ValueId,
        stmt: &SelectStmt,
    ) -> Result<ValueId, String> {
        if !stmt.sort_clause.is_empty() {
            self.input = Some(input);
            let mut operands = vec![input];
            let mut attrs = Attrs::new();
            let mut asc_values: Vec<bool> = Vec::new();
            for (index, item) in stmt.sort_clause.iter().enumerate() {
                let sort = match item {
                    Node::SortBy(sort) => sort,
                    other => {
                        return self.malformed(
                            node_location(other),
                            "ORDER BY item is not SortBy",
                        )
                    }
                };
                match sort.sortby_dir {
                    SortByDir::Desc => {
                        put_bool(&mut attrs, &format!("sort_keys.{index}.asc"), false);
                        asc_values.push(false);
                    }
                    SortByDir::Asc | SortByDir::Default => {
                        put_bool(&mut attrs, &format!("sort_keys.{index}.asc"), true);
                        asc_values.push(true);
                    }
                    SortByDir::Using => {
                        return self.unsupported(sort.location, "ORDER BY ... USING");
                    }
                }
                if !sort.use_op.is_empty() {
                    return self.unsupported(sort.location, "ORDER BY ... USING");
                }
                if sort.sortby_nulls != SortByNulls::Default {
                    return self.unsupported(
                        sort.location,
                        "ORDER BY NULLS FIRST/LAST (not representable in the v1 plan)",
                    );
                }
                operands.push(self.lower_expr(&sort.node, false)?);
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
            input = self.ir.standard_plan("std.sort", operands, attrs, None)?;
        }

        let limit = if is_empty(&stmt.limit_count) {
            None
        } else {
            Some(self.const_u64(&stmt.limit_count, "LIMIT")?)
        };
        let offset = if is_empty(&stmt.limit_offset) {
            0
        } else {
            self.const_u64(&stmt.limit_offset, "OFFSET")?
        };
        if limit.is_some() || offset > 0 {
            let mut attrs = Attrs::new();
            if let Some(limit) = limit {
                attrs.insert(
                    "limit".to_string(),
                    dendro_ir::Attr::Int(i64::try_from(limit).map_err(|_| {
                        "unsupported PG SQL: LIMIT larger than i64::MAX".to_string()
                    })?),
                );
            }
            let offset = i64::try_from(offset)
                .map_err(|_| "unsupported PG SQL: OFFSET larger than i64::MAX".to_string())?;
            attrs.insert("offset".to_string(), dendro_ir::Attr::Int(offset));
            input = self.ir.standard_plan("std.limit", vec![input], attrs, None)?;
        }
        Ok(input)
    }

    fn const_u64(&self, node: &Node, what: &str) -> Result<u64, String> {
        let value = match node {
            Node::AConst(c) if !c.isnull && c.fval.is_none() && c.sval.is_none() && c.bool.is_none() && c.bsval.is_none() => {
                c.ival
            }
            _ => {
                return self.unsupported(
                    node_location(node),
                    format!("{what} with a non-integer constant"),
                )
            }
        };
        u64::try_from(value).map_err(|_| {
            format!(
                "unsupported PG SQL: negative {what} at {}",
                self.span_at(node_location(node))
            )
        })
    }

    fn lower_expr(&mut self, node: &Node, predicate: bool) -> Result<ValueId, String> {
        match node {
            Node::AConst(c) => self.lower_const(c, predicate),
            Node::ColumnRef(cr) => self.lower_column_ref(cr, predicate),
            Node::AExpr(ae) => self.lower_aexpr(ae, predicate),
            Node::BoolExpr(be) => self.lower_boolexpr(be),
            Node::NullTest(nt) => self.lower_null_test(nt),
            Node::FuncCall(fc) => self.lower_funcall(fc, predicate),
            other => self.unsupported(
                node_location(other),
                format!("expression `{}` (unified PG lowering subset)", node_kind(other)),
            ),
        }
    }

    fn lower_const(&mut self, c: &AConst, predicate: bool) -> Result<ValueId, String> {
        let span = self.ir_span(c.location);
        if c.isnull {
            return self.ir.literal("null", None, expr_type(predicate), span);
        }
        if let Some(b) = c.bool {
            return self.ir.bool_const(b, span);
        }
        if let Some(s) = &c.sval {
            return self
                .ir
                .literal("text", Some(s.as_str()), expr_type(predicate), span);
        }
        if let Some(f) = &c.fval {
            return self.number_literal(f.as_str(), "float", predicate, span);
        }
        if c.bsval.is_some() {
            return self.unsupported(c.location, "bit-string literal");
        }
        let value = c.ival.to_string();
        self.number_literal(&value, "int", predicate, span)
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

    fn lower_column_ref(
        &mut self,
        cr: &ColumnRef,
        predicate: bool,
    ) -> Result<ValueId, String> {
        let mut parts = Vec::with_capacity(cr.fields.len());
        for field in &cr.fields {
            match field {
                Node::String(name) => parts.push(name.clone()),
                Node::AStar => return self.unsupported(cr.location, "`*` in expression"),
                other => {
                    return self.malformed(node_location(other), "non-string ColumnRef field");
                }
            }
        }
        if parts.is_empty() {
            return self.malformed(cr.location, "empty column reference");
        }
        let input = self.field_input()?;
        self.ir
            .column(input, &parts, predicate, self.ir_span(cr.location))
    }

    fn lower_aexpr(&mut self, ae: &AExpr, predicate: bool) -> Result<ValueId, String> {
        let span = self.ir_span(ae.location);
        let op = aexpr_op(ae);
        match ae.kind {
            AExprKind::Op => {
                if is_empty(&ae.lexpr) {
                    let operand = self.lower_expr(&ae.rexpr, false)?;
                    let text = normalize_op(&op)
                        .ok_or_else(|| self.unsupported_error(ae.location, format!("unary operator `{op}`")))?;
                    if text == "-" || text == "+" {
                        return self
                            .ir
                            .unary(text, operand, expr_type(predicate), span);
                    }
                    return self.unsupported(
                        ae.location,
                        format!("unary operator `{op}`"),
                    );
                }
                let text = normalize_op(&op)
                    .ok_or_else(|| self.unsupported_error(ae.location, format!("operator `{op}`")))?;
                let left = self.lower_expr(&ae.lexpr, false)?;
                let right = self.lower_expr(&ae.rexpr, false)?;
                self.ir.binary(text, left, right, predicate, span)
            }
            AExprKind::In => {
                if is_empty(&ae.lexpr) {
                    return self.malformed(ae.location, "IN without a left operand");
                }
                let items = match &*ae.rexpr {
                    Node::List(items) => items,
                    Node::SelectStmt(_) => {
                        return self.unsupported(ae.location, "IN (SELECT ...) subquery")
                    }
                    other => {
                        return self.malformed(node_location(other), "IN right operand is not a list")
                    }
                };
                let expr = self.lower_expr(&ae.lexpr, false)?;
                let mut lowered = Vec::with_capacity(items.len());
                for item in items {
                    lowered.push(self.lower_expr(item, false)?);
                }
                let negated = op == "<>" || op == "!=";
                self.ir.in_list(expr, lowered, negated, span)
            }
            AExprKind::Between | AExprKind::NotBetween => {
                if is_empty(&ae.lexpr) {
                    return self.malformed(ae.location, "BETWEEN without a left operand");
                }
                let bounds = match &*ae.rexpr {
                    Node::List(items) if items.len() == 2 => items,
                    Node::List(_) => {
                        return self.malformed(ae.location, "BETWEEN needs exactly two bounds")
                    }
                    other => {
                        return self.malformed(
                            node_location(other),
                            "BETWEEN right operand is not a list",
                        )
                    }
                };
                let expr = self.lower_expr(&ae.lexpr, false)?;
                let low = self.lower_expr(&bounds[0], false)?;
                let high = self.lower_expr(&bounds[1], false)?;
                let negated = matches!(ae.kind, AExprKind::NotBetween);
                self.ir.between(expr, low, high, negated, span)
            }
            AExprKind::Like => {
                if is_empty(&ae.lexpr) {
                    return self.malformed(ae.location, "LIKE without a left operand");
                }
                let negated = op.starts_with('!');
                let expr = self.lower_expr(&ae.lexpr, false)?;
                let pattern = self.lower_expr(&ae.rexpr, false)?;
                self.ir.like(expr, pattern, negated, None, span)
            }
            other => self.unsupported(
                ae.location,
                format!("operator form `{other:?}` (unified PG lowering subset)"),
            ),
        }
    }

    fn unsupported_error(&self, location: i32, what: impl AsRef<str>) -> String {
        format!(
            "unsupported PG SQL: {} at {}",
            what.as_ref(),
            self.span_at(location)
        )
    }

    fn lower_boolexpr(&mut self, be: &BoolExpr) -> Result<ValueId, String> {
        let span = self.ir_span(be.location);
        match be.boolop {
            BoolExprOp::Not => {
                let arg = be
                    .args
                    .first()
                    .ok_or_else(|| "malformed PG AST: NOT without an operand".to_string())?;
                let value = self.lower_expr(arg, true)?;
                self.ir.not(value, span)
            }
            BoolExprOp::And | BoolExprOp::Or => {
                let mut flat: Vec<&Node> = Vec::new();
                flatten_bool(&be.args, be.boolop, &mut flat);
                if flat.is_empty() {
                    return self.malformed(be.location, "empty AND/OR argument list");
                }
                // Fold right-to-left like the SQLite lowering (`lower_logic_chain`):
                // the rightmost operand's ops are emitted first and each
                // remaining operand wraps the accumulated value as its left.
                let text = if be.boolop == BoolExprOp::And { "AND" } else { "OR" };
                let mut iter = flat.iter().rev();
                let last = *iter.next().expect("non-empty AND/OR chain");
                let mut value = self.lower_expr(last, true)?;
                for arg in iter {
                    let left = self.lower_expr(arg, true)?;
                    value = self.ir.binary(text, left, value, false, span)?;
                }
                Ok(value)
            }
        }
    }

    fn lower_null_test(&mut self, nt: &NullTest) -> Result<ValueId, String> {
        let arg = self.lower_expr(&nt.arg, false)?;
        let negated = match nt.nulltesttype {
            NullTestType::IsNull => false,
            NullTestType::IsNotNull => true,
        };
        self.ir.is_null(arg, negated, self.ir_span(nt.location))
    }

    fn lower_funcall(&mut self, fc: &FuncCall, predicate: bool) -> Result<ValueId, String> {
        if fc.over.is_some() {
            return self.unsupported(fc.location, "window function (OVER)");
        }
        if !is_empty(&fc.agg_filter) {
            return self.unsupported(fc.location, "aggregate FILTER (WHERE ...)");
        }
        if fc.agg_within_group || !fc.agg_order.is_empty() || fc.func_variadic {
            return self.unsupported(fc.location, "aggregate ORDER BY/WITHIN GROUP/VARIADIC");
        }
        let mut names = Vec::with_capacity(fc.funcname.len());
        for part in &fc.funcname {
            match part {
                Node::String(name) => names.push(name.clone()),
                other => return self.malformed(node_location(other), "function name is not a string"),
            }
        }
        if names.len() != 1 {
            return self.unsupported(fc.location, "schema-qualified function call");
        }
        let name = names.remove(0);
        let lower_name = name.to_ascii_lowercase();
        if is_aggregate_name(&lower_name) {
            return self.unsupported(
                fc.location,
                format!("aggregate function `{name}` (GROUP BY/aggregate lowering not in the unified subset)"),
            );
        }
        if fc.agg_star {
            return self.unsupported(fc.location, "`*` function argument");
        }
        if fc.agg_distinct {
            return self.unsupported(fc.location, "DISTINCT function arguments");
        }
        let mut args = Vec::with_capacity(fc.args.len());
        for arg in &fc.args {
            args.push(self.lower_expr(arg, false)?);
        }
        self.ir
            .function(&name, args, false, false, predicate, self.ir_span(fc.location))
    }
}

fn is_aggregate_name(name: &str) -> bool {
    matches!(name, "count" | "sum" | "avg" | "min" | "max")
}

fn is_empty(node: &Node) -> bool {
    matches!(node, Node::Empty)
}

fn aexpr_op(ae: &AExpr) -> String {
    match ae.name.first() {
        Some(Node::String(op)) => op.clone(),
        _ => String::new(),
    }
}

fn normalize_op(op: &str) -> Option<&'static str> {
    Some(match op {
        "=" => "=",
        "<>" | "!=" => "<>",
        ">" => ">",
        ">=" => ">=",
        "<" => "<",
        "<=" => "<=",
        "+" => "+",
        "-" => "-",
        "*" => "*",
        "/" => "/",
        "%" => "%",
        "||" => "||",
        _ => return None,
    })
}

fn flatten_bool<'a>(args: &'a [Node], op: BoolExprOp, out: &mut Vec<&'a Node>) {
    for arg in args {
        match arg {
            Node::BoolExpr(inner) if inner.boolop == op => flatten_bool(&inner.args, op, out),
            other => out.push(other),
        }
    }
}

fn is_plain_wildcard(node: &Node) -> bool {
    match node {
        Node::ColumnRef(cr) => {
            cr.fields.len() == 1 && matches!(cr.fields[0], Node::AStar)
        }
        _ => false,
    }
}

fn is_qualified_wildcard(node: &Node) -> bool {
    match node {
        Node::ColumnRef(cr) => {
            cr.fields.len() > 1 && matches!(cr.fields.last(), Some(Node::AStar))
        }
        _ => false,
    }
}

fn node_kind(node: &Node) -> &'static str {
    match node {
        Node::Empty => "empty",
        Node::RawStmt(_) => "RawStmt",
        Node::SelectStmt(_) => "SelectStmt",
        Node::ResTarget(_) => "ResTarget",
        Node::AConst(_) => "A_Const",
        Node::SetToDefault(_) => "SetToDefault",
        Node::ParamRef(_) => "ParamRef",
        Node::String(_) => "String",
        Node::AStar => "A_Star",
        Node::ColumnRef(_) => "ColumnRef",
        Node::RangeVar(_) => "RangeVar",
        Node::JoinExpr(_) => "JoinExpr",
        Node::AExpr(_) => "A_Expr",
        Node::BoolExpr(_) => "BoolExpr",
        Node::NullTest(_) => "NullTest",
        Node::BooleanTest(_) => "BooleanTest",
        Node::TypeCast(_) => "TypeCast",
        Node::CollateClause(_) => "CollateClause",
        Node::CaseExpr(_) => "CaseExpr",
        Node::CaseWhen(_) => "CaseWhen",
        Node::RowExpr(_) => "RowExpr",
        Node::CoalesceExpr(_) => "CoalesceExpr",
        Node::MinMaxExpr(_) => "MinMaxExpr",
        Node::SQLValueFunction(_) => "SQLValueFunction",
        Node::XmlExpr(_) => "XmlExpr",
        Node::XmlSerialize(_) => "XmlSerialize",
        Node::FuncCall(_) => "FuncCall",
        Node::NamedArgExpr(_) => "NamedArgExpr",
        Node::WindowDef(_) => "WindowDef",
        Node::List(_) => "List",
        Node::SortBy(_) => "SortBy",
        Node::InsertStmt(_) => "InsertStmt",
        Node::UpdateStmt(_) => "UpdateStmt",
        Node::DeleteStmt(_) => "DeleteStmt",
        Node::WithClause(_) => "WithClause",
        _ => "other node",
    }
}

fn node_location(node: &Node) -> i32 {
    match node {
        Node::ResTarget(rt) => rt.location,
        Node::AConst(c) => c.location,
        Node::ColumnRef(cr) => cr.location,
        Node::RangeVar(r) => r.location,
        Node::AExpr(ae) => ae.location,
        Node::BoolExpr(be) => be.location,
        Node::NullTest(nt) => nt.location,
        Node::BooleanTest(bt) => bt.location,
        Node::TypeCast(tc) => tc.location,
        Node::CaseExpr(ce) => ce.location,
        Node::CoalesceExpr(ce) => ce.location,
        Node::MinMaxExpr(me) => me.location,
        Node::FuncCall(fc) => fc.location,
        Node::SortBy(sb) => sb.location,
        Node::SelectStmt(stmt) => stmt
            .target_list
            .first()
            .map(node_location)
            .unwrap_or(0),
        Node::JoinExpr(join) => node_location(&join.larg),
        Node::String(_) => 0,
        _ => 0,
    }
}

// ---------------------------------------------------------------------------
// Projection display name rendering (matches SQLite lowering's canonical text
// for the shared subset; used only when no explicit alias is present).
// ---------------------------------------------------------------------------

fn render_expr(node: &Node) -> String {
    match node {
        Node::AConst(c) => render_const(c),
        Node::ColumnRef(cr) => {
            let mut parts = Vec::new();
            for field in &cr.fields {
                match field {
                    Node::String(name) => parts.push(name.clone()),
                    Node::AStar => parts.push("*".to_string()),
                    _ => {}
                }
            }
            parts.join(".")
        }
        Node::AExpr(ae) => {
            let op = aexpr_op(ae);
            let left = render_expr(&ae.lexpr);
            let right = render_expr(&ae.rexpr);
            match ae.kind {
                AExprKind::Op => {
                    if is_empty(&ae.lexpr) {
                        format!("{op}{right}")
                    } else {
                        format!("{left} {op} {right}")
                    }
                }
                AExprKind::In => {
                    let items = match &*ae.rexpr {
                        Node::List(items) => items
                            .iter()
                            .map(render_expr)
                            .collect::<Vec<_>>()
                            .join(", "),
                        _ => String::new(),
                    };
                    let not = if op == "<>" || op == "!=" { "NOT " } else { "" };
                    format!("{left} {not}IN ({items})")
                }
                AExprKind::Between => {
                    let bounds = match &*ae.rexpr {
                        Node::List(items) if items.len() == 2 => {
                            format!("{} AND {}", render_expr(&items[0]), render_expr(&items[1]))
                        }
                        _ => String::new(),
                    };
                    format!("{left} BETWEEN {bounds}")
                }
                AExprKind::NotBetween => {
                    let bounds = match &*ae.rexpr {
                        Node::List(items) if items.len() == 2 => {
                            format!("{} AND {}", render_expr(&items[0]), render_expr(&items[1]))
                        }
                        _ => String::new(),
                    };
                    format!("{left} NOT BETWEEN {bounds}")
                }
                AExprKind::Like => {
                    let not = if op.starts_with('!') { "NOT " } else { "" };
                    format!("{left} {not}LIKE {right}")
                }
                _ => format!("{left} {op} {right}"),
            }
        }
        Node::BoolExpr(be) => match be.boolop {
            BoolExprOp::And => be.args.iter().map(render_expr).collect::<Vec<_>>().join(" AND "),
            BoolExprOp::Or => be.args.iter().map(render_expr).collect::<Vec<_>>().join(" OR "),
            BoolExprOp::Not => format!(
                "NOT {}",
                be.args.first().map(render_expr).unwrap_or_default()
            ),
        },
        Node::NullTest(nt) => format!(
            "{} IS {}NULL",
            render_expr(&nt.arg),
            if matches!(nt.nulltesttype, NullTestType::IsNotNull) {
                "NOT "
            } else {
                ""
            }
        ),
        Node::FuncCall(fc) => {
            let name = fc
                .funcname
                .iter()
                .map(|part| match part {
                    Node::String(s) => s.clone(),
                    _ => String::new(),
                })
                .collect::<Vec<_>>()
                .join(".");
            let rendered = if fc.agg_star {
                "*".to_string()
            } else {
                fc.args.iter().map(render_expr).collect::<Vec<_>>().join(", ")
            };
            let distinct = if fc.agg_distinct { "DISTINCT " } else { "" };
            format!("{name}({distinct}{rendered})")
        }
        _ => String::new(),
    }
}

fn render_const(c: &AConst) -> String {
    if c.isnull {
        return "NULL".to_string();
    }
    if let Some(b) = c.bool {
        return if b { "TRUE".to_string() } else { "FALSE".to_string() };
    }
    if let Some(s) = &c.sval {
        return format!("'{s}'");
    }
    if let Some(f) = &c.fval {
        return f.clone();
    }
    c.ival.to_string()
}
