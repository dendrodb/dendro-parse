//! Raw frontend normalization AST (private; converted to IR-aligned public API).
//!
//! PG and MySQL parse trees have very different shapes.  A gateway engine
//! should not need to match both dialects directly, so this module lowers a
//! parsed batch into one small, owned statement/expression model.  It is a
//! pure parser consumer: no IO, no catalog, no evaluator.
//!
//! Anything outside the supported execution subset is rejected with
//! [`ParseError::Unsupported`] (never silently dropped).  Syntax errors keep
//! the parser's source span and SQLSTATE (`42601`).

use crate::error::ParseError;
use crate::span::Span;

/// A parsed batch plus the number of positional parameters it uses.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Script {
    pub statements: Vec<Stmt>,
    pub params: usize,
}

/// Normalized statement.
// `Command` 等变体是语法面预留位，暂未由解析器产出。
#[allow(dead_code)]
#[derive(Clone, Debug, PartialEq)]
pub enum Stmt {
    Query(Query),
    Insert(Insert),
    Update(Update),
    Delete(Delete),
    CreateTable(CreateTable),
    DropTable { if_exists: bool, names: Vec<String> },
    Truncate { names: Vec<String> },
    Begin,
    Commit,
    Rollback,
    Set { name: String, value: Option<Expr> },
    Show { name: String },
    Command(()),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Query {
    pub distinct: bool,
    pub distinct_on: Vec<Expr>,
    pub items: Vec<SelectItem>,
    pub from: Option<TableRef>,
    pub filter: Option<Expr>,
    pub group_by: Vec<Expr>,
    pub group_by_all: bool,
    pub having: Option<Expr>,
    pub window_defs: Vec<WindowDef>,
    pub qualify: Option<Expr>,
    pub order_by: Vec<OrderItem>,
    pub order_by_all: bool,
    pub limit: Option<Expr>,
    pub offset: Option<Expr>,
    pub limit_percent: bool,
    pub fetch_with_ties: bool,
    pub with: Vec<Cte>,
    pub recursive: bool,
    pub set_ops: Vec<SetOpBranch>,
    pub values: Option<Vec<Vec<Expr>>>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Cte {
    pub name: String,
    pub columns: Option<Vec<String>>,
    pub query: Box<Query>,
    pub materialized: Option<bool>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SetOpKind {
    Union,
    Intersect,
    Except,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SetOpBranch {
    pub kind: SetOpKind,
    pub all: bool,
    pub by_name: bool,
    pub query: Box<Query>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct WindowDef {
    pub name: String,
    pub ref_name: Option<String>,
    pub partition_by: Vec<Expr>,
    pub order_by: Vec<OrderItem>,
    pub frame: Option<WindowFrame>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct WindowFrame {
    pub mode: WindowFrameMode,
    pub start: FrameBound,
    pub end: Option<FrameBound>,
    pub exclude: Option<WindowFrameExclude>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowFrameMode {
    Rows,
    Range,
    Groups,
}

#[derive(Clone, Debug, PartialEq)]
pub enum FrameBound {
    UnboundedPreceding,
    Preceding(Option<Box<Expr>>),
    CurrentRow,
    Following(Option<Box<Expr>>),
    UnboundedFollowing,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowFrameExclude {
    NoOthers,
    CurrentRow,
    Group,
    Ties,
}

#[derive(Clone, Debug, PartialEq)]
pub enum SelectItem {
    Wildcard {
        table: Option<String>,
        exclude: Vec<String>,
        replace: Vec<(Expr, String)>,
        rename: Vec<(String, String)>,
    },
    Expr { expr: Expr, alias: Option<String> },
}

#[derive(Clone, Debug, PartialEq)]
pub struct OrderItem {
    pub expr: Expr,
    pub desc: bool,
    pub nulls_first: Option<bool>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PivotClause {
    pub aggregates: Vec<SelectItem>,
    pub for_columns: Vec<Expr>,
    pub in_values: Vec<Vec<Expr>>,
    pub group_by: Vec<Expr>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct UnpivotClause {
    pub include_nulls: Option<bool>,
    pub value_columns: Vec<String>,
    pub name_columns: Vec<String>,
    pub for_columns: Vec<Expr>,
}

// `Values` / `Pivot` / `Unpivot` 是语法面预留位，暂未由解析器产出。
#[allow(dead_code)]
#[derive(Clone, Debug, PartialEq)]
pub enum TableRef {
    Table {
        name: String,
        alias: Option<String>,
    },
    Join {
        left: Box<TableRef>,
        right: Box<TableRef>,
        kind: JoinKind,
        on: Option<Expr>,
        using: Vec<String>,
    },
    Subquery {
        query: Box<Query>,
        alias: Option<String>,
        column_aliases: Vec<String>,
        lateral: bool,
    },
    TableFunction {
        name: String,
        args: Vec<Expr>,
        alias: Option<String>,
        column_aliases: Vec<String>,
    },
    Values {
        rows: Vec<Vec<Expr>>,
        alias: Option<String>,
        column_aliases: Vec<String>,
    },
    Pivot {
        source: Box<TableRef>,
        clause: PivotClause,
        alias: Option<String>,
    },
    Unpivot {
        source: Box<TableRef>,
        clause: UnpivotClause,
        alias: Option<String>,
    },
}

// `Semi` / `Anti` / `Asof` / `Positional` / `Natural` 是语法面预留位，暂未产出。
#[allow(dead_code)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JoinKind {
    Inner,
    Left,
    Right,
    Full,
    Cross,
    Semi,
    Anti,
    Asof,
    Positional,
    Natural,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Insert {
    pub table: String,
    pub columns: Option<Vec<String>>,
    pub rows: Vec<Vec<Expr>>,
    pub source: Option<Box<Query>>,
    pub default_values: bool,
    pub returning: Vec<SelectItem>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Update {
    pub table: String,
    pub alias: Option<String>,
    pub assignments: Vec<(String, Expr)>,
    pub filter: Option<Expr>,
    pub returning: Vec<SelectItem>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Delete {
    pub table: String,
    pub alias: Option<String>,
    pub filter: Option<Expr>,
    pub returning: Vec<SelectItem>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CreateTable {
    pub name: String,
    pub if_not_exists: bool,
    pub columns: Vec<ColumnDef>,
    pub primary_key: Vec<String>,
    pub unique_keys: Vec<Vec<String>>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ColumnDef {
    pub name: String,
    pub ty: ValueType,
    pub nullable: bool,
    pub default: Option<Expr>,
    pub auto_increment: bool,
}

/// Column value domain supported by the wire type system.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ValueType {
    Bool,
    Int32,
    Int64,
    Float64,
    Text,
    Bytes,
    Date,
    Timestamp,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Expr {
    Null,
    Bool(bool),
    Int(i64),
    Float(f64),
    Str(String),
    Bytes(Vec<u8>),
    Default,
    Position(usize),
    Param(usize),
    Column {
        table: Option<String>,
        name: String,
    },
    Unary {
        op: UnaryOp,
        expr: Box<Expr>,
    },
    Binary {
        op: BinOp,
        left: Box<Expr>,
        right: Box<Expr>,
    },
    IsNull {
        expr: Box<Expr>,
        negated: bool,
    },
    IsTruth {
        expr: Box<Expr>,
        negated: bool,
        value: Option<bool>,
    },
    Between {
        expr: Box<Expr>,
        low: Box<Expr>,
        high: Box<Expr>,
        negated: bool,
    },
    InList {
        expr: Box<Expr>,
        items: Vec<Expr>,
        negated: bool,
    },
    Like {
        expr: Box<Expr>,
        pattern: Box<Expr>,
        negated: bool,
        escape: Option<char>,
        case_insensitive: bool,
    },
    Func {
        name: String,
        args: Vec<Expr>,
        distinct: bool,
        star: bool,
    },
    WindowFunc {
        name: String,
        args: Vec<Expr>,
        distinct: bool,
        star: bool,
        filter: Option<Box<Expr>>,
        within_group: Vec<OrderItem>,
        ignore_nulls: bool,
        window: WindowDef,
    },
    Subquery {
        kind: SubqueryKind,
        query: Box<Query>,
        lhs: Option<Box<Expr>>,
        compare_op: Option<String>,
        negated: bool,
    },
    Cast {
        expr: Box<Expr>,
        ty: ValueType,
        try_: bool,
    },
    Case {
        operand: Option<Box<Expr>>,
        whens: Vec<(Expr, Expr)>,
        else_expr: Option<Box<Expr>>,
    },
}

// `Quantified` 是语法面预留位，暂未由解析器产出。
#[allow(dead_code)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SubqueryKind {
    Scalar,
    Exists,
    In,
    Quantified,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnaryOp {
    Neg,
    Pos,
    Not,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    Concat,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    NullSafeEq,
    And,
    Or,
}

fn unsupported<T>(message: impl Into<String>) -> Result<T, ParseError> {
    Err(ParseError::unsupported(Span::START, message))
}

fn lower_name(name: &str) -> String {
    name.to_ascii_lowercase()
}

// ---------------------------------------------------------------------------
// PostgreSQL
// ---------------------------------------------------------------------------

pub(crate) fn parse_pg(sql: &str) -> Result<Script, ParseError> {
    let tree = crate::dialect::pg::bison_glue::parse(sql)?;
    let mut ctx = Ctx::default();
    let mut statements = Vec::new();
    for node in tree.stmts {
        match node {
            crate::dialect::pg::ast::Node::RawStmt(raw) => {
                let stmt = pg::stmt(*raw.stmt, &mut ctx)?;
                statements.push(stmt);
            }
            crate::dialect::pg::ast::Node::Empty => {}
            other => {
                return unsupported(format!("unsupported PG parse tree node {other:?}"))
            }
        }
    }
    Ok(Script {
        statements,
        params: ctx.params,
    })
}

#[derive(Default)]
struct Ctx {
    params: usize,
}

impl Ctx {
    fn param(&mut self, index: usize) -> Expr {
        self.params = self.params.max(index + 1);
        Expr::Param(index)
    }
}

mod pg {
    use super::*;
    use crate::dialect::pg::ast::*;
    use super::{ColumnDef, Expr};

    fn is_empty(node: &Node) -> bool {
        matches!(node, Node::Empty)
    }

    fn loc(node: &Node) -> Span {
        let offset = match node {
            Node::AConst(c) => c.location,
            Node::ColumnRef(c) => c.location,
            Node::AExpr(e) => e.location,
            Node::BoolExpr(e) => e.location,
            Node::NullTest(e) => e.location,
            Node::BooleanTest(e) => e.location,
            Node::TypeCast(e) => e.location,
            Node::CaseExpr(e) => e.location,
            Node::FuncCall(e) => e.location,
            Node::RangeVar(e) => e.location,
            Node::ResTarget(e) => e.location,
            Node::ParamRef(e) => e.location,
            _ => 0,
        };
        let offset = offset.max(0) as usize;
        Span::from_offsets("", offset, offset)
    }

    fn unsupported_at<T>(node: &Node, what: impl AsRef<str>) -> Result<T, ParseError> {
        Err(ParseError::unsupported(loc(node), what.as_ref()))
    }

    pub(super) fn stmt(node: Node, ctx: &mut Ctx) -> Result<Stmt, ParseError> {
        match node {
            Node::SelectStmt(select) => Ok(Stmt::Query(select_stmt(&select, ctx)?)),
            Node::InsertStmt(insert) => insert_stmt(&insert, ctx),
            Node::UpdateStmt(update) => update_stmt(&update, ctx),
            Node::DeleteStmt(delete) => delete_stmt(&delete, ctx),
            Node::CreateStmt(create) => create_table(&create, ctx),
            Node::DropStmt(drop) => drop_stmt(&drop),
            Node::TruncateStmt(truncate) => {
                let mut names = Vec::new();
                for relation in &truncate.relations {
                    match relation {
                        Node::RangeVar(r) => names.push(r.relname.clone()),
                        other => return unsupported_at(other, "TRUNCATE non-table relation"),
                    }
                }
                Ok(Stmt::Truncate { names })
            }
            Node::TransactionStmt(tx) => match tx.kind {
                TransactionStmtKind::Begin | TransactionStmtKind::Start => Ok(Stmt::Begin),
                TransactionStmtKind::Commit => Ok(Stmt::Commit),
                TransactionStmtKind::Rollback => Ok(Stmt::Rollback),
                _ => unsupported_at(
                    &Node::TransactionStmt(tx),
                    "SAVEPOINT/PREPARE TRANSACTION is not supported",
                ),
            },
            Node::VariableSetStmt(set) => {
                let name = set.name.clone().unwrap_or_else(|| "all".to_string());
                let value = match set.args.first() {
                    Some(Node::AConst(c)) => Some(const_expr(c, ctx)?),
                    Some(Node::TypeCast(tc)) => Some(expr(&Node::TypeCast(tc.clone()), ctx)?),
                    None => None,
                    Some(other) => {
                        return unsupported_at(other, "SET expression")
                    }
                };
                Ok(Stmt::Set { name, value })
            }
            Node::VariableShowStmt(show) => Ok(Stmt::Show {
                name: show.name.clone(),
            }),
            other => unsupported_at(&other, format!("unsupported PG statement {}", node_name(&other))),
        }
    }

    fn node_name(node: &Node) -> &'static str {
        match node {
            Node::SelectStmt(_) => "SELECT",
            Node::InsertStmt(_) => "INSERT",
            Node::UpdateStmt(_) => "UPDATE",
            Node::DeleteStmt(_) => "DELETE",
            Node::CreateStmt(_) => "CREATE TABLE",
            Node::DropStmt(_) => "DROP",
            Node::TruncateStmt(_) => "TRUNCATE",
            Node::TransactionStmt(_) => "transaction control",
            Node::VariableSetStmt(_) => "SET",
            Node::VariableShowStmt(_) => "SHOW",
            _ => "node",
        }
    }

    fn select_stmt(stmt: &SelectStmt, ctx: &mut Ctx) -> Result<Query, ParseError> {
        if stmt.op != SetOperation::None || stmt.larg.is_some() || stmt.rarg.is_some() {
            return unsupported("set operations (UNION/INTERSECT/EXCEPT) are not supported");
        }
        if !is_empty(&stmt.with_clause) {
            return unsupported("WITH clauses are not supported");
        }
        if !stmt.values_lists.is_empty() {
            return unsupported("VALUES queries are not supported");
        }
        if !is_empty(&stmt.into_clause) {
            return unsupported("SELECT INTO is not supported");
        }
        if !stmt.window_clause.is_empty() {
            return unsupported("WINDOW clauses are not supported");
        }
        if !stmt.locking_clause.is_empty() {
            return unsupported("locking clauses are not supported");
        }
        let distinct = match stmt.distinct_clause.as_slice() {
            [] => false,
            [Node::Empty] => true,
            _ => return unsupported("DISTINCT ON is not supported"),
        };
        let mut items = Vec::with_capacity(stmt.target_list.len());
        for target in &stmt.target_list {
            let rt = match target {
                Node::ResTarget(rt) => rt,
                other => return unsupported_at(other, "target list item is not a target"),
            };
            if !rt.indirection.is_empty() {
                return unsupported_at(&rt.val, "column indirection is not supported");
            }
            if let Node::ColumnRef(cr) = &*rt.val {
                if matches!(cr.fields.last(), Some(Node::AStar)) {
                    if rt.name.is_some() || cr.fields.len() > 2 {
                        return unsupported_at(&rt.val, "invalid wildcard target");
                    }
                    let table = if cr.fields.len() == 2 {
                        match &cr.fields[0] {
                            Node::String(name) => Some(name.clone()),
                            _ => return unsupported_at(&rt.val, "invalid wildcard qualifier"),
                        }
                    } else {
                        None
                    };
                    items.push(SelectItem::Wildcard { table, exclude: Vec::new(), replace: Vec::new(), rename: Vec::new() });
                    continue;
                }
            }
            let expr = expr(&rt.val, ctx)?;
            items.push(SelectItem::Expr {
                expr,
                alias: rt.name.clone(),
            });
        }
        let from = if stmt.from_clause.is_empty() {
            None
        } else {
            let mut iter = stmt.from_clause.iter();
            let first = iter.next().expect("non-empty");
            let mut current = from_item(first, ctx)?;
            for item in iter {
                let right = from_item(item, ctx)?;
                current = TableRef::Join {
                    left: Box::new(current),
                    right: Box::new(right),
                    kind: JoinKind::Cross,
                    on: None,
                    using: Vec::new(),
                };
            }
            Some(current)
        };
        let filter = if is_empty(&stmt.where_clause) {
            None
        } else {
            Some(expr(&stmt.where_clause, ctx)?)
        };
        let mut group_by = Vec::with_capacity(stmt.group_clause.len());
        for group in &stmt.group_clause {
            group_by.push(expr(group, ctx)?);
        }
        let having = if is_empty(&stmt.having_clause) {
            None
        } else {
            Some(expr(&stmt.having_clause, ctx)?)
        };
        let mut order_by = Vec::with_capacity(stmt.sort_clause.len());
        for item in &stmt.sort_clause {
            let sort = match item {
                Node::SortBy(sort) => sort,
                other => return unsupported_at(other, "ORDER BY item is not a sort"),
            };
            if sort.sortby_dir == SortByDir::Using || !sort.use_op.is_empty() {
                return unsupported_at(item, "ORDER BY USING is not supported");
            }
            let desc = sort.sortby_dir == SortByDir::Desc;
            let expr = match &*sort.node {
                Node::AConst(c) if !c.isnull && c.fval.is_none() && c.sval.is_none() && c.bool.is_none() && c.bsval.is_none() => {
                    if c.ival <= 0 {
                        return unsupported_at(item, "ORDER BY position must be positive");
                    }
                    Expr::Position(c.ival as usize)
                }
                _ => expr(&sort.node, ctx)?,
            };
            let nulls_first = match sort.sortby_nulls {
                SortByNulls::Default => None,
                SortByNulls::First => Some(true),
                SortByNulls::Last => Some(false),
            };
            order_by.push(OrderItem {
                expr,
                desc,
                nulls_first,
            });
        }
        let limit = if is_empty(&stmt.limit_count) {
            None
        } else if let Node::AConst(c) = &*stmt.limit_count {
            if c.isnull {
                None
            } else {
                Some(const_expr(c, ctx)?)
            }
        } else {
            Some(expr(&stmt.limit_count, ctx)?)
        };
        let offset = if is_empty(&stmt.limit_offset) {
            None
        } else {
            Some(expr(&stmt.limit_offset, ctx)?)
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
            ..Query::default()
        })
    }

    fn from_item(node: &Node, ctx: &mut Ctx) -> Result<TableRef, ParseError> {
        match node {
            Node::RangeVar(r) => Ok(TableRef::Table {
                name: r.relname.clone(),
                alias: r.alias.as_ref().map(|a| a.aliasname.clone()),
            }),
            Node::JoinExpr(join) => {
                if join.is_natural || !join.using_clause.is_empty() {
                    return unsupported_at(node, "NATURAL/USING JOIN is not supported");
                }
                if join.alias.is_some() {
                    return unsupported_at(node, "JOIN alias is not supported");
                }
                let kind = match join.jointype {
                    JoinType::Inner => JoinKind::Inner,
                    JoinType::Left => JoinKind::Left,
                    JoinType::Right => JoinKind::Right,
                    JoinType::Full => JoinKind::Full,
                    JoinType::Cross => JoinKind::Cross,
                };
                let left = from_item(&join.larg, ctx)?;
                let right = from_item(&join.rarg, ctx)?;
                let on = if is_empty(&join.quals) {
                    None
                } else {
                    Some(expr(&join.quals, ctx)?)
                };
                Ok(TableRef::Join {
                    left: Box::new(left),
                    right: Box::new(right),
                    kind,
                    on,
                    using: Vec::new(),
                })
            }
            other => unsupported_at(other, "FROM subqueries/functions are not supported"),
        }
    }

    fn const_expr(c: &AConst, ctx: &mut Ctx) -> Result<Expr, ParseError> {
        if c.isnull {
            return Ok(Expr::Null);
        }
        if let Some(b) = c.bool {
            return Ok(Expr::Bool(b));
        }
        if let Some(s) = &c.sval {
            return Ok(Expr::Str(s.clone()));
        }
        if let Some(f) = &c.fval {
            let v: f64 = f
                .parse()
                .map_err(|_| ParseError::syntax(Span::START, format!("invalid float literal {f}")))?;
            return Ok(Expr::Float(v));
        }
        if c.bsval.is_some() {
            return Err(ParseError::unsupported(Span::START, "bit-string literals are not supported"));
        }
        let _ = ctx;
        Ok(Expr::Int(c.ival))
    }

    fn expr(node: &Node, ctx: &mut Ctx) -> Result<Expr, ParseError> {
        match node {
            Node::AConst(c) => const_expr(c, ctx),
            Node::ParamRef(p) => {
                if p.number <= 0 {
                    return unsupported_at(node, "parameter number must be positive");
                }
                Ok(ctx.param((p.number - 1) as usize))
            }
            Node::ColumnRef(cr) => {
                let mut parts = Vec::new();
                for field in &cr.fields {
                    match field {
                        Node::String(s) => parts.push(s.clone()),
                        Node::AStar => return unsupported_at(node, "wildcard in expression"),
                        other => return unsupported_at(other, "column reference field"),
                    }
                }
                match parts.len() {
                    1 => Ok(Expr::Column {
                        table: None,
                        name: parts.remove(0),
                    }),
                    2 => {
                        let name = parts.pop().expect("two parts");
                        let table = parts.pop().expect("two parts");
                        Ok(Expr::Column {
                            table: Some(table),
                            name,
                        })
                    }
                    _ => unsupported_at(node, "schema-qualified column reference"),
                }
            }
            Node::AExpr(ae) => aexpr(ae, ctx),
            Node::BoolExpr(be) => {
                let mut iter = be.args.iter();
                match be.boolop {
                    BoolExprOp::Not => {
                        let arg = iter
                            .next()
                            .ok_or_else(|| ParseError::syntax(Span::START, "NOT without operand"))?;
                        Ok(Expr::Unary {
                            op: UnaryOp::Not,
                            expr: Box::new(expr(arg, ctx)?),
                        })
                    }
                    BoolExprOp::And | BoolExprOp::Or => {
                        let op = if be.boolop == BoolExprOp::And {
                            BinOp::And
                        } else {
                            BinOp::Or
                        };
                        let first = iter
                            .next()
                            .ok_or_else(|| ParseError::syntax(Span::START, "empty boolean expression"))?;
                        let mut acc = expr(first, ctx)?;
                        for arg in iter {
                            acc = Expr::Binary {
                                op,
                                left: Box::new(acc),
                                right: Box::new(expr(arg, ctx)?),
                            };
                        }
                        Ok(acc)
                    }
                }
            }
            Node::NullTest(nt) => Ok(Expr::IsNull {
                expr: Box::new(expr(&nt.arg, ctx)?),
                negated: matches!(nt.nulltesttype, NullTestType::IsNotNull),
            }),
            Node::BooleanTest(bt) => {
                let (negated, value) = match bt.booltesttype {
                    BoolTestType::IsTrue => (false, Some(true)),
                    BoolTestType::IsNotTrue => (true, Some(true)),
                    BoolTestType::IsFalse => (false, Some(false)),
                    BoolTestType::IsNotFalse => (true, Some(false)),
                    BoolTestType::IsUnknown => (false, None),
                    BoolTestType::IsNotUnknown => (true, None),
                };
                Ok(Expr::IsTruth {
                    expr: Box::new(expr(&bt.arg, ctx)?),
                    negated,
                    value,
                })
            }
            Node::TypeCast(tc) => Ok(Expr::Cast {
                expr: Box::new(expr(&tc.arg, ctx)?),
                ty: pg_type(&tc.type_name)?,
                try_: false,
            }),
            Node::CaseExpr(case) => {
                let operand = if is_empty(&case.arg) {
                    None
                } else {
                    Some(Box::new(expr(&case.arg, ctx)?))
                };
                let mut whens = Vec::with_capacity(case.args.len());
                for arg in &case.args {
                    let when = match arg {
                        Node::CaseWhen(w) => w,
                        other => return unsupported_at(other, "CASE branch is not a WHEN"),
                    };
                    whens.push((expr(&when.expr, ctx)?, expr(&when.result, ctx)?));
                }
                let else_expr = if is_empty(&case.defresult) {
                    None
                } else {
                    Some(Box::new(expr(&case.defresult, ctx)?))
                };
                Ok(Expr::Case {
                    operand,
                    whens,
                    else_expr,
                })
            }
            Node::CoalesceExpr(c) => {
                let mut args = Vec::with_capacity(c.args.len());
                for arg in &c.args {
                    args.push(expr(arg, ctx)?);
                }
                Ok(Expr::Func {
                    name: "coalesce".to_string(),
                    args,
                    distinct: false,
                    star: false,
                })
            }
            Node::MinMaxExpr(mm) => {
                let name = match mm.op {
                    MinMaxOp::Greatest => "greatest",
                    MinMaxOp::Least => "least",
                };
                let mut args = Vec::with_capacity(mm.args.len());
                for arg in &mm.args {
                    args.push(expr(arg, ctx)?);
                }
                Ok(Expr::Func {
                    name: name.to_string(),
                    args,
                    distinct: false,
                    star: false,
                })
            }
            Node::FuncCall(fc) => {
                if fc.over.is_some() {
                    return unsupported_at(node, "window functions are not supported");
                }
                if !is_empty(&fc.agg_filter) || fc.agg_within_group || !fc.agg_order.is_empty() {
                    return unsupported_at(node, "aggregate FILTER/ORDER BY is not supported");
                }
                let mut names = Vec::new();
                for part in &fc.funcname {
                    match part {
                        Node::String(s) => names.push(s.clone()),
                        _ => return unsupported_at(node, "function name"),
                    }
                }
                let name = names.last().cloned().unwrap_or_default();
                let mut args = Vec::with_capacity(fc.args.len());
                for arg in &fc.args {
                    args.push(expr(arg, ctx)?);
                }
                Ok(Expr::Func {
                    name: lower_name(&name),
                    args,
                    distinct: fc.agg_distinct,
                    star: fc.agg_star,
                })
            }
            Node::SetToDefault(_) => Ok(Expr::Default),
            other => unsupported_at(other, format!("unsupported PG expression {}", expr_name(other))),
        }
    }

    fn expr_name(node: &Node) -> &'static str {
        match node {
            Node::SubLink(_) => "subquery expression",
            Node::RowExpr(_) => "row expression",
            Node::SQLValueFunction(_) => "SQL value function",
            Node::AArrayExpr(_) => "array expression",
            _ => "node",
        }
    }

    fn aexpr(ae: &AExpr, ctx: &mut Ctx) -> Result<Expr, ParseError> {
        let op_raw = ae
            .name
            .iter()
            .find_map(|n| match n {
                Node::String(s) => Some(s.as_str()),
                _ => None,
            })
            .unwrap_or("");
        match ae.kind {
            AExprKind::Op => {
                if is_empty(&ae.lexpr) {
                    let operand = expr(&ae.rexpr, ctx)?;
                    let op = match op_raw {
                        "-" => UnaryOp::Neg,
                        "+" => UnaryOp::Pos,
                        other => {
                            return unsupported_at(
                                &Node::AExpr(ae.clone()),
                                format!("unary operator {other}"),
                            )
                        }
                    };
                    return Ok(Expr::Unary {
                        op,
                        expr: Box::new(operand),
                    });
                }
                let op = match op_raw {
                    "+" => BinOp::Add,
                    "-" => BinOp::Sub,
                    "*" => BinOp::Mul,
                    "/" => BinOp::Div,
                    "%" => BinOp::Mod,
                    "||" => BinOp::Concat,
                    "=" => BinOp::Eq,
                    "<>" | "!=" => BinOp::Ne,
                    "<" => BinOp::Lt,
                    "<=" => BinOp::Le,
                    ">" => BinOp::Gt,
                    ">=" => BinOp::Ge,
                    other => {
                        return unsupported_at(
                            &Node::AExpr(ae.clone()),
                            format!("operator {other}"),
                        )
                    }
                };
                Ok(Expr::Binary {
                    op,
                    left: Box::new(expr(&ae.lexpr, ctx)?),
                    right: Box::new(expr(&ae.rexpr, ctx)?),
                })
            }
            AExprKind::Like | AExprKind::ILike => {
                let negated = op_raw.starts_with('!');
                Ok(Expr::Like {
                    expr: Box::new(expr(&ae.lexpr, ctx)?),
                    pattern: Box::new(expr(&ae.rexpr, ctx)?),
                    negated,
                    escape: None,
                    case_insensitive: ae.kind == AExprKind::ILike,
                })
            }
            AExprKind::Between | AExprKind::NotBetween => {
                let bounds = match &*ae.rexpr {
                    Node::List(items) if items.len() == 2 => items,
                    _ => return unsupported_at(&Node::AExpr(ae.clone()), "BETWEEN bounds"),
                };
                Ok(Expr::Between {
                    expr: Box::new(expr(&ae.lexpr, ctx)?),
                    low: Box::new(expr(&bounds[0], ctx)?),
                    high: Box::new(expr(&bounds[1], ctx)?),
                    negated: ae.kind == AExprKind::NotBetween,
                })
            }
            AExprKind::In => {
                let items = match &*ae.rexpr {
                    Node::List(items) => items,
                    _ => return unsupported_at(&Node::AExpr(ae.clone()), "IN subquery"),
                };
                let mut normalized = Vec::with_capacity(items.len());
                for item in items {
                    normalized.push(expr(item, ctx)?);
                }
                Ok(Expr::InList {
                    expr: Box::new(expr(&ae.lexpr, ctx)?),
                    items: normalized,
                    negated: op_raw == "<>" || op_raw == "!=",
                })
            }
            AExprKind::Distinct | AExprKind::NotDistinct => {
                if ae.kind == AExprKind::NotDistinct {
                    Ok(Expr::Binary {
                        op: BinOp::NullSafeEq,
                        left: Box::new(expr(&ae.lexpr, ctx)?),
                        right: Box::new(expr(&ae.rexpr, ctx)?),
                    })
                } else {
                    unsupported_at(&Node::AExpr(ae.clone()), "IS DISTINCT FROM")
                }
            }
            other => unsupported_at(
                &Node::AExpr(ae.clone()),
                format!("expression kind {other:?}"),
            ),
        }
    }

    fn pg_type(name: &TypeName) -> Result<ValueType, ParseError> {
        let parts = name
            .name_parts()
            .ok_or_else(|| ParseError::unsupported(Span::START, "invalid type name"))?;
        let last = parts.last().copied().unwrap_or("").to_ascii_lowercase();
        if !name.array_bounds.is_empty() {
            return unsupported("array types are not supported");
        }
        Ok(match last.as_str() {
            "bool" | "boolean" => ValueType::Bool,
            "int2" | "smallint" | "int4" | "integer" | "int" | "serial" | "smallserial" => {
                ValueType::Int32
            }
            "int8" | "bigint" | "bigserial" => ValueType::Int64,
            "float4" | "real" | "float8" | "double precision" | "numeric" | "decimal" => {
                ValueType::Float64
            }
            "text" | "varchar" | "character varying" | "char" | "character" | "name" => {
                ValueType::Text
            }
            "bytea" => ValueType::Bytes,
            "date" => ValueType::Date,
            "timestamp" | "timestamp without time zone" | "timestamptz"
            | "timestamp with time zone" => ValueType::Timestamp,
            other => return unsupported(format!("type {other}")),
        })
    }

    fn insert_stmt(insert: &InsertStmt, ctx: &mut Ctx) -> Result<Stmt, ParseError> {
        if !is_empty(&insert.with_clause) {
            return unsupported("WITH INSERT is not supported");
        }
        if !is_empty(&insert.on_conflict_clause) {
            return unsupported("ON CONFLICT is not supported");
        }
        let columns = if insert.cols.is_empty() {
            None
        } else {
            let mut names = Vec::with_capacity(insert.cols.len());
            for col in &insert.cols {
                match col {
                    Node::ResTarget(rt) => names.push(
                        rt.name
                            .clone()
                            .ok_or_else(|| ParseError::unsupported(Span::START, "INSERT column"))?,
                    ),
                    other => return unsupported_at(other, "INSERT column"),
                }
            }
            Some(names)
        };
        let (rows, source, default_values) = match &*insert.select_stmt {
            Node::Empty => (Vec::new(), None, true),
            Node::SelectStmt(sel) => {
                if !sel.values_lists.is_empty() {
                    let mut rows = Vec::with_capacity(sel.values_lists.len());
                    for row in &sel.values_lists {
                        let values = match row {
                            Node::List(items) => items,
                            other => return unsupported_at(other, "VALUES row"),
                        };
                        let mut out = Vec::with_capacity(values.len());
                        for value in values {
                            out.push(expr(value, ctx)?);
                        }
                        rows.push(out);
                    }
                    (rows, None, false)
                } else {
                    let query = select_stmt(sel, ctx)?;
                    (Vec::new(), Some(Box::new(query)), false)
                }
            }
            _ => return unsupported_at(&insert.select_stmt, "INSERT source"),
        };
        let returning = returning_list(&insert.returning_list, ctx)?;
        Ok(Stmt::Insert(Insert {
            table: insert.relation.relname.clone(),
            columns,
            rows,
            source,
            default_values,
            returning,
        }))
    }

    fn update_stmt(update: &UpdateStmt, ctx: &mut Ctx) -> Result<Stmt, ParseError> {
        if !update.from_clause.is_empty() {
            return unsupported("UPDATE ... FROM is not supported");
        }
        if !is_empty(&update.with_clause) {
            return unsupported("WITH UPDATE is not supported");
        }
        let mut assignments = Vec::with_capacity(update.target_list.len());
        for item in &update.target_list {
            let rt = match item {
                Node::ResTarget(rt) => rt,
                other => return unsupported_at(other, "UPDATE assignment"),
            };
            let name = rt
                .name
                .clone()
                .ok_or_else(|| ParseError::unsupported(Span::START, "UPDATE assignment column"))?;
            assignments.push((name, expr(&rt.val, ctx)?));
        }
        let filter = if is_empty(&update.where_clause) {
            None
        } else {
            Some(expr(&update.where_clause, ctx)?)
        };
        let returning = returning_list(&update.returning_list, ctx)?;
        Ok(Stmt::Update(Update {
            table: update.relation.relname.clone(),
            alias: update.relation.alias.as_ref().map(|a| a.aliasname.clone()),
            assignments,
            filter,
            returning,
        }))
    }

    fn delete_stmt(delete: &DeleteStmt, ctx: &mut Ctx) -> Result<Stmt, ParseError> {
        if !delete.using_clause.is_empty() {
            return unsupported("DELETE ... USING is not supported");
        }
        if !is_empty(&delete.with_clause) {
            return unsupported("WITH DELETE is not supported");
        }
        let filter = if is_empty(&delete.where_clause) {
            None
        } else {
            Some(expr(&delete.where_clause, ctx)?)
        };
        let returning = returning_list(&delete.returning_list, ctx)?;
        Ok(Stmt::Delete(Delete {
            table: delete.relation.relname.clone(),
            alias: delete.relation.alias.as_ref().map(|a| a.aliasname.clone()),
            filter,
            returning,
        }))
    }

    fn returning_list(items: &[Node], ctx: &mut Ctx) -> Result<Vec<SelectItem>, ParseError> {
        let mut out = Vec::with_capacity(items.len());
        for item in items {
            let rt = match item {
                Node::ResTarget(rt) => rt,
                other => return unsupported_at(other, "RETURNING item"),
            };
            if let Node::ColumnRef(cr) = &*rt.val {
                if matches!(cr.fields.last(), Some(Node::AStar)) {
                    let table = if cr.fields.len() == 2 {
                        match &cr.fields[0] {
                            Node::String(s) => Some(s.clone()),
                            _ => return unsupported_at(&rt.val, "RETURNING wildcard"),
                        }
                    } else {
                        None
                    };
                    out.push(SelectItem::Wildcard { table, exclude: Vec::new(), replace: Vec::new(), rename: Vec::new() });
                    continue;
                }
            }
            out.push(SelectItem::Expr {
                expr: expr(&rt.val, ctx)?,
                alias: rt.name.clone(),
            });
        }
        Ok(out)
    }

    fn create_table(create: &CreateStmt, ctx: &mut Ctx) -> Result<Stmt, ParseError> {
        let mut columns = Vec::new();
        let mut primary_key = Vec::new();
        let mut unique_keys = Vec::new();
        for elt in &create.table_elts {
            match elt {
                Node::ColumnDef(col) => {
                    let type_name = col
                        .type_name
                        .as_ref()
                        .ok_or_else(|| ParseError::unsupported(Span::START, "column without type"))?;
                    let ty = pg_type(type_name)?;
                    let mut nullable = true;
                    let mut default = None;
                    let mut primary = false;
                    let mut unique = false;
                    for constraint in &col.constraints {
                        let c = match constraint {
                            Node::Constraint(c) => c,
                            other => return unsupported_at(other, "column constraint"),
                        };
                        match c.contype {
                            ConstrType::NotNull => nullable = false,
                            ConstrType::Null => nullable = true,
                            ConstrType::Default => {
                                default = Some(expr(&c.raw_expr, ctx)?);
                            }
                            ConstrType::Primary => {
                                primary = true;
                                nullable = false;
                            }
                            ConstrType::Unique => unique = true,
                            ConstrType::Generated | ConstrType::Identity => {
                                return unsupported_at(constraint, "generated/identity columns")
                            }
                            ConstrType::Check => {
                                return unsupported_at(constraint, "CHECK constraints")
                            }
                            _ => {}
                        }
                    }
                    if primary {
                        primary_key.push(col.colname.clone());
                    }
                    if unique {
                        unique_keys.push(vec![col.colname.clone()]);
                    }
                    columns.push(ColumnDef {
                        name: col.colname.clone(),
                        ty,
                        nullable,
                        default,
                        auto_increment: false,
                    });
                }
                Node::Constraint(c) => {
                    let keys = constraint_keys(&c.keys)?;
                    match c.contype {
                        ConstrType::Primary => primary_key.extend(keys),
                        ConstrType::Unique => unique_keys.push(keys),
                        ConstrType::NotNull => {}
                        _ => return unsupported_at(elt, "table constraint"),
                    }
                }
                other => return unsupported_at(other, "CREATE TABLE element"),
            }
        }
        Ok(Stmt::CreateTable(CreateTable {
            name: create.relation.relname.clone(),
            if_not_exists: create.if_not_exists,
            columns,
            primary_key,
            unique_keys,
        }))
    }

    fn constraint_keys(keys: &[Node]) -> Result<Vec<String>, ParseError> {
        let mut out = Vec::with_capacity(keys.len());
        for key in keys {
            match key {
                Node::String(s) => out.push(s.clone()),
                other => return unsupported_at(other, "constraint column"),
            }
        }
        Ok(out)
    }

    fn drop_stmt(drop: &DropStmt) -> Result<Stmt, ParseError> {
        if drop.remove_type != ObjectType::Table {
            return unsupported("only DROP TABLE is supported");
        }
        let mut names = Vec::new();
        for obj in &drop.objects {
            match obj {
                Node::List(parts) => {
                    let mut last = None;
                    for part in parts {
                        match part {
                            Node::String(s) => last = Some(s.clone()),
                            _ => return unsupported_at(obj, "DROP TABLE name"),
                        }
                    }
                    let name = last
                        .ok_or_else(|| ParseError::unsupported(Span::START, "empty DROP TABLE name"))?;
                    names.push(name);
                }
                Node::String(s) => names.push(s.clone()),
                other => return unsupported_at(other, "DROP TABLE name"),
            }
        }
        Ok(Stmt::DropTable {
            if_exists: drop.missing_ok,
            names,
        })
    }
}

// ---------------------------------------------------------------------------
// MySQL
// ---------------------------------------------------------------------------

pub(crate) fn parse_my(sql: &str) -> Result<Script, ParseError> {
    use crate::dialect::my::ast::Statement;
    let tree = crate::dialect::my::bison_glue::parse(sql)?;
    let mut ctx = Ctx::default();
    let mut statements = Vec::new();
    for stmt in tree.stmts {
        match stmt {
            Statement::Empty => {}
            Statement::Select(select) => statements.push(Stmt::Query(my::select_stmt(&select, &mut ctx)?)),
            Statement::Insert(insert) => statements.push(my::insert_stmt(&insert, &mut ctx)?),
            Statement::Update(update) => statements.push(my::update_stmt(&update, &mut ctx)?),
            Statement::Delete(delete) => statements.push(my::delete_stmt(&delete, &mut ctx)?),
            Statement::CreateTable(create) => statements.push(my::create_table(&create, &mut ctx)?),
            Statement::DropTable(drop) => {
                if drop.is_view {
                    return unsupported("DROP VIEW is not supported");
                }
                statements.push(Stmt::DropTable {
                    if_exists: drop.if_exists,
                    names: drop.tables.iter().map(|t| t.name.clone()).collect(),
                });
            }
            Statement::TruncateTable(truncate) => statements.push(Stmt::Truncate {
                names: vec![truncate.table.name.clone()],
            }),
            Statement::Begin(_) => statements.push(Stmt::Begin),
            Statement::Commit(_) => statements.push(Stmt::Commit),
            Statement::Rollback(rollback) => {
                if !rollback.savepoint_name.is_empty() {
                    return unsupported("ROLLBACK TO SAVEPOINT is not supported");
                }
                statements.push(Stmt::Rollback);
            }
            Statement::Set(set) => {
                if set.variables.len() > 1 {
                    return unsupported("multi-variable SET is not supported");
                }
                let name = set
                    .variables
                    .first()
                    .map(|v| v.name.clone())
                    .unwrap_or_else(|| "all".to_string());
                let value = match set.variables.first() {
                    Some(var) => Some(my::expr(&var.value, &mut ctx)?),
                    None => None,
                };
                statements.push(Stmt::Set { name, value });
            }
            Statement::Use(_) => statements.push(Stmt::Set {
                name: "database".to_string(),
                value: None,
            }),
            other => {
                return unsupported(format!("unsupported MySQL statement {other:?}"))
            }
        }
    }
    Ok(Script {
        statements,
        params: ctx.params,
    })
}

mod my {
    use super::*;
    use crate::dialect::my::ast::*;
    use crate::dialect::my::ast::Expr as MyExpr;
    use super::{ColumnDef, Expr};

    pub(super) fn select_stmt(stmt: &SelectStmt, ctx: &mut Ctx) -> Result<Query, ParseError> {
        if stmt.with.is_some() {
            return unsupported("WITH clauses are not supported");
        }
        if stmt.after_set_operator.is_some() {
            return unsupported("set operations are not supported");
        }
        if !matches!(stmt.kind, SelectStmtKind::Select) {
            return unsupported("TABLE/VALUES queries are not supported");
        }
        if !stmt.window_specs.is_empty() {
            return unsupported("WINDOW clauses are not supported");
        }
        if stmt.select_into.is_some() {
            return unsupported("SELECT INTO is not supported");
        }
        if stmt.lock_info.is_some() {
            return unsupported("locking clauses are not supported");
        }
        let mut items = Vec::with_capacity(stmt.fields.fields.len());
        for field in &stmt.fields.fields {
            if let Some(wild) = &field.wild_card {
                if !wild.schema.is_empty() {
                    return unsupported("schema-qualified wildcard is not supported");
                }
                items.push(SelectItem::Wildcard {
                    table: if wild.table.is_empty() {
                        None
                    } else {
                        Some(wild.table.clone())
                    },
                    exclude: Vec::new(),
                    replace: Vec::new(),
                    rename: Vec::new(),
                });
                continue;
            }
            let expr_node = field
                .expr
                .as_ref()
                .ok_or_else(|| ParseError::unsupported(Span::START, "empty SELECT field"))?;
            items.push(SelectItem::Expr {
                expr: expr(expr_node, ctx)?,
                alias: if field.as_name.is_empty() {
                    None
                } else {
                    Some(field.as_name.clone())
                },
            });
        }
        let from = match &stmt.from {
            None => None,
            Some(refs) => Some(table_ref(&refs.table_refs, ctx)?),
        };
        let filter = match &stmt.where_clause {
            None => None,
            Some(expr_node) => Some(expr(expr_node, ctx)?),
        };
        let mut group_by = Vec::new();
        if let Some(group) = &stmt.group_by {
            if group.rollup {
                return unsupported("GROUP BY WITH ROLLUP is not supported");
            }
            for item in &group.items {
                group_by.push(by_expr(&item.expr, ctx)?);
            }
        }
        let having = match &stmt.having {
            None => None,
            Some(having) => Some(expr(&having.expr, ctx)?),
        };
        let mut order_by = Vec::new();
        if let Some(order) = &stmt.order_by {
            for item in &order.items {
                let expr_node = match &item.expr {
                    MyExpr::PositionExpr(p) => {
                        if p.n <= 0 {
                            return unsupported("ORDER BY position must be positive");
                        }
                        Expr::Position(p.n as usize)
                    }
                    other => expr(other, ctx)?,
                };
                order_by.push(OrderItem {
                    expr: expr_node,
                    desc: item.desc,
                    nulls_first: None,
                });
            }
        }
        let limit = stmt.limit.as_ref().and_then(|l| l.count.as_ref()).map(|e| expr(e, ctx)).transpose()?;
        let offset = stmt.limit.as_ref().and_then(|l| l.offset.as_ref()).map(|e| expr(e, ctx)).transpose()?;
        Ok(Query {
            distinct: stmt.distinct,
            items,
            from,
            filter,
            group_by,
            having,
            order_by,
            limit,
            offset,
            ..Query::default()
        })
    }

    fn by_expr(expr_node: &MyExpr, ctx: &mut Ctx) -> Result<Expr, ParseError> {
        match expr_node {
            MyExpr::PositionExpr(p) => {
                if p.n <= 0 {
                    return unsupported("GROUP BY position must be positive");
                }
                Ok(Expr::Position(p.n as usize))
            }
            other => expr(other, ctx),
        }
    }

    fn table_ref(join: &Join, ctx: &mut Ctx) -> Result<TableRef, ParseError> {
        let left_node = join
            .left
            .as_ref()
            .ok_or_else(|| ParseError::unsupported(Span::START, "JOIN without left side"))?;
        let left = result_set(left_node, ctx)?;
        let Some(right_node) = &join.right else {
            return Ok(left);
        };
        if join.natural_join || !join.r#using.is_empty() {
            return unsupported("NATURAL/USING JOIN is not supported");
        }
        if join.straight_join {
            return unsupported("STRAIGHT_JOIN is not supported");
        }
        let right = result_set(right_node, ctx)?;
        let kind = match join.tp {
            JoinType::CrossJoin if join.on.is_none() => JoinKind::Cross,
            JoinType::CrossJoin => JoinKind::Inner,
            JoinType::LeftJoin => JoinKind::Left,
            JoinType::RightJoin => JoinKind::Right,
            JoinType::FullJoin => JoinKind::Full,
        };
        let on = match &join.on {
            None => None,
            Some(condition) => Some(expr(&condition.expr, ctx)?),
        };
        Ok(TableRef::Join {
            left: Box::new(left),
            right: Box::new(right),
            kind,
            on,
            using: Vec::new(),
        })
    }

    fn result_set(node: &ResultSetNode, ctx: &mut Ctx) -> Result<TableRef, ParseError> {
        match node {
            ResultSetNode::TableName(table) => Ok(TableRef::Table {
                name: table.name.clone(),
                alias: None,
            }),
            ResultSetNode::TableSource(source) => {
                if !source.as_col_names.is_empty() {
                    return unsupported("column aliases on table source are not supported");
                }
                match &*source.source {
                    ResultSetNode::TableName(table) => Ok(TableRef::Table {
                        name: table.name.clone(),
                        alias: if source.as_name.is_empty() {
                            None
                        } else {
                            Some(source.as_name.clone())
                        },
                    }),
                    _ => unsupported("derived tables are not supported"),
                }
            }
            ResultSetNode::Join(join) => table_ref(join, ctx),
            _ => unsupported("derived tables are not supported"),
        }
    }

    pub(super) fn expr(node: &MyExpr, ctx: &mut Ctx) -> Result<Expr, ParseError> {
        match node {
            MyExpr::ValueExpr(v) => match &v.value {
                Value::Int(n) => Ok(Expr::Int(*n)),
                Value::Float(s) | Value::Decimal(s) => {
                    let parsed = s
                        .parse()
                        .map_err(|_| ParseError::syntax(Span::START, format!("invalid number {s}")))?;
                    Ok(Expr::Float(parsed))
                }
                Value::Str(s) => Ok(Expr::Str(s.clone())),
                Value::Bool(b) => Ok(Expr::Bool(*b)),
                Value::Null => Ok(Expr::Null),
                Value::Hex(hex) => Ok(Expr::Bytes(decode_hex(hex)?)),
                Value::BigInt(s) => s
                    .parse::<i64>()
                    .map(Expr::Int)
                    .map_err(|_| ParseError::unsupported(Span::START, "integer literal out of range")),
                Value::Introduced { value, .. } => expr(
                    &MyExpr::ValueExpr(ValueExpr {
                        value: (**value).clone(),
                        offset: v.offset,
                    }),
                    ctx,
                ),
            },
            MyExpr::ColumnNameExpr(c) => {
                if !c.name.schema.is_empty() {
                    return unsupported("schema-qualified columns are not supported");
                }
                Ok(Expr::Column {
                    table: if c.name.table.is_empty() {
                        None
                    } else {
                        Some(c.name.table.clone())
                    },
                    name: c.name.name.clone(),
                })
            }
            MyExpr::BinaryOperationExpr(b) => {
                if let Some(op) = binary_op(b.op) {
                    return Ok(Expr::Binary {
                        op,
                        left: Box::new(expr(&b.l, ctx)?),
                        right: Box::new(expr(&b.r, ctx)?),
                    });
                }
                unsupported(format!("binary operator {:?}", b.op))
            }
            MyExpr::UnaryOperationExpr(u) => {
                let op = match u.op {
                    Op::Minus => UnaryOp::Neg,
                    Op::Plus => UnaryOp::Pos,
                    Op::Not | Op::Not2 => UnaryOp::Not,
                    other => return unsupported(format!("unary operator {other:?}")),
                };
                Ok(Expr::Unary {
                    op,
                    expr: Box::new(expr(&u.v, ctx)?),
                })
            }
            MyExpr::ParenthesesExpr(p) => expr(&p.expr, ctx),
            MyExpr::IsNullExpr(i) => Ok(Expr::IsNull {
                expr: Box::new(expr(&i.expr, ctx)?),
                negated: i.not,
            }),
            MyExpr::IsTruthExpr(t) => Ok(Expr::IsTruth {
                expr: Box::new(expr(&t.expr, ctx)?),
                negated: t.not,
                value: Some(t.true_ != 0),
            }),
            MyExpr::BetweenExpr(b) => Ok(Expr::Between {
                expr: Box::new(expr(&b.expr, ctx)?),
                low: Box::new(expr(&b.left, ctx)?),
                high: Box::new(expr(&b.right, ctx)?),
                negated: b.not,
            }),
            MyExpr::PatternInExpr(i) => {
                if i.sel.is_some() {
                    return unsupported("IN subquery is not supported");
                }
                let mut items = Vec::with_capacity(i.list.len());
                for item in &i.list {
                    items.push(expr(item, ctx)?);
                }
                Ok(Expr::InList {
                    expr: Box::new(expr(&i.expr, ctx)?),
                    items,
                    negated: i.not,
                })
            }
            MyExpr::PatternLikeOrIlikeExpr(l) => Ok(Expr::Like {
                expr: Box::new(expr(&l.expr, ctx)?),
                pattern: Box::new(expr(&l.pattern, ctx)?),
                negated: l.not,
                escape: Some(l.escape as char),
                case_insensitive: !l.is_like,
            }),
            MyExpr::FuncCallExpr(f) => {
                let name = lower_name(&f.fn_name);
                if let Some(kind) = typed_literal_name(&name) {
                    if f.args.len() == 1 {
                        let target = match kind {
                            "date" => ValueType::Date,
                            "timestamp" => ValueType::Timestamp,
                            _ => ValueType::Text,
                        };
                        return Ok(Expr::Cast {
                            expr: Box::new(expr(&f.args[0], ctx)?),
                            ty: target,
                            try_: false,
                        });
                    }
                }
                let mut args = Vec::with_capacity(f.args.len());
                for arg in &f.args {
                    args.push(expr(arg, ctx)?);
                }
                Ok(Expr::Func {
                    name,
                    args,
                    distinct: false,
                    star: false,
                })
            }
            MyExpr::AggregateFuncExpr(a) => {
                let mut args = Vec::with_capacity(a.args.len());
                for arg in &a.args {
                    args.push(expr(arg, ctx)?);
                }
                let star = a.f.eq_ignore_ascii_case("count")
                    && args.len() == 1
                    && matches!(args[0], Expr::Int(1));
                Ok(Expr::Func {
                    name: lower_name(&a.f),
                    args,
                    distinct: a.distinct,
                    star,
                })
            }
            MyExpr::FuncCastExpr(c) => Ok(Expr::Cast {
                expr: Box::new(expr(&c.expr, ctx)?),
                ty: field_type(&c.tp)?,
                try_: false,
            }),
            MyExpr::CaseExpr(c) => {
                let operand = match &c.value {
                    None => None,
                    Some(value) => Some(Box::new(expr(value, ctx)?)),
                };
                let mut whens = Vec::with_capacity(c.when_clauses.len());
                for when in &c.when_clauses {
                    whens.push((expr(&when.expr, ctx)?, expr(&when.result, ctx)?));
                }
                let else_expr = match &c.else_clause {
                    None => None,
                    Some(value) => Some(Box::new(expr(value, ctx)?)),
                };
                Ok(Expr::Case {
                    operand,
                    whens,
                    else_expr,
                })
            }
            MyExpr::ParamMarkerExpr(_) => {
                let index = ctx.params;
                ctx.params += 1;
                Ok(Expr::Param(index))
            }
            MyExpr::DefaultExpr(_) => Ok(Expr::Default),
            other => unsupported(format!("unsupported MySQL expression {other:?}")),
        }
    }

    fn binary_op(op: Op) -> Option<BinOp> {
        Some(match op {
            Op::LogicAnd => BinOp::And,
            Op::LogicOr => BinOp::Or,
            Op::Eq => BinOp::Eq,
            Op::Ne => BinOp::Ne,
            Op::Lt => BinOp::Lt,
            Op::Le => BinOp::Le,
            Op::Gt => BinOp::Gt,
            Op::Ge => BinOp::Ge,
            Op::NullEq => BinOp::NullSafeEq,
            Op::Plus => BinOp::Add,
            Op::Minus => BinOp::Sub,
            Op::Mul => BinOp::Mul,
            Op::Div | Op::IntDiv => BinOp::Div,
            Op::Mod => BinOp::Mod,
            _ => return None,
        })
    }

    fn decode_hex(hex: &str) -> Result<Vec<u8>, ParseError> {
        if !hex.len().is_multiple_of(2) {
            return unsupported("odd-length hex literal");
        }
        let mut out = Vec::with_capacity(hex.len() / 2);
        let bytes = hex.as_bytes();
        for pair in bytes.chunks(2) {
            let s = std::str::from_utf8(pair)
                .map_err(|_| ParseError::syntax(Span::START, "invalid hex literal"))?;
            let byte = u8::from_str_radix(s, 16)
                .map_err(|_| ParseError::syntax(Span::START, "invalid hex literal"))?;
            out.push(byte);
        }
        Ok(out)
    }

    fn field_type(tp: &FieldType) -> Result<ValueType, ParseError> {
        Ok(match tp.tp {
            FieldTypeTp::Tiny | FieldTypeTp::Short | FieldTypeTp::Int24 | FieldTypeTp::Long => {
                ValueType::Int32
            }
            FieldTypeTp::Longlong => ValueType::Int64,
            FieldTypeTp::Float | FieldTypeTp::Double | FieldTypeTp::NewDecimal => {
                ValueType::Float64
            }
            FieldTypeTp::Varchar
            | FieldTypeTp::Blob
            | FieldTypeTp::TinyBlob
            | FieldTypeTp::MediumBlob
            | FieldTypeTp::LongBlob
            | FieldTypeTp::String
            | FieldTypeTp::VarString
            | FieldTypeTp::Duration
            | FieldTypeTp::Enum
            | FieldTypeTp::Set
            | FieldTypeTp::Json => ValueType::Text,
            FieldTypeTp::Date => ValueType::Date,
            FieldTypeTp::Datetime | FieldTypeTp::Timestamp => ValueType::Timestamp,
            FieldTypeTp::Bit => ValueType::Bytes,
            other => return unsupported(format!("column type {other:?}")),
        })
    }

    fn bool_type(tp: &FieldType) -> ValueType {
        if tp.tp == FieldTypeTp::Tiny && tp.flen == 1 && !tp.unsigned {
            ValueType::Bool
        } else {
            field_type(tp).unwrap_or(ValueType::Text)
        }
    }

    pub(super) fn insert_stmt(insert: &InsertStmt, ctx: &mut Ctx) -> Result<Stmt, ParseError> {
        if insert.is_replace
            || insert.ignore_err
            || !insert.on_duplicate.is_empty()
            || insert.priority != Priority::NoPriority
            || !insert.partition_names.is_empty()
            || !insert.row_alias.is_empty()
        {
            return unsupported("REPLACE/IGNORE/ON DUPLICATE/priority INSERT is not supported");
        }
        let table = match insert.table.table_refs.left.as_deref() {
            Some(ResultSetNode::TableName(table)) => table.name.clone(),
            Some(ResultSetNode::TableSource(source)) => match &*source.source {
                ResultSetNode::TableName(table) => table.name.clone(),
                _ => return unsupported("INSERT into derived table"),
            },
            _ => return unsupported("complex INSERT target"),
        };
        let columns = insert.columns.as_ref().map(|cols| cols.iter().map(|c| c.name.clone()).collect());
        let mut rows = Vec::with_capacity(insert.lists.len());
        for list in &insert.lists {
            let mut row = Vec::with_capacity(list.len());
            for value in list {
                row.push(expr(value, ctx)?);
            }
            rows.push(row);
        }
        let source = match &insert.select {
            None => None,
            Some(node) => match &**node {
                ResultSetNode::Select(sel) => Some(Box::new(select_stmt(sel, ctx)?)),
                _ => return unsupported("INSERT ... SELECT source"),
            },
        };
        Ok(Stmt::Insert(Insert {
            table,
            columns,
            rows,
            source,
            default_values: false,
            returning: Vec::new(),
        }))
    }

    pub(super) fn update_stmt(update: &UpdateStmt, ctx: &mut Ctx) -> Result<Stmt, ParseError> {
        if update.ignore_err || update.priority != Priority::NoPriority || update.with.is_some() {
            return unsupported("UPDATE options/WITH are not supported");
        }
        if update.order.is_some() || update.limit.is_some() {
            return unsupported("UPDATE ORDER BY/LIMIT is not supported");
        }
        let (table, alias) = simple_table(&update.table_refs)?;
        let mut assignments = Vec::with_capacity(update.list.len());
        for assignment in &update.list {
            if !assignment.column.table.is_empty() || !assignment.column.schema.is_empty() {
                return unsupported("qualified UPDATE target column");
            }
            assignments.push((
                assignment.column.name.clone(),
                expr(&assignment.expr, ctx)?,
            ));
        }
        let filter = match &update.where_clause {
            None => None,
            Some(where_clause) => Some(expr(where_clause, ctx)?),
        };
        Ok(Stmt::Update(Update {
            table,
            alias,
            assignments,
            filter,
            returning: Vec::new(),
        }))
    }

    pub(super) fn delete_stmt(delete: &DeleteStmt, ctx: &mut Ctx) -> Result<Stmt, ParseError> {
        if delete.is_multi_table
            || delete.tables.is_some()
            || delete.ignore_err
            || delete.priority != Priority::NoPriority
            || delete.with.is_some()
            || delete.order.is_some()
            || delete.limit.is_some()
        {
            return unsupported("multi-table/ORDER LIMIT DELETE is not supported");
        }
        let (table, alias) = simple_table(&delete.table_refs)?;
        let filter = match &delete.where_clause {
            None => None,
            Some(where_clause) => Some(expr(where_clause, ctx)?),
        };
        Ok(Stmt::Delete(Delete {
            table,
            alias,
            filter,
            returning: Vec::new(),
        }))
    }

    fn simple_table(refs: &TableRefsClause) -> Result<(String, Option<String>), ParseError> {
        let join = &refs.table_refs;
        if join.right.is_some() || join.on.is_some() || !join.r#using.is_empty() || join.natural_join {
            return unsupported("multi-table UPDATE/DELETE");
        }
        let node = join
            .left
            .as_ref()
            .ok_or_else(|| ParseError::unsupported(Span::START, "missing target table"))?;
        match &**node {
            ResultSetNode::TableName(table) => Ok((table.name.clone(), None)),
            ResultSetNode::TableSource(source) => match &*source.source {
                ResultSetNode::TableName(table) => Ok((
                    table.name.clone(),
                    if source.as_name.is_empty() {
                        None
                    } else {
                        Some(source.as_name.clone())
                    },
                )),
                _ => unsupported("derived target table"),
            },
            _ => unsupported("target table"),
        }
    }

    pub(super) fn create_table(create: &CreateTableStmt, ctx: &mut Ctx) -> Result<Stmt, ParseError> {
        if create.temporary != TemporaryKeyword::None
            || create.refer_table.is_some()
            || create.select.is_some()
            || create.partition.is_some()
        {
            return unsupported("temporary/LIKE/CTAS/partitioned CREATE TABLE is not supported");
        }
        let mut columns = Vec::new();
        let mut primary_key = Vec::new();
        let mut unique_keys = Vec::new();
        for col in &create.cols {
            if !col.name.table.is_empty() || !col.name.schema.is_empty() {
                return unsupported("qualified column name");
            }
            let mut nullable = true;
            let mut default = None;
            let mut primary = false;
            let mut unique = false;
            let mut auto_increment = false;
            for option in &col.options {
                match option.tp {
                    ColumnOptionType::NotNull => nullable = false,
                    ColumnOptionType::Null => nullable = true,
                    ColumnOptionType::DefaultValue => {
                        if let Some(value) = &option.expr {
                            default = Some(expr(value, ctx)?);
                        }
                    }
                    ColumnOptionType::PrimaryKey => {
                        primary = true;
                        nullable = false;
                    }
                    ColumnOptionType::UniqKey => unique = true,
                    ColumnOptionType::AutoIncrement => {
                        auto_increment = true;
                        nullable = false;
                    }
                    ColumnOptionType::Collate => {}
                    other => return unsupported(format!("column option {other:?}")),
                }
            }
            if primary {
                primary_key.push(col.name.name.clone());
            }
            if unique {
                unique_keys.push(vec![col.name.name.clone()]);
            }
            columns.push(ColumnDef {
                name: col.name.name.clone(),
                ty: bool_type(&col.tp),
                nullable,
                default,
                auto_increment,
            });
        }
        for constraint in &create.constraints {
            match constraint.tp {
                IndexDefType::PrimaryKey => {
                    let keys = index_keys(&constraint.keys)?;
                    primary_key.extend(keys);
                }
                IndexDefType::Uniq => unique_keys.push(index_keys(&constraint.keys)?),
                IndexDefType::Index => {}
                other => return unsupported(format!("table constraint {other:?}")),
            }
        }
        Ok(Stmt::CreateTable(CreateTable {
            name: create.table.name.clone(),
            if_not_exists: create.if_not_exists,
            columns,
            primary_key,
            unique_keys,
        }))
    }

    fn index_keys(keys: &[IndexPartSpecification]) -> Result<Vec<String>, ParseError> {
        let mut out = Vec::with_capacity(keys.len());
        for key in keys {
            if key.expr.is_some() {
                return unsupported("expression indexes are not supported");
            }
            out.push(key.column.name.clone());
        }
        Ok(out)
    }
}
