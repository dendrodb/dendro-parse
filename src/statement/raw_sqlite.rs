//! SQLite / SQLite-compatible DuckDB frontend → raw normalized statements.
//!
//! Uses the grammar-owned SQLite parser (`dialect::slt`) and the same raw
//! statement model as PG/MySQL.  The public `statement` module converts raw
//! expressions to `dendro-ir` SSA; this module only handles SQLite AST shape
//! differences and fail-closed unsupported checks.

use super::raw::{self, BinOp, Expr, Insert, JoinKind, OrderItem, Query, SelectItem, Stmt, TableRef, UnaryOp, Update, Delete, ColumnDef, ValueType};
use crate::error::ParseError;
use crate::span::Span;

use crate::dialect::slt::ast as sa;

fn unsupported<T>(span: Span, what: impl AsRef<str>) -> Result<T, ParseError> {
    Err(ParseError::unsupported(
        span,
        format!("SQLite statement normalization: {}", what.as_ref()),
    ))
}

#[derive(Default)]
struct Ctx {
    params: usize,
}

impl Ctx {
    fn positional(&mut self, explicit: Option<usize>) -> Expr {
        let index = match explicit {
            Some(n) => n.saturating_sub(1),
            None => self.params,
        };
        self.params = self.params.max(index + 1);
        Expr::Param(index)
    }
}

pub(super) fn parse(sql: &str) -> Result<raw::Script, ParseError> {
    let batch = crate::dialect::slt::parse(sql)?;
    let mut ctx = Ctx::default();
    let mut statements = Vec::new();
    for cmd in batch.stmts {
        if let Some(stmt) = convert_cmd(cmd, &mut ctx)? {
            statements.push(stmt);
        }
    }
    Ok(raw::Script {
        statements,
        params: ctx.params,
    })
}

fn convert_cmd(cmd: sa::SltCmd, ctx: &mut Ctx) -> Result<Option<Stmt>, ParseError> {
    match cmd {
        sa::SltCmd::Nop => Ok(None),
        sa::SltCmd::Select(select) => Ok(Some(Stmt::Query(convert_select(*select, ctx)?))),
        sa::SltCmd::Insert(insert) => Ok(Some(convert_insert(*insert, ctx)?)),
        sa::SltCmd::Update(update) => Ok(Some(convert_update(*update, ctx)?)),
        sa::SltCmd::Delete(delete) => Ok(Some(convert_delete(*delete, ctx)?)),
        sa::SltCmd::CreateTable(create) => Ok(Some(convert_create_table(*create, ctx)?)),
        sa::SltCmd::Drop(drop) => convert_drop(*drop),
        sa::SltCmd::Begin { .. } => Ok(Some(Stmt::Begin)),
        sa::SltCmd::Commit { .. } => Ok(Some(Stmt::Commit)),
        sa::SltCmd::Rollback { .. } => Ok(Some(Stmt::Rollback)),
        sa::SltCmd::Pragma(pragma) => Ok(Some(convert_pragma(*pragma, ctx)?)),
        other => {
            let span = command_span(&other);
            unsupported(span, format!("statement `{}`", command_kind(&other)))
        }
    }
}

fn command_span(cmd: &sa::SltCmd) -> Span {
    match cmd {
        sa::SltCmd::Select(s) => s.span,
        sa::SltCmd::Insert(i) => i.span,
        sa::SltCmd::Update(u) => u.span,
        sa::SltCmd::Delete(d) => d.span,
        sa::SltCmd::CreateTable(c) => c.span,
        sa::SltCmd::CreateIndex(c) => c.span,
        sa::SltCmd::CreateView(c) => c.span,
        sa::SltCmd::CreateTrigger(c) => c.span,
        sa::SltCmd::Drop(d) => d.span,
        sa::SltCmd::Pragma(p) => p.span,
        _ => Span::START,
    }
}

fn command_kind(cmd: &sa::SltCmd) -> &'static str {
    match cmd {
        sa::SltCmd::Select(_) => "SELECT",
        sa::SltCmd::Insert(_) => "INSERT",
        sa::SltCmd::Update(_) => "UPDATE",
        sa::SltCmd::Delete(_) => "DELETE",
        sa::SltCmd::CreateTable(_) => "CREATE TABLE",
        sa::SltCmd::CreateIndex(_) => "CREATE INDEX",
        sa::SltCmd::CreateView(_) => "CREATE VIEW",
        sa::SltCmd::CreateTrigger(_) => "CREATE TRIGGER",
        sa::SltCmd::Drop(_) => "DROP",
        sa::SltCmd::Pragma(_) => "PRAGMA",
        sa::SltCmd::Explain { .. } => "EXPLAIN",
        sa::SltCmd::Begin { .. } => "BEGIN",
        sa::SltCmd::Commit { .. } => "COMMIT",
        sa::SltCmd::Rollback { .. } => "ROLLBACK",
        sa::SltCmd::Savepoint(_) => "SAVEPOINT",
        sa::SltCmd::Release { .. } => "RELEASE",
        _ => "statement",
    }
}

fn convert_select(select: sa::Select, ctx: &mut Ctx) -> Result<Query, ParseError> {
    if select.with.is_some() {
        return unsupported(select.span, "WITH clauses are not supported");
    }
    if select.prior.is_some() || select.op.is_some() {
        return unsupported(select.span, "compound SELECT is not supported");
    }
    if select.values.is_some() {
        return unsupported(select.span, "VALUES SELECT is not supported");
    }
    if !select.window_defs.is_empty() {
        return unsupported(select.span, "WINDOW clauses are not supported");
    }
    let distinct = select.distinct.unwrap_or(false);

    let mut items = Vec::with_capacity(select.cols.items.len());
    for elem in &select.cols.items {
        items.push(convert_select_item(&elem.expr, elem.name.as_ref().map(|n| n.text.clone()), ctx)?);
    }

    let from = match &select.from {
        None => None,
        Some(srcs) => Some(convert_src_list(srcs, ctx)?),
    };

    let filter = match &select.where_ {
        None => None,
        Some(expr) => Some(convert_expr(expr, ctx)?),
    };

    let mut group_by = Vec::new();
    if let Some(group) = &select.group_by {
        for elem in &group.items {
            group_by.push(convert_order_expr(&elem.expr, true, ctx)?);
        }
    }
    let having = match &select.having {
        None => None,
        Some(expr) => Some(convert_expr(expr, ctx)?),
    };
    let mut order_by = Vec::new();
    if let Some(order) = &select.order_by {
        for elem in &order.items {
            order_by.push(OrderItem {
                expr: convert_order_expr(&elem.expr, true, ctx)?,
                desc: elem.sort_order == Some(sa::SortDir::Desc),
                nulls_first: match elem.sort_nulls {
                    Some(sa::NullsSort::First) => Some(true),
                    Some(sa::NullsSort::Last) => Some(false),
                    None => None,
                },
            });
        }
    }
    let limit = match &select.limit {
        None => None,
        Some(expr) => Some(convert_expr(expr, ctx)?),
    };
    let offset = match &select.offset {
        None => None,
        Some(expr) => Some(convert_expr(expr, ctx)?),
    };
    Ok(Query {
        distinct,
        items,
        from,
        filter,
        group_by,
        having,
        order_by,
        limit,
        offset,
    })
}

fn convert_select_item(
    expr: &sa::Expr,
    alias: Option<String>,
    ctx: &mut Ctx,
) -> Result<SelectItem, ParseError> {
    if expr.op == sa::EOp::Asterisk {
        return Ok(SelectItem::Wildcard { table: None });
    }
    if expr.op == sa::EOp::Dot {
        if let Some(table) = qualified_wildcard(expr) {
            return Ok(SelectItem::Wildcard { table });
        }
    }
    Ok(SelectItem::Expr {
        expr: convert_expr(expr, ctx)?,
        alias,
    })
}

fn qualified_wildcard(expr: &sa::Expr) -> Option<Option<String>> {
    let right = expr.right.as_deref()?;
    if right.op != sa::EOp::Asterisk && right.tok.as_ref().map(|t| t.text.as_str()) != Some("*") {
        return None;
    }
    let left = expr.left.as_deref()?;
    match left.op {
        sa::EOp::Id | sa::EOp::Column => left.tok.as_ref().map(|t| Some(t.text.clone())),
        _ => None,
    }
}

fn convert_src_list(srcs: &sa::SrcList, ctx: &mut Ctx) -> Result<TableRef, ParseError> {
    let mut iter = srcs.items.iter();
    let first = match iter.next() {
        Some(item) => item,
        None => return unsupported(Span::START, "empty FROM clause"),
    };
    if first.select.is_some() || first.func_args.is_some() {
        return unsupported(first.table.as_ref().map(|_| Span::START).unwrap_or(Span::START), "derived tables/table-valued functions are not supported");
    }
    let mut current = src_item_table(first)?;
    for item in iter {
        if item.select.is_some() || item.func_args.is_some() {
            return unsupported(Span::START, "derived tables/table-valued functions are not supported");
        }
        if item.using.is_some() {
            return unsupported(Span::START, "JOIN USING is not supported");
        }
        if item.jointype.0 & sa::JoinFlags::NATURAL != 0 {
            return unsupported(Span::START, "NATURAL JOIN is not supported");
        }
        let flags = item.jointype.0;
        let kind = if flags & sa::JoinFlags::LEFT != 0 {
            JoinKind::Left
        } else if flags & sa::JoinFlags::RIGHT != 0 {
            JoinKind::Right
        } else if flags & sa::JoinFlags::CROSS != 0 {
            JoinKind::Cross
        } else {
            JoinKind::Inner
        };
        let right = src_item_table(item)?;
        let on = match &item.on {
            None => None,
            Some(expr) => Some(convert_expr(expr, ctx)?),
        };
        current = TableRef::Join {
            left: Box::new(current),
            right: Box::new(right),
            kind,
            on,
        };
    }
    Ok(current)
}

fn src_item_table(item: &sa::SrcItem) -> Result<TableRef, ParseError> {
    if item.db.is_some() {
        return unsupported(Span::START, "database-qualified table names are not supported");
    }
    let table = match &item.table {
        Some(table) => table.text.clone(),
        None => return unsupported(Span::START, "FROM item without a base table"),
    };
    Ok(TableRef::Table {
        name: table,
        alias: item.alias.as_ref().map(|a| a.text.clone()),
    })
}

fn convert_order_expr(expr: &sa::Expr, allow_position: bool, ctx: &mut Ctx) -> Result<Expr, ParseError> {
    if allow_position && expr.op == sa::EOp::Integer {
        if let Some(tok) = &expr.tok {
            if let Ok(n) = tok.text.parse::<i64>() {
                if n > 0 {
                    return Ok(Expr::Position(n as usize));
                }
            }
        }
    }
    convert_expr(expr, ctx)
}

fn convert_insert(insert: sa::Insert, ctx: &mut Ctx) -> Result<Stmt, ParseError> {
    if insert.with.is_some() {
        return unsupported(insert.span, "WITH INSERT is not supported");
    }
    if insert.upsert.is_some() {
        return unsupported(insert.span, "UPSERT/ON CONFLICT is not supported");
    }
    if insert.replace_or.is_some() {
        return unsupported(insert.span, "INSERT OR ... override is not supported");
    }
    if insert.db.is_some() {
        return unsupported(insert.span, "database-qualified INSERT target is not supported");
    }
    if insert.alias.is_some() {
        return unsupported(insert.span, "INSERT target alias is not supported");
    }
    let columns = insert
        .columns
        .as_ref()
        .map(|cols| cols.items.iter().map(|c| c.text.clone()).collect());
    let returning = match &insert.returning {
        None => Vec::new(),
        Some(list) => convert_returning(list, ctx)?,
    };
    let mut rows = Vec::new();
    let mut source = None;
    let mut default_values = insert.default_values;
    if let Some(sel) = &insert.source {
        if let Some(values) = &sel.values {
            for row in values {
                let mut out = Vec::with_capacity(row.items.len());
                for elem in &row.items {
                    out.push(convert_expr(&elem.expr, ctx)?);
                }
                rows.push(out);
            }
        } else {
            source = Some(Box::new(convert_select((**sel).clone(), ctx)?));
        }
    } else if !insert.default_values && !rows.is_empty() {
        default_values = false;
    }
    Ok(Stmt::Insert(Insert {
        table: insert.table.text,
        columns,
        rows,
        source,
        default_values,
        returning,
    }))
}

fn convert_update(update: sa::Update, ctx: &mut Ctx) -> Result<Stmt, ParseError> {
    if update.with.is_some() {
        return unsupported(update.span, "WITH UPDATE is not supported");
    }
    if update.replace_or.is_some() {
        return unsupported(update.span, "UPDATE OR ... override is not supported");
    }
    if update.db.is_some() {
        return unsupported(update.span, "database-qualified UPDATE target is not supported");
    }
    if update.from.is_some() {
        return unsupported(update.span, "UPDATE ... FROM is not supported");
    }
    if update.indexed_by.is_some() || update.not_indexed {
        return unsupported(update.span, "UPDATE INDEXED BY is not supported");
    }
    let mut assignments = Vec::with_capacity(update.sets.items.len());
    for elem in &update.sets.items {
        let name = elem
            .name
            .as_ref()
            .ok_or_else(|| ParseError::unsupported(elem.expr.span, "UPDATE assignment without column"))?;
        assignments.push((name.text.clone(), convert_expr(&elem.expr, ctx)?));
    }
    let filter = match &update.where_ {
        None => None,
        Some(expr) => Some(convert_expr(expr, ctx)?),
    };
    let returning = match &update.returning {
        None => Vec::new(),
        Some(list) => convert_returning(list, ctx)?,
    };
    Ok(Stmt::Update(Update {
        table: update.table.text,
        alias: update.alias.as_ref().map(|a| a.text.clone()),
        assignments,
        filter,
        returning,
    }))
}

fn convert_delete(delete: sa::Delete, ctx: &mut Ctx) -> Result<Stmt, ParseError> {
    if delete.with.is_some() {
        return unsupported(delete.span, "WITH DELETE is not supported");
    }
    if delete.replace_or.is_some() {
        return unsupported(delete.span, "DELETE OR ... override is not supported");
    }
    if delete.db.is_some() {
        return unsupported(delete.span, "database-qualified DELETE target is not supported");
    }
    if delete.indexed_by.is_some() || delete.not_indexed {
        return unsupported(delete.span, "DELETE INDEXED BY is not supported");
    }
    let filter = match &delete.where_ {
        None => None,
        Some(expr) => Some(convert_expr(expr, ctx)?),
    };
    let returning = match &delete.returning {
        None => Vec::new(),
        Some(list) => convert_returning(list, ctx)?,
    };
    Ok(Stmt::Delete(Delete {
        table: delete.table.text,
        alias: delete.alias.as_ref().map(|a| a.text.clone()),
        filter,
        returning,
    }))
}

fn convert_returning(list: &sa::ExprList, ctx: &mut Ctx) -> Result<Vec<SelectItem>, ParseError> {
    let mut out = Vec::with_capacity(list.items.len());
    for elem in &list.items {
        out.push(convert_select_item(
            &elem.expr,
            elem.name.as_ref().map(|n| n.text.clone()),
            ctx,
        )?);
    }
    Ok(out)
}

fn convert_create_table(create: sa::CreateTable, ctx: &mut Ctx) -> Result<Stmt, ParseError> {
    if create.temp {
        return unsupported(create.span, "TEMPORARY TABLE is not supported");
    }
    if create.db.is_some() {
        return unsupported(create.span, "database-qualified CREATE TABLE is not supported");
    }
    if create.select.is_some() {
        return unsupported(create.span, "CREATE TABLE AS SELECT is not supported");
    }
    if create.without_rowid || create.strict {
        return unsupported(create.span, "WITHOUT ROWID/STRICT tables are not supported");
    }
    let mut columns = Vec::new();
    let mut primary_key = Vec::new();
    let mut unique_keys = Vec::new();
    for elem in &create.body {
        match elem {
            sa::TableElem::Column(col) => {
                let ty = match &col.type_ {
                    Some(type_name) => sqlite_type(&type_name.text, col.span)?,
                    None => ValueType::Text,
                };
                let mut nullable = true;
                let mut default = None;
                let mut primary = false;
                let mut unique = false;
                let mut auto_increment = false;
                for constraint in &col.constraints {
                    match &constraint.kind {
                        sa::ColumnConstraintKind::NotNull => nullable = false,
                        sa::ColumnConstraintKind::Primary { autoincrement, .. } => {
                            primary = true;
                            nullable = false;
                            auto_increment |= *autoincrement;
                        }
                        sa::ColumnConstraintKind::Unique { .. } => unique = true,
                        sa::ColumnConstraintKind::Default(expr) => {
                            default = Some(convert_expr(expr, ctx)?);
                        }
                        sa::ColumnConstraintKind::Collate(_) => {}
                        sa::ColumnConstraintKind::Check(_) => {
                            return unsupported(constraint.span, "CHECK constraints are not supported")
                        }
                        sa::ColumnConstraintKind::References(_) => {
                            return unsupported(constraint.span, "FOREIGN KEY constraints are not supported")
                        }
                        sa::ColumnConstraintKind::Generated { .. } => {
                            return unsupported(constraint.span, "generated columns are not supported")
                        }
                    }
                }
                if primary {
                    primary_key.push(col.name.text.clone());
                }
                if unique {
                    unique_keys.push(vec![col.name.text.clone()]);
                }
                columns.push(ColumnDef {
                    name: col.name.text.clone(),
                    ty,
                    nullable,
                    default,
                    auto_increment,
                });
            }
            sa::TableElem::Constraint(constraint) => match constraint {
                sa::TableConstraint::Primary { columns: cols, span, .. } => {
                    primary_key.extend(list_column_names(cols, *span)?);
                }
                sa::TableConstraint::Unique { columns: cols, span, .. } => {
                    unique_keys.push(list_column_names(cols, *span)?);
                }
                sa::TableConstraint::Check { span, .. } => {
                    return unsupported(*span, "CHECK constraints are not supported")
                }
                sa::TableConstraint::ForeignKey { span, .. } => {
                    return unsupported(*span, "FOREIGN KEY constraints are not supported")
                }
            },
        }
    }
    for name in &primary_key {
        if let Some(col) = columns.iter_mut().find(|c| c.name.eq_ignore_ascii_case(name)) {
            col.nullable = false;
        }
    }
    Ok(Stmt::CreateTable(raw::CreateTable {
        name: create.name.text,
        if_not_exists: create.if_not_exists,
        columns,
        primary_key,
        unique_keys,
    }))
}

fn list_column_names(list: &sa::ExprList, span: Span) -> Result<Vec<String>, ParseError> {
    let mut out = Vec::with_capacity(list.items.len());
    for elem in &list.items {
        let name = match elem.expr.op {
            sa::EOp::Id | sa::EOp::Column => elem.expr.tok.as_ref().map(|t| t.text.clone()),
            _ => None,
        };
        match name {
            Some(name) => out.push(name),
            None => return unsupported(span, "non-column key in table constraint"),
        }
    }
    Ok(out)
}

fn convert_drop(drop: sa::Drop) -> Result<Option<Stmt>, ParseError> {
    if drop.kind != sa::DropKind::Table {
        return unsupported(drop.span, "only DROP TABLE is supported");
    }
    if drop.db.is_some() {
        return unsupported(drop.span, "database-qualified DROP TABLE is not supported");
    }
    Ok(Some(Stmt::DropTable {
        if_exists: drop.if_exists,
        names: vec![drop.name.text],
    }))
}

fn convert_pragma(pragma: sa::Pragma, ctx: &mut Ctx) -> Result<Stmt, ParseError> {
    if pragma.db.is_some() {
        return unsupported(pragma.span, "database-qualified PRAGMA is not supported");
    }
    let value = match &pragma.value {
        None => None,
        Some(sa::PragmaValue::Eq(expr)) => Some(convert_expr(expr, ctx)?),
        Some(sa::PragmaValue::Args(_)) => {
            return unsupported(pragma.span, "PRAGMA with call arguments is not supported")
        }
    };
    Ok(Stmt::Set {
        name: format!("pragma.{}", pragma.name.text.to_ascii_lowercase()),
        value,
    })
}

fn sqlite_type(name: &str, span: Span) -> Result<ValueType, ParseError> {
    let upper = name.trim().to_ascii_uppercase();
    let head = upper.split(|c: char| c.is_whitespace() || c == '(').next().unwrap_or("");
    Ok(match head {
        "BOOL" | "BOOLEAN" => ValueType::Bool,
        "INT" | "INTEGER" | "BIGINT" | "TINYINT" | "SMALLINT" | "MEDIUMINT" => ValueType::Int64,
        "REAL" | "DOUBLE" | "FLOAT" | "NUMERIC" | "DECIMAL" => ValueType::Float64,
        "TEXT" | "CHAR" | "VARCHAR" | "CLOB" | "NVARCHAR" | "NCHAR" => ValueType::Text,
        "BLOB" | "BINARY" | "VARBINARY" => ValueType::Bytes,
        "DATE" => ValueType::Date,
        "TIMESTAMP" | "DATETIME" => ValueType::Timestamp,
        other => return unsupported(span, format!("type `{other}`")),
    })
}

fn convert_expr(expr: &sa::Expr, ctx: &mut Ctx) -> Result<Expr, ParseError> {
    let span = expr.span;
    match expr.op {
        sa::EOp::Null => Ok(Expr::Null),
        sa::EOp::Integer => {
            let tok = expr
                .tok
                .as_ref()
                .ok_or_else(|| ParseError::syntax(span, "integer literal without token"))?;
            let value = parse_i64(&tok.text)
                .ok_or_else(|| ParseError::syntax(span, format!("invalid integer literal {}", tok.text)))?;
            Ok(Expr::Int(value))
        }
        sa::EOp::Float | sa::EOp::QNumber => {
            let tok = expr
                .tok
                .as_ref()
                .ok_or_else(|| ParseError::syntax(span, "float literal without token"))?;
            let value = tok
                .text
                .parse::<f64>()
                .map_err(|_| ParseError::syntax(span, format!("invalid float literal {}", tok.text)))?;
            Ok(Expr::Float(value))
        }
        sa::EOp::String => {
            let tok = expr
                .tok
                .as_ref()
                .ok_or_else(|| ParseError::syntax(span, "string literal without token"))?;
            Ok(Expr::Str(tok.text.clone()))
        }
        sa::EOp::Blob => {
            let tok = expr
                .tok
                .as_ref()
                .ok_or_else(|| ParseError::syntax(span, "blob literal without token"))?;
            let bytes = decode_hex(&tok.text)
                .ok_or_else(|| ParseError::syntax(span, format!("invalid blob literal {}", tok.text)))?;
            Ok(Expr::Bytes(bytes))
        }
        sa::EOp::TrueFalse => {
            let tok = expr
                .tok
                .as_ref()
                .ok_or_else(|| ParseError::syntax(span, "boolean literal without token"))?;
            Ok(Expr::Bool(tok.text.eq_ignore_ascii_case("true")))
        }
        sa::EOp::Variable => {
            let tok = expr
                .tok
                .as_ref()
                .ok_or_else(|| ParseError::syntax(span, "parameter without token"))?;
            let text = tok.text.trim();
            if let Some(rest) = text.strip_prefix('?') {
                if rest.is_empty() {
                    Ok(ctx.positional(None))
                } else if let Ok(n) = rest.parse::<usize>() {
                    if n == 0 {
                        return unsupported(span, "parameter index must be positive");
                    }
                    Ok(ctx.positional(Some(n)))
                } else {
                    unsupported(span, format!("named parameter `{text}`"))
                }
            } else {
                unsupported(span, format!("named parameter `{text}`"))
            }
        }
        sa::EOp::Id | sa::EOp::Column => {
            let tok = expr
                .tok
                .as_ref()
                .ok_or_else(|| ParseError::syntax(span, "column reference without token"))?;
            if expr.op == sa::EOp::Id && expr.table.is_none() {
                if tok.text.eq_ignore_ascii_case("true") {
                    return Ok(Expr::Bool(true));
                }
                if tok.text.eq_ignore_ascii_case("false") {
                    return Ok(Expr::Bool(false));
                }
            }
            Ok(Expr::Column {
                table: expr.table.as_ref().map(|t| t.text.clone()),
                name: tok.text.clone(),
            })
        }
        sa::EOp::Dot => {
            let parts = column_parts(expr)?;
            let (name, table) = match parts.as_slice() {
                [name] => (name.clone(), None),
                [table, name] => (name.clone(), Some(table.clone())),
                _ => return unsupported(span, "schema-qualified column reference"),
            };
            Ok(Expr::Column { table, name })
        }
        sa::EOp::Uminus | sa::EOp::Uplus => {
            let inner = expr
                .left
                .as_deref()
                .ok_or_else(|| ParseError::syntax(span, "unary operator without operand"))?;
            let op = if expr.op == sa::EOp::Uminus {
                UnaryOp::Neg
            } else {
                UnaryOp::Pos
            };
            Ok(Expr::Unary {
                op,
                expr: Box::new(convert_expr(inner, ctx)?),
            })
        }
        sa::EOp::Not => {
            let inner = expr
                .left
                .as_deref()
                .ok_or_else(|| ParseError::syntax(span, "NOT without operand"))?;
            match inner.op {
                sa::EOp::In => convert_in(inner, true, ctx),
                sa::EOp::Between => convert_between(inner, true, ctx),
                sa::EOp::LikeKw => convert_like(inner, true, ctx),
                _ => Ok(Expr::Unary {
                    op: UnaryOp::Not,
                    expr: Box::new(convert_expr(inner, ctx)?),
                }),
            }
        }
        sa::EOp::Isnull => {
            let inner = expr
                .left
                .as_deref()
                .ok_or_else(|| ParseError::syntax(span, "ISNULL without operand"))?;
            Ok(Expr::IsNull {
                expr: Box::new(convert_expr(inner, ctx)?),
                negated: false,
            })
        }
        sa::EOp::Notnull => {
            let inner = expr
                .left
                .as_deref()
                .ok_or_else(|| ParseError::syntax(span, "NOTNULL without operand"))?;
            Ok(Expr::IsNull {
                expr: Box::new(convert_expr(inner, ctx)?),
                negated: true,
            })
        }
        sa::EOp::Eq | sa::EOp::Ne | sa::EOp::Gt | sa::EOp::Ge | sa::EOp::Lt | sa::EOp::Le => {
            convert_binary(expr, ctx, None)
        }
        sa::EOp::Plus | sa::EOp::Minus | sa::EOp::Star | sa::EOp::Slash | sa::EOp::Rem | sa::EOp::Concat => {
            convert_binary(expr, ctx, None)
        }
        sa::EOp::And | sa::EOp::Or => convert_binary(expr, ctx, None),
        sa::EOp::Is | sa::EOp::Isnot => {
            let binary = convert_binary(expr, ctx, Some(BinOp::NullSafeEq))?;
            if expr.op == sa::EOp::Isnot {
                Ok(Expr::Unary {
                    op: UnaryOp::Not,
                    expr: Box::new(binary),
                })
            } else {
                Ok(binary)
            }
        }
        sa::EOp::In => convert_in(expr, false, ctx),
        sa::EOp::Between => convert_between(expr, false, ctx),
        sa::EOp::LikeKw => convert_like(expr, false, ctx),
        sa::EOp::Function => convert_function(expr, ctx),
        sa::EOp::Case => convert_case(expr, ctx),
        sa::EOp::Cast => {
            let inner = expr
                .left
                .as_deref()
                .ok_or_else(|| ParseError::syntax(span, "CAST without operand"))?;
            let ty = expr
                .tok
                .as_ref()
                .ok_or_else(|| ParseError::syntax(span, "CAST without target type"))?;
            Ok(Expr::Cast {
                expr: Box::new(convert_expr(inner, ctx)?),
                ty: sqlite_type(&ty.text, span)?,
            })
        }
        sa::EOp::Asterisk => unsupported(span, "`*` is only valid in wildcard/aggregate position"),
        sa::EOp::Truth => {
            // SQLite's IS TRUE / IS FALSE family: represent via the shared
            // internal truth-test form if present in the AST token.
            let inner = expr
                .left
                .as_deref()
                .ok_or_else(|| ParseError::syntax(span, "truth test without operand"))?;
            let tok = expr.tok.as_ref().map(|t| t.text.to_ascii_lowercase()).unwrap_or_default();
            let (negated, value) = match tok.as_str() {
                "true" | "is true" => (false, Some(true)),
                "not true" | "is not true" => (true, Some(true)),
                "false" | "is false" => (false, Some(false)),
                "not false" | "is not false" => (true, Some(false)),
                "unknown" | "is null" => (false, None),
                _ => return unsupported(span, format!("truth test `{tok}`")),
            };
            Ok(Expr::IsTruth {
                expr: Box::new(convert_expr(inner, ctx)?),
                negated,
                value,
            })
        }
        sa::EOp::CtimeKw => {
            let tok = expr.tok.as_ref().map(|t| t.text.to_ascii_lowercase()).unwrap_or_default();
            let name = match tok.as_str() {
                "current_timestamp" | "current_date" | "current_time" => tok,
                other if other.is_empty() => "current_timestamp".to_string(),
                other => other.to_string(),
            };
            Ok(Expr::Func {
                name,
                args: Vec::new(),
                distinct: false,
                star: false,
            })
        }
        other => unsupported(span, format!("expression operator {}", other.name())),
    }
}

fn parse_i64(text: &str) -> Option<i64> {
    let t = text.trim().replace('_', "");
    if let Some(rest) = t.strip_prefix("0x").or_else(|| t.strip_prefix("0X")) {
        i64::from_str_radix(rest, 16).ok()
    } else {
        t.parse().ok()
    }
}

fn decode_hex(text: &str) -> Option<Vec<u8>> {
    let hex = text.trim();
    if hex.len() % 2 != 0 {
        return None;
    }
    let bytes = hex.as_bytes();
    let mut out = Vec::with_capacity(bytes.len() / 2);
    for pair in bytes.chunks(2) {
        let s = std::str::from_utf8(pair).ok()?;
        out.push(u8::from_str_radix(s, 16).ok()?);
    }
    Some(out)
}

fn column_parts(expr: &sa::Expr) -> Result<Vec<String>, ParseError> {
    match expr.op {
        sa::EOp::Id | sa::EOp::Column => expr
            .tok
            .as_ref()
            .map(|t| vec![t.text.clone()])
            .ok_or_else(|| ParseError::syntax(expr.span, "column reference without token")),
        sa::EOp::Dot => {
            let left = expr
                .left
                .as_deref()
                .ok_or_else(|| ParseError::syntax(expr.span, "qualified name without left"))?;
            let right = expr
                .right
                .as_deref()
                .ok_or_else(|| ParseError::syntax(expr.span, "qualified name without right"))?;
            let mut parts = column_parts(left)?;
            match right.op {
                sa::EOp::Id | sa::EOp::Column => {
                    if let Some(tok) = &right.tok {
                        parts.push(tok.text.clone());
                    }
                }
                _ => {
                    if let Some(tok) = &right.tok {
                        parts.push(tok.text.clone());
                    } else {
                        return unsupported(expr.span, "qualified name segment");
                    }
                }
            }
            Ok(parts)
        }
        other => unsupported(expr.span, format!("{} is not a column reference", other.name())),
    }
}

fn convert_binary(expr: &sa::Expr, ctx: &mut Ctx, override_op: Option<BinOp>) -> Result<Expr, ParseError> {
    let left = expr
        .left
        .as_deref()
        .ok_or_else(|| ParseError::syntax(expr.span, "binary operator without left operand"))?;
    let right = expr
        .right
        .as_deref()
        .ok_or_else(|| ParseError::syntax(expr.span, "binary operator without right operand"))?;
    let op = match override_op {
        Some(op) => op,
        None => match expr.op {
            sa::EOp::Eq => BinOp::Eq,
            sa::EOp::Ne => BinOp::Ne,
            sa::EOp::Gt => BinOp::Gt,
            sa::EOp::Ge => BinOp::Ge,
            sa::EOp::Lt => BinOp::Lt,
            sa::EOp::Le => BinOp::Le,
            sa::EOp::Plus => BinOp::Add,
            sa::EOp::Minus => BinOp::Sub,
            sa::EOp::Star => BinOp::Mul,
            sa::EOp::Slash => BinOp::Div,
            sa::EOp::Rem => BinOp::Mod,
            sa::EOp::Concat => BinOp::Concat,
            sa::EOp::And => BinOp::And,
            sa::EOp::Or => BinOp::Or,
            other => return unsupported(expr.span, format!("binary operator {}", other.name())),
        },
    };
    Ok(Expr::Binary {
        op,
        left: Box::new(convert_expr(left, ctx)?),
        right: Box::new(convert_expr(right, ctx)?),
    })
}

fn convert_in(expr: &sa::Expr, negated: bool, ctx: &mut Ctx) -> Result<Expr, ParseError> {
    if expr.select.is_some() {
        return unsupported(expr.span, "IN (SELECT ...) subquery");
    }
    let inner = expr
        .left
        .as_deref()
        .ok_or_else(|| ParseError::syntax(expr.span, "IN without left operand"))?;
    let list = expr
        .args
        .as_ref()
        .ok_or_else(|| ParseError::syntax(expr.span, "IN without value list"))?;
    if list.items.is_empty() {
        return unsupported(expr.span, "empty IN list");
    }
    let mut items = Vec::with_capacity(list.items.len());
    for item in &list.items {
        items.push(convert_expr(&item.expr, ctx)?);
    }
    Ok(Expr::InList {
        expr: Box::new(convert_expr(inner, ctx)?),
        items,
        negated,
    })
}

fn convert_between(expr: &sa::Expr, negated: bool, ctx: &mut Ctx) -> Result<Expr, ParseError> {
    let inner = expr
        .left
        .as_deref()
        .ok_or_else(|| ParseError::syntax(expr.span, "BETWEEN without left operand"))?;
    let list = expr
        .args
        .as_ref()
        .ok_or_else(|| ParseError::syntax(expr.span, "BETWEEN without bounds"))?;
    if list.items.len() != 2 {
        return unsupported(expr.span, "BETWEEN needs exactly two bounds");
    }
    Ok(Expr::Between {
        expr: Box::new(convert_expr(inner, ctx)?),
        low: Box::new(convert_expr(&list.items[0].expr, ctx)?),
        high: Box::new(convert_expr(&list.items[1].expr, ctx)?),
        negated,
    })
}

fn convert_like(expr: &sa::Expr, negated: bool, ctx: &mut Ctx) -> Result<Expr, ParseError> {
    let list = expr
        .args
        .as_ref()
        .ok_or_else(|| ParseError::syntax(expr.span, "LIKE without arguments"))?;
    if list.items.len() != 2 && list.items.len() != 3 {
        return unsupported(expr.span, "LIKE needs a pattern and expression");
    }
    let pattern = convert_expr(&list.items[0].expr, ctx)?;
    let value = convert_expr(&list.items[1].expr, ctx)?;
    let escape = if let Some(item) = list.items.get(2) {
        if item.expr.op != sa::EOp::String {
            return unsupported(expr.span, "LIKE ESCAPE with non-string constant");
        }
        item.expr.tok.as_ref().and_then(|t| t.text.chars().next())
    } else {
        None
    };
    Ok(Expr::Like {
        expr: Box::new(value),
        pattern: Box::new(pattern),
        negated,
        escape,
        case_insensitive: false,
    })
}

fn convert_function(expr: &sa::Expr, ctx: &mut Ctx) -> Result<Expr, ParseError> {
    if expr.window.is_some() {
        return unsupported(expr.span, "window function (OVER)");
    }
    if expr.filter.is_some() {
        return unsupported(expr.span, "aggregate FILTER");
    }
    let name = expr
        .tok
        .as_ref()
        .ok_or_else(|| ParseError::syntax(expr.span, "function call without name"))?;
    let list = expr.args.as_ref();
    let mut args = Vec::new();
    let mut star = false;
    if let Some(list) = list {
        for item in &list.items {
            if item.expr.op == sa::EOp::Asterisk {
                star = true;
            } else {
                args.push(convert_expr(&item.expr, ctx)?);
            }
        }
    }
    let lower = name.text.to_ascii_lowercase();
    if lower == "count" && args.is_empty() && expr.num == Some(1) {
        star = true;
    }
    Ok(Expr::Func {
        name: lower,
        args,
        distinct: expr.distinct,
        star,
    })
}

fn convert_case(expr: &sa::Expr, ctx: &mut Ctx) -> Result<Expr, ParseError> {
    let list = expr
        .args
        .as_ref()
        .ok_or_else(|| ParseError::syntax(expr.span, "CASE without WHEN branches"))?;
    if list.items.is_empty() {
        return unsupported(expr.span, "CASE without WHEN branches");
    }
    let has_else = list.items.len() % 2 == 1;
    let pairs = list.items.len() / 2;
    if pairs == 0 || (has_else && list.items.len() < 3) {
        return Err(ParseError::syntax(expr.span, "CASE shape"));
    }
    let operand = match &expr.left {
        None => None,
        Some(inner) => Some(Box::new(convert_expr(inner, ctx)?)),
    };
    let mut whens = Vec::with_capacity(pairs);
    for pair in 0..pairs {
        let when = convert_expr(&list.items[pair * 2].expr, ctx)?;
        let then = convert_expr(&list.items[pair * 2 + 1].expr, ctx)?;
        whens.push((when, then));
    }
    let else_expr = if has_else {
        Some(Box::new(convert_expr(&list.items[list.items.len() - 1].expr, ctx)?))
    } else {
        None
    };
    Ok(Expr::Case {
        operand,
        whens,
        else_expr,
    })
}
