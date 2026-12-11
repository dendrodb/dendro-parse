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
//!   带 `ON` 的 `[INNER|CROSS] JOIN` 规范化为 `JOIN … ON …`；`LEFT [OUTER]`/
//!   `RIGHT [OUTER] JOIN` 规范化为 `LEFT JOIN`/`RIGHT JOIN`（OUTER 与
//!   INNER/CROSS 拼写不进入 AST，故不可重建）；`TableSource` 渲染
//!   `table [AS alias]`；
//! - WHERE 表达式（WHERE 片）：`AND`/`OR`/`NOT`、比较（`= <> < <= > >= <=>`）、
//!   `IS [NOT] NULL`、`[NOT] IN (list)`、`[NOT] BETWEEN a AND b`、
//!   `[NOT] LIKE p [ESCAPE c]`、括号表达式；结构由 AST 决定，括号只在 AST
//!   里有 `ParenthesesExpr` 时才输出（解析时任何优先级偏移都伴随该节点，故
//!   渲染后重解析得到同构 AST；`LIKE` 的缺省 escape 反斜杠不输出 `ESCAPE`）；
//! - SELECT 选项：`DISTINCT` / 显式 `ALL`（ORDER/LIMIT 片）；
//! - `ORDER BY`：逐项 `expr [ASC|DESC]`；隐式升序不写 `ASC`（`null_order`
//!   为 `true`），显式 `ASC` 必须保留（`null_order = false`），以保证 AST
//!   同构；
//! - `LIMIT`：无 offset 写 `LIMIT count`；有 offset 规范化为
//!   `LIMIT offset, count`（`LIMIT n OFFSET m` 输入会改写为逗号形式，属
//!   canonical 化偏差，见 docs）；
//! - 子集外节点/字段渲染为 `/* unsupported: … */` 显式标记，绝不静默输出
//!   语义错误的 SQL（对应 `ParseError::Unsupported` 的“未译不静默”铁律）。

use super::ast::{
    ByItem, ColumnName, Expr, FieldList, Join, JoinType, Limit, Op, ParseTree, ResultSetNode,
    SelectField, SelectStmt, SelectStmtKind, Statement, TableName, TableRefsClause, TableSource,
    Value, ValueExpr,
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
    // SELECT 选项：DISTINCT 优先于显式 ALL（上游 Restore 同序）。
    if sel.distinct {
        out.push_str(" DISTINCT");
    } else if sel.select_stmt_opts.explicit_all {
        out.push_str(" ALL");
    }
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
    if let Some(ob) = &sel.order_by {
        out.push_str(" ORDER BY ");
        out.push_str(&order_by_sql(ob));
    }
    if let Some(lim) = &sel.limit {
        out.push_str(" LIMIT ");
        out.push_str(&limit_sql(lim));
    }
    out
}

/// `OrderByClause` → `item [ASC|DESC], …`。
///
/// `null_order` 只有隐式方向（未写 ASC/DESC）才为 `true`，因此显式 `ASC`
/// 必须重建，否则再解析得到 `null_order = true`，AST 不再同构。
fn order_by_sql(ob: &super::ast::OrderByClause) -> String {
    if ob.items.is_empty() {
        // 解析不会产生空列表（`ORDER BY` 至少一项）。
        return "/* unsupported: empty ORDER BY */".to_string();
    }
    let mut out = String::new();
    for (i, item) in ob.items.iter().enumerate() {
        if i > 0 {
            out.push_str(", ");
        }
        out.push_str(&by_item_sql(item));
    }
    out
}

fn by_item_sql(item: &ByItem) -> String {
    let mut out = expr_sql(&item.expr);
    if item.desc {
        out.push_str(" DESC");
    } else if !item.null_order {
        out.push_str(" ASC");
    }
    out
}

/// `Limit` → `count` 或 `offset, count`（canonical 用逗号形式）。
fn limit_sql(lim: &Limit) -> String {
    match (&lim.offset, &lim.count) {
        (Some(off), Some(count)) => format!("{}, {}", expr_sql(off), expr_sql(count)),
        (None, Some(count)) => expr_sql(count),
        (Some(off), None) => format!("/* unsupported: LIMIT offset without count: {} */", expr_sql(off)),
        (None, None) => "/* unsupported: empty LIMIT */".to_string(),
    }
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
        // `JOIN` 片 canonical：带 ON 的 CrossJoin → `JOIN … ON …`；LEFT/RIGHT
        // 保留方向；无 ON 的 CrossJoin（逗号连接 / `a JOIN b`）→ `a, b`。
        // INNER/CROSS/OUTER 拼写与 `JOIN`/`LEFT JOIN` 同 AST，规范化为后者。
        match (&j.tp, &j.on) {
            (JoinType::CrossJoin, None) => format!("{left}, {right}"),
            (JoinType::CrossJoin, Some(on)) => {
                format!("{left} JOIN {right} ON {}", expr_sql(&on.expr))
            }
            (JoinType::LeftJoin, Some(on)) => {
                format!("{left} LEFT JOIN {right} ON {}", expr_sql(&on.expr))
            }
            (JoinType::RightJoin, Some(on)) => {
                format!("{left} RIGHT JOIN {right} ON {}", expr_sql(&on.expr))
            }
            // 解析器不会产生无 ON 的 LEFT/RIGHT JOIN（语法要求 ON/USING，
            // 而 USING 被显式拒绝）；显式标记而非输出不可再解析的 SQL。
            (JoinType::LeftJoin, None) => {
                format!("/* unsupported: LEFT JOIN without ON */ {left} LEFT JOIN {right}")
            }
            (JoinType::RightJoin, None) => {
                format!("/* unsupported: RIGHT JOIN without ON */ {left} RIGHT JOIN {right}")
            }
        }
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
        Expr::BinaryOperationExpr(b) => match binary_op_sql(b.op) {
            Some(sym) => format!("{} {} {}", expr_sql(&b.l), sym, expr_sql(&b.r)),
            None => format!("/* unsupported: binary op {:?} */", b.op),
        },
        Expr::UnaryOperationExpr(u) => match u.op {
            Op::Not => format!("NOT {}", expr_sql(&u.v)),
            other => format!("/* unsupported: unary op {other:?} */"),
        },
        Expr::ParenthesesExpr(p) => format!("({})", expr_sql(&p.expr)),
        Expr::IsNullExpr(n) => {
            format!("{} IS {}NULL", expr_sql(&n.expr), not_kw(n.not))
        }
        Expr::PatternInExpr(p) => {
            let list: Vec<String> = p.list.iter().map(expr_sql).collect();
            format!(
                "{} {}IN ({})",
                expr_sql(&p.expr),
                not_kw(p.not),
                list.join(", ")
            )
        }
        Expr::BetweenExpr(b) => format!(
            "{} {}BETWEEN {} AND {}",
            expr_sql(&b.expr),
            not_kw(b.not),
            expr_sql(&b.left),
            expr_sql(&b.right)
        ),
        Expr::PatternLikeOrIlikeExpr(l) => {
            // 本片只产生 LIKE；ILIKE 节点不可由解析得到，显式标记而非错译。
            if !l.is_like {
                return "/* unsupported: ILIKE expression */".to_string();
            }
            let mut out = format!(
                "{} {}LIKE {}",
                expr_sql(&l.expr),
                not_kw(l.not),
                expr_sql(&l.pattern)
            );
            // 缺省 escape 为反斜杠；只有非缺省时才重建 ESCAPE 子句。
            if l.escape != b'\\' {
                out.push_str(" ESCAPE ");
                out.push_str(&quoted_string(&(l.escape as char).to_string()));
            }
            out
        }
        Expr::PositionExpr(p) => p.n.to_string(),
        Expr::Empty => "/* unsupported: empty expression */".to_string(),
    }
}

/// 谓词可选项的 `NOT ` 前缀（`true` → `"NOT "`）。
fn not_kw(not: bool) -> &'static str {
    if not {
        "NOT "
    } else {
        ""
    }
}

/// 二元运算 AST 的运算符拼写；本片未产生的算子返回 `None`（上层显式标记）。
fn binary_op_sql(op: Op) -> Option<&'static str> {
    match op {
        Op::LogicAnd => Some("AND"),
        Op::LogicOr => Some("OR"),
        Op::Eq => Some("="),
        Op::Ne => Some("<>"),
        Op::Lt => Some("<"),
        Op::Le => Some("<="),
        Op::Gt => Some(">"),
        Op::Ge => Some(">="),
        Op::NullEq => Some("<=>"),
        Op::Not | Op::LogicXor => None,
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
const KEYWORDS: &[&str] = &[
    "SELECT", "FROM", "WHERE", "AS", "TRUE", "FALSE", "NULL", "DUAL", "AND", "OR", "NOT",
    "DISTINCT", "IS", "LIKE", "IN", "BETWEEN", "ESCAPE", "ALL", "ORDER", "BY", "ASC", "DESC",
    "LIMIT", "OFFSET", "JOIN", "INNER", "LEFT", "RIGHT", "CROSS", "OUTER", "ON", "NATURAL",
    "USING", "STRAIGHT_JOIN", "FULL", "LATERAL",
];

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
