//! MySQL AST → canonical SQL（P2 首片已直译子集的“解析与重建”）。
//!
//! 口径与 PG/SQLite 重建一致（见 `src/dialect/pg/unparse.rs`）：同方言 AST
//! 直接还原为 SQL，保证再解析后 **AST 同构**（含 `offset` 字节位置），不承诺
//! 与任意输入逐字节相同。
//! - 多语句以 `; ` 分隔，末句不带分号；
//! - 标识符：满足 `[A-Za-z_$][A-Za-z0-9_$]*` 且不是本词法器识别关键字
//!   （`SELECT/FROM/WHERE/AS/TRUE/FALSE/NULL/DUAL`）时裸写，否则反引号包裹
//!   （`` ` `` 加倍）。这样本片 canonical 输出再解析仍是同一 AST；
//! - 字符串：单引号 + 反斜杠转义（`\'` `\\` `\0` `\n` `\r` `\t` `\b` `\Z`）；
//! - 整数/小数/浮点按 AST 值渲染；`Value::Null` → `NULL`；布尔 → `TRUE/FALSE`；
//! - FROM 为 `TableRefsClause`/`Join`：逗号交叉连接按左结合展平为 `t1, t2`；
//!   `TableSource` 渲染 `table [AS alias]`；
//! - 子集外节点/字段渲染为 `/* unsupported: … */` 显式标记，绝不静默输出
//!   语义错误的 SQL（对应 `ParseError::Unsupported` 的“未译不静默”铁律）。

use super::ast::{
    ColumnName, Expr, FieldList, Join, ParseTree, ResultSetNode, SelectField, SelectStmt,
    SelectStmtKind, Statement, TableName, TableRefsClause, TableSource, Value, ValueExpr,
};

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

fn stmt_sql(stmt: &Statement) -> String {
    match stmt {
        Statement::Select(sel) => select_sql(sel),
        Statement::Empty => String::new(),
        Statement::Unsupported => "/* unsupported: statement */".to_string(),
    }
}

fn select_sql(sel: &SelectStmt) -> String {
    if sel.kind != SelectStmtKind::Select {
        return format!("/* unsupported: SelectStmt kind {:?} */", sel.kind);
    }
    let mut out = String::from("SELECT");
    if !sel.fields.fields.is_empty() {
        out.push(' ');
        out.push_str(&fields_sql(&sel.fields));
    }
    if let Some(from) = &sel.from {
        out.push_str(" FROM ");
        out.push_str(&table_refs_sql(from));
    }
    if let Some(w) = &sel.where_clause {
        out.push_str(" WHERE ");
        out.push_str(&expr_sql(w));
    }
    if let Some(h) = &sel.having {
        out.push_str(" HAVING ");
        out.push_str(&expr_sql(h));
    }
    out
}

fn fields_sql(fields: &FieldList) -> String {
    let mut out = String::new();
    for (i, f) in fields.fields.iter().enumerate() {
        if i > 0 {
            out.push_str(", ");
        }
        out.push_str(&field_sql(f));
    }
    out
}

fn field_sql(f: &SelectField) -> String {
    let mut out = if let Some(w) = &f.wild_card {
        let mut s = String::new();
        if !w.schema.is_empty() {
            s.push_str(&ident(&w.schema));
            s.push('.');
        }
        if !w.table.is_empty() {
            s.push_str(&ident(&w.table));
            s.push('.');
        }
        s.push('*');
        s
    } else if let Some(e) = &f.expr {
        expr_sql(e)
    } else {
        "/* unsupported: SelectField */".to_string()
    };
    if !f.as_name.is_empty() {
        out.push_str(" AS ");
        out.push_str(&ident(&f.as_name));
    }
    out
}

fn table_refs_sql(tr: &TableRefsClause) -> String {
    join_sql(&tr.table_refs)
}

fn join_sql(j: &Join) -> String {
    let left = j.left.as_deref().map(rsn_sql).unwrap_or_default();
    let right = j.right.as_deref().map(rsn_sql).unwrap_or_default();
    if right.is_empty() {
        left
    } else if left.is_empty() {
        right
    } else {
        format!("{left}, {right}")
    }
}

fn rsn_sql(node: &ResultSetNode) -> String {
    match node {
        ResultSetNode::TableSource(ts) => table_source_sql(ts),
        ResultSetNode::Join(j) => join_sql(j),
    }
}

fn table_source_sql(ts: &TableSource) -> String {
    let mut out = table_name_sql(&ts.source);
    if !ts.as_name.is_empty() {
        out.push_str(" AS ");
        out.push_str(&ident(&ts.as_name));
    }
    out
}

fn table_name_sql(t: &TableName) -> String {
    let mut out = String::new();
    if !t.schema.is_empty() {
        out.push_str(&ident(&t.schema));
        out.push('.');
    }
    out.push_str(&ident(&t.name));
    out
}

fn expr_sql(e: &Expr) -> String {
    match e {
        Expr::ValueExpr(v) => value_sql(v),
        Expr::ColumnNameExpr(c) => column_name_sql(&c.name),
        Expr::Empty => "/* unsupported: empty expression */".to_string(),
    }
}

fn column_name_sql(c: &ColumnName) -> String {
    let mut out = String::new();
    if !c.schema.is_empty() {
        out.push_str(&ident(&c.schema));
        out.push('.');
    }
    if !c.table.is_empty() {
        out.push_str(&ident(&c.table));
        out.push('.');
    }
    out.push_str(&ident(&c.name));
    out
}

fn value_sql(v: &ValueExpr) -> String {
    match &v.value {
        Value::Int(i) => i.to_string(),
        Value::Float(f) => f.clone(),
        Value::Decimal(d) => d.clone(),
        Value::Str(s) => quoted_string(s),
        Value::Bool(true) => "TRUE".to_string(),
        Value::Bool(false) => "FALSE".to_string(),
        Value::Null => "NULL".to_string(),
    }
}

/// 字符串字面量：单引号 + 反斜杠转义（canonical，再解析同值）。
fn quoted_string(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('\'');
    for c in s.chars() {
        match c {
            '\'' => out.push_str("\\'"),
            '\\' => out.push_str("\\\\"),
            '\0' => out.push_str("\\0"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{08}' => out.push_str("\\b"),
            '\u{1a}' => out.push_str("\\Z"),
            other => out.push(other),
        }
    }
    out.push('\'');
    out
}

/// 本词法器识别的关键字（与 `lexer::keyword_sym` 保持一致）。
const KEYWORDS: &[&str] = &["SELECT", "FROM", "WHERE", "AS", "TRUE", "FALSE", "NULL", "DUAL"];

/// 标识符：可安全裸写才裸写，否则反引号包裹。
fn ident(name: &str) -> String {
    if is_simple_ident(name) {
        let upper = name.to_ascii_uppercase();
        if !KEYWORDS.contains(&upper.as_str()) {
            return name.to_string();
        }
    }
    format!("`{}`", name.replace('`', "``"))
}

fn is_simple_ident(s: &str) -> bool {
    let mut chars = s.chars();
    match chars.next() {
        Some(c) if c.is_ascii_alphabetic() || c == '_' || c == '$' => {}
        _ => return false,
    }
    chars.all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '$')
}
