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
//!   连接树为 `JoinExpr`：`larg <JOIN 关键字> rarg ON quals`，`(…) AS alias`
//!   形式保留括号，右子树是连接树时加括号（`JOIN` 左结合）；
//! - WHERE 为二元 `A_Expr`：`l OP r`（嵌套比较加括号）；
//! - `DISTINCT` / `DISTINCT ON (…)`、`GROUP BY [DISTINCT] …`、`HAVING …`、
//!   `ORDER BY … [ASC|DESC] [NULLS FIRST|LAST]` 按原语义重建；
//! - `LIMIT`/`OFFSET` 统一渲染为 `LIMIT <expr>` / `OFFSET <expr>`（顺序固定
//!   LIMIT 在前）；`FETCH FIRST … ONLY` 的计数与 `LIMIT n` 同形，canonical 化
//!   为 `LIMIT n`；没有显式计数的 `FETCH FIRST ROW ONLY`（上游
//!   `makeIntConst(1, -1)`）保留 `FETCH` 形态以维持 `location = -1`；
//!   `WITH TIES` 只能渲染为 `FETCH FIRST … ROWS WITH TIES`；
//! - 别名统一渲染为 `AS <name>`（`BareColLabel` / 裸表别名的 AST 语义等价）。
//!
//! 子集外的 AST 节点渲染为 `/* unsupported: <kind> */` 显式标记，绝不静默
//! 输出语义错误的 SQL（对应 `ParseError::Unsupported` 的“未译不静默”铁律）。

use super::ast::{
    AConst, AExpr, AExprKind, ColumnRef, JoinExpr, JoinType, LimitOption, Node, ParseTree,
    RangeVar, SelectStmt, SortBy, SortByDir, SortByNulls,
};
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
    out.push_str(&distinct_sql(sel));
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
    if !sel.group_clause.is_empty() {
        out.push_str(" GROUP BY ");
        if sel.group_distinct {
            out.push_str("DISTINCT ");
        }
        for (i, e) in sel.group_clause.iter().enumerate() {
            if i > 0 {
                out.push_str(", ");
            }
            out.push_str(&expr_sql(e));
        }
    }
    if !sel.having_clause.is_empty() {
        out.push_str(" HAVING ");
        out.push_str(&expr_sql(&sel.having_clause));
    }
    if !sel.sort_clause.is_empty() {
        out.push_str(" ORDER BY ");
        for (i, s) in sel.sort_clause.iter().enumerate() {
            if i > 0 {
                out.push_str(", ");
            }
            out.push_str(&sortby_sql(s));
        }
    }
    out.push_str(&limit_sql(sel));
    // 未直译/未建模的子句在 AST 里是默认值；若有人手工填入则显式标记，
    // 避免 unparse 静默丢掉子句。
    let unsupported_clauses = !sel.into_clause.is_empty()
        || !sel.window_clause.is_empty()
        || (sel.group_distinct && sel.group_clause.is_empty());
    if unsupported_clauses {
        out.push_str(" /* unsupported: select clauses */");
    }
    out
}

/// `DISTINCT` 子句：`[Node::Empty]` = 上游 `list_make1(NIL)`（所有目标列）；
/// 表达式列表 = `DISTINCT ON (…)`；空列表 = 无 DISTINCT。
fn distinct_sql(sel: &SelectStmt) -> String {
    if sel.distinct_clause.is_empty() {
        return String::new();
    }
    if sel.distinct_clause.len() == 1 && sel.distinct_clause[0].is_empty() {
        return " DISTINCT".to_string();
    }
    let mut out = String::from(" DISTINCT ON (");
    for (i, e) in sel.distinct_clause.iter().enumerate() {
        if i > 0 {
            out.push_str(", ");
        }
        out.push_str(&expr_sql(e));
    }
    out.push(')');
    out
}

/// `ORDER BY` 列表项：`expr [ASC|DESC] [NULLS FIRST|LAST]`。
///
/// 上游 `sortby: a_expr opt_asc_desc opt_nulls_order` 的 `location` 恒为 -1，
/// 因此重建只依赖表达式与两个枚举。`USING op` 形态（`use_op` 非空 /
/// `SORTBY_USING`）本片未支持，显式标记。
fn sortby_sql(node: &Node) -> String {
    match node {
        Node::SortBy(sb) => sortby_item_sql(sb),
        other => unsupported(other),
    }
}

fn sortby_item_sql(sb: &SortBy) -> String {
    if sb.sortby_dir == SortByDir::Using || !sb.use_op.is_empty() {
        return "/* unsupported: SortBy USING */".to_string();
    }
    if sb.node.is_empty() {
        return "/* unsupported: SortBy node */".to_string();
    }
    let mut out = expr_sql(&sb.node);
    match sb.sortby_dir {
        SortByDir::Asc => out.push_str(" ASC"),
        SortByDir::Desc => out.push_str(" DESC"),
        _ => {}
    }
    match sb.sortby_nulls {
        SortByNulls::First => out.push_str(" NULLS FIRST"),
        SortByNulls::Last => out.push_str(" NULLS LAST"),
        _ => {}
    }
    out
}

/// `LIMIT` / `OFFSET`（含 `FETCH FIRST` 的上游两种计数形态）。
///
/// - 顺序固定：先 `LIMIT` 后 `OFFSET`（上游 AST 不记录书写顺序）；
/// - `LIMIT ALL` 与 `LIMIT NULL` 在上游都是 `isnull` 常量，统一渲染 `LIMIT NULL`；
/// - 没有显式计数的 `FETCH FIRST ROW ONLY` 上游是 `makeIntConst(1, -1)`，
///   保留 `FETCH` 形态才能再解析回同样的 `location = -1`；
/// - `WITH TIES` 只能渲染为 `FETCH FIRST … ROWS WITH TIES`。
fn limit_sql(sel: &SelectStmt) -> String {
    let count_empty = sel.limit_count.is_empty();
    let offset_empty = sel.limit_offset.is_empty();
    match sel.limit_option {
        LimitOption::Default => {
            if count_empty && offset_empty {
                String::new()
            } else {
                " /* unsupported: limit option */".to_string()
            }
        }
        LimitOption::Count => {
            let mut out = String::new();
            if !count_empty {
                if is_untracked_one(&sel.limit_count) {
                    out.push_str(" FETCH FIRST ROW ONLY");
                } else {
                    out.push_str(" LIMIT ");
                    out.push_str(&expr_sql(&sel.limit_count));
                }
            } else if offset_empty {
                out.push_str(" /* unsupported: empty limit */");
            }
            if !offset_empty {
                out.push_str(" OFFSET ");
                out.push_str(&expr_sql(&sel.limit_offset));
            }
            out
        }
        LimitOption::WithTies => {
            let mut out = String::new();
            if count_empty {
                out.push_str(" /* unsupported: FETCH WITH TIES without count */");
            } else if is_untracked_one(&sel.limit_count) {
                out.push_str(" FETCH FIRST ROW WITH TIES");
            } else {
                out.push_str(" FETCH FIRST ");
                out.push_str(&expr_sql(&sel.limit_count));
                out.push_str(" ROWS WITH TIES");
            }
            if !offset_empty {
                out.push_str(" OFFSET ");
                out.push_str(&expr_sql(&sel.limit_offset));
            }
            out
        }
    }
}

/// 上游 `FETCH FIRST ROW ONLY/WITH TIES`（无计数）的标记：`makeIntConst(1, -1)`。
/// 正常字面量 `1` 的 `location >= 0`，因此不会与 `LIMIT 1` 混淆。
fn is_untracked_one(node: &Node) -> bool {
    matches!(node, Node::AConst(c)
        if c.ival == 1
            && !c.isnull
            && c.fval.is_none()
            && c.sval.is_none()
            && c.bool.is_none()
            && c.bsval.is_none()
            && c.location == -1)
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

/// FROM 项：裸表（`RangeVar`，可带别名）或连接树（`JoinExpr`）。
fn from_item_sql(node: &Node) -> String {
    match node {
        Node::RangeVar(rv) => rangevar_sql(rv),
        Node::JoinExpr(j) => join_sql(j),
        other => unsupported(other),
    }
}

/// `JoinExpr` → SQL。
///
/// - 连接别名：`(<连接树>) AS x`（上游只允许括号形式挂别名）；
/// - `NATURAL` / `USING` 本片不可达（解析期显式拒绝），若手工构造则标记
///   unsupported，绝不静默丢掉列匹配语义。
fn join_sql(j: &JoinExpr) -> String {
    if j.is_natural || !j.using_clause.is_empty() || j.join_using_alias.is_some() {
        return "/* unsupported: JoinExpr NATURAL/USING */".to_string();
    }
    let mut out = join_core_sql(j);
    if let Some(a) = &j.alias {
        out = format!("({}) AS {}", out, ident(&a.aliasname, IdentCtx::Column));
        if !a.colnames.is_empty() {
            out.push_str(" /* unsupported: Alias.colnames */");
        }
    }
    out
}

/// 连接主体：`larg <JOIN> rarg [ON quals]`（不含连接别名）。
///
/// 关键字口径（AST 不记录 `INNER`/`OUTER` 噪音词，canonical 化）：
/// `Inner` → `JOIN`，`Left`→`LEFT JOIN`，`Right` → `RIGHT JOIN`，
/// `Full` → `FULL JOIN`，`Cross` → `CROSS JOIN`（无 `ON`）。
fn join_core_sql(j: &JoinExpr) -> String {
    let mut out = join_operand_sql(&j.larg, false);
    out.push(' ');
    out.push_str(match j.jointype {
        JoinType::Inner => "JOIN",
        JoinType::Left => "LEFT JOIN",
        JoinType::Right => "RIGHT JOIN",
        JoinType::Full => "FULL JOIN",
        JoinType::Cross => "CROSS JOIN",
    });
    out.push(' ');
    out.push_str(&join_operand_sql(&j.rarg, true));
    if j.jointype == JoinType::Cross {
        if !j.quals.is_empty() {
            out.push_str(" /* unsupported: CROSS JOIN quals */");
        }
    } else if j.quals.is_empty() {
        out.push_str(" /* unsupported: JOIN without ON */");
    } else {
        out.push_str(" ON ");
        out.push_str(&expr_sql(&j.quals));
    }
    out
}

/// 连接操作数。`JOIN` 左结合，因此：
/// - 右子树是连接树时**必须加括号**（否则会变成左深树）；
/// - 左子树是连接树时无需括号（再解析仍是同一棵左深树），但带连接别名的
///   子树由 [`join_sql`] 自行包成 `(…) AS alias`。
fn join_operand_sql(node: &Node, right: bool) -> String {
    match node {
        Node::JoinExpr(j) if j.alias.is_some() => join_sql(j),
        Node::JoinExpr(j) if right => format!("({})", join_core_sql(j)),
        Node::JoinExpr(j) => join_core_sql(j),
        other => from_item_sql(other),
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
        Node::JoinExpr(_) => "JoinExpr",
        Node::AExpr(_) => "A_Expr",
        Node::SortBy(_) => "SortBy",
    }
}
