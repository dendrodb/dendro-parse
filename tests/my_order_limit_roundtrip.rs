//! MySQL ORDER/LIMIT 片 golden：SELECT 选项（DISTINCT/ALL）、ORDER BY
//! （ASC/DESC/缺省方向/位置引用）、LIMIT/OFFSET 的 AST 形状、字节位置、
//! canonical roundtrip 与负例 span / 显式拒绝。
//!
//! 账本：`docs/ACTION-TRANSLATION-MYSQL.md`（yyn 1395–1401、1406、1461–1462、
//! 1828–1841、1843、1851–1853 等）。

use dendro_parse::dialect::my::ast::{
    ByItem, Expr, Limit, OrderByClause, ParseTree, SelectStmt, Statement, Value,
};
use dendro_parse::dialect::my::{parse, unparse};
use dendro_parse::ParseError;

fn parse_ok(sql: &str) -> ParseTree {
    match parse(sql) {
        Ok(t) => t,
        Err(e) => panic!("expected parse OK for {sql:?}, got {e:?}"),
    }
}

fn only_select(tree: &ParseTree) -> &SelectStmt {
    assert_eq!(tree.stmts.len(), 1, "expected one statement: {tree:?}");
    match &tree.stmts[0] {
        Statement::Select(s) => s,
        other => panic!("expected Select, got {other:?}"),
    }
}

fn order_by(tree: &ParseTree) -> &OrderByClause {
    only_select(tree).order_by.as_ref().expect("ORDER BY clause")
}

fn limit(tree: &ParseTree) -> &Limit {
    only_select(tree).limit.as_ref().expect("LIMIT clause")
}

fn value(e: &Expr) -> (&Value, usize) {
    match e {
        Expr::ValueExpr(v) => (&v.value, v.offset),
        other => panic!("expected ValueExpr, got {other:?}"),
    }
}

fn column(e: &Expr) -> (&str, usize) {
    match e {
        Expr::ColumnNameExpr(c) => (&c.name.name, c.offset),
        other => panic!("expected ColumnNameExpr, got {other:?}"),
    }
}

/// canonical 输入：unparse 输出必须逐字节相同，且再解析 AST（含 pos）同构。
fn assert_roundtrip(canonical: &str) {
    let a = parse_ok(canonical);
    let text = unparse(&a);
    assert_eq!(text, canonical, "canonical unparse mismatch");
    let b = parse_ok(&text);
    assert_eq!(a, b, "AST changed across parse->unparse->parse for {canonical:?}");
}

/// 非 canonical 输入：只保证规范化后是稳定不动点。
fn assert_reparse_stable(sql: &str) -> String {
    let a = parse_ok(sql);
    let text = unparse(&a);
    let b = parse_ok(&text);
    let text2 = unparse(&b);
    assert_eq!(text, text2, "unparse is not a fixed point for {sql:?}");
    assert_eq!(b, parse_ok(&text2), "canonical AST unstable for {sql:?}");
    text
}

#[test]
fn select_options_distinct_and_all() {
    // SELECT DISTINCT ...
    let t = parse_ok("SELECT DISTINCT 1");
    let s = only_select(&t);
    assert!(s.distinct);
    assert!(s.select_stmt_opts.distinct);
    assert!(!s.select_stmt_opts.explicit_all);
    assert!(s.select_stmt_opts.sql_cache, "SQLCache defaults to true");
    assert_eq!(s.fields.fields[0].offset, 16);
    assert_roundtrip("SELECT DISTINCT 1");

    // SELECT ALL ...：Distinct=false，ExplicitAll=true。
    let t = parse_ok("SELECT ALL 1");
    let s = only_select(&t);
    assert!(!s.distinct);
    assert!(!s.select_stmt_opts.distinct);
    assert!(s.select_stmt_opts.explicit_all);
    assert_roundtrip("SELECT ALL 1");

    // 与 FROM / 表达式组合。
    assert_roundtrip("SELECT DISTINCT a FROM t");
    assert_roundtrip("SELECT ALL a, b FROM t");

    // DISTINCT 与 ALL 同时出现：上游报错（ALL/DISTINCT 不可共存）。
    match parse("SELECT ALL DISTINCT 1") {
        Err(ParseError::Syntax { message, .. }) => {
            assert!(
                message.contains("ALL and DISTINCT"),
                "unexpected message: {message}"
            );
        }
        other => panic!("expected Syntax error for ALL+DISTINCT, got {other:?}"),
    }

    // 大小写不敏感；canonical unparse 统一大写关键字。
    assert_reparse_stable("SELECT distinct 1");
    assert_reparse_stable("SELECT all 1");
    // 保留字不能裸用作列名；非保留字 `OFFSET` 可以（名词在测试下方覆盖）。
    assert_roundtrip("SELECT `all`, `distinct` FROM t");
}

#[test]
fn order_by_shapes_and_offsets() {
    // SELECT a FROM t ORDER BY a
    let t = parse_ok("SELECT a FROM t ORDER BY a");
    let ob = order_by(&t);
    assert_eq!(ob.pos, 16, "ORDER keyword offset");
    assert_eq!(ob.items.len(), 1);
    let ByItem { expr, desc, null_order, pos } = &ob.items[0];
    assert!(!desc);
    assert!(*null_order, "implicit direction has NullOrder=true");
    assert_eq!(*pos, 25);
    assert_eq!(column(expr), ("a", 25));
    assert_roundtrip("SELECT a FROM t ORDER BY a");

    // 显式 ASC：Desc=false 且 NullOrder=false（必须重建 ASC 才有同构 AST）。
    let t = parse_ok("SELECT a FROM t ORDER BY a ASC");
    let item = &order_by(&t).items[0];
    assert!(!item.desc);
    assert!(!item.null_order);
    assert_roundtrip("SELECT a FROM t ORDER BY a ASC");

    // 显式 DESC。
    let t = parse_ok("SELECT a FROM t ORDER BY a DESC");
    let item = &order_by(&t).items[0];
    assert!(item.desc);
    assert!(!item.null_order);
    assert_roundtrip("SELECT a FROM t ORDER BY a DESC");

    // 多项 + 混合方向；BY 之后的位置逐项记录。
    let t = parse_ok("SELECT a, b FROM t ORDER BY a ASC, b DESC");
    let ob = order_by(&t);
    assert_eq!(ob.items.len(), 2);
    let pos: Vec<usize> = ob.items.iter().map(|i| i.pos).collect();
    assert_eq!(pos, vec![28, 35]);
    assert_eq!((ob.items[0].desc, ob.items[0].null_order), (false, false));
    assert_eq!((ob.items[1].desc, ob.items[1].null_order), (true, false));
    assert_roundtrip("SELECT a, b FROM t ORDER BY a ASC, b DESC");

    // ORDER BY 整数字面量：上游改写为 PositionExpr（ORDER BY 1 = 第 1 列）。
    let t = parse_ok("SELECT a FROM t ORDER BY 1");
    match &order_by(&t).items[0].expr {
        Expr::PositionExpr(p) => {
            assert_eq!(p.n, 1);
            assert_eq!(p.pos, 25);
        }
        other => panic!("expected PositionExpr, got {other:?}"),
    }
    assert_roundtrip("SELECT a FROM t ORDER BY 1");

    // 无 FROM 的 SELECT 也支持 ORDER BY（1704 臂）。
    let t = parse_ok("SELECT 1 ORDER BY 1 DESC");
    assert!(only_select(&t).order_by.is_some());
    assert_roundtrip("SELECT 1 ORDER BY 1 DESC");

    // 表达式排序（WHERE 片节点）：order_by 项是完整表达式（括号节点）。
    assert_roundtrip("SELECT a FROM t ORDER BY (a)");
}

#[test]
fn limit_shapes_and_offsets() {
    // SELECT 1 LIMIT 5
    let t = parse_ok("SELECT 1 LIMIT 5");
    let lim = limit(&t);
    assert_eq!(lim.pos, 9, "LIMIT keyword offset");
    assert!(lim.offset.is_none());
    let (v, off) = value(lim.count.as_deref().expect("count"));
    assert_eq!((v, off), (&Value::Int(5), 15));
    assert_roundtrip("SELECT 1 LIMIT 5");

    // LIMIT offset, count
    let t = parse_ok("SELECT 1 LIMIT 2, 5");
    let lim = limit(&t);
    let (ov, ooff) = value(lim.offset.as_deref().expect("offset"));
    let (cv, coff) = value(lim.count.as_deref().expect("count"));
    assert_eq!((ov, ooff), (&Value::Int(2), 15));
    assert_eq!((cv, coff), (&Value::Int(5), 18));
    assert_roundtrip("SELECT 1 LIMIT 2, 5");

    // LIMIT count OFFSET offset：同一 AST，unparse 规范化为逗号形式。
    let t = parse_ok("SELECT 1 LIMIT 5 OFFSET 2");
    let lim = limit(&t);
    assert_eq!(value(lim.offset.as_deref().expect("offset")).0, &Value::Int(2));
    assert_eq!(value(lim.count.as_deref().expect("count")).0, &Value::Int(5));
    let canon = assert_reparse_stable("SELECT 1 LIMIT 5 OFFSET 2");
    assert_eq!(canon, "SELECT 1 LIMIT 2, 5");

    // LIMIT 0 合法。
    assert_roundtrip("SELECT 1 LIMIT 0");

    // 与 FROM / WHERE / ORDER BY 组合（1706 臂接线）。
    let t = parse_ok("SELECT a FROM t WHERE a > 1 ORDER BY a DESC LIMIT 10");
    let s = only_select(&t);
    assert!(s.where_clause.is_some());
    assert!(s.order_by.is_some());
    assert!(s.limit.is_some());
    assert_roundtrip("SELECT a FROM t WHERE a > 1 ORDER BY a DESC LIMIT 10");

    // OFFSET 形式 + ORDER BY：规范化后稳定。
    let canon =
        assert_reparse_stable("SELECT DISTINCT a FROM t ORDER BY a ASC LIMIT 3 OFFSET 4");
    assert_eq!(
        canon,
        "SELECT DISTINCT a FROM t ORDER BY a ASC LIMIT 4, 3"
    );
}

#[test]
fn full_clause_roundtrips() {
    for sql in [
        "SELECT DISTINCT a FROM t",
        "SELECT ALL a FROM t",
        "SELECT a FROM t ORDER BY a",
        "SELECT a FROM t ORDER BY a ASC, b DESC",
        "SELECT a FROM t LIMIT 1",
        "SELECT a FROM t LIMIT 2, 1",
        "SELECT DISTINCT a, b FROM t WHERE a = 1 ORDER BY b DESC, a ASC LIMIT 5",
        "SELECT 1 ORDER BY 1 LIMIT 1",
    ] {
        assert_roundtrip(sql);
    }
}

#[test]
fn keyword_identifiers_need_backticks() {
    // 新增保留字（ALL/ORDER/BY/ASC/DESC/LIMIT）裸写不再是列名。
    for sql in [
        "SELECT all FROM t",
        "SELECT order FROM t",
        "SELECT by FROM t",
        "SELECT asc FROM t",
        "SELECT desc FROM t",
        "SELECT limit FROM t",
    ] {
        assert!(parse(sql).is_err(), "expected error for {sql:?}");
    }
    // `OFFSET` 在上游是**非保留字**（UnReservedKeyword）：裸写仍是合法列名，
    // 名字由关键字 token 的 ident 载荷回填（不能是空串）。
    let t = parse_ok("SELECT offset FROM t");
    let f = &only_select(&t).fields.fields[0];
    assert_eq!(column(f.expr.as_ref().expect("expr")), ("offset", 7));
    // canonical unparse 对其加反引号；裸写不是 canonical 形式（反引号会改变
    // TableSource.offset），只要求规范化后稳定，canonical 形式再走 AST 同构。
    let text = unparse(&t);
    assert_eq!(text, "SELECT `offset` FROM t");
    assert_eq!(unparse(&parse_ok(&text)), text);
    assert_roundtrip("SELECT `offset` FROM t");

    // 反引号形式仍是标识符，canonical unparse 保留反引号。
    assert_roundtrip("SELECT `all`, `order`, `by`, `asc`, `desc`, `limit`, `offset` FROM t");

    // `ESCAPE`（WHERE 片加入的关键字）同为非保留字：名字不再是空串
    // （修复：关键字 token 现在携带 ident 载荷）。
    let t = parse_ok("SELECT escape FROM t");
    let f = &only_select(&t).fields.fields[0];
    assert_eq!(column(f.expr.as_ref().expect("expr")), ("escape", 7));
}

#[test]
fn negative_syntax_spans() {
    for (sql, start, end) in [
        // ORDER BY 后缺少表达式（错误定位在 `BY` token 上）。
        ("SELECT 1 ORDER BY", 15, 17),
        // 逗号后缺少第二项（定位在逗号上）。
        ("SELECT 1 ORDER BY 1,", 19, 20),
        // LIMIT 后缺少数字。
        ("SELECT 1 LIMIT", 9, 14),
        // 逗号后缺少 count（定位在逗号上）。
        ("SELECT 1 LIMIT 1,", 16, 17),
        // OFFSET 后缺少数字。
        ("SELECT 1 LIMIT 1 OFFSET", 17, 23),
    ] {
        match parse(sql) {
            Err(ParseError::Syntax { span, .. }) => {
                assert_eq!(
                    (span.start.offset, span.end.offset),
                    (start, end),
                    "wrong span for {sql:?}: {span:?}"
                );
            }
            other => panic!("expected Syntax error for {sql:?}, got {other:?}"),
        }
    }
}

#[test]
fn unsupported_and_rejected_limit_forms() {
    // 小数不是 LengthNum（NUM 只有整数）——语法错误，不静默截断。
    assert!(parse("SELECT 1 LIMIT 1.5").is_err());
    assert!(parse("SELECT 1 LIMIT 'x'").is_err());
    assert!(parse("SELECT 1 LIMIT 1 OFFSET 2 OFFSET 3").is_err());
    // 显式 ASC/DESC 之外的排序修饰（NULLS FIRST 等）未词法化：语法错误。
    assert!(parse("SELECT 1 ORDER BY 1 NULLS FIRST").is_err());
}
