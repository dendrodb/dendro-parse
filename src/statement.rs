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

mod duckdb_tree;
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
    /// Nested query bodies referenced by expression IR subquery nodes.
    pub subqueries: Vec<Query>,
}

impl Default for Script {
    fn default() -> Self {
        Self {
            dialect: Dialect::Pg,
            module: Module::new(),
            statements: Vec::new(),
            params: 0,
            subqueries: Vec::new(),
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
    Command(CommandStatement),
}

/// Structured envelope for DuckDB DDL/utility statements that are not query
/// plans (CREATE MACRO/TYPE/SEQUENCE/VIEW/INDEX/..., ALTER, DROP, ATTACH,
/// DETACH, COPY, EXPORT/IMPORT, LOAD/INSTALL, USE, MERGE, SHOW/DESCRIBE/
/// EXPLAIN/SUMMARIZE, SET/RESET, PRAGMA/CALL, etc.).
///
/// Statement parts preserve structure without storing raw SQL: keywords,
/// identifiers, literals and operators remain ordered parts and every nested
/// expression/query is lowered to IR (`Expr`/`Query`).
#[derive(Clone, Debug, PartialEq)]
pub struct CommandStatement {
    pub kind: String,
    pub parts: Vec<CommandPart>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum CommandPart {
    Keyword(String),
    Identifier(String),
    Literal(String),
    Operator(String),
    Expression(Expr),
    Query(Box<Query>),
}

#[derive(Clone, Debug, PartialEq)]
pub struct OnConflictClause {
    pub target: Vec<String>,
    pub action: OnConflictAction,
    pub assignments: Vec<(String, Expr)>,
    pub where_expr: Option<Expr>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OnConflictAction {
    Nothing,
    Update,
}

#[derive(Clone, Debug, PartialEq)]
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
    pub by_name: bool,
    pub or_replace: bool,
    pub or_ignore: bool,
    pub on_conflict: Option<OnConflictClause>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Update {
    pub table: String,
    pub alias: Option<String>,
    pub assignments: Vec<(String, Expr)>,
    pub tuple_assignments: Vec<(Vec<String>, Expr)>,
    pub from: Option<TableRef>,
    pub filter: Option<Expr>,
    pub returning: Vec<SelectItem>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Delete {
    pub table: String,
    pub alias: Option<String>,
    pub using: Vec<TableRef>,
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
    if dialect == Dialect::Duckdb {
        // DuckDB is a SQLite superset: first use the complete SQLite-compatible
        // frontend, then fall back to the DuckDB PEG tree for DuckDB syntax
        // extensions (EXCLUDE/PIVOT/QUALIFY/...).
        return match raw_sqlite::parse(sql) {
            Ok(raw) => convert_script(raw, dialect),
            Err(sqlite_err) => duckdb_tree::parse_script(sql).or_else(|tree_err| {
                if matches!(tree_err, ParseError::Unsupported { .. }) {
                    Err(tree_err)
                } else if matches!(sqlite_err, ParseError::Unsupported { .. }) {
                    Err(sqlite_err)
                } else {
                    Err(tree_err)
                }
            }),
        };
    }
    let raw = match dialect {
        Dialect::Pg => raw::parse_pg(sql)?,
        Dialect::Mysql => raw::parse_my(sql)?,
        Dialect::Sqlite => raw_sqlite::parse(sql)?,
        Dialect::Duckdb => unreachable!(),
    };
    convert_script(raw, dialect)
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
    subqueries: Vec<Query>,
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
            subqueries: Vec::new(),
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

    fn cast(&mut self, operand: ValueId, target_type: &str, try_cast: bool) -> ValueId {
        let target = target_type.to_ascii_uppercase();
        let mut attrs = BTreeMap::new();
        Self::str_attr(&mut attrs, "kind", if try_cast { "try_cast" } else { "cast" });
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

    fn lower_order_item(&mut self, item: raw::OrderItem) -> Result<OrderItem, ParseError> {
        Ok(OrderItem {
            expr: self.lower_expr(item.expr)?,
            desc: item.desc,
            nulls_first: item.nulls_first,
        })
    }

    fn lower_window_def(&mut self, def: raw::WindowDef) -> Result<WindowDef, ParseError> {
        let mut partition_by = Vec::with_capacity(def.partition_by.len());
        for expr in def.partition_by {
            partition_by.push(self.lower_expr(expr)?);
        }
        let mut order_by = Vec::with_capacity(def.order_by.len());
        for item in def.order_by {
            order_by.push(self.lower_order_item(item)?);
        }
        let frame = match def.frame {
            None => None,
            Some(frame) => Some(WindowFrame {
                mode: match frame.mode {
                    raw::WindowFrameMode::Rows => WindowFrameMode::Rows,
                    raw::WindowFrameMode::Range => WindowFrameMode::Range,
                    raw::WindowFrameMode::Groups => WindowFrameMode::Groups,
                },
                start: self.lower_frame_bound(frame.start)?,
                end: match frame.end {
                    None => None,
                    Some(bound) => Some(self.lower_frame_bound(bound)?),
                },
                exclude: frame.exclude.map(|exclude| match exclude {
                    raw::WindowFrameExclude::NoOthers => WindowFrameExclude::NoOthers,
                    raw::WindowFrameExclude::CurrentRow => WindowFrameExclude::CurrentRow,
                    raw::WindowFrameExclude::Group => WindowFrameExclude::Group,
                    raw::WindowFrameExclude::Ties => WindowFrameExclude::Ties,
                }),
            }),
        };
        Ok(WindowDef {
            name: def.name,
            ref_name: def.ref_name,
            partition_by,
            order_by,
            frame,
        })
    }

    fn lower_frame_bound(&mut self, bound: raw::FrameBound) -> Result<FrameBound, ParseError> {
        Ok(match bound {
            raw::FrameBound::UnboundedPreceding => FrameBound::UnboundedPreceding,
            raw::FrameBound::Preceding(expr) => FrameBound::Preceding(match expr {
                None => None,
                Some(expr) => Some(Box::new(self.lower_expr(*expr)?)),
            }),
            raw::FrameBound::CurrentRow => FrameBound::CurrentRow,
            raw::FrameBound::Following(expr) => FrameBound::Following(match expr {
                None => None,
                Some(expr) => Some(Box::new(self.lower_expr(*expr)?)),
            }),
            raw::FrameBound::UnboundedFollowing => FrameBound::UnboundedFollowing,
        })
    }

    fn window_function(
        &mut self,
        name: &str,
        args: Vec<ValueId>,
        distinct: bool,
        star: bool,
        filter: Option<ValueId>,
        within_group: Vec<OrderItem>,
        ignore_nulls: bool,
        window: WindowDef,
    ) -> ValueId {
        let mut attrs = BTreeMap::new();
        Self::int_attr(&mut attrs, "name_len", 1);
        Self::str_attr(&mut attrs, "name.0.value", name);
        Self::str_attr(&mut attrs, "name", name);
        Self::str_attr(&mut attrs, "args_style", "list");
        if distinct {
            Self::str_attr(&mut attrs, "duplicate_treatment", "distinct");
        }
        let mut operands = args;
        let args_len = operands.len();
        if star {
            Self::str_attr(&mut attrs, "args.0.kind", "wildcard");
        } else {
            for index in 0..args_len {
                Self::str_attr(&mut attrs, &format!("args.{index}.kind"), "expr");
            }
        }
        // Keep the function argument count separate from window/filter operands.
        Self::int_attr(&mut attrs, "args_len", if star { 1 } else { args_len as i64 });
        if let Some(filter) = filter {
            Self::int_attr(&mut attrs, "filter_index", operands.len() as i64);
            operands.push(filter);
        }
        if !within_group.is_empty() {
            let start = operands.len();
            for item in &within_group {
                operands.push(item.expr);
            }
            Self::int_attr(&mut attrs, "within_group_start", start as i64);
            Self::int_attr(&mut attrs, "within_group_len", within_group.len() as i64);
            for (index, item) in within_group.iter().enumerate() {
                Self::bool_attr(&mut attrs, &format!("within_group.{index}.desc"), item.desc);
                Self::str_attr(
                    &mut attrs,
                    &format!("within_group.{index}.nulls"),
                    match item.nulls_first {
                        Some(true) => "first",
                        Some(false) => "last",
                        None => "default",
                    },
                );
            }
        }
        Self::bool_attr(&mut attrs, "ignore_nulls", ignore_nulls);
        if let Some(ref_name) = &window.ref_name {
            Self::str_attr(&mut attrs, "over_name", ref_name.as_str());
        } else {
            Self::str_attr(&mut attrs, "over_name", window.name.as_str());
        }
        if !window.partition_by.is_empty() {
            let start = operands.len();
            for expr in &window.partition_by {
                operands.push(*expr);
            }
            Self::int_attr(&mut attrs, "over_partition_start", start as i64);
            Self::int_attr(&mut attrs, "over_partition_len", window.partition_by.len() as i64);
        }
        if !window.order_by.is_empty() {
            let start = operands.len();
            for item in &window.order_by {
                operands.push(item.expr);
            }
            Self::int_attr(&mut attrs, "over_order_start", start as i64);
            Self::int_attr(&mut attrs, "over_order_len", window.order_by.len() as i64);
            for (index, item) in window.order_by.iter().enumerate() {
                Self::bool_attr(&mut attrs, &format!("over_order.{index}.desc"), item.desc);
                Self::str_attr(
                    &mut attrs,
                    &format!("over_order.{index}.nulls"),
                    match item.nulls_first {
                        Some(true) => "first",
                        Some(false) => "last",
                        None => "default",
                    },
                );
            }
        }
        if let Some(frame) = &window.frame {
            Self::str_attr(
                &mut attrs,
                "over_frame_mode",
                match frame.mode {
                    WindowFrameMode::Rows => "rows",
                    WindowFrameMode::Range => "range",
                    WindowFrameMode::Groups => "groups",
                },
            );
            self.encode_frame_bound(&mut operands, &mut attrs, "start", &frame.start);
            if let Some(end) = &frame.end {
                self.encode_frame_bound(&mut operands, &mut attrs, "end", end);
            }
            Self::str_attr(
                &mut attrs,
                "over_frame_exclude",
                match frame.exclude.unwrap_or(WindowFrameExclude::NoOthers) {
                    WindowFrameExclude::NoOthers => "no_others",
                    WindowFrameExclude::CurrentRow => "current_row",
                    WindowFrameExclude::Group => "group",
                    WindowFrameExclude::Ties => "ties",
                },
            );
        }
        self.add(
            "std.function",
            operands,
            Type::Other("expr".to_string()),
            attrs,
        )
    }

    fn encode_frame_bound(
        &mut self,
        operands: &mut Vec<ValueId>,
        attrs: &mut BTreeMap<String, Attr>,
        prefix: &str,
        bound: &FrameBound,
    ) {
        let kind = match bound {
            FrameBound::UnboundedPreceding => "unbounded_preceding",
            FrameBound::Preceding(_) => "preceding",
            FrameBound::CurrentRow => "current_row",
            FrameBound::Following(_) => "following",
            FrameBound::UnboundedFollowing => "unbounded_following",
        };
        Self::str_attr(attrs, &format!("over_frame_{prefix}_kind"), kind);
        let expr = match bound {
            FrameBound::Preceding(Some(expr)) | FrameBound::Following(Some(expr)) => {
                Some(**expr)
            }
            _ => None,
        };
        if let Some(expr) = expr {
            Self::int_attr(
                attrs,
                &format!("over_frame_{prefix}_expr_index"),
                operands.len() as i64,
            );
            operands.push(expr);
        }
    }

    pub(super) fn parse_std_expr_text(&mut self, text: &str) -> Result<ValueId, ParseError> {
        let raw_expr = raw_sqlite::parse_expression_text(text)?;
        self.lower_expr(raw_expr)
    }

    fn array_literal(&mut self, items: Vec<ValueId>) -> ValueId {
        self.add(
            "std.array_literal",
            items,
            Type::Other("expr".to_string()),
            BTreeMap::new(),
        )
    }

    fn subquery(
        &mut self,
        kind: raw::SubqueryKind,
        query: raw::Query,
        lhs: Option<ValueId>,
        compare_op: Option<String>,
        negated: bool,
    ) -> Result<ValueId, ParseError> {
        let lowered_query = self.lower_query(query)?;
        Ok(self.subquery_public(kind, lowered_query, lhs, compare_op, negated))
    }

    fn subquery_public(
        &mut self,
        kind: raw::SubqueryKind,
        lowered_query: Query,
        lhs: Option<ValueId>,
        compare_op: Option<String>,
        negated: bool,
    ) -> ValueId {
        let subquery_id = self.subqueries.len() as i64;
        self.subqueries.push(lowered_query);
        let name = match kind {
            raw::SubqueryKind::Scalar => "__scalar_subquery",
            raw::SubqueryKind::Exists => "__exists_subquery",
            raw::SubqueryKind::In => "__in_subquery",
            raw::SubqueryKind::Quantified => "__quantified_subquery",
        };
        let mut attrs = BTreeMap::new();
        Self::int_attr(&mut attrs, "name_len", 1);
        Self::str_attr(&mut attrs, "name.0.value", name);
        Self::str_attr(&mut attrs, "name", name);
        Self::str_attr(&mut attrs, "args_style", "list");
        Self::int_attr(&mut attrs, "subquery_id", subquery_id);
        Self::bool_attr(&mut attrs, "negated", negated);
        if let Some(op) = &compare_op {
            Self::str_attr(&mut attrs, "compare_op", op.as_str());
        }
        let mut operands = Vec::new();
        if let Some(lhs) = lhs {
            operands.push(lhs);
            Self::int_attr(&mut attrs, "args_len", 1);
            Self::str_attr(&mut attrs, "args.0.kind", "expr");
        } else {
            Self::int_attr(&mut attrs, "args_len", 0);
        }
        let ty = if matches!(kind, raw::SubqueryKind::Scalar) {
            Type::Other("expr".to_string())
        } else {
            Type::Bool
        };
        self.add("std.function", operands, ty, attrs)
    }

    fn finish(mut self) -> Result<(Module, Vec<Query>), ParseError> {
        let subqueries = std::mem::take(&mut self.subqueries);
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
        Ok((self.module, subqueries))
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
            raw::Expr::WindowFunc {
                name,
                args,
                distinct,
                star,
                filter,
                within_group,
                ignore_nulls,
                window,
            } => {
                let mut lowered_args = Vec::with_capacity(args.len());
                for arg in args {
                    lowered_args.push(self.lower_expr(arg)?);
                }
                let filter = match filter {
                    None => None,
                    Some(filter) => Some(self.lower_expr(*filter)?),
                };
                let mut lowered_within = Vec::with_capacity(within_group.len());
                for item in within_group {
                    lowered_within.push(self.lower_order_item(item)?);
                }
                let window = self.lower_window_def(window)?;
                self.window_function(
                    &name,
                    lowered_args,
                    distinct,
                    star,
                    filter,
                    lowered_within,
                    ignore_nulls,
                    window,
                )
            }
            raw::Expr::Subquery {
                kind,
                query,
                lhs,
                compare_op,
                negated,
            } => {
                let lhs = match lhs {
                    None => None,
                    Some(lhs) => Some(self.lower_expr(*lhs)?),
                };
                self.subquery(kind, *query, lhs, compare_op, negated)?
            }
            raw::Expr::Cast { expr, ty, try_ } => {
                let operand = self.lower_expr(*expr)?;
                self.cast(operand, value_type_name(ty), try_)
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
                raw::SelectItem::Wildcard {
                    table,
                    exclude,
                    replace,
                    rename,
                } => {
                    let mut lowered_replace = Vec::with_capacity(replace.len());
                    for (expr, name) in replace {
                        lowered_replace.push((self.lower_expr(expr)?, name));
                    }
                    SelectItem::Wildcard {
                        table,
                        exclude,
                        replace: lowered_replace,
                        rename,
                    }
                }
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
                using,
            } => TableRef::Join {
                left: Box::new(self.lower_table_ref(*left)?),
                right: Box::new(self.lower_table_ref(*right)?),
                kind: map_join_kind(kind),
                on: match on {
                    None => None,
                    Some(on) => Some(self.lower_expr(on)?),
                },
                using,
            },
            raw::TableRef::Subquery {
                query,
                alias,
                column_aliases,
                lateral,
            } => TableRef::Subquery {
                query: Box::new(self.lower_query(*query)?),
                alias,
                column_aliases,
                lateral,
            },
            raw::TableRef::TableFunction {
                name,
                args,
                alias,
                column_aliases,
            } => {
                let mut lowered = Vec::with_capacity(args.len());
                for arg in args {
                    lowered.push(self.lower_expr(arg)?);
                }
                TableRef::TableFunction {
                    name,
                    args: lowered,
                    alias,
                    column_aliases,
                }
            }
            raw::TableRef::Values {
                rows,
                alias,
                column_aliases,
            } => {
                let mut lowered_rows = Vec::with_capacity(rows.len());
                for row in rows {
                    let mut converted = Vec::with_capacity(row.len());
                    for expr in row {
                        converted.push(self.lower_expr(expr)?);
                    }
                    lowered_rows.push(converted);
                }
                TableRef::Values {
                    rows: lowered_rows,
                    alias,
                    column_aliases,
                }
            }
            raw::TableRef::Pivot {
                source,
                clause,
                alias,
            } => {
                let source = Box::new(self.lower_table_ref(*source)?);
                let aggregates = self.lower_select_items(clause.aggregates)?;
                let mut for_columns = Vec::with_capacity(clause.for_columns.len());
                for expr in clause.for_columns {
                    for_columns.push(self.lower_expr(expr)?);
                }
                let mut in_values = Vec::with_capacity(clause.in_values.len());
                for row in clause.in_values {
                    let mut converted = Vec::with_capacity(row.len());
                    for expr in row {
                        converted.push(self.lower_expr(expr)?);
                    }
                    in_values.push(converted);
                }
                let mut group_by = Vec::with_capacity(clause.group_by.len());
                for expr in clause.group_by {
                    group_by.push(self.lower_expr(expr)?);
                }
                TableRef::Pivot {
                    source,
                    clause: PivotClause {
                        aggregates,
                        for_columns,
                        in_values,
                        group_by,
                    },
                    alias,
                }
            }
            raw::TableRef::Unpivot {
                source,
                clause,
                alias,
            } => {
                let source = Box::new(self.lower_table_ref(*source)?);
                let mut for_columns = Vec::with_capacity(clause.for_columns.len());
                for expr in clause.for_columns {
                    for_columns.push(self.lower_expr(expr)?);
                }
                TableRef::Unpivot {
                    source,
                    clause: UnpivotClause {
                        include_nulls: clause.include_nulls,
                        value_columns: clause.value_columns,
                        name_columns: clause.name_columns,
                        for_columns,
                    },
                    alias,
                }
            }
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
        let mut window_defs = Vec::with_capacity(query.window_defs.len());
        for def in query.window_defs {
            window_defs.push(self.lower_window_def(def)?);
        }
        let qualify = match query.qualify {
            None => None,
            Some(expr) => Some(self.lower_expr(expr)?),
        };
        let mut order_by = Vec::with_capacity(query.order_by.len());
        for item in query.order_by {
            order_by.push(self.lower_order_item(item)?);
        }
        let limit = match query.limit {
            None => None,
            Some(expr) => Some(self.lower_expr(expr)?),
        };
        let offset = match query.offset {
            None => None,
            Some(expr) => Some(self.lower_expr(expr)?),
        };
        let mut distinct_on = Vec::with_capacity(query.distinct_on.len());
        for expr in query.distinct_on {
            distinct_on.push(self.lower_expr(expr)?);
        }
        let mut with = Vec::with_capacity(query.with.len());
        for cte in query.with {
            with.push(Cte {
                name: cte.name,
                columns: cte.columns,
                query: Box::new(self.lower_query(*cte.query)?),
                materialized: cte.materialized,
            });
        }
        let mut set_ops = Vec::with_capacity(query.set_ops.len());
        for branch in query.set_ops {
            set_ops.push(SetOpBranch {
                kind: match branch.kind {
                    raw::SetOpKind::Union => SetOpKind::Union,
                    raw::SetOpKind::Intersect => SetOpKind::Intersect,
                    raw::SetOpKind::Except => SetOpKind::Except,
                },
                all: branch.all,
                by_name: branch.by_name,
                query: Box::new(self.lower_query(*branch.query)?),
            });
        }
        let values = match query.values {
            None => None,
            Some(rows) => {
                let mut lowered_rows = Vec::with_capacity(rows.len());
                for row in rows {
                    let mut converted = Vec::with_capacity(row.len());
                    for expr in row {
                        converted.push(self.lower_expr(expr)?);
                    }
                    lowered_rows.push(converted);
                }
                Some(lowered_rows)
            }
        };
        Ok(Query {
            distinct: query.distinct,
            distinct_on,
            items,
            from,
            filter,
            group_by,
            group_by_all: query.group_by_all,
            having,
            window_defs,
            qualify,
            order_by,
            order_by_all: query.order_by_all,
            limit,
            offset,
            limit_percent: query.limit_percent,
            fetch_with_ties: query.fetch_with_ties,
            with,
            recursive: query.recursive,
            set_ops,
            values,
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
                    by_name: false,
                    or_replace: false,
                    or_ignore: false,
                    on_conflict: None,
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
                    tuple_assignments: Vec::new(),
                    from: None,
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
                    using: Vec::new(),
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
            raw::Stmt::Command(_) => unreachable!("raw frontends never emit commands"),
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
        raw::JoinKind::Semi => JoinKind::Semi,
        raw::JoinKind::Anti => JoinKind::Anti,
        raw::JoinKind::Asof => JoinKind::Asof,
        raw::JoinKind::Positional => JoinKind::Positional,
        raw::JoinKind::Natural => JoinKind::Natural,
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
    let (module, subqueries) = builder.finish()?;
    Ok(Script {
        dialect,
        module,
        statements,
        params: raw.params,
        subqueries,
    })
}
