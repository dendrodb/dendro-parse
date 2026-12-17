//! sltAST → SQL 重建（同方言直接还原；SQLite）。
//!
//! 与 MLIR 语义对齐：**同方言输入输出**在方言 IR/AST 上直接重建成 SQL；
//! 跨方言才需要 std 方言 lower/convert（见 dendro-sql pipeline / legalize）。
//!
//! 本模块是测试与网关同方言路径共用的规范渲染器：只保证**语义/结构**还原
//! （再解析后 AST 同构 + 不动点），不承诺与输入文本逐字节相同。
//!
//! 渲染规则：表达式按 SQLite 优先级加必要括号（括号在再解析时会被 SQLite
//! 语法消除，因此不影响结构同构）；DDL 覆盖列/表约束、外键动作、生成列、
//! WITHOUT ROWID/STRICT；DML 覆盖 OR 冲突子句、UPSERT 链、RETURNING、WITH。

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
        "SELECT" | "FROM" | "WHERE" | "GROUP" | "ORDER" | "BY" | "JOIN" | "ON" | "AS" | "IN"
            | "IS" | "NOT" | "AND" | "OR" | "CASE" | "WHEN" | "THEN" | "ELSE" | "END" | "UNION"
            | "ALL" | "DISTINCT" | "LIMIT" | "OFFSET" | "NULL" | "TRUE" | "FALSE" | "PRIMARY"
            | "KEY" | "UNIQUE" | "CHECK" | "DEFAULT" | "COLLATE" | "REFERENCES" | "CONSTRAINT"
            | "FOREIGN" | "TABLE" | "INDEX" | "VIEW" | "TRIGGER" | "CREATE" | "INSERT" | "UPDATE"
            | "DELETE" | "VALUES" | "WITH" | "RETURNING" | "CONFLICT" | "DO" | "SET"
    )
}

/// 运算符括号优先级（数值越大结合越紧）。
/// Render a SQLite expression AST node as SQL text (diagnostics/metadata use).
pub fn unparse_expr(e: &Expr) -> String {
    let mut out = String::new();
    expr_to_sql(e, &mut out);
    out
}

fn expr_prec(e: &Expr) -> u8 {
    use EOp::*;
    match e.op {
        Or => 1,
        And => 2,
        Not => 3,
        Is | Isnot | Eq | Ne | Gt | Ge | Lt | Le | LikeKw | Glob | Regexp | Match | In
        | Between | Truth => 4,
        Bitand | Bitor | Lshift | Rshift => 5,
        Plus | Minus => 6,
        Star | Slash | Rem => 7,
        Concat => 8,
        Ptr => 9,
        Collate => 10,
        Bitnot | Uminus | Uplus => 11,
        Isnull | Notnull => 12,
        _ => 20,
    }
}

fn expr_to_sql(e: &Expr, out: &mut String) {
    expr_ctx(e, out, 0);
}

/// 带最小结合力上下文的渲染：低于 min 时加括号（再解析会被消除）。
fn expr_ctx(e: &Expr, out: &mut String, min: u8) {
    if expr_prec(e) < min {
        out.push('(');
        expr_inner(e, out);
        out.push(')');
    } else {
        expr_inner(e, out);
    }
}

fn expr_inner(e: &Expr, out: &mut String) {
    use EOp::*;
    match e.op {
        Id | Column => {
            if let (Some(t), Some(tbl)) = (&e.tok, &e.table) {
                ident(&tbl.text, out);
                out.push('.');
                ident(&t.text, out);
            } else if let Some(t) = &e.tok {
                ident(&t.text, out);
            }
        }
        Integer | Float | QNumber => {
            if let Some(t) = &e.tok {
                out.push_str(&t.text);
            }
        }
        String => {
            if let Some(t) = &e.tok {
                out.push_str(&format!("'{}'", t.text.replace('\'', "''")));
            }
        }
        Blob => {
            if let Some(t) = &e.tok {
                out.push_str(&t.text);
            }
        }
        Null => {
            if let Some(t) = &e.tok {
                out.push_str(&t.text);
            } else {
                out.push_str("NULL");
            }
        }
        TrueFalse => {
            if let Some(t) = &e.tok {
                out.push_str(&t.text);
            }
        }
        CtimeKw => {
            if let Some(t) = &e.tok {
                out.push_str(&t.text);
            }
        }
        Variable => {
            if let Some(t) = &e.tok {
                out.push_str(&t.text);
            }
        }
        Asterisk => out.push('*'),
        Dot => {
            // a.b：TK_DOT(Id(a), Id(b))；a.b.c：嵌套 Dot；t.*：右为 Asterisk。
            if let (Some(l), Some(r)) = (&e.left, &e.right) {
                expr_to_sql(l, out);
                out.push('.');
                expr_to_sql(r, out);
            }
        }
        LikeKw | Glob | Regexp | Match => {
            if let Some(a) = &e.args {
                // 参数序 [rhs, lhs(, escape)]（上游 likeFunc 约定）：
                // 渲染为 lhs op rhs [ESCAPE esc]。
                let mut parts: Vec<&Expr> = a.items.iter().map(|it| &it.expr).collect();
                if parts.len() >= 2 {
                    parts.swap(0, 1);
                }
                if parts.len() >= 2 {
                    expr_ctx(parts[0], out, 4);
                    out.push(' ');
                    if let Some(t) = &e.tok {
                        out.push_str(&t.text);
                    } else {
                        out.push_str(match e.op {
                            LikeKw => "LIKE",
                            Glob => "GLOB",
                            Regexp => "REGEXP",
                            _ => "MATCH",
                        });
                    }
                    out.push(' ');
                    expr_ctx(parts[1], out, 5);
                    if let Some(e3) = parts.get(2) {
                        out.push_str(" ESCAPE ");
                        expr_ctx(e3, out, 5);
                    }
                }
            }
        }
        Between => {
            if let (Some(l), Some(a)) = (&e.left, &e.args) {
                if a.items.len() == 2 {
                    expr_ctx(l, out, 4);
                    out.push_str(" BETWEEN ");
                    expr_ctx(&a.items[0].expr, out, 5);
                    out.push_str(" AND ");
                    expr_ctx(&a.items[1].expr, out, 5);
                }
            }
        }
        Collate => {
            if let (Some(l), Some(r)) = (&e.left, &e.right) {
                expr_ctx(l, out, 10);
                out.push_str(" COLLATE ");
                if let Some(t) = &r.tok {
                    ident(&t.text, out);
                }
            }
        }
        Cast => {
            if let (Some(l), Some(t)) = (&e.left, &e.tok) {
                out.push_str("CAST(");
                expr_to_sql(l, out);
                out.push_str(" AS ");
                out.push_str(&t.text);
                out.push(')');
            }
        }
        Select => {
            if let Some(sub) = &e.select {
                out.push('(');
                select_to_sql(sub, out);
                out.push(')');
            }
        }
        Exists => {
            if let Some(sub) = &e.select {
                out.push_str("EXISTS (");
                select_to_sql(sub, out);
                out.push(')');
            }
        }
        In => {
            if let Some(l) = &e.left {
                expr_ctx(l, out, 4);
                out.push_str(" IN ");
                if let Some(sub) = &e.select {
                    if let Some(func) = single_table_func(sub) {
                        // expr IN table(args) 形态
                        if let Some(d) = &func.db {
                            ident(&d.text, out);
                            out.push('.');
                        }
                        if let Some(t) = &func.table {
                            ident(&t.text, out);
                        }
                        out.push('(');
                        if let Some(a) = &func.func_args {
                            list_to_sql(a, out);
                        }
                        out.push(')');
                    } else {
                        out.push('(');
                        select_to_sql(sub, out);
                        out.push(')');
                    }
                } else if let Some(a) = &e.args {
                    out.push('(');
                    list_to_sql(a, out);
                    out.push(')');
                }
            }
        }
        Vector => {
            if let Some(a) = &e.args {
                out.push('(');
                list_to_sql(a, out);
                out.push(')');
            }
        }
        Case => {
            out.push_str("CASE ");
            if let Some(l) = &e.left {
                expr_to_sql(l, out);
                out.push(' ');
            }
            if let Some(a) = &e.args {
                let mut items: Vec<&Expr> = a.items.iter().map(|it| &it.expr).collect();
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
            }
            out.push_str("END");
        }
        Raise => {
            // num：4=IGNORE；1=ROLLBACK 2=ABORT 3=FAIL（tok=消息）。
            match e.num {
                Some(4) => out.push_str("RAISE(IGNORE)"),
                Some(n) => {
                    out.push_str("RAISE(");
                    out.push_str(match n {
                        1 => "ROLLBACK",
                        2 => "ABORT",
                        3 => "FAIL",
                        _ => "ABORT",
                    });
                    if let Some(t) = &e.tok {
                        out.push_str(", '");
                        out.push_str(&t.text.replace('\'', "''"));
                        out.push('\'');
                    }
                    out.push(')');
                }
                None => out.push_str("RAISE(IGNORE)"),
            }
        }
        Function => {
            if let Some(t) = &e.tok {
                out.push_str(&t.text);
                out.push('(');
                if e.distinct {
                    out.push_str("DISTINCT ");
                }
                match &e.args {
                    Some(a) if !a.items.is_empty() => list_to_sql(a, out),
                    // f(*)：空参数 + num==1 表示星号（count(*) 等）
                    _ if e.num == Some(1) => out.push('*'),
                    _ => {}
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
            }
        }
        // 一元（前缀/后缀）
        Not | Bitnot | Uminus | Uplus => {
            let p = expr_prec(e);
            match e.op {
                Not => out.push_str("NOT "),
                Bitnot => out.push('~'),
                Uminus => out.push('-'),
                Uplus => out.push('+'),
                _ => {}
            }
            if let Some(l) = &e.left {
                expr_ctx(l, out, p + 1);
            }
        }
        Isnull | Notnull => {
            let p = expr_prec(e);
            if let Some(l) = &e.left {
                expr_ctx(l, out, p + 1);
            }
            out.push_str(if e.op == Isnull { " ISNULL" } else { " NOTNULL" });
        }
        // 通用二元
        _ => {
            if let (Some(l), Some(r)) = (&e.left, &e.right) {
                let p = expr_prec(e);
                expr_ctx(l, out, p);
                if let Some(op) = e.op.infix() {
                    out.push(' ');
                    out.push_str(op);
                    out.push(' ');
                    expr_ctx(r, out, p + 1);
                } else {
                    out.push(' ');
                    expr_ctx(r, out, p + 1);
                }
            } else if let Some(l) = &e.left {
                expr_to_sql(l, out);
            } else {
                out.push_str("/*?*/");
            }
        }
    }
}

/// 识别 `IN table(args)` 形态：Sel 仅含单个表值函数来源且无投影。
fn single_table_func(s: &Select) -> Option<&SrcItem> {
    if s.values.is_some() || s.prior.is_some() || !s.cols.items.is_empty() {
        return None;
    }
    let f = s.from.as_ref()?;
    if f.items.len() != 1 {
        return None;
    }
    let it = &f.items[0];
    if it.select.is_none() && it.func_args.is_some() {
        Some(it)
    } else {
        None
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
        out.push_str(match f.mode {
            FrameMode::Range => "RANGE ",
            FrameMode::Rows => "ROWS ",
            FrameMode::Groups => "GROUPS ",
        });
        if f.end.is_some() {
            out.push_str("BETWEEN ");
        }
        frame_bound_to_sql(&f.start, out);
        if let Some(b) = &f.end {
            out.push_str(" AND ");
            frame_bound_to_sql(b, out);
        }
        if let Some(x) = f.exclude {
            out.push_str(" EXCLUDE ");
            out.push_str(match x {
                Exclude::NoOthers => "NO OTHERS",
                Exclude::CurrentRow => "CURRENT ROW",
                Exclude::Group => "GROUP",
                Exclude::Ties => "TIES",
            });
        }
    }
}

fn frame_bound_to_sql(b: &FrameBound, out: &mut String) {
    match b.kind {
        BoundKind::UnboundedPreceding => out.push_str("UNBOUNDED PRECEDING"),
        BoundKind::UnboundedFollowing => out.push_str("UNBOUNDED FOLLOWING"),
        BoundKind::CurrentRow => out.push_str("CURRENT ROW"),
        BoundKind::Preceding => {
            if let Some(e) = &b.expr {
                expr_to_sql(e, out);
                out.push(' ');
            }
            out.push_str("PRECEDING");
        }
        BoundKind::Following => {
            if let Some(e) = &b.expr {
                expr_to_sql(e, out);
                out.push(' ');
            }
            out.push_str("FOLLOWING");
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

fn idlist_to_sql(l: &IdList, out: &mut String) {
    for (i, s) in l.items.iter().enumerate() {
        if i > 0 {
            out.push_str(", ");
        }
        ident(&s.text, out);
    }
}

fn with_to_sql(w: &With, out: &mut String) {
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
            idlist_to_sql(cols, out);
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
}

fn compound_op_str(op: CompoundOp) -> &'static str {
    match op {
        CompoundOp::Union => " UNION ",
        CompoundOp::UnionAll => " UNION ALL ",
        CompoundOp::Except => " EXCEPT ",
        CompoundOp::Intersect => " INTERSECT ",
    }
}

fn select_to_sql(s: &Select, out: &mut String) {
    if let Some(w) = &s.with {
        with_to_sql(w, out);
        out.push(' ');
    }
    if let Some(rows) = &s.values {
        if let (Some(p), Some(op)) = (&s.prior, s.op) {
            select_to_sql(p, out);
            out.push_str(compound_op_str(op));
        }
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
        if let (Some(p), Some(op)) = (&s.prior, s.op) {
            select_to_sql(p, out);
            out.push_str(compound_op_str(op));
        }
        out.push_str("SELECT ");
        match s.distinct {
            Some(true) => out.push_str("DISTINCT "),
            Some(false) => out.push_str("ALL "),
            None => {}
        }
        list_to_sql(&s.cols, out);
        if let Some(f) = &s.from {
            out.push_str(" FROM ");
            from_to_sql(f, out);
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

/// 连接关键字：从左侧项 jointype 位重建（与 joinop 位一一对应）。
fn push_join(flags: JoinFlags, out: &mut String) {
    let f = flags.0;
    if f & JoinFlags::CROSS != 0 {
        out.push_str(" CROSS JOIN ");
        return;
    }
    out.push(' ');
    if f & JoinFlags::NATURAL != 0 {
        out.push_str("NATURAL ");
    }
    let left = f & JoinFlags::LEFT != 0;
    let right = f & JoinFlags::RIGHT != 0;
    if left && right {
        out.push_str("FULL ");
    } else if left {
        out.push_str("LEFT ");
    } else if right {
        out.push_str("RIGHT ");
    }
    if f & JoinFlags::OUTER != 0 && !(left && right) {
        out.push_str("OUTER ");
    }
    if !left && !right && f & (JoinFlags::INNER | JoinFlags::LINNER) != 0 {
        out.push_str("INNER ");
    }
    out.push_str("JOIN ");
}

fn from_to_sql(f: &SrcList, out: &mut String) {
    for (i, it) in f.items.iter().enumerate() {
        if i > 0 {
            push_join(f.items[i - 1].jointype, out);
        }
        src_item_to_sql(it, out);
    }
}

/// 括号来源列表（FROM (a JOIN b)）产生的子 Select：仅含 from、无投影。
fn is_nested_from(s: &Select) -> bool {
    s.values.is_none()
        && s.prior.is_none()
        && s.cols.items.is_empty()
        && s.from.is_some()
        && s.where_.is_none()
        && s.group_by.is_none()
        && s.having.is_none()
        && s.order_by.is_none()
        && s.limit.is_none()
        && s.window_defs.is_empty()
}

fn src_item_to_sql(it: &SrcItem, out: &mut String) {
    if let Some(sub) = &it.select {
        out.push('(');
        if is_nested_from(sub) {
            if let Some(f) = &sub.from {
                from_to_sql(f, out);
            }
        } else {
            select_to_sql(sub, out);
        }
        out.push(')');
    } else if let Some(t) = &it.table {
        if let Some(d) = &it.db {
            ident(&d.text, out);
            out.push('.');
        }
        ident(&t.text, out);
        if let Some(a) = &it.func_args {
            out.push('(');
            list_to_sql(a, out);
            out.push(')');
        }
    }
    if let Some(a) = &it.alias {
        out.push_str(" AS ");
        ident(&a.text, out);
    }
    if let Some(ib) = &it.indexed_by {
        out.push_str(" INDEXED BY ");
        ident(&ib.text, out);
    }
    if it.not_indexed {
        out.push_str(" NOT INDEXED");
    }
    if let Some(u) = &it.using {
        out.push_str(" USING (");
        idlist_to_sql(u, out);
        out.push(')');
    }
    if let Some(o) = &it.on {
        out.push_str(" ON ");
        expr_to_sql(o, out);
    }
}

/// SET 列表：name = expr 形态。
fn setlist_to_sql(l: &ExprList, out: &mut String) {
    for (i, it) in l.items.iter().enumerate() {
        if i > 0 {
            out.push_str(", ");
        }
        if let Some(n) = &it.name {
            ident(&n.text, out);
            out.push_str(" = ");
        }
        expr_to_sql(&it.expr, out);
    }
}

fn onconf_str(a: OnConflictAction) -> &'static str {
    match a {
        OnConflictAction::Rollback => "ROLLBACK",
        OnConflictAction::Abort => "ABORT",
        OnConflictAction::Fail => "FAIL",
        OnConflictAction::Ignore => "IGNORE",
        OnConflictAction::Replace => "REPLACE",
    }
}

fn push_onconf(a: Option<OnConflictAction>, out: &mut String) {
    if let Some(a) = a {
        out.push_str(" ON CONFLICT ");
        out.push_str(onconf_str(a));
    }
}

fn fk_act_str(a: FkAct) -> &'static str {
    match a {
        FkAct::SetNull => "SET NULL",
        FkAct::SetDefault => "SET DEFAULT",
        FkAct::Cascade => "CASCADE",
        FkAct::Restrict => "RESTRICT",
        FkAct::NoAction => "NO ACTION",
    }
}

fn references_to_sql(fk: &FkClause, out: &mut String) {
    out.push_str("REFERENCES ");
    ident(&fk.target.text, out);
    if let Some(cols) = &fk.columns {
        out.push_str(" (");
        idlist_to_sql(cols, out);
        out.push(')');
    }
    for a in &fk.actions {
        match a {
            FkAction::Match(s) => {
                out.push_str(" MATCH ");
                ident(&s.text, out);
            }
            FkAction::OnDelete(a) => {
                out.push_str(" ON DELETE ");
                out.push_str(fk_act_str(*a));
            }
            FkAction::OnInsert(a) => {
                out.push_str(" ON INSERT ");
                out.push_str(fk_act_str(*a));
            }
            FkAction::OnUpdate(a) => {
                out.push_str(" ON UPDATE ");
                out.push_str(fk_act_str(*a));
            }
        }
    }
    match fk.defer {
        Some(FkDefer::NotDeferred) => out.push_str(" DEFERRABLE"),
        Some(FkDefer::InitiallyDeferred) => out.push_str(" DEFERRABLE INITIALLY DEFERRED"),
        Some(FkDefer::InitiallyImmediate) => out.push_str(" DEFERRABLE INITIALLY IMMEDIATE"),
        None => {}
    }
}

fn is_term_literal(e: &Expr) -> bool {
    use EOp::*;
    match e.op {
        Integer | Float | QNumber | String | Blob | Null | TrueFalse | CtimeKw | Variable => true,
        Uminus | Uplus => e.left.as_ref().map(|l| is_term_literal(l)).unwrap_or(false),
        _ => false,
    }
}

fn default_to_sql(e: &Expr, out: &mut String) {
    // SQLite 的 DEFAULT term 仅接受字面量/项；复杂表达式需括号。
    if is_term_literal(e) {
        expr_to_sql(e, out);
    } else {
        out.push('(');
        expr_to_sql(e, out);
        out.push(')');
    }
}

fn sort_suffix(sort: Option<SortDir>, out: &mut String) {
    if let Some(s) = sort {
        out.push_str(match s {
            SortDir::Asc => " ASC",
            SortDir::Desc => " DESC",
        });
    }
}

fn col_constraint_to_sql(c: &ColumnConstraint, out: &mut String) {
    if let Some(n) = &c.name {
        out.push_str("CONSTRAINT ");
        ident(&n.text, out);
        out.push(' ');
    }
    match &c.kind {
        ColumnConstraintKind::NotNull => out.push_str("NOT NULL"),
        ColumnConstraintKind::Primary { autoincrement, sort } => {
            out.push_str("PRIMARY KEY");
            sort_suffix(*sort, out);
            push_onconf(c.on_conflict, out);
            if *autoincrement {
                out.push_str(" AUTOINCREMENT");
            }
            return;
        }
        ColumnConstraintKind::Unique { sort } => {
            out.push_str("UNIQUE");
            sort_suffix(*sort, out);
        }
        ColumnConstraintKind::Check(e) => {
            out.push_str("CHECK (");
            expr_to_sql(e, out);
            out.push(')');
            return;
        }
        ColumnConstraintKind::Default(e) => {
            out.push_str("DEFAULT ");
            default_to_sql(e, out);
            return;
        }
        ColumnConstraintKind::Collate(n) => {
            out.push_str("COLLATE ");
            ident(&n.text, out);
            return;
        }
        ColumnConstraintKind::References(fk) => {
            references_to_sql(fk, out);
            return;
        }
        ColumnConstraintKind::Generated { expr, stored } => {
            out.push_str("GENERATED ALWAYS AS (");
            expr_to_sql(expr, out);
            out.push(')');
            if *stored {
                out.push_str(" STORED");
            }
            return;
        }
    }
    push_onconf(c.on_conflict, out);
}

fn type_to_sql(t: &TypeName, out: &mut String) {
    out.push_str(&t.text);
    if let Some(n) = &t.n {
        out.push('(');
        expr_to_sql(n, out);
        if let Some(m) = &t.m {
            out.push(',');
            expr_to_sql(m, out);
        }
        out.push(')');
    }
}

fn column_def_to_sql(c: &ColumnDef, out: &mut String) {
    ident(&c.name.text, out);
    if let Some(t) = &c.type_ {
        out.push(' ');
        type_to_sql(t, out);
    }
    for cst in &c.constraints {
        out.push(' ');
        col_constraint_to_sql(cst, out);
    }
}

fn table_constraint_to_sql(c: &TableConstraint, out: &mut String) {
    match c {
        TableConstraint::Primary { name, columns, on_conflict, .. } => {
            if let Some(n) = name {
                out.push_str("CONSTRAINT ");
                ident(&n.text, out);
                out.push(' ');
            }
            out.push_str("PRIMARY KEY (");
            list_to_sql(columns, out);
            out.push(')');
            push_onconf(*on_conflict, out);
        }
        TableConstraint::Unique { name, columns, on_conflict, .. } => {
            if let Some(n) = name {
                out.push_str("CONSTRAINT ");
                ident(&n.text, out);
                out.push(' ');
            }
            out.push_str("UNIQUE (");
            list_to_sql(columns, out);
            out.push(')');
            push_onconf(*on_conflict, out);
        }
        TableConstraint::Check { name, expr, on_conflict, .. } => {
            if let Some(n) = name {
                out.push_str("CONSTRAINT ");
                ident(&n.text, out);
                out.push(' ');
            }
            out.push_str("CHECK (");
            expr_to_sql(expr, out);
            out.push(')');
            push_onconf(*on_conflict, out);
        }
        TableConstraint::ForeignKey { name, columns, fk, .. } => {
            if let Some(n) = name {
                out.push_str("CONSTRAINT ");
                ident(&n.text, out);
                out.push(' ');
            }
            out.push_str("FOREIGN KEY (");
            idlist_to_sql(columns, out);
            out.push_str(") ");
            references_to_sql(fk, out);
        }
    }
}

fn create_table_to_sql(t: &CreateTable, out: &mut String) {
    out.push_str("CREATE ");
    if t.temp {
        out.push_str("TEMP ");
    }
    out.push_str("TABLE ");
    if t.if_not_exists {
        out.push_str("IF NOT EXISTS ");
    }
    if let Some(d) = &t.db {
        ident(&d.text, out);
        out.push('.');
    }
    ident(&t.name.text, out);
    if let Some(sel) = &t.select {
        out.push_str(" AS ");
        select_to_sql(sel, out);
        return;
    }
    out.push_str(" (");
    for (i, e) in t.body.iter().enumerate() {
        if i > 0 {
            out.push_str(", ");
        }
        match e {
            TableElem::Column(c) => column_def_to_sql(c, out),
            TableElem::Constraint(c) => table_constraint_to_sql(c, out),
        }
    }
    out.push(')');
    if t.without_rowid && t.strict {
        out.push_str(" WITHOUT ROWID, STRICT");
    } else if t.without_rowid {
        out.push_str(" WITHOUT ROWID");
    } else if t.strict {
        out.push_str(" STRICT");
    }
}

fn create_index_to_sql(i: &CreateIndex, out: &mut String) {
    out.push_str("CREATE ");
    if i.unique {
        out.push_str("UNIQUE ");
    }
    out.push_str("INDEX ");
    if i.if_not_exists {
        out.push_str("IF NOT EXISTS ");
    }
    if let Some(d) = &i.db {
        ident(&d.text, out);
        out.push('.');
    }
    ident(&i.name.text, out);
    out.push_str(" ON ");
    ident(&i.table.text, out);
    out.push_str(" (");
    list_to_sql(&i.columns, out);
    out.push(')');
    if let Some(w) = &i.where_ {
        out.push_str(" WHERE ");
        expr_to_sql(w, out);
    }
}

fn create_view_to_sql(v: &CreateView, out: &mut String) {
    out.push_str("CREATE ");
    if v.temp {
        out.push_str("TEMP ");
    }
    out.push_str("VIEW ");
    if v.if_not_exists {
        out.push_str("IF NOT EXISTS ");
    }
    if let Some(d) = &v.db {
        ident(&d.text, out);
        out.push('.');
    }
    ident(&v.name.text, out);
    if let Some(cols) = &v.columns {
        out.push_str(" (");
        idlist_to_sql(cols, out);
        out.push(')');
    }
    out.push_str(" AS ");
    select_to_sql(&v.select, out);
}

fn trigger_step_to_sql(s: &TriggerStep, out: &mut String) {
    match s {
        TriggerStep::Update { or, db, table, sets, from, where_ } => {
            out.push_str("UPDATE ");
            if let Some(o) = or {
                out.push_str("OR ");
                out.push_str(onconf_str(*o));
                out.push(' ');
            }
            if let Some(d) = db {
                ident(&d.text, out);
                out.push('.');
            }
            ident(&table.text, out);
            out.push_str(" SET ");
            setlist_to_sql(sets, out);
            if let Some(f) = from {
                out.push_str(" FROM ");
                from_to_sql(f, out);
            }
            if let Some(w) = where_ {
                out.push_str(" WHERE ");
                expr_to_sql(w, out);
            }
        }
        TriggerStep::Insert { or, db, table, columns, select, upsert } => {
            out.push_str("INSERT ");
            if let Some(o) = or {
                out.push_str("OR ");
                out.push_str(onconf_str(*o));
                out.push(' ');
            }
            out.push_str("INTO ");
            if let Some(d) = db {
                ident(&d.text, out);
                out.push('.');
            }
            ident(&table.text, out);
            if let Some(c) = columns {
                out.push_str(" (");
                idlist_to_sql(c, out);
                out.push(')');
            }
            out.push(' ');
            select_to_sql(select, out);
            if let Some(u) = upsert {
                upsert_to_sql(u, out);
            }
        }
        TriggerStep::Delete { db, table, where_ } => {
            out.push_str("DELETE FROM ");
            if let Some(d) = db {
                ident(&d.text, out);
                out.push('.');
            }
            ident(&table.text, out);
            if let Some(w) = where_ {
                out.push_str(" WHERE ");
                expr_to_sql(w, out);
            }
        }
        TriggerStep::Select(sel) => select_to_sql(sel, out),
    }
}

fn create_trigger_to_sql(t: &CreateTrigger, out: &mut String) {
    out.push_str("CREATE ");
    if t.temp {
        out.push_str("TEMP ");
    }
    out.push_str("TRIGGER ");
    if t.if_not_exists {
        out.push_str("IF NOT EXISTS ");
    }
    if let Some(d) = &t.db {
        ident(&d.text, out);
        out.push('.');
    }
    ident(&t.name.text, out);
    out.push(' ');
    if t.instead {
        out.push_str("INSTEAD OF ");
    } else if t.before {
        out.push_str("BEFORE ");
    } else {
        out.push_str("AFTER ");
    }
    if t.delete {
        out.push_str("DELETE ");
    } else if t.insert {
        out.push_str("INSERT ");
    } else {
        out.push_str("UPDATE ");
        if let Some(cols) = &t.update_of {
            out.push_str("OF ");
            idlist_to_sql(cols, out);
            out.push(' ');
        }
    }
    out.push_str("ON ");
    ident(&t.table.text, out);
    out.push(' ');
    if t.for_each_row {
        out.push_str("FOR EACH ROW ");
    }
    if let Some(w) = &t.when {
        out.push_str("WHEN ");
        expr_to_sql(w, out);
        out.push(' ');
    }
    out.push_str("BEGIN ");
    for step in &t.body {
        trigger_step_to_sql(step, out);
        out.push_str("; ");
    }
    out.push_str("END");
}

fn drop_to_sql(d: &Drop, out: &mut String) {
    out.push_str("DROP ");
    out.push_str(match d.kind {
        DropKind::Table => "TABLE ",
        DropKind::View => "VIEW ",
        DropKind::Index => "INDEX ",
        DropKind::Trigger => "TRIGGER ",
    });
    if d.if_exists {
        out.push_str("IF EXISTS ");
    }
    if let Some(db) = &d.db {
        ident(&db.text, out);
        out.push('.');
    }
    ident(&d.name.text, out);
}

fn pragma_to_sql(p: &Pragma, out: &mut String) {
    out.push_str("PRAGMA ");
    if let Some(db) = &p.db {
        ident(&db.text, out);
        out.push('.');
    }
    ident(&p.name.text, out);
    match &p.value {
        Some(PragmaValue::Eq(e)) => {
            out.push_str(" = ");
            expr_to_sql(e, out);
        }
        Some(PragmaValue::Args(a)) => {
            out.push('(');
            if let Some(a) = a {
                list_to_sql(a, out);
            }
            out.push(')');
        }
        None => {}
    }
}

fn qualified_name(db: &Option<SStr>, name: &Option<SStr>, out: &mut String) {
    if let Some(d) = db {
        ident(&d.text, out);
        if let Some(n) = name {
            out.push('.');
            ident(&n.text, out);
        }
    } else if let Some(n) = name {
        ident(&n.text, out);
    }
}

fn schema_table(db: &Option<SStr>, name: &SStr, out: &mut String) {
    if let Some(d) = db {
        ident(&d.text, out);
        out.push('.');
    }
    ident(&name.text, out);
}

fn upsert_to_sql(u: &Upsert, out: &mut String) {
    let mut cur = Some(u);
    while let Some(u) = cur {
        out.push_str(" ON CONFLICT");
        if let Some(t) = &u.target {
            out.push_str(" (");
            list_to_sql(t, out);
            out.push(')');
        }
        if let Some(tw) = &u.target_where {
            out.push_str(" WHERE ");
            expr_to_sql(tw, out);
        }
        match &u.update {
            Some((sets, w)) => {
                out.push_str(" DO UPDATE SET ");
                setlist_to_sql(sets, out);
                if let Some(w) = w {
                    out.push_str(" WHERE ");
                    expr_to_sql(w, out);
                }
            }
            None => out.push_str(" DO NOTHING"),
        }
        cur = u.next.as_deref();
    }
}

fn insert_to_sql(i: &Insert, out: &mut String) {
    if let Some(w) = &i.with {
        with_to_sql(w, out);
        out.push(' ');
    }
    out.push_str("INSERT");
    if let Some(or) = &i.replace_or {
        out.push_str(" OR ");
        out.push_str(onconf_str(*or));
    }
    out.push_str(" INTO ");
    if let Some(d) = &i.db {
        ident(&d.text, out);
        out.push('.');
    }
    ident(&i.table.text, out);
    if let Some(a) = &i.alias {
        out.push_str(" AS ");
        ident(&a.text, out);
    }
    if let Some(c) = &i.columns {
        out.push_str(" (");
        idlist_to_sql(c, out);
        out.push(')');
    }
    if i.default_values {
        out.push_str(" DEFAULT VALUES");
    } else if let Some(src) = &i.source {
        out.push(' ');
        select_to_sql(src, out);
    }
    if let Some(u) = &i.upsert {
        upsert_to_sql(u, out);
    }
    if let Some(r) = &i.returning {
        out.push_str(" RETURNING ");
        list_to_sql(r, out);
    }
}

fn update_to_sql(u: &Update, out: &mut String) {
    if let Some(w) = &u.with {
        with_to_sql(w, out);
        out.push(' ');
    }
    out.push_str("UPDATE ");
    if let Some(or) = &u.replace_or {
        out.push_str("OR ");
        out.push_str(onconf_str(*or));
        out.push(' ');
    }
    if let Some(d) = &u.db {
        ident(&d.text, out);
        out.push('.');
    }
    ident(&u.table.text, out);
    if let Some(a) = &u.alias {
        out.push_str(" AS ");
        ident(&a.text, out);
    }
    if let Some(ib) = &u.indexed_by {
        out.push_str(" INDEXED BY ");
        ident(&ib.text, out);
    }
    if u.not_indexed {
        out.push_str(" NOT INDEXED");
    }
    out.push_str(" SET ");
    setlist_to_sql(&u.sets, out);
    if let Some(f) = &u.from {
        out.push_str(" FROM ");
        from_to_sql(f, out);
    }
    if let Some(w) = &u.where_ {
        out.push_str(" WHERE ");
        expr_to_sql(w, out);
    }
    if let Some(r) = &u.returning {
        out.push_str(" RETURNING ");
        list_to_sql(r, out);
    }
}

fn delete_to_sql(d: &Delete, out: &mut String) {
    if let Some(w) = &d.with {
        with_to_sql(w, out);
        out.push(' ');
    }
    out.push_str("DELETE FROM ");
    if let Some(db) = &d.db {
        ident(&db.text, out);
        out.push('.');
    }
    ident(&d.table.text, out);
    if let Some(a) = &d.alias {
        out.push_str(" AS ");
        ident(&a.text, out);
    }
    if let Some(ib) = &d.indexed_by {
        out.push_str(" INDEXED BY ");
        ident(&ib.text, out);
    }
    if d.not_indexed {
        out.push_str(" NOT INDEXED");
    }
    if let Some(w) = &d.where_ {
        out.push_str(" WHERE ");
        expr_to_sql(w, out);
    }
    if let Some(r) = &d.returning {
        out.push_str(" RETURNING ");
        list_to_sql(r, out);
    }
}

fn cmd_to_sql(s: &SltCmd, out: &mut String) {
    match s {
        SltCmd::Select(s) => select_to_sql(s, out),
        SltCmd::Insert(i) => insert_to_sql(i, out),
        SltCmd::Update(u) => update_to_sql(u, out),
        SltCmd::Delete(d) => delete_to_sql(d, out),
        SltCmd::CreateTable(t) => create_table_to_sql(t, out),
        SltCmd::CreateIndex(i) => create_index_to_sql(i, out),
        SltCmd::CreateView(v) => create_view_to_sql(v, out),
        SltCmd::CreateTrigger(t) => create_trigger_to_sql(t, out),
        SltCmd::Drop(d) => drop_to_sql(d, out),
        SltCmd::Pragma(p) => pragma_to_sql(p, out),
        SltCmd::Begin { kind, name } => {
            out.push_str("BEGIN");
            match kind {
                Some(TxKind::Deferred) => out.push_str(" DEFERRED"),
                Some(TxKind::Immediate) => out.push_str(" IMMEDIATE"),
                Some(TxKind::Exclusive) => out.push_str(" EXCLUSIVE"),
                None => {}
            }
            if let Some(n) = name {
                out.push_str(" TRANSACTION ");
                ident(&n.text, out);
            }
        }
        SltCmd::Commit { name } => {
            out.push_str("COMMIT");
            if let Some(n) = name {
                out.push_str(" TRANSACTION ");
                ident(&n.text, out);
            }
        }
        SltCmd::Rollback { name, to_savepoint: _, to_name } => {
            out.push_str("ROLLBACK");
            if let Some(n) = name {
                out.push_str(" TRANSACTION ");
                ident(&n.text, out);
            }
            if let Some(n) = to_name {
                out.push_str(" TO ");
                ident(&n.text, out);
            }
        }
        SltCmd::Savepoint(n) => {
            out.push_str("SAVEPOINT ");
            ident(&n.text, out);
        }
        SltCmd::Release { name } => {
            out.push_str("RELEASE ");
            ident(&name.text, out);
        }
        SltCmd::Attach { expr, db, key } => {
            out.push_str("ATTACH ");
            expr_to_sql(expr, out);
            out.push_str(" AS ");
            ident(&db.text, out);
            if let Some(k) = key {
                out.push_str(" KEY ");
                expr_to_sql(k, out);
            }
        }
        SltCmd::Detach { expr } => {
            out.push_str("DETACH ");
            expr_to_sql(expr, out);
        }
        SltCmd::Analyze { db, name } => {
            out.push_str("ANALYZE");
            if db.is_some() || name.is_some() {
                out.push(' ');
                qualified_name(db, name, out);
            }
        }
        SltCmd::Vacuum { db, into } => {
            out.push_str("VACUUM");
            if let Some(d) = db {
                out.push(' ');
                ident(&d.text, out);
            }
            if let Some(e) = into {
                out.push_str(" INTO ");
                expr_to_sql(e, out);
            }
        }
        SltCmd::Reindex { db, name } => {
            out.push_str("REINDEX");
            if db.is_some() || name.is_some() {
                out.push(' ');
                qualified_name(db, name, out);
            }
        }
        SltCmd::Explain { query_plan, cmd } => {
            out.push_str("EXPLAIN ");
            if *query_plan {
                out.push_str("QUERY PLAN ");
            }
            cmd_to_sql(cmd, out);
        }
        SltCmd::AlterRenameTable { db, name, new_name } => {
            out.push_str("ALTER TABLE ");
            schema_table(db, name, out);
            out.push_str(" RENAME TO ");
            ident(&new_name.text, out);
        }
        SltCmd::AlterAddColumn { db, name, col } => {
            out.push_str("ALTER TABLE ");
            schema_table(db, name, out);
            out.push_str(" ADD COLUMN ");
            column_def_to_sql(col, out);
        }
        SltCmd::AlterDropColumn { db, name, col } => {
            out.push_str("ALTER TABLE ");
            schema_table(db, name, out);
            out.push_str(" DROP COLUMN ");
            ident(&col.text, out);
        }
        SltCmd::AlterRenameColumn { db, name, old, new } => {
            out.push_str("ALTER TABLE ");
            schema_table(db, name, out);
            out.push_str(" RENAME COLUMN ");
            ident(&old.text, out);
            out.push_str(" TO ");
            ident(&new.text, out);
        }
        SltCmd::Nop => {}
    }
}

fn batch_to_sql(b: &Batch) -> String {
    let mut out = String::new();
    for (i, s) in b.stmts.iter().enumerate() {
        if i > 0 {
            out.push_str("; ");
        }
        cmd_to_sql(s, &mut out);
    }
    out
}
