//! sltAST → SQL 重建（同方言直接还原；SQLite）。
//!
//! 与 MLIR 语义对齐：**同方言输入输出**在方言 IR/AST 上直接重建成 SQL；
//! 跨方言才需要 std 方言 lower/convert（见 dendro-sql pipeline / legalize）。
//!
//! 本模块是测试与网关同方言路径共用的规范渲染器：只保证**语义/结构**还原
//! （再解析后 AST 同构 + 不动点），不承诺与输入文本逐字节相同。

use super::ast::*;

/// Batch → SQL（多语句以 `; ` 分隔）。
pub fn unparse_batch(batch: &Batch) -> String {
    batch_to_sql(batch)
}

/// 标识符重建：空/非常规字符用双引号（SQLite 语法）；保持 AST 值不变。
fn ident(name: &str, out: &mut String) {
    let simple = !name.is_empty()
        && name
            .chars()
            .next()
            .map(|c| c.is_ascii_alphabetic() || c == '_')
            .unwrap_or(false)
        && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
    if simple && !is_keyword(name) {
        out.push_str(name);
    } else {
        out.push('"');
        out.push_str(&name.replace('"', "\"\""));
        out.push('"');
    }
}

fn is_keyword(s: &str) -> bool {
    matches!(
        s.to_ascii_uppercase().as_str(),
        "TRUE" | "FALSE" | "NULL" | "SELECT" | "FROM" | "WHERE" | "GROUP" | "ORDER" | "BY"
            | "JOIN" | "ON" | "AS" | "IN" | "IS" | "NOT" | "AND" | "OR" | "CASE" | "WHEN"
            | "THEN" | "ELSE" | "END" | "UNION" | "ALL" | "DISTINCT" | "LIMIT" | "OFFSET"
    )
}

fn expr_to_sql(e: &Expr, out: &mut String) {
    match e.op {
        EOp::Id | EOp::Column => {
            if let (Some(t), Some(tbl)) = (&e.tok, &e.table) {
                ident(&tbl.text, out);
                out.push('.');
                ident(&t.text, out);
            } else if let Some(t) = &e.tok {
                ident(&t.text, out);
            }
        }
        EOp::Integer | EOp::Float | EOp::QNumber => {
            if let Some(t) = &e.tok {
                out.push_str(&t.text);
            }
        }
        EOp::String => {
            if let Some(t) = &e.tok {
                out.push_str(&format!("'{}'", t.text.replace('\'', "''")));
            }
        }
        EOp::Blob => {
            if let Some(t) = &e.tok {
                out.push_str(&t.text);
            }
        }
        EOp::Null => out.push_str("NULL"),
        EOp::TrueFalse => {
            if let Some(t) = &e.tok {
                out.push_str(&t.text);
            }
        }
        EOp::CtimeKw => {
            if let Some(t) = &e.tok {
                out.push_str(&t.text);
            }
        }
        EOp::Variable => {
            if let Some(t) = &e.tok {
                out.push_str(&t.text);
            }
        }
        EOp::Asterisk => out.push('*'),
        EOp::Dot => {
            // a.b：TK_DOT(Id(a), Id(b))；a.b.c：TK_DOT(Id(a), TK_DOT(Id(b), Id(c)))
            if let (Some(l), Some(r)) = (&e.left, &e.right) {
                expr_to_sql(l, out);
                out.push('.');
                expr_to_sql(r, out);
            }
        }
        _ => {
            // 特殊形状优先
            if matches!(e.op, EOp::LikeKw | EOp::Glob | EOp::Regexp | EOp::Match) {
                if let Some(t) = &e.tok {
                    if let Some(a) = &e.args {
                        // 参数序 [rhs, lhs(, escape)]（上游 likeFunc 约定）：
                    // 渲染为 item[1] op item[0] [ESCAPE item[2]]，再解析同构
                    let mut parts: Vec<&Expr> = a.items.iter().map(|it| &it.expr).collect();
                    if parts.len() >= 2 {
                        parts.swap(0, 1);
                    }
                    expr_to_sql(parts[0], out);
                    out.push(' ');
                    out.push_str(&t.text);
                    out.push(' ');
                    expr_to_sql(parts[1], out);
                    if let Some(e3) = parts.get(2) {
                        out.push_str(" ESCAPE ");
                        expr_to_sql(e3, out);
                    }
                    return;
                    }
                }
            }
            if e.op == EOp::Between {
                if let (Some(l), Some(a)) = (&e.left, &e.args) {
                    if a.items.len() == 2 {
                        let not = e.left.as_ref().map(|_| false).unwrap_or(false);
                        let _ = not;
                        expr_to_sql(l, out);
                        out.push_str(" BETWEEN ");
                        expr_to_sql(&a.items[0].expr, out);
                        out.push_str(" AND ");
                        expr_to_sql(&a.items[1].expr, out);
                        return;
                    }
                }
            }
            if e.op == EOp::Collate {
                if let (Some(l), Some(r)) = (&e.left, &e.right) {
                    expr_to_sql(l, out);
                    out.push_str(" COLLATE ");
                    if let Some(t) = &r.tok {
                        out.push_str(&t.text);
                    }
                    return;
                }
            }
            if e.op == EOp::Cast {
                if let (Some(l), Some(t)) = (&e.left, &e.tok) {
                    out.push_str("CAST(");
                    expr_to_sql(l, out);
                    out.push_str(&format!(" AS {})", t.text));
                    return;
                }
            }
            if e.op == EOp::Select || e.op == EOp::Exists {
                if let Some(sub) = &e.select {
                    if e.op == EOp::Exists {
                        out.push_str("EXISTS (");
                        select_to_sql(sub, out);
                        out.push(')');
                    } else {
                        out.push('(');
                        select_to_sql(sub, out);
                        out.push(')');
                    }
                    return;
                }
            }
            if e.op == EOp::In && e.select.is_some() {
                if let (Some(l), Some(sub)) = (&e.left, &e.select) {
                    expr_to_sql(l, out);
                    out.push_str(" IN (");
                    select_to_sql(sub, out);
                    out.push(')');
                    return;
                }
            }
            if e.op == EOp::Vector {
                if let Some(a) = &e.args {
                    out.push('(');
                    list_to_sql(a, out);
                    out.push(')');
                    return;
                }
            }
            if e.op == EOp::Case {
                // x.pList = [operand?, (when, then)…, else?]
                let mut idx = 0usize;
                if let Some(a) = &e.args {
                    let mut items: Vec<&Expr> = a.items.iter().map(|it| &it.expr).collect();
                    let has_operand = items.len() % 2 == 1 && e.left.is_none();
                    if let Some(l) = &e.left {
                        out.push_str("CASE ");
                        expr_to_sql(l, out);
                        out.push(' ');
                        let _ = has_operand;
                    } else {
                        out.push_str("CASE ");
                    }
                    let has_else = items.len() % 2 == 1;
                    let else_e = if has_else { items.pop() } else { None };
                    while items.len() >= 2 {
                        let w = items.remove(0);
                        let t = items.remove(0);
                        out.push_str("WHEN ");
                        expr_to_sql(w, out);
                        out.push_str(" THEN ");
                        expr_to_sql(t, out);
                        out.push(' ');
                    }
                    if let Some(el) = else_e {
                        out.push_str("ELSE ");
                        expr_to_sql(el, out);
                        out.push(' ');
                    }
                    out.push_str("END");
                    let _ = idx;
                    return;
                }
            }
            if e.op == EOp::In {
                if let Some(l) = &e.left {
                    expr_to_sql(l, out);
                    out.push_str(" IN (");
                    if let Some(a) = &e.args {
                        for (i, it) in a.items.iter().enumerate() {
                            if i > 0 {
                                out.push_str(", ");
                            }
                            expr_to_sql(&it.expr, out);
                        }
                    }
                    out.push(')');
                    return;
                }
            }
            // 通用形态：二元/一元
            if let Some(l) = &e.left {
                if let Some(r) = &e.right {
                    expr_to_sql(l, out);
                    if let Some(op) = e.op.infix() {
                        out.push(' ');
                        out.push_str(op);
                        out.push(' ');
                    } else {
                        out.push(' ');
                    }
                    expr_to_sql(r, out);
                    return;
                }
                // 一元
                match e.op {
                    EOp::Not => out.push_str("NOT "),
                    EOp::Bitnot => out.push('~'),
                    EOp::Uminus => out.push('-'),
                    EOp::Uplus => out.push('+'),
                    EOp::Isnull => {
                        expr_to_sql(l, out);
                        out.push_str(" ISNULL");
                        return;
                    }
                    EOp::Notnull => {
                        expr_to_sql(l, out);
                        out.push_str(" NOTNULL");
                        return;
                    }
                    _ => {}
                }
                expr_to_sql(l, out);
                return;
            }
            if e.op == EOp::Function {
                if let Some(t) = &e.tok {
                    out.push_str(&t.text);
                    out.push('(');
                    if e.distinct {
                        out.push_str("DISTINCT ");
                    }
                    if let Some(a) = &e.args {
                        for (i, it) in a.items.iter().enumerate() {
                            if i > 0 {
                                out.push_str(", ");
                            }
                            expr_to_sql(&it.expr, out);
                        }
                    }
                    out.push(')');
                    if let Some(f) = &e.filter {
                        out.push_str(" FILTER (WHERE ");
                        expr_to_sql(f, out);
                        out.push(')');
                    }
                    if let Some(w) = &e.window {
                        if let Some(n) = &w.name {
                            out.push_str(" OVER ");
                            ident(&n.text, out);
                        } else {
                            out.push_str(" OVER (");
                            window_to_sql(w, out);
                            out.push(')');
                        }
                    }
                    return;
                }
            }
            out.push_str("/*?*/");
        }
    }
}

fn window_to_sql(w: &WindowDef, out: &mut String) {
    if let Some(p) = &w.partition {
        out.push_str("PARTITION BY ");
        list_to_sql(p, out);
        out.push(' ');
    }
    if let Some(o) = &w.order_by {
        out.push_str("ORDER BY ");
        list_to_sql(o, out);
        out.push(' ');
    }
    if let Some(f) = &w.frame {
        out.push_str(&format!(
            "{} ",
            match f.mode {
                FrameMode::Range => "RANGE",
                FrameMode::Rows => "ROWS",
                FrameMode::Groups => "GROUPS",
            }
        ));
        if f.end.is_some() {
            out.push_str("BETWEEN ");
        }
        match f.start.kind {
            BoundKind::UnboundedPreceding => out.push_str("UNBOUNDED PRECEDING"),
            BoundKind::Preceding => {
                if let Some(e) = &f.start.expr {
                    expr_to_sql(e, out);
                    out.push(' ');
                }
                out.push_str("PRECEDING");
            }
            BoundKind::CurrentRow => out.push_str("CURRENT ROW"),
            _ => {}
        }
        if let Some(b) = &f.end {
            out.push_str(" AND ");
            match b.kind {
                BoundKind::CurrentRow => out.push_str("CURRENT ROW"),
                BoundKind::UnboundedFollowing => out.push_str("UNBOUNDED FOLLOWING"),
                BoundKind::Following => {
                    out.push_str("FOLLOWING ");
                    if let Some(e) = &b.expr {
                        expr_to_sql(e, out);
                    }
                }
                _ => {}
            }
        }
        if let Some(x) = f.exclude {
            out.push_str(&format!(
                " EXCLUDE {}",
                match x {
                    Exclude::NoOthers => "NO OTHERS",
                    Exclude::CurrentRow => "CURRENT ROW",
                    Exclude::Group => "GROUP",
                    Exclude::Ties => "TIES",
                }
            ));
        }
    }
}

fn list_to_sql(l: &ExprList, out: &mut String) {
    for (i, it) in l.items.iter().enumerate() {
        if i > 0 {
            out.push_str(", ");
        }
        expr_to_sql(&it.expr, out);
        if let Some(n) = &it.name {
            out.push_str(" AS ");
            ident(&n.text, out);
        }
        if let Some(d) = it.sort_order {
            out.push_str(match d {
                SortDir::Asc => " ASC",
                SortDir::Desc => " DESC",
            });
        }
        if let Some(n) = it.sort_nulls {
            out.push_str(match n {
                NullsSort::First => " NULLS FIRST",
                NullsSort::Last => " NULLS LAST",
            });
        }
    }
}

fn select_to_sql(s: &Select, out: &mut String) {
    if let Some(w) = &s.with {
        out.push_str("WITH ");
        if w.recursive {
            out.push_str("RECURSIVE ");
        }
        for (i, c) in w.ctes.iter().enumerate() {
            if i > 0 {
                out.push_str(", ");
            }
            ident(&c.name.text, out);
            if let Some(cols) = &c.columns {
                out.push('(');
                out.push_str(&cols.items.iter().map(|x| x.text.clone()).collect::<Vec<_>>().join(", "));
                out.push(')');
            }
            match c.materialized {
                Some(true) => out.push_str(" AS MATERIALIZED ("),
                Some(false) => out.push_str(" AS NOT MATERIALIZED ("),
                None => out.push_str(" AS ("),
            }
            select_to_sql(&c.select, out);
            out.push(')');
        }
        out.push(' ');
    }
    if s.values.is_some() {
        let rows = s.values.as_ref().unwrap();
        for (i, row) in rows.iter().enumerate() {
            if i == 0 {
                out.push_str("VALUES (");
            } else {
                out.push_str(", (");
            }
            list_to_sql(row, out);
            out.push(')');
        }
    } else {
        // 复合链：先渲染 prior，再本体的连接词
        if let (Some(p), Some(op)) = (&s.prior, s.op) {
            select_to_sql(p, out);
            out.push_str(match op {
                CompoundOp::Union => " UNION ",
                CompoundOp::UnionAll => " UNION ALL ",
                CompoundOp::Except => " EXCEPT ",
                CompoundOp::Intersect => " INTERSECT ",
            });
        }
        out.push_str("SELECT ");
        if s.distinct == Some(true) {
            out.push_str("DISTINCT ");
        }
        list_to_sql(&s.cols, out);
        if let Some(f) = &s.from {
            out.push_str(" FROM ");
            // sqlite3 语义：item[k].jointype 描述 k 与 k+1 之间的连接
            for (i, it) in f.items.iter().enumerate() {
                if i > 0 {
                    let prev_jt = f.items[i - 1].jointype.0;
                    let flags = if prev_jt & JoinFlags::CROSS != 0 {
                        " CROSS JOIN "
                    } else if prev_jt & JoinFlags::LEFT != 0 {
                        " LEFT JOIN "
                    } else if prev_jt & (JoinFlags::INNER | JoinFlags::LINNER) != 0 {
                        " JOIN "
                    } else {
                        ", "
                    };
                    out.push_str(flags);
                }
                if let Some(t) = &it.table {
                    if let Some(d) = &it.db {
                        ident(&d.text, out);
                        out.push('.');
                    }
                    ident(&t.text, out);
                } else if let Some(sub) = &it.select {
                    out.push('(');
                    select_to_sql(sub, out);
                    out.push(')');
                }
                if let Some(a) = &it.alias {
                    out.push_str(" AS ");
                    ident(&a.text, out);
                }
                if let Some(ib) = &it.indexed_by {
                    out.push_str(&format!(" INDEXED BY {}", ib.text));
                }
                if it.not_indexed {
                    out.push_str(" NOT INDEXED");
                }
                if let Some(o) = &it.on {
                    out.push_str(" ON ");
                    expr_to_sql(o, out);
                }
            }
        }
        if let Some(w) = &s.where_ {
            out.push_str(" WHERE ");
            expr_to_sql(w, out);
        }
        if let Some(g) = &s.group_by {
            out.push_str(" GROUP BY ");
            list_to_sql(g, out);
        }
        if let Some(h) = &s.having {
            out.push_str(" HAVING ");
            expr_to_sql(h, out);
        }
        if !s.window_defs.is_empty() {
            out.push_str(" WINDOW ");
            for (i, w) in s.window_defs.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                if let Some(n) = &w.defined_as {
                    ident(&n.text, out);
                    out.push_str(" AS (");
                    window_to_sql(w, out);
                    out.push(')');
                }
            }
        }
        if let Some(o) = &s.order_by {
            out.push_str(" ORDER BY ");
            list_to_sql(o, out);
        }
        if let Some(l) = &s.limit {
            out.push_str(" LIMIT ");
            expr_to_sql(l, out);
            if let Some(o) = &s.offset {
                out.push_str(" OFFSET ");
                expr_to_sql(o, out);
            }
        }
    }
}

/// SET 列表：name = expr 形态。
fn setlist_to_sql(l: &ExprList, out: &mut String) {
    for (i, it) in l.items.iter().enumerate() {
        if i > 0 {
            out.push_str(", ");
        }
        if let Some(n) = &it.name {
            out.push_str(&n.text);
            out.push_str(" = ");
        }
        expr_to_sql(&it.expr, out);
    }
}

fn batch_to_sql(b: &Batch) -> String {
    let mut out = String::new();
    for (i, s) in b.stmts.iter().enumerate() {
        if i > 0 {
            out.push_str("; ");
        }
        match s {
            SltCmd::Select(s) => select_to_sql(s, &mut out),
            SltCmd::Insert(i) => {
                out.push_str("INSERT");
                if let Some(or) = &i.replace_or {
                    out.push_str(match or {
                        OnConflictAction::Rollback => " OR ROLLBACK",
                        OnConflictAction::Abort => " OR ABORT",
                        OnConflictAction::Fail => " OR FAIL",
                        OnConflictAction::Ignore => " OR IGNORE",
                        OnConflictAction::Replace => " OR REPLACE",
                    });
                }
                out.push_str(" INTO ");
                if let Some(d) = &i.db {
                    ident(&d.text, &mut out);
                    out.push('.');
                }
                ident(&i.table.text, &mut out);
                if let Some(c) = &i.columns {
                    out.push_str(" (");
                    for (k, x) in c.items.iter().enumerate() {
                        if k > 0 {
                            out.push_str(", ");
                        }
                        ident(&x.text, &mut out);
                    }
                    out.push(')');
                }
                if i.default_values {
                    out.push_str(" DEFAULT VALUES");
                } else if let Some(src) = &i.source {
                    out.push(' ');
                    select_to_sql(src, &mut out);
                }
                if let Some(r) = &i.returning {
                    out.push_str(" RETURNING ");
                    list_to_sql(r, &mut out);
                }
                if let Some(u) = &i.upsert {
                    out.push_str(" ON CONFLICT");
                    if let Some(t) = &u.target {
                        out.push_str(" (");
                        list_to_sql(t, &mut out);
                        out.push(')');
                    }
                    if let Some(tw) = &u.target_where {
                        out.push_str(" WHERE ");
                        expr_to_sql(tw, &mut out);
                    }
                    match &u.update {
                        Some((sets, w)) => {
                            out.push_str(" DO UPDATE SET ");
                            list_to_sql(sets, &mut out);
                            if let Some(w) = w {
                                out.push_str(" WHERE ");
                                expr_to_sql(w, &mut out);
                            }
                        }
                        None => out.push_str(" DO NOTHING"),
                    }
                }
            }
            SltCmd::Update(u) => {
                out.push_str("UPDATE ");
                ident(&u.table.text, &mut out);
                out.push_str(" SET ");
                setlist_to_sql(&u.sets, &mut out);
                if let Some(w) = &u.where_ {
                    out.push_str(" WHERE ");
                    expr_to_sql(w, &mut out);
                }
            }
            SltCmd::Delete(d) => {
                out.push_str("DELETE FROM ");
                ident(&d.table.text, &mut out);
                if let Some(w) = &d.where_ {
                    out.push_str(" WHERE ");
                    expr_to_sql(w, &mut out);
                }
            }
            SltCmd::Begin { .. } => out.push_str("BEGIN"),
            SltCmd::Commit { .. } => out.push_str("COMMIT"),
            _ => out.push_str("/*unparsed*/"),
        }
    }
    out
}

