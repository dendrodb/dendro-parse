//! IR-aligned normalized statement AST shared by all grammar frontends.
//!
//! PG / MySQL / SQLite / DuckDB (SQLite-compatible profile) parse trees are
//! lowered into one owned statement model.  Every SQL expression is not a
//! parallel expression AST: it is an SSA value in [`Script::module`] built from
//! registered `dendro-ir` standard ops (`std.literal`, `std.field`,
//! `std.compare`, `std.arith`, `std.logic`, `std.cast`, `std.function`, ...).
//! The document/SQL body keeps only statement metadata and `ValueId` handles.
//!
//! Pure frontend: no IO, catalog or evaluator.  Anything outside the supported
//! subset is rejected with [`ParseError::Unsupported`] (never silently
//! dropped); syntax errors preserve the parser span and SQLSTATE `42601`.

use std::collections::BTreeMap;

use dendro_ir::{BlockId, ValueId};

use crate::error::ParseError;
use crate::span::Span;

mod raw;
mod raw_sqlite;

pub use dendro_ir::channel::Dialect;
pub use dendro_ir::{Attr, Module, Operation, Type, ValueDef};
pub use dendro_ir::Dialect as WireDialect;

/// Expression handle: an SSA value in [`Script::module`] whose defining op is
/// a standard IR expression op.
pub type Expr = ValueId;

/// A parsed batch, its expression IR module, and positional parameter count.
#[derive(Clone, Debug, PartialEq)]
pub struct Script {
    pub dialect: Dialect,
    pub module: Module,
    pub statements: Vec<Stmt>,
    pub params: usize,
}

impl Default for Script {
    fn default() -> Self {
        Self {
            dialect: Dialect::Pg,
            module: Module::new(),
            statements: Vec::new(),
            params: 0,
        }
    }
}

/// Normalized statement.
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
}

#[derive(Clone, Debug, PartialEq)]
pub struct Query {
    pub distinct: bool,
    pub items: Vec<SelectItem>,
    pub from: Option<TableRef>,
    pub filter: Option<Expr>,
    pub group_by: Vec<Expr>,
    pub having: Option<Expr>,
    pub order_by: Vec<OrderItem>,
    pub limit: Option<Expr>,
    pub offset: Option<Expr>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum SelectItem {
    Wildcard { table: Option<String> },
    Expr { expr: Expr, alias: Option<String> },
}

#[derive(Clone, Debug, PartialEq)]
pub struct OrderItem {
    pub expr: Expr,
    pub desc: bool,
    pub nulls_first: Option<bool>,
}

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
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JoinKind {
    Inner,
    Left,
    Right,
    Full,
    Cross,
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

/// Column definition.  `ty` is an IR type (`I32`/`I64`/`Bool`/`Text` or a
/// typed `Other("date" | "timestamp" | "bytea" | "float8")`); `default` is an
/// expression SSA value in the script module.
#[derive(Clone, Debug, PartialEq)]
pub struct ColumnDef {
    pub name: String,
    pub ty: Type,
    pub nullable: bool,
    pub default: Option<Expr>,
    pub auto_increment: bool,
}

/// Parse a SQL batch into the normalized, IR-aligned statement model.
pub fn parse_statements(sql: &str, dialect: Dialect) -> Result<Script, ParseError> {
    let raw = match dialect {
        Dialect::Pg => raw::parse_pg(sql)?,
        Dialect::Mysql => raw::parse_my(sql)?,
        Dialect::Sqlite => raw_sqlite::parse(sql)?,
        Dialect::Duckdb => normalize_duckdb(sql)?,
    };
    convert_script(raw, dialect)
}

fn normalize_duckdb(sql: &str) -> Result<raw::Script, ParseError> {
    match raw_sqlite::parse(sql) {
        Ok(script) => Ok(script),
        Err(_sqlite_err) => {
            // DuckDB's SQLite-compatible profile shares the SQLite parser
            // path.  DuckDB-specific syntax (QUALIFY/PIVOT/EXCLUDE/... ) has
            // no semantic statement normalization yet; detect parser
            // acceptance to report an explicit Unsupported instead of a
            // misleading syntax error.
            match crate::dialect::duckdb::parse_tree(
                sql,
                crate::dialect::duckdb::DialectProfile::DuckDb,
            ) {
                Ok(_) => Err(ParseError::unsupported(
                    Span::START,
                    "DuckDB-specific statement is outside the SQLite-compatible Statement AST subset",
                )),
                Err(message) => Err(ParseError::syntax(Span::START, message)),
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Raw AST -> IR SSA expression lowering
// ---------------------------------------------------------------------------

struct IrBuilder {
    module: Module,
    block: BlockId,
    input: ValueId,
    last_root: Option<ValueId>,
    dialect: Dialect,
}

impl IrBuilder {
    fn new(dialect: Dialect) -> Self {
        let mut module = Module::new();
        let (_func, block) = module.add_function(
            "statement",
            vec![Type::Other("plan".to_string())],
            Type::Other("expr".to_string()),
        );
        let input = module.blocks[block.0 as usize].args[0];
        Self {
            module,
            block,
            input,
            last_root: None,
            dialect,
        }
    }

    fn add(&mut self, name: &str, operands: Vec<ValueId>, ty: Type, attrs: BTreeMap<String, Attr>) -> ValueId {
        let (_op, results) = self
            .module
            .add_op(self.block, name, operands, vec![ty], attrs, Vec::new());
        let value = results[0];
        self.last_root = Some(value);
        value
    }

    fn str_attr(attrs: &mut BTreeMap<String, Attr>, key: &str, value: impl Into<String>) {
        attrs.insert(key.to_string(), Attr::Str(value.into()));
    }

    fn int_attr(attrs: &mut BTreeMap<String, Attr>, key: &str, value: i64) {
        attrs.insert(key.to_string(), Attr::Int(value));
    }

    fn bool_attr(attrs: &mut BTreeMap<String, Attr>, key: &str, value: bool) {
        attrs.insert(key.to_string(), Attr::Bool(value));
    }

    fn literal(&mut self, kind: &str, value: impl Into<String>) -> ValueId {
        let mut attrs = BTreeMap::new();
        Self::str_attr(&mut attrs, "kind", kind);
        Self::str_attr(&mut attrs, "value", value);
        self.add("std.literal", Vec::new(), Type::Other("expr".to_string()), attrs)
    }

    fn bool_literal(&mut self, value: bool) -> ValueId {
        let mut attrs = BTreeMap::new();
        Self::bool_attr(&mut attrs, "value", value);
        self.add("std.bool_literal", Vec::new(), Type::Bool, attrs)
    }

    fn column(&mut self, parts: &[String]) -> ValueId {
        let mut attrs = BTreeMap::new();
        Self::int_attr(&mut attrs, "part_len", parts.len() as i64);
        for (index, part) in parts.iter().enumerate() {
            Self::str_attr(&mut attrs, &format!("part.{index}.value"), part.as_str());
        }
        Self::str_attr(
            &mut attrs,
            "name",
            parts.last().cloned().unwrap_or_default(),
        );
        Self::int_attr(&mut attrs, "col_id", 0);
        self.add(
            "std.field",
            vec![self.input],
            Type::Other("expr".to_string()),
            attrs,
        )
    }

    fn compare(&mut self, op: &str, left: ValueId, right: ValueId) -> ValueId {
        let mut attrs = BTreeMap::new();
        Self::str_attr(&mut attrs, "op", op);
        self.add("std.compare", vec![left, right], Type::Bool, attrs)
    }

    fn logic(&mut self, op: &str, left: ValueId, right: ValueId) -> ValueId {
        let mut attrs = BTreeMap::new();
        Self::str_attr(&mut attrs, "op", op);
        self.add("std.logic", vec![left, right], Type::Bool, attrs)
    }

    fn arith(&mut self, op: &str, left: ValueId, right: ValueId) -> ValueId {
        let mut attrs = BTreeMap::new();
        Self::str_attr(&mut attrs, "op", op);
        self.add(
            "std.arith",
            vec![left, right],
            Type::Other("expr".to_string()),
            attrs,
        )
    }

    fn concat(&mut self, left: ValueId, right: ValueId) -> ValueId {
        self.add(
            "std.concat",
            vec![left, right],
            Type::Other("expr".to_string()),
            BTreeMap::new(),
        )
    }

    fn unary(&mut self, op: &str, operand: ValueId) -> ValueId {
        let name = match op {
            "-" => "std.neg",
            "+" => "std.pos",
            "NOT" => "std.not",
            _ => "std.neg",
        };
        let ty = if name == "std.not" {
            Type::Bool
        } else {
            Type::Other("expr".to_string())
        };
        self.add(name, vec![operand], ty, BTreeMap::new())
    }

    fn not(&mut self, operand: ValueId) -> ValueId {
        self.add("std.not", vec![operand], Type::Bool, BTreeMap::new())
    }

    fn is_null(&mut self, operand: ValueId, negated: bool) -> ValueId {
        let mut attrs = BTreeMap::new();
        Self::bool_attr(&mut attrs, "negated", negated);
        self.add("std.is_null", vec![operand], Type::Bool, attrs)
    }

    fn is_truth(&mut self, operand: ValueId, negated: bool, value: Option<bool>) -> ValueId {
        let mut attrs = BTreeMap::new();
        let name = "__is_truth";
        Self::int_attr(&mut attrs, "name_len", 1);
        Self::str_attr(&mut attrs, "name.0.value", name);
        Self::str_attr(&mut attrs, "name", name);
        Self::str_attr(&mut attrs, "args_style", "list");
        Self::int_attr(&mut attrs, "args_len", 1);
        Self::str_attr(&mut attrs, "args.0.kind", "expr");
        Self::bool_attr(&mut attrs, "negated", negated);
        Self::str_attr(
            &mut attrs,
            "truth",
            match value {
                Some(true) => "true",
                Some(false) => "false",
                None => "unknown",
            },
        );
        self.add(
            "std.function",
            vec![operand],
            Type::Bool,
            attrs,
        )
    }

    fn between(&mut self, input: ValueId, low: ValueId, high: ValueId, negated: bool) -> ValueId {
        let mut attrs = BTreeMap::new();
        Self::bool_attr(&mut attrs, "negated", negated);
        self.add("std.between", vec![input, low, high], Type::Bool, attrs)
    }

    fn in_list(&mut self, input: ValueId, items: Vec<ValueId>, negated: bool) -> ValueId {
        let mut attrs = BTreeMap::new();
        Self::bool_attr(&mut attrs, "negated", negated);
        let mut operands = Vec::with_capacity(items.len() + 1);
        operands.push(input);
        operands.extend(items);
        self.add("std.in_list", operands, Type::Bool, attrs)
    }

    fn like(
        &mut self,
        input: ValueId,
        pattern: ValueId,
        negated: bool,
        escape: Option<char>,
        case_insensitive: bool,
    ) -> ValueId {
        let mut attrs = BTreeMap::new();
        Self::bool_attr(&mut attrs, "negated", negated);
        Self::bool_attr(&mut attrs, "any", false);
        if let Some(escape) = escape {
            Self::str_attr(&mut attrs, "escape", escape.to_string());
        }
        if case_insensitive {
            Self::bool_attr(&mut attrs, "case_insensitive", true);
        }
        self.add("std.like", vec![input, pattern], Type::Bool, attrs)
    }

    fn function(
        &mut self,
        name: &str,
        args: Vec<ValueId>,
        distinct: bool,
        star: bool,
    ) -> ValueId {
        let mut attrs = BTreeMap::new();
        Self::int_attr(&mut attrs, "name_len", 1);
        Self::str_attr(&mut attrs, "name.0.value", name);
        Self::str_attr(&mut attrs, "name", name);
        Self::str_attr(&mut attrs, "args_style", "list");
        if distinct {
            Self::str_attr(&mut attrs, "duplicate_treatment", "distinct");
        }
        if star {
            Self::int_attr(&mut attrs, "args_len", 1);
            Self::str_attr(&mut attrs, "args.0.kind", "wildcard");
            self.add(
                "std.function",
                Vec::new(),
                Type::Other("expr".to_string()),
                attrs,
            )
        } else {
            Self::int_attr(&mut attrs, "args_len", args.len() as i64);
            for index in 0..args.len() {
                Self::str_attr(&mut attrs, &format!("args.{index}.kind"), "expr");
            }
            self.add(
                "std.function",
                args,
                Type::Other("expr".to_string()),
                attrs,
            )
        }
    }

    fn cast(&mut self, operand: ValueId, target_type: &str) -> ValueId {
        let target = target_type.to_ascii_uppercase();
        let mut attrs = BTreeMap::new();
        Self::str_attr(&mut attrs, "kind", "cast");
        Self::str_attr(&mut attrs, "target_type", target.as_str());
        Self::str_attr(&mut attrs, "data_type", target.as_str());
        self.add(
            "std.cast",
            vec![operand],
            Type::Other("expr".to_string()),
            attrs,
        )
    }

    fn case(
        &mut self,
        operand: Option<ValueId>,
        whens: Vec<(ValueId, ValueId)>,
        else_expr: Option<ValueId>,
    ) -> ValueId {
        let mut operands = Vec::new();
        let has_operand = operand.is_some();
        if let Some(operand) = operand {
            operands.push(operand);
        }
        let when_count = whens.len();
        for (when, then) in whens {
            operands.push(when);
            operands.push(then);
        }
        let has_else = else_expr.is_some();
        if let Some(else_expr) = else_expr {
            operands.push(else_expr);
        }
        let mut attrs = BTreeMap::new();
        Self::bool_attr(&mut attrs, "operand", has_operand);
        Self::int_attr(&mut attrs, "when_count", when_count as i64);
        Self::bool_attr(&mut attrs, "has_else", has_else);
        self.add(
            "std.case",
            operands,
            Type::Other("expr".to_string()),
            attrs,
        )
    }

    fn finish(mut self) -> Result<Module, ParseError> {
        let _ = self.dialect;
        let root = match self.last_root {
            Some(root) => root,
            None => {
                let mut attrs = BTreeMap::new();
                Self::str_attr(&mut attrs, "kind", "null");
                Self::str_attr(&mut attrs, "value", "");
                let (_op, results) = self.module.add_op(
                    self.block,
                    "std.literal",
                    Vec::new(),
                    vec![Type::Other("expr".to_string())],
                    attrs,
                    Vec::new(),
                );
                results[0]
            }
        };
        let result_ty = self.module.value_type(root).clone();
        self.module.functions[0].result = result_ty;
        let (_op, _) = self.module.add_op(
            self.block,
            "std.return",
            vec![root],
            Vec::new(),
            BTreeMap::new(),
            Vec::new(),
        );
        if let Err(errors) = dendro_ir::verify(&self.module) {
            let messages: Vec<String> = errors.into_iter().map(|e| e.message).collect();
            return Err(ParseError::unsupported(
                Span::START,
                format!("internal statement IR does not verify: {}", messages.join("; ")),
            ));
        }
        Ok(self.module)
    }

    fn lower_expr(&mut self, expr: raw::Expr) -> Result<ValueId, ParseError> {
        Ok(match expr {
            raw::Expr::Null => self.literal("null", ""),
            raw::Expr::Bool(v) => self.bool_literal(v),
            raw::Expr::Int(v) => self.literal("int", v.to_string()),
            raw::Expr::Float(v) => self.literal("float", format!("{v}")),
            raw::Expr::Str(v) => self.literal("text", v),
            raw::Expr::Bytes(v) => self.literal("bytes", encode_hex(&v)),
            raw::Expr::Default => self.literal("default", ""),
            raw::Expr::Position(n) => self.literal("position", n.to_string()),
            raw::Expr::Param(i) => self.literal("param", i.to_string()),
            raw::Expr::Column { table, name } => {
                let mut parts = Vec::new();
                if let Some(table) = table {
                    parts.push(table);
                }
                parts.push(name);
                self.column(&parts)
            }
            raw::Expr::Unary { op, expr } => {
                let operand = self.lower_expr(*expr)?;
                match op {
                    raw::UnaryOp::Neg => self.unary("-", operand),
                    raw::UnaryOp::Pos => self.unary("+", operand),
                    raw::UnaryOp::Not => self.not(operand),
                }
            }
            raw::Expr::Binary { op, left, right } => {
                let l = self.lower_expr(*left)?;
                let r = self.lower_expr(*right)?;
                match op {
                    raw::BinOp::Add => self.arith("+", l, r),
                    raw::BinOp::Sub => self.arith("-", l, r),
                    raw::BinOp::Mul => self.arith("*", l, r),
                    raw::BinOp::Div => self.arith("/", l, r),
                    raw::BinOp::Mod => self.arith("%", l, r),
                    raw::BinOp::Concat => self.concat(l, r),
                    raw::BinOp::Eq => self.compare("=", l, r),
                    raw::BinOp::Ne => self.compare("<>", l, r),
                    raw::BinOp::Lt => self.compare("<", l, r),
                    raw::BinOp::Le => self.compare("<=", l, r),
                    raw::BinOp::Gt => self.compare(">", l, r),
                    raw::BinOp::Ge => self.compare(">=", l, r),
                    raw::BinOp::NullSafeEq => self.compare("IS NOT DISTINCT FROM", l, r),
                    raw::BinOp::And => self.logic("AND", l, r),
                    raw::BinOp::Or => self.logic("OR", l, r),
                }
            }
            raw::Expr::IsNull { expr, negated } => {
                let operand = self.lower_expr(*expr)?;
                self.is_null(operand, negated)
            }
            raw::Expr::IsTruth {
                expr,
                negated,
                value,
            } => {
                let operand = self.lower_expr(*expr)?;
                self.is_truth(operand, negated, value)
            }
            raw::Expr::Between {
                expr,
                low,
                high,
                negated,
            } => {
                let e = self.lower_expr(*expr)?;
                let l = self.lower_expr(*low)?;
                let h = self.lower_expr(*high)?;
                self.between(e, l, h, negated)
            }
            raw::Expr::InList {
                expr,
                items,
                negated,
            } => {
                let e = self.lower_expr(*expr)?;
                let mut list = Vec::with_capacity(items.len());
                for item in items {
                    list.push(self.lower_expr(item)?);
                }
                self.in_list(e, list, negated)
            }
            raw::Expr::Like {
                expr,
                pattern,
                negated,
                escape,
                case_insensitive,
            } => {
                let e = self.lower_expr(*expr)?;
                let p = self.lower_expr(*pattern)?;
                self.like(e, p, negated, escape, case_insensitive)
            }
            raw::Expr::Func {
                name,
                args,
                distinct,
                star,
            } => {
                let mut lowered = Vec::with_capacity(args.len());
                for arg in args {
                    lowered.push(self.lower_expr(arg)?);
                }
                self.function(&name, lowered, distinct, star)
            }
            raw::Expr::Cast { expr, ty } => {
                let operand = self.lower_expr(*expr)?;
                self.cast(operand, value_type_name(ty))
            }
            raw::Expr::Case {
                operand,
                whens,
                else_expr,
            } => {
                let operand = match operand {
                    None => None,
                    Some(operand) => Some(self.lower_expr(*operand)?),
                };
                let mut lowered_whens = Vec::with_capacity(whens.len());
                for (when, then) in whens {
                    lowered_whens.push((self.lower_expr(when)?, self.lower_expr(then)?));
                }
                let else_expr = match else_expr {
                    None => None,
                    Some(else_expr) => Some(self.lower_expr(*else_expr)?),
                };
                self.case(operand, lowered_whens, else_expr)
            }
        })
    }

    fn lower_select_items(&mut self, items: Vec<raw::SelectItem>) -> Result<Vec<SelectItem>, ParseError> {
        let mut out = Vec::with_capacity(items.len());
        for item in items {
            out.push(match item {
                raw::SelectItem::Wildcard { table } => SelectItem::Wildcard { table },
                raw::SelectItem::Expr { expr, alias } => SelectItem::Expr {
                    expr: self.lower_expr(expr)?,
                    alias,
                },
            });
        }
        Ok(out)
    }

    fn lower_table_ref(&mut self, table_ref: raw::TableRef) -> Result<TableRef, ParseError> {
        Ok(match table_ref {
            raw::TableRef::Table { name, alias } => TableRef::Table { name, alias },
            raw::TableRef::Join {
                left,
                right,
                kind,
                on,
            } => TableRef::Join {
                left: Box::new(self.lower_table_ref(*left)?),
                right: Box::new(self.lower_table_ref(*right)?),
                kind: map_join_kind(kind),
                on: match on {
                    None => None,
                    Some(on) => Some(self.lower_expr(on)?),
                },
            },
        })
    }

    fn lower_query(&mut self, query: raw::Query) -> Result<Query, ParseError> {
        let items = self.lower_select_items(query.items)?;
        let from = match query.from {
            None => None,
            Some(table_ref) => Some(self.lower_table_ref(table_ref)?),
        };
        let filter = match query.filter {
            None => None,
            Some(expr) => Some(self.lower_expr(expr)?),
        };
        let mut group_by = Vec::with_capacity(query.group_by.len());
        for expr in query.group_by {
            group_by.push(self.lower_expr(expr)?);
        }
        let having = match query.having {
            None => None,
            Some(expr) => Some(self.lower_expr(expr)?),
        };
        let mut order_by = Vec::with_capacity(query.order_by.len());
        for item in query.order_by {
            order_by.push(OrderItem {
                expr: self.lower_expr(item.expr)?,
                desc: item.desc,
                nulls_first: item.nulls_first,
            });
        }
        let limit = match query.limit {
            None => None,
            Some(expr) => Some(self.lower_expr(expr)?),
        };
        let offset = match query.offset {
            None => None,
            Some(expr) => Some(self.lower_expr(expr)?),
        };
        Ok(Query {
            distinct: query.distinct,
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

    fn lower_stmt(&mut self, stmt: raw::Stmt) -> Result<Stmt, ParseError> {
        Ok(match stmt {
            raw::Stmt::Query(query) => Stmt::Query(self.lower_query(query)?),
            raw::Stmt::Insert(insert) => {
                let mut rows = Vec::with_capacity(insert.rows.len());
                for row in insert.rows {
                    let mut converted = Vec::with_capacity(row.len());
                    for expr in row {
                        converted.push(self.lower_expr(expr)?);
                    }
                    rows.push(converted);
                }
                let source = match insert.source {
                    None => None,
                    Some(query) => Some(Box::new(self.lower_query(*query)?)),
                };
                let returning = self.lower_select_items(insert.returning)?;
                Stmt::Insert(Insert {
                    table: insert.table,
                    columns: insert.columns,
                    rows,
                    source,
                    default_values: insert.default_values,
                    returning,
                })
            }
            raw::Stmt::Update(update) => {
                let mut assignments = Vec::with_capacity(update.assignments.len());
                for (name, expr) in update.assignments {
                    assignments.push((name, self.lower_expr(expr)?));
                }
                let filter = match update.filter {
                    None => None,
                    Some(expr) => Some(self.lower_expr(expr)?),
                };
                let returning = self.lower_select_items(update.returning)?;
                Stmt::Update(Update {
                    table: update.table,
                    alias: update.alias,
                    assignments,
                    filter,
                    returning,
                })
            }
            raw::Stmt::Delete(delete) => {
                let filter = match delete.filter {
                    None => None,
                    Some(expr) => Some(self.lower_expr(expr)?),
                };
                let returning = self.lower_select_items(delete.returning)?;
                Stmt::Delete(Delete {
                    table: delete.table,
                    alias: delete.alias,
                    filter,
                    returning,
                })
            }
            raw::Stmt::CreateTable(create) => {
                let mut columns = Vec::with_capacity(create.columns.len());
                for column in create.columns {
                    let default = match column.default {
                        None => None,
                        Some(expr) => Some(self.lower_expr(expr)?),
                    };
                    columns.push(ColumnDef {
                        name: column.name,
                        ty: value_type_to_ir(column.ty),
                        nullable: column.nullable,
                        default,
                        auto_increment: column.auto_increment,
                    });
                }
                Stmt::CreateTable(CreateTable {
                    name: create.name,
                    if_not_exists: create.if_not_exists,
                    columns,
                    primary_key: create.primary_key,
                    unique_keys: create.unique_keys,
                })
            }
            raw::Stmt::DropTable { if_exists, names } => Stmt::DropTable { if_exists, names },
            raw::Stmt::Truncate { names } => Stmt::Truncate { names },
            raw::Stmt::Begin => Stmt::Begin,
            raw::Stmt::Commit => Stmt::Commit,
            raw::Stmt::Rollback => Stmt::Rollback,
            raw::Stmt::Set { name, value } => Stmt::Set {
                name,
                value: match value {
                    None => None,
                    Some(expr) => Some(self.lower_expr(expr)?),
                },
            },
            raw::Stmt::Show { name } => Stmt::Show { name },
        })
    }
}

fn map_join_kind(kind: raw::JoinKind) -> JoinKind {
    match kind {
        raw::JoinKind::Inner => JoinKind::Inner,
        raw::JoinKind::Left => JoinKind::Left,
        raw::JoinKind::Right => JoinKind::Right,
        raw::JoinKind::Full => JoinKind::Full,
        raw::JoinKind::Cross => JoinKind::Cross,
    }
}

fn value_type_to_ir(ty: raw::ValueType) -> Type {
    match ty {
        raw::ValueType::Bool => Type::Bool,
        raw::ValueType::Int32 => Type::I32,
        raw::ValueType::Int64 => Type::I64,
        raw::ValueType::Float64 => Type::Other("float8".to_string()),
        raw::ValueType::Text => Type::Text,
        raw::ValueType::Bytes => Type::Other("bytea".to_string()),
        raw::ValueType::Date => Type::Other("date".to_string()),
        raw::ValueType::Timestamp => Type::Other("timestamp".to_string()),
    }
}

fn value_type_name(ty: raw::ValueType) -> &'static str {
    match ty {
        raw::ValueType::Bool => "BOOLEAN",
        raw::ValueType::Int32 => "INTEGER",
        raw::ValueType::Int64 => "BIGINT",
        raw::ValueType::Float64 => "DOUBLE PRECISION",
        raw::ValueType::Text => "TEXT",
        raw::ValueType::Bytes => "BYTEA",
        raw::ValueType::Date => "DATE",
        raw::ValueType::Timestamp => "TIMESTAMP",
    }
}

fn encode_hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        use std::fmt::Write as _;
        let _ = write!(out, "{byte:02x}");
    }
    out
}

fn convert_script(raw: raw::Script, dialect: Dialect) -> Result<Script, ParseError> {
    let mut builder = IrBuilder::new(dialect);
    let mut statements = Vec::with_capacity(raw.statements.len());
    for stmt in raw.statements {
        statements.push(builder.lower_stmt(stmt)?);
    }
    let module = builder.finish()?;
    Ok(Script {
        dialect,
        module,
        statements,
        params: raw.params,
    })
}
