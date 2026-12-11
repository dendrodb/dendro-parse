//! MySQL 窗口/关键字函数片 golden：`OVER ()` / `OVER (PARTITION BY … [ORDER BY …]
//! [frame])`、命名 `WINDOW w AS (…)` / `OVER w`、帧（`ROWS/RANGE/GROUPS`、
//! `BETWEEN … AND …`、`UNBOUNDED/PRECEDING/FOLLOWING/CURRENT ROW`）、聚合
//! `DISTINCT`/`ALL`、`FILTER (WHERE …)`、关键字函数（`COALESCE`/`LEFT`/`RIGHT`/
//! `MOD`，`IFNULL`/`NULLIF` 为普通函数路径）与 `IS [NOT] TRUE/FALSE/UNKNOWN`。
//!
//! 断言 canonical unparse 与 `parse -> unparse -> parse` 的 ParseTree（含字节
//! offset）同构；非 canonical 输入只要求“规范化后是不动点”。负例覆盖仍显式
//! 拒绝/报语法错误的形态。
//!
//! 账本：`docs/ACTION-TRANSLATION-MYSQL.md`（窗口/关键字函数片）。

use dendro_parse::dialect::my::ast::{
    AggregateFuncExpr, Expr, FrameBoundType, FrameType, FuncCallExprType, IsTruthExpr, Op,
    ParseTree, SelectStmt, Statement, Value, WindowFuncExpr, WindowSpec,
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
    let sel = only_select(tree);
    sel.fields.fields[0].expr.as_ref().expect("field expression")
}

fn window(e: &Expr) -> &WindowFuncExpr {
    match e {
        Expr::WindowFuncExpr(w) => w,
        other => panic!("expected WindowFuncExpr, got {other:?}"),
    }
}

fn aggregate(e: &Expr) -> &AggregateFuncExpr {
    match e {
        Expr::AggregateFuncExpr(a) => a,
        other => panic!("expected AggregateFuncExpr, got {other:?}"),
    }
}

fn is_truth(e: &Expr) -> &IsTruthExpr {
    match e {
        Expr::IsTruthExpr(t) => t,
        other => panic!("expected IsTruthExpr, got {other:?}"),
    }
}

fn column_name(e: &Expr) -> &str {
    match e {
        Expr::ColumnNameExpr(c) => c.name.name.as_str(),
        other => panic!("expected ColumnNameExpr, got {other:?}"),
    }
}

/// canonical 输入：unparse 输出必须逐字节相同，且再解析 ParseTree 同构。
fn assert_roundtrip(canonical: &str) {
    let a = parse_ok(canonical);
    let text = unparse(&a);
    assert_eq!(text, canonical, "canonical unparse mismatch for {canonical:?}");
    let b = parse_ok(&text);
    assert_eq!(a, b, "ParseTree changed across parse->unparse->parse for {canonical:?}");
}

/// 非 canonical 输入：unparse 输出是不动点；返回 canonical 文本。
fn assert_stable(sql: &str) -> String {
    let a = parse_ok(sql);
    let text = unparse(&a);
    let b = parse_ok(&text);
    let text2 = unparse(&b);
    assert_eq!(text, text2, "unparse is not a fixed point for {sql:?}");
    assert_eq!(b, parse_ok(&text2), "canonical ParseTree unstable for {sql:?}");
    text
}

fn syntax_error(sql: &str) -> (usize, usize) {
    match parse(sql) {
        Err(ParseError::Syntax { span, .. }) => (span.start.offset, span.end.offset),
        other => panic!("expected Syntax error for {sql:?}, got {other:?}"),
    }
}

fn unsupported(sql: &str) -> (String, usize, usize) {
    match parse(sql) {
        Err(ParseError::Unsupported { production, span }) => {
            (production, span.start.offset, span.end.offset)
        }
        other => panic!("expected Unsupported for {sql:?}, got {other:?}"),
    }
}

#[test]
fn canonical_window_forms_roundtrip() {
    for sql in [
        // 具名窗口函数与空/别名/完整窗口规范。
        "SELECT ROW_NUMBER() OVER ()",
        "SELECT RANK() OVER (PARTITION BY a)",
        "SELECT DENSE_RANK() OVER ()",
        "SELECT CUME_DIST() OVER w FROM t WINDOW w AS (ORDER BY a)",
        "SELECT PERCENT_RANK() OVER (PARTITION BY a ORDER BY b)",
        "SELECT NTILE(4) OVER (PARTITION BY a)",
        "SELECT LEAD(a, 1) OVER (ORDER BY b) FROM t",
        "SELECT LAG(a, 1, 0) IGNORE NULLS OVER (ORDER BY b) FROM t",
        "SELECT FIRST_VALUE(a) OVER (PARTITION BY b) FROM t",
        "SELECT LAST_VALUE(a) OVER (ORDER BY b) FROM t",
        "SELECT NTH_VALUE(a, 2) FROM LAST OVER (ORDER BY b) FROM t",
        // 聚合窗口（有/无 DISTINCT）。
        "SELECT SUM(a) OVER (PARTITION BY b ORDER BY c) FROM t",
        "SELECT AVG(a) OVER (PARTITION BY b, c) FROM t",
        "SELECT MIN(a) OVER (ORDER BY b DESC) FROM t",
        "SELECT MAX(a) OVER (ORDER BY 1) FROM t",
        "SELECT COUNT(*) OVER (ORDER BY a ROWS 1 PRECEDING) FROM t",
        "SELECT COUNT(a) OVER (PARTITION BY b) FROM t",
        "SELECT SUM(DISTINCT a) OVER (PARTITION BY b) FROM t",
        // 帧：单边界/ BETWEEN / 三种单位。
        "SELECT SUM(a) OVER (ORDER BY b ROWS UNBOUNDED PRECEDING) FROM t",
        "SELECT SUM(a) OVER (ORDER BY b RANGE UNBOUNDED PRECEDING) FROM t",
        "SELECT SUM(a) OVER (ORDER BY b GROUPS BETWEEN 1 PRECEDING AND 2 FOLLOWING) FROM t",
        "SELECT SUM(a) OVER (ORDER BY b ROWS BETWEEN UNBOUNDED PRECEDING AND 1 FOLLOWING) FROM t",
        "SELECT SUM(a) OVER (ORDER BY b ROWS BETWEEN CURRENT ROW AND UNBOUNDED FOLLOWING) FROM t",
        // 命名 WINDOW 定义（含引用与多定义）。
        "SELECT SUM(a) OVER w FROM t WINDOW w AS (PARTITION BY b ORDER BY c)",
        "SELECT SUM(a) OVER (w ORDER BY c) FROM t WINDOW w AS (PARTITION BY b)",
        "SELECT SUM(a) OVER w1, SUM(b) OVER w2 FROM t WINDOW w1 AS (PARTITION BY a), w2 AS (ORDER BY b)",
        // 聚合 DISTINCT / ALL 与 FILTER。
        "SELECT COUNT(DISTINCT a) FROM t",
        "SELECT COUNT(DISTINCT a, b) FROM t",
        "SELECT SUM(DISTINCT a) FROM t",
        "SELECT COUNT(*) FILTER (WHERE a > 0) FROM t",
        "SELECT SUM(a) OVER (PARTITION BY b) FILTER (WHERE a > 0) FROM t",
        // 关键字函数（MOD 见非 canonical 测试）。
        "SELECT COALESCE(a, b, 1)",
        "SELECT IFNULL(a, b)",
        "SELECT NULLIF(a, b)",
        "SELECT LEFT(a, 1)",
        "SELECT RIGHT(a, 1)",
        // IS [NOT] TRUE/FALSE（UNKNOWN 规范化成 NULL）。
        "SELECT a IS TRUE",
        "SELECT a IS NOT TRUE",
        "SELECT a IS FALSE",
        "SELECT a IS NOT FALSE",
        "SELECT a IS NULL",
        "SELECT a IS NOT NULL",
    ] {
        assert_roundtrip(sql);
    }
}

#[test]
fn window_ast_shapes_and_offsets() {
    // OVER ()：WindowFuncExpr{name:"ROW_NUMBER", spec 全空}。
    let t = parse_ok("SELECT ROW_NUMBER() OVER ()");
    let w = window(field_expr(&t));
    assert_eq!(w.name, "ROW_NUMBER");
    assert!(w.args.is_empty());
    assert!(!w.distinct && !w.ignore_null && !w.from_last);
    assert_eq!(w.spec, WindowSpec { offset: 26, ..WindowSpec::default() });
    assert_eq!(w.offset, 7);

    // OVER (PARTITION BY a ORDER BY b) 的位置：PARTITION/ORDER 关键字起点。
    let t = parse_ok("SELECT RANK() OVER (PARTITION BY a ORDER BY b)");
    let w = window(field_expr(&t));
    let p = w.spec.partition_by.as_ref().expect("partition");
    assert_eq!(p.offset, 20);
    assert_eq!(column_name(&p.items[0].expr), "a");
    let o = w.spec.order_by.as_ref().expect("order");
    assert_eq!(o.pos, 35);
    assert_eq!(column_name(&o.items[0].expr), "b");

    // 帧：ROWS BETWEEN 1 PRECEDING AND CURRENT ROW（AST 的 End 为 CURRENT ROW）。
    let t = parse_ok(
        "SELECT SUM(a) OVER (ORDER BY b ROWS BETWEEN 1 PRECEDING AND CURRENT ROW) FROM t",
    );
    let w = window(field_expr(&t));
    let f = w.spec.frame.as_ref().expect("frame");
    assert_eq!(f.type_, FrameType::Rows);
    assert_eq!(f.extent.start.type_, FrameBoundType::Preceding);
    assert!(!f.extent.start.unbounded);
    match f.extent.start.expr.as_deref().expect("preceding expr") {
        Expr::ValueExpr(v) => assert_eq!(v.value, Value::Int(1)),
        other => panic!("expected ValueExpr, got {other:?}"),
    }
    assert_eq!(f.extent.end.type_, FrameBoundType::CurrentRow);

    // 命名窗口：SelectStmt.window_specs 与函数上的别名 spec 分开存储。
    let t = parse_ok("SELECT SUM(a) OVER w FROM t WINDOW w AS (PARTITION BY b)");
    let sel = only_select(&t);
    assert_eq!(sel.window_specs.len(), 1);
    assert_eq!(sel.window_specs[0].name, "w");
    assert_eq!(sel.window_specs[0].offset, 41);
    let w = window(field_expr(&t));
    assert!(w.spec.only_alias);
    assert_eq!(w.spec.name, "w");
    assert!(w.spec.partition_by.is_none());
}

#[test]
fn aggregate_distinct_all_and_filter() {
    let t = parse_ok("SELECT COUNT(DISTINCT a) FROM t");
    let a = aggregate(field_expr(&t));
    assert_eq!(a.f, "count");
    assert!(a.distinct);
    assert!(a.filter.is_none());
    assert_eq!(column_name(&a.args[0]), "a");

    let t = parse_ok("SELECT SUM(DISTINCT a) FROM t");
    assert!(aggregate(field_expr(&t)).distinct);

    let t = parse_ok("SELECT COUNT(*) FILTER (WHERE a > 0) FROM t");
    let a = aggregate(field_expr(&t));
    assert_eq!(a.f, "count");
    assert!(a.args.len() == 1);
    let filter = a.filter.as_deref().expect("filter");
    match filter {
        Expr::BinaryOperationExpr(b) => assert_eq!(b.op, Op::Gt),
        other => panic!("expected Gt, got {other:?}"),
    }

    // 窗口聚合的 FILTER（adapt 扩展：语法顺序为 OVER → FILTER）。
    let t = parse_ok("SELECT SUM(a) OVER (PARTITION BY b) FILTER (WHERE a > 0) FROM t");
    let w = window(field_expr(&t));
    assert_eq!(w.name, "sum");
    assert!(w.filter.is_some());
    assert!(w.spec.partition_by.is_some());

    // COUNT(ALL a) / SUM(ALL a) 与无修饰同构（canonical 去掉 ALL）。
    let text = assert_stable("SELECT COUNT(ALL a) FROM t");
    assert_eq!(text, "SELECT COUNT(a) FROM t");
    let text = assert_stable("SELECT SUM(ALL a) FROM t");
    assert_eq!(text, "SELECT SUM(a) FROM t");
}

#[test]
fn keyword_functions_and_mod() {
    // COALESCE/LEFT/RIGHT 构造 `Tp=Keyword` 的 FuncCallExpr（关键字裸写）。
    for (sql, name, argc) in [
        ("SELECT COALESCE(a, b, 1)", "COALESCE", 3),
        ("SELECT LEFT(a, 1)", "LEFT", 2),
        ("SELECT RIGHT(a, 1)", "RIGHT", 2),
    ] {
        let t = parse_ok(sql);
        match field_expr(&t) {
            Expr::FuncCallExpr(f) => {
                assert_eq!(f.tp, FuncCallExprType::Keyword);
                assert_eq!(f.fn_name, name);
                assert_eq!(f.args.len(), argc);
            }
            other => panic!("expected FuncCallExpr for {sql:?}, got {other:?}"),
        }
    }

    // IFNULL/NULLIF 不是关键字 token，走普通函数路径（Tp=Generic）。
    let t = parse_ok("SELECT IFNULL(a, b)");
    match field_expr(&t) {
        Expr::FuncCallExpr(f) => {
            assert_eq!(f.tp, FuncCallExprType::Generic);
            assert_eq!(f.fn_name, "IFNULL");
        }
        other => panic!("expected FuncCallExpr, got {other:?}"),
    }

    // MOD(a, b) 在上游折成 BinaryOperationExpr{Mod}，canonical 输出 `a % b`；
    // 位置随拼写变化，故只要求规范化后是不动点。
    let t = parse_ok("SELECT MOD(a, b)");
    match field_expr(&t) {
        Expr::BinaryOperationExpr(b) => {
            assert_eq!(b.op, Op::Mod);
            assert_eq!(column_name(&b.l), "a");
            assert_eq!(column_name(&b.r), "b");
        }
        other => panic!("expected BinaryOperationExpr, got {other:?}"),
    }
    assert_eq!(unparse(&t), "SELECT a % b");
    let text = assert_stable("SELECT MOD(a, b)");
    assert_eq!(text, "SELECT a % b");
}

#[test]
fn is_truth_and_unknown() {
    let t = parse_ok("SELECT a IS TRUE");
    let tr = is_truth(field_expr(&t));
    assert!(!tr.not);
    assert_eq!(tr.true_, 1);
    assert_eq!(tr.offset, 7);
    assert_eq!(column_name(&tr.expr), "a");

    let t = parse_ok("SELECT a IS NOT FALSE");
    let tr = is_truth(field_expr(&t));
    assert!(tr.not);
    assert_eq!(tr.true_, 0);

    // IS [NOT] UNKNOWN 折叠为 IS [NOT] NULL（上游同义）。
    for (sql, canonical) in [
        ("SELECT a IS UNKNOWN", "SELECT a IS NULL"),
        ("SELECT a IS NOT UNKNOWN", "SELECT a IS NOT NULL"),
    ] {
        let t = parse_ok(sql);
        match field_expr(&t) {
            Expr::IsNullExpr(n) => assert_eq!(n.not, sql.contains("NOT")),
            other => panic!("expected IsNullExpr for {sql:?}, got {other:?}"),
        }
        assert_eq!(assert_stable(sql), canonical);
    }
}

#[test]
fn non_canonical_window_forms_are_stable() {
    // BETWEEN … AND CURRENT ROW 与单边界同 AST，canonical 取单边界。
    let text = assert_stable(
        "SELECT SUM(a) OVER (ORDER BY b ROWS BETWEEN 1 PRECEDING AND CURRENT ROW) FROM t",
    );
    assert_eq!(text, "SELECT SUM(a) OVER (ORDER BY b ROWS 1 PRECEDING) FROM t");

    // `RESPECT NULLS` 与缺省同值，canonical 省略。
    let text = assert_stable("SELECT FIRST_VALUE(a) RESPECT NULLS OVER (ORDER BY b) FROM t");
    assert_eq!(text, "SELECT FIRST_VALUE(a) OVER (ORDER BY b) FROM t");

    // 普通函数 OVER（adapt 扩展）与具名窗口路径同节点。
    let text = assert_stable("SELECT foo(a) OVER (PARTITION BY a)");
    assert_eq!(text, "SELECT foo(a) OVER (PARTITION BY a)");
    let text = assert_stable("SELECT foo(a) OVER w");
    assert_eq!(text, "SELECT foo(a) OVER w");

    // 关键字/别名大小写与括号：`(w)` 的引用规范化为 `w` + 细节。
    let text = assert_stable("SELECT SUM(a) OVER (w) FROM t WINDOW w AS (PARTITION BY b)");
    assert_eq!(text, "SELECT SUM(a) OVER (w) FROM t WINDOW w AS (PARTITION BY b)");
}

#[test]
fn explicit_rejects_and_syntax_errors() {
    // 关键字函数族里未直译的名字仍显式 Unsupported（IF 是关键字 token）。
    let (production, start, end) = unsupported("SELECT IF(a, 1, 2)");
    assert_eq!(production, "function call (keyword)");
    assert_eq!((start, end), (7, 18));

    // 普通函数上的 FILTER 仍拒绝（聚合 FILTER 已直译）。
    let (production, start, end) = unsupported("SELECT foo(a) FILTER (WHERE a > 0)");
    assert_eq!(production, "function call FILTER clause");
    assert_eq!((start, end), (7, 13));

    // GROUP_CONCAT 的聚合内 ORDER BY 仍拒绝。
    let (production, _, _) = unsupported("SELECT GROUP_CONCAT(a ORDER BY b) FROM t");
    assert_eq!(production, "aggregate function GROUP_CONCAT (ORDER BY inside aggregate)");

    // 语法错误：缺 OVER、空 spec、缺帧终点、标准序 FILTER+OVER。
    for sql in [
        "SELECT ROW_NUMBER()",
        "SELECT SUM(a) OVER",
        "SELECT SUM(a) OVER (PARTITION BY)",
        "SELECT SUM(a) OVER (ROWS BETWEEN 1 PRECEDING)",
        "SELECT SUM(a) OVER (ROWS BETWEEN 1 PRECEDING AND)",
        "SELECT SUM(a) FILTER (WHERE a > 0) OVER w",
    ] {
        let _ = syntax_error(sql);
    }

    // `WINDOW`/`RANK` 等保留字裸写作列名是语法错误；反引号仍可用。
    let _ = syntax_error("SELECT window FROM t");
    let _ = syntax_error("SELECT rank FROM t");
    assert_roundtrip("SELECT `rank` FROM t");
}
