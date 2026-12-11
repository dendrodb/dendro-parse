//! PG AST → canonical SQL（PP10b 已直译子集的“解析与重建”）。
//!
//! 口径与 slt 重建一致（见 `dialect/slt/unparse.rs`）：同方言 AST 直接还原为
//! SQL，保证再解析后 **AST 同构**，不承诺与输入文本逐字节相同。
//! - 多语句以 `; ` 分隔，末句不带分号（对应无分号的 `stmt_len = 0`；带尾分号
//!   的输入重建后仅 `stmt_len` 不同，见 `docs/ACTION-TRANSLATION.md`）；
//! - 整数/浮点/布尔/NULL 按原值渲染；字符串单引号转义（`''`）；位串保留
//!   `B'...'` / `X'...'` 前缀；标识符仅在语法位置不接受该关键字（或非常规
//!   字符）时加双引号，裸写关键字不改变再解析结果；
//! - `SELECT *` 由 `ColumnRef { fields: [A_Star] }` 还原为 `*`；
//! - FROM 项为 `RangeVar`：`[ONLY ][catalog.][schema.]relname [AS alias]`；
//! - WHERE 为二元 `A_Expr`：`l OP r`（嵌套比较加括号）；
//! - 别名统一渲染为 `AS <name>`（`BareColLabel` / 裸表别名的 AST 语义等价）。
//!
//! 子集外的 AST 节点渲染为 `/* unsupported: <kind> */` 显式标记，绝不静默
//! 输出语义错误的 SQL（对应 `ParseError::Unsupported` 的“未译不静默”铁律）。

use super::ast::{AConst, AExpr, AExprKind, ColumnRef, Node, ParseTree, RangeVar, SelectStmt};
use super::keywords_gen::KEYWORDS;

/// `ParseTree` → canonical SQL（多语句 `; ` 分隔，无尾分号）。
pub fn unparse(tree: &ParseTree) -> String {
    let mut out = String::new();
    for (i, stmt) in tree.stmts.iter().enumerate() {
        if i > 0 {
            out.push_str("; ");
        }
        out.push_str(&stmt_sql(stmt));
    }
    out
}

fn stmt_sql(node: &Node) -> String {
    match node {
        Node::RawStmt(raw) => stmt_sql(&raw.stmt),
        Node::SelectStmt(sel) => select_sql(sel),
        other => unsupported(other),
    }
}

fn select_sql(sel: &SelectStmt) -> String {
    let mut out = String::from("SELECT");
    if !sel.target_list.is_empty() {
        out.push(' ');
        for (i, t) in sel.target_list.iter().enumerate() {
            if i > 0 {
                out.push_str(", ");
            }
            out.push_str(&target_sql(t));
        }
    }
    if !sel.from_clause.is_empty() {
        out.push_str(" FROM ");
        for (i, t) in sel.from_clause.iter().enumerate() {
            if i > 0 {
                out.push_str(", ");
            }
            out.push_str(&from_item_sql(t));
        }
    }
    if !sel.where_clause.is_empty() {
        out.push_str(" WHERE ");
        out.push_str(&expr_sql(&sel.where_clause));
    }
    // 本片未直译的子句在 AST 里是默认值；若有人手工填入则显式标记，
    // 避免 unparse 静默丢掉子句。
    let unsupported_clauses = !sel.distinct_clause.is_empty()
        || !sel.into_clause.is_empty()
        || !sel.group_clause.is_empty()
        || sel.group_distinct
        || !sel.having_clause.is_empty()
        || !sel.window_clause.is_empty();
    if unsupported_clauses {
        out.push_str(" /* unsupported: select clauses */");
    }
    out
}

fn target_sql(node: &Node) -> String {
    match node {
        Node::ResTarget(rt) => {
            let mut out = expr_sql(&rt.val);
            if !rt.indirection.is_empty() {
                out.push_str(" /* unsupported: ResTarget.indirection */");
            }
            if let Some(name) = &rt.name {
                out.push_str(" AS ");
                out.push_str(&ident(name, IdentCtx::Label));
            }
            out
        }
        other => unsupported(other),
    }
}

fn expr_sql(node: &Node) -> String {
    match node {
        Node::AConst(c) => aconst_sql(c),
        Node::ColumnRef(c) => columnref_sql(c),
        Node::AExpr(e) => aexpr_sql(e),
        other => unsupported(other),
    }
}

/// FROM 项：本片只支持裸表（`RangeVar`，可带别名）。
fn from_item_sql(node: &Node) -> String {
    match node {
        Node::RangeVar(rv) => rangevar_sql(rv),
        other => unsupported(other),
    }
}

/// `RangeVar`：`[ONLY] [catalog.][schema.]relname [AS alias]`。
///
/// `inh = false` 只来自 `extended_relation_expr` 的 `ONLY` 形态；重建为
/// `ONLY` 前缀才能再解析出相同 AST。别名统一渲染为 `AS`（`alias_clause`
/// 的 `AS ColId` / `ColId` 语义等价）。
fn rangevar_sql(rv: &RangeVar) -> String {
    let mut out = String::new();
    if !rv.inh {
        out.push_str("ONLY ");
    }
    if let Some(c) = &rv.catalogname {
        out.push_str(&ident(c, IdentCtx::Column));
        out.push('.');
    }
    if let Some(s) = &rv.schemaname {
        out.push_str(&ident(s, IdentCtx::Column));
        out.push('.');
    }
    out.push_str(&ident(&rv.relname, IdentCtx::Column));
    if let Some(a) = &rv.alias {
        out.push_str(" AS ");
        out.push_str(&ident(&a.aliasname, IdentCtx::Column));
        if !a.colnames.is_empty() {
            out.push_str(" /* unsupported: Alias.colnames */");
        }
    }
    out
}

/// `A_Expr`（本片只有 `AEXPR_OP` 的二元形式）：`l OP r`。
///
/// 操作数本身若是 `A_Expr`（只能来自手工构造或括号输入），加括号保住
/// 结合性；括号由 `c_expr: '(' a_expr ')'` 解析回同一棵子树（不含括号节点）。
fn aexpr_sql(e: &AExpr) -> String {
    if e.kind != AExprKind::Op {
        return "/* unsupported: A_Expr kind */".to_string();
    }
    if e.lexpr.is_empty() || e.rexpr.is_empty() {
        return "/* unsupported: A_Expr operand */".to_string();
    }
    let mut op = String::new();
    for (i, n) in e.name.iter().enumerate() {
        match n {
            Node::String(s) => {
                if i > 0 {
                    op.push('.');
                }
                op.push_str(s);
            }
            _ => return "/* unsupported: A_Expr operator */".to_string(),
        }
    }
    if op.is_empty() {
        return "/* unsupported: A_Expr operator */".to_string();
    }
    format!("{} {} {}", operand_sql(&e.lexpr), op, operand_sql(&e.rexpr))
}

/// 二元运算符操作数：嵌套 `A_Expr` 加括号（无括号节点，AST 仍同构）。
fn operand_sql(node: &Node) -> String {
    match node {
        Node::AExpr(e) => format!("({})", aexpr_sql(e)),
        other => expr_sql(other),
    }
}

/// `A_Const`：按 `isnull` / bool / sval / fval / bsval / ival 的优先级取唯一
/// 有效值（见 `ast::AConst` 的不变量）。
fn aconst_sql(c: &AConst) -> String {
    if c.isnull {
        return "NULL".to_string();
    }
    if let Some(b) = c.bool {
        return if b { "TRUE" } else { "FALSE" }.to_string();
    }
    if let Some(s) = &c.sval {
        return quoted_string(s);
    }
    if let Some(f) = &c.fval {
        // FCONST 原文（如 `1.5` / `1e3`）：原样回写即可再解析为同一字面量。
        return f.clone();
    }
    if let Some(b) = &c.bsval {
        return bit_string_sql(b);
    }
    c.ival.to_string()
}

/// 位串：`bsval` 保留词法前缀（`b0101` / `x1f`），重建为大写前缀形态。
fn bit_string_sql(v: &str) -> String {
    if let Some(rest) = v.strip_prefix('b').or_else(|| v.strip_prefix('B')) {
        format!("B'{rest}'")
    } else if let Some(rest) = v.strip_prefix('x').or_else(|| v.strip_prefix('X')) {
        format!("X'{rest}'")
    } else {
        format!("/* unsupported: bit string {v:?} */")
    }
}

fn columnref_sql(c: &ColumnRef) -> String {
    if c.fields.is_empty() {
        return "/* unsupported: empty ColumnRef */".to_string();
    }
    let mut out = String::new();
    for (i, f) in c.fields.iter().enumerate() {
        if i > 0 {
            out.push('.');
        }
        match f {
            Node::String(s) => out.push_str(&ident(s, IdentCtx::Column)),
            Node::AStar => out.push('*'),
            other => out.push_str(&unsupported(other)),
        }
    }
    out
}

/// 字符串字面量：单引号加倍（standard_conforming_strings=true，反斜杠原样）。
fn quoted_string(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('\'');
    out.push_str(&s.replace('\'', "''"));
    out.push('\'');
    out
}

/// 标识符出现的语法位置：决定哪些关键字可以裸写（不改变再解析结果）。
#[derive(Clone, Copy)]
enum IdentCtx {
    /// 列引用字段：`ColId` 只接受 IDENT / unreserved / col_name 关键字。
    Column,
    /// `AS` 后的别名：`ColLabel` 接受全部关键字。
    Label,
}

/// 标识符：可安全不加引号的形态才裸写；其余加双引号。
///
/// 关键字按上下文区分：`ColId` 不接受 reserved/type_func_name 关键字，
/// `ColLabel` 接受全部。裸写时词法器给出的 `keyword` 值就是 kwlist 规范
/// 小写拼写，与 AST 中的名字一致，因此 roundtrip 不会改变 AST（含字节位置）。
fn ident(name: &str, ctx: IdentCtx) -> String {
    if is_simple_ident(name) {
        match keyword_category(name) {
            None => return name.to_string(),
            Some(category) => {
                let bare_ok = match ctx {
                    IdentCtx::Column => {
                        matches!(category, "UNRESERVED_KEYWORD" | "COL_NAME_KEYWORD")
                    }
                    IdentCtx::Label => true,
                };
                if bare_ok {
                    return name.to_string();
                }
            }
        }
    }
    format!("\"{}\"", name.replace('"', "\"\""))
}

fn is_simple_ident(s: &str) -> bool {
    let mut chars = s.chars();
    match chars.next() {
        Some(c) if c.is_ascii_lowercase() || c == '_' => {}
        _ => return false,
    }
    chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '$')
}

fn keyword_category(s: &str) -> Option<&'static str> {
    KEYWORDS
        .iter()
        .find(|(word, _, _, _)| *word == s)
        .map(|(_, _, category, _)| *category)
}

fn unsupported(node: &Node) -> String {
    format!("/* unsupported: {} */", node_kind(node))
}

fn node_kind(node: &Node) -> &'static str {
    match node {
        Node::Empty => "NULL",
        Node::RawStmt(_) => "RawStmt",
        Node::SelectStmt(_) => "SelectStmt",
        Node::ResTarget(_) => "ResTarget",
        Node::AConst(_) => "A_Const",
        Node::String(_) => "String",
        Node::AStar => "A_Star",
        Node::ColumnRef(_) => "ColumnRef",
        Node::RangeVar(_) => "RangeVar",
        Node::AExpr(_) => "A_Expr",
    }
}
