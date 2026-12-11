//! MySQL GROUP BY / HAVING / 聚合函数片 golden：`GroupByClause` /
//! `HavingClause` / `AggregateFuncExpr` 的 AST 形状与字节位置、GROUP BY
//! 单/多键与 `WITH ROLLUP`、HAVING 复用 WHERE 表达式、聚合在 SELECT/HAVING
//! 中的接线、canonical unparse、`parse -> unparse -> parse` 同构，以及
//! 负例 span / 显式 Unsupported（聚合内 DISTINCT / ORDER BY / 窗口 OVER）。
//!
//! 账本：`docs/ACTION-TRANSLATION-MYSQL.md`（yyn 755–759、1468、1563/1572–1579、
//! 1749–1750、1861–1862 等）。

use dendro_parse::dialect::my::ast::{
    AggregateFuncExpr, ByItem, Expr, GroupByClause, HavingClause, Op, ParseTree, SelectStmt,
    Statement, Value,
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

fn field_expr(tree: &ParseTree) -> &Expr {
    let s = only_select(tree);
    s.fields.fields[0].expr.as_ref().expect("field expression")
}

fn group_by(tree: &ParseTree) -> &GroupByClause {
    only_select(tree).group_by.as_ref().expect("GROUP BY clause")
}

fn having(tree: &ParseTree) -> &HavingClause {
    only_select(tree).having.as_ref().expect("HAVING clause")
}

fn aggregate(e: &Expr) -> &AggregateFuncExpr {
    match e {
        Expr::AggregateFuncExpr(a) => a,
        other => panic!("expected AggregateFuncExpr, got {other:?}"),
    }
}

fn binary(e: &Expr) -> (Op, &Expr, &Expr, usize) {
    match e {
        Expr::BinaryOperationExpr(b) => (b.op, &b.l, &b.r, b.offset),
        other => panic!("expected BinaryOperationExpr, got {other:?}"),
    }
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

fn item_column(item: &ByItem) -> (&str, usize) {
    column(&item.expr)
}

/// canonical 输入：unparse 输出必须逐字节相同，且再解析 AST（含 pos/offset）同构。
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
fn aggregate_shapes_and_offsets() {
    // COUNT(*)：上游把 `*` 改写成合成 `ValueExpr(Int(1))`，offset 取 `*` 起点。
    let t = parse_ok("SELECT COUNT(*) FROM t");
    let a = aggregate(field_expr(&t));
    assert_eq!(a.f, "count");
    assert!(!a.distinct);
    assert_eq!(a.offset, 7, "COUNT token offset");
    assert_eq!(a.args.len(), 1);
    assert_eq!(value(&a.args[0]), (&Value::Int(1), 13));
    assert_roundtrip("SELECT COUNT(*) FROM t");

    // COUNT(expr)。
    let t = parse_ok("SELECT COUNT(a) FROM t");
    let a = aggregate(field_expr(&t));
    assert_eq!(a.f, "count");
    assert_eq!(a.offset, 7);
    assert_eq!(column(&a.args[0]), ("a", 13));
    assert_roundtrip("SELECT COUNT(a) FROM t");

    // 四个单参聚合：函数名 / 起点 / 实参位置逐项记录。
    let t = parse_ok("SELECT SUM(a), MIN(b), MAX(c), AVG(d) FROM t");
    let s = only_select(&t);
    assert_eq!(s.fields.fields.len(), 4);
    let expect = [
        ("sum", 7usize, "a", 11usize),
        ("min", 15, "b", 19),
        ("max", 23, "c", 27),
        ("avg", 31, "d", 35),
    ];
    for (i, (f, off, arg_name, arg_off)) in expect.iter().enumerate() {
        let a = aggregate(s.fields.fields[i].expr.as_ref().expect("expr"));
        assert_eq!(a.f, *f, "field {i}");
        assert!(!a.distinct);
        assert_eq!(a.offset, *off, "field {i} function offset");
        assert_eq!(column(&a.args[0]), (*arg_name, *arg_off), "field {i} argument");
    }
    assert_roundtrip("SELECT SUM(a), MIN(b), MAX(c), AVG(d) FROM t");

    // 聚合可以带别名（复用既有 FieldAsName 路径）。
    assert_roundtrip("SELECT COUNT(*) AS c FROM t");
    assert_eq!(
        assert_reparse_stable("SELECT AVG(a) total FROM t"),
        "SELECT AVG(a) AS total FROM t"
    );
}

#[test]
fn group_by_shapes_and_offsets() {
    // 单键。
    let t = parse_ok("SELECT a FROM t GROUP BY a");
    let g = group_by(&t);
    assert_eq!(g.pos, 16, "GROUP keyword offset");
    assert!(!g.rollup);
    assert_eq!(g.items.len(), 1);
    assert_eq!(item_column(&g.items[0]), ("a", 25));
    assert_eq!((g.items[0].desc, g.items[0].null_order), (false, true));
    assert_roundtrip("SELECT a FROM t GROUP BY a");

    // 多键。
    let t = parse_ok("SELECT a, b FROM t GROUP BY a, b");
    let g = group_by(&t);
    assert_eq!(g.pos, 19);
    let cols: Vec<(&str, usize)> = g.items.iter().map(item_column).collect();
    assert_eq!(cols, vec![("a", 28), ("b", 31)]);
    assert_roundtrip("SELECT a, b FROM t GROUP BY a, b");

    // 整数字面量：复用 ORDER BY 的 PositionExpr 改写（GROUP BY 1 = 第 1 列）。
    let t = parse_ok("SELECT a FROM t GROUP BY 1");
    match &group_by(&t).items[0].expr {
        Expr::PositionExpr(p) => {
            assert_eq!(p.n, 1);
            assert_eq!(p.pos, 25);
        }
        other => panic!("expected PositionExpr, got {other:?}"),
    }
    assert_roundtrip("SELECT a FROM t GROUP BY 1");

    // 显式方向（上游 ByList 与 ORDER BY 共用，GROUP BY 也可带 ASC/DESC）。
    let t = parse_ok("SELECT a FROM t GROUP BY a DESC");
    let item = &group_by(&t).items[0];
    assert!(item.desc);
    assert!(!item.null_order);
    assert_roundtrip("SELECT a FROM t GROUP BY a DESC");

    // WITH ROLLUP。
    let t = parse_ok("SELECT a FROM t GROUP BY a WITH ROLLUP");
    let g = group_by(&t);
    assert!(g.rollup);
    assert_eq!(g.pos, 16);
    assert_roundtrip("SELECT a FROM t GROUP BY a WITH ROLLUP");

    // 无 FROM 的 SELECT 也支持 GROUP BY（1704 臂接线）。
    let t = parse_ok("SELECT 1 GROUP BY 1");
    assert!(only_select(&t).group_by.is_some());
    assert_roundtrip("SELECT 1 GROUP BY 1");
}

#[test]
fn having_shapes_and_expression_reuse() {
    // HAVING 复用 WHERE 表达式（比较 + 聚合左操作数）。
    let t = parse_ok("SELECT a FROM t GROUP BY a HAVING COUNT(*) > 1");
    let h = having(&t);
    assert_eq!(h.offset, 27, "HAVING keyword offset");
    let (op, l, r, off) = binary(&h.expr);
    assert_eq!(op, Op::Gt);
    assert_eq!(off, 34, "expression starts at COUNT");
    let a = aggregate(l);
    assert_eq!((a.f.as_str(), a.offset), ("count", 34));
    assert_eq!(value(r), (&Value::Int(1), 45));
    assert_roundtrip("SELECT a FROM t GROUP BY a HAVING COUNT(*) > 1");

    // 无 GROUP BY 的 HAVING；多条件表达式（AND/OR 优先级复用 WHERE 片）。
    let t = parse_ok("SELECT a FROM t HAVING a > 1");
    assert_eq!(having(&t).offset, 16);
    assert_roundtrip("SELECT a FROM t HAVING a > 1");

    let t = parse_ok("SELECT a FROM t GROUP BY a HAVING SUM(a) > 1 AND COUNT(*) = 2");
    let (op, l, r, _) = binary(&having(&t).expr);
    assert_eq!(op, Op::LogicAnd);
    assert_eq!(binary(l).0, Op::Gt);
    assert_eq!(aggregate(binary(l).1).f, "sum");
    assert_eq!(binary(r).0, Op::Eq);
    assert_eq!(aggregate(binary(r).1).f, "count");
    assert_roundtrip("SELECT a FROM t GROUP BY a HAVING SUM(a) > 1 AND COUNT(*) = 2");

    // 无 FROM 的 SELECT：HAVING 由 SelectStmtBasic 接线。
    let t = parse_ok("SELECT 1 HAVING 1 = 1");
    assert_eq!(having(&t).offset, 9);
    assert_roundtrip("SELECT 1 HAVING 1 = 1");
}

#[test]
fn canonical_group_having_and_aggregates() {
    // 小写 / 多余空白 / 非 canonical 的 COUNT(1) 规范化。
    let text = assert_reparse_stable("select count(*) from t group by a having count(*) > 1");
    assert_eq!(text, "SELECT COUNT(*) FROM t GROUP BY a HAVING COUNT(*) > 1");

    assert_eq!(
        assert_reparse_stable("SELECT AVG( a ) FROM t"),
        "SELECT AVG(a) FROM t"
    );

    // COUNT(1) 与 COUNT(*) 上游同构（合成 ValueExpr(1)），canonical 输出 `COUNT(*)`。
    let t = parse_ok("SELECT COUNT(1) FROM t");
    assert_eq!(unparse(&t), "SELECT COUNT(*) FROM t");
    assert_eq!(t, parse_ok("SELECT COUNT(*) FROM t"));
    assert_roundtrip("SELECT COUNT(*) FROM t");

    // `WITH ROLLUP` 与 GROUP BY 的 canonical 拼写。
    assert_eq!(
        assert_reparse_stable("select a from t group by a with rollup"),
        "SELECT a FROM t GROUP BY a WITH ROLLUP"
    );

    for sql in [
        "SELECT COUNT(*) FROM t",
        "SELECT COUNT(a) FROM t",
        "SELECT SUM(a) FROM t GROUP BY b",
        "SELECT MIN(a), MAX(b), AVG(c) FROM t GROUP BY a, b",
        "SELECT a FROM t GROUP BY a, b WITH ROLLUP",
        "SELECT a FROM t GROUP BY 1, 2",
        "SELECT a FROM t WHERE a > 1 GROUP BY a HAVING COUNT(*) > 1 ORDER BY a LIMIT 10",
        "SELECT COUNT(*) FROM t1 JOIN t2 ON t1.a = t2.a GROUP BY t1.b HAVING SUM(t2.c) > 0",
        "SELECT COUNT(*) AS n FROM t GROUP BY a",
    ] {
        assert_roundtrip(sql);
    }
}

#[test]
fn group_having_keyword_identifiers() {
    // GROUP / HAVING / WITH 是 MySQL 保留字：裸写作列名是语法错误。
    for sql in [
        "SELECT group FROM t",
        "SELECT having FROM t",
        "SELECT with FROM t",
    ] {
        assert!(parse(sql).is_err(), "expected error for {sql:?}");
    }
    // GROUP BY 子句里也不能裸写这些保留字。
    assert!(parse("SELECT a FROM t GROUP BY group").is_err());

    // ROLLUP / SUM / MIN / MAX / AVG 是非保留字（UnReservedKeyword），
    // 裸写仍是列名；关键字 token 必须携带 ident 原文（不能是空串）。
    let t = parse_ok("SELECT rollup, sum, min, max, avg FROM t");
    let s = only_select(&t);
    let names: Vec<&str> = s
        .fields
        .fields
        .iter()
        .map(|f| column(f.expr.as_ref().expect("expr")).0)
        .collect();
    assert_eq!(names, vec!["rollup", "sum", "min", "max", "avg"]);

    // COUNT 没有同名关键字 token：不紧跟 `(` 时是普通标识符。
    let t = parse_ok("SELECT count FROM t");
    assert_eq!(column(field_expr(&t)), ("count", 7));

    // canonical unparse 对关键字/聚合名加反引号，再解析 AST 同构。
    let text = assert_reparse_stable("SELECT count, rollup, sum, min, max, avg FROM t");
    assert_eq!(
        text,
        "SELECT `count`, `rollup`, `sum`, `min`, `max`, `avg` FROM t"
    );
    assert_roundtrip("SELECT `count`, `rollup`, `sum`, `min`, `max`, `avg` FROM t");
    assert_roundtrip("SELECT `group`, `having`, `with` FROM t");
}

#[test]
fn negative_syntax_spans() {
    for (sql, start, end) in [
        // GROUP BY 后缺少表达式（错误定位在 `BY` token 上）。
        ("SELECT a FROM t GROUP BY", 22, 24),
        // 逗号后缺少第二键（定位在逗号上）。
        ("SELECT a FROM t GROUP BY a,", 26, 27),
        // HAVING 后缺少表达式。
        ("SELECT a FROM t GROUP BY a HAVING", 27, 33),
        // 聚合括号内缺少实参（定位在 `)` 上）。
        ("SELECT COUNT() FROM t", 13, 14),
        ("SELECT SUM() FROM t", 11, 12),
        // WITH ROLLUP 拼写不完整。
        ("SELECT a FROM t GROUP BY a WITH", 27, 31),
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

    // 聚合函数名与 `(` 之间有空隙时，COUNT 不是 builtin token（TiDB 同款）：
    // `SELECT COUNT (*) FROM t` 是语法错误，不会被静默当成 COUNT(*)。
    assert!(parse("SELECT COUNT (*) FROM t").is_err());
    // 空参 COUNT() / SUM() 已在上方形 span 断言。
    assert!(parse("SELECT AVG() FROM t").is_err());
    // 聚合只接受单参（COUNT 除外）；多参需要 FunctionCall 族（本片拒绝）。
    assert!(parse("SELECT SUM(a, b) FROM t").is_err());
}

#[test]
fn explicit_rejects_for_unsupported_aggregate_forms() {
    // (SQL, 产生式名, span start, span end)
    for (sql, production, start, end) in [
        // 聚合内 DISTINCT：COUNT(DISTINCT …) 走独立备选；SUM/MIN/MAX/AVG
        // 走 BuggyDefaultFalseDistinctOpt，动作里显式拒绝。
        (
            "SELECT COUNT(DISTINCT a) FROM t",
            "aggregate function DISTINCT",
            7,
            12,
        ),
        (
            "SELECT SUM(DISTINCT a) FROM t",
            "aggregate function DISTINCT",
            7,
            10,
        ),
        (
            "SELECT MIN(DISTINCT a) FROM t",
            "aggregate function DISTINCT",
            7,
            10,
        ),
        (
            "SELECT MAX(DISTINCT a) FROM t",
            "aggregate function DISTINCT",
            7,
            10,
        ),
        (
            "SELECT AVG(DISTINCT a) FROM t",
            "aggregate function DISTINCT",
            7,
            10,
        ),
        // 聚合内 ALL。
        (
            "SELECT COUNT(ALL a) FROM t",
            "aggregate function ALL",
            7,
            12,
        ),
        // 窗口 OVER：OptWindowingClause 非空臂显式拒绝。
        (
            "SELECT COUNT(*) OVER w FROM t",
            "aggregate function window (OVER)",
            16,
            22,
        ),
        (
            "SELECT SUM(a) OVER w FROM t",
            "aggregate function window (OVER)",
            14,
            20,
        ),
        // 聚合内 ORDER BY（GROUP_CONCAT 是上游唯一带 ORDER BY 的聚合形态）。
        (
            "SELECT GROUP_CONCAT(a ORDER BY b) FROM t",
            "aggregate function GROUP_CONCAT (ORDER BY inside aggregate)",
            7,
            19,
        ),
    ] {
        match parse(sql) {
            Err(ParseError::Unsupported { production: got, span }) => {
                assert_eq!(got, production, "wrong production for {sql:?}");
                assert_eq!(
                    (span.start.offset, span.end.offset),
                    (start, end),
                    "wrong span for {sql:?}: {span:?}"
                );
            }
            other => panic!("expected Unsupported for {sql:?}, got {other:?}"),
        }
    }
}
