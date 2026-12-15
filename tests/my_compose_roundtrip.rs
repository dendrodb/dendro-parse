//! MySQL 查询组合片 golden：`WITH [RECURSIVE]`/CTE（SELECT/UPDATE/DELETE 与
//! INSERT … SELECT）、FROM 派生表、标量/`IN`/`EXISTS`/`ANY|SOME|ALL` 子查询、
//! 比较算子对子查询、嵌套组合；canonical unparse 与
//! `parse -> unparse -> parse` AST（含字节位置）同构。
//!
//! 递归 CTE 只做**语法结构性**支持（记录 `is_recursive`、canonical 输出
//! `RECURSIVE`），解析器不校验递归体；派生表缺别名在解析层显式拒绝。
//!
//! 账本：`docs/ACTION-TRANSLATION-MYSQL.md`（查询组合片）。

use dendro_parse::dialect::my::ast::{
    Expr, Op, ParseTree, ResultSetNode, SelectStmt, Statement, UpdateStmt,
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

fn only_update(tree: &ParseTree) -> &UpdateStmt {
    assert_eq!(tree.stmts.len(), 1, "expected one statement: {tree:?}");
    match &tree.stmts[0] {
        Statement::Update(s) => s,
        other => panic!("expected Update, got {other:?}"),
    }
}

fn field_expr(tree: &ParseTree) -> &Expr {
    only_select(tree).fields.fields[0].expr.as_ref().expect("field expr")
}

fn where_expr(tree: &ParseTree) -> &Expr {
    only_select(tree).where_clause.as_ref().expect("WHERE expr")
}

/// canonical 输入：unparse 输出必须逐字节相同，且再解析 AST（含 offset）同构。
fn assert_roundtrip(canonical: &str) {
    let a = parse_ok(canonical);
    let text = unparse(&a);
    assert_eq!(text, canonical, "canonical unparse mismatch");
    let b = parse_ok(&text);
    assert_eq!(a, b, "AST changed across parse->unparse->parse for {canonical:?}");
}

/// 非 canonical 输入：规范化后必须是稳定不动点，并返回 canonical 文本。
fn assert_reparse_stable(sql: &str) -> String {
    let a = parse_ok(sql);
    let text = unparse(&a);
    let b = parse_ok(&text);
    let text2 = unparse(&b);
    assert_eq!(text, text2, "unparse is not a fixed point for {sql:?}");
    assert_eq!(b, parse_ok(&text2), "canonical AST unstable for {sql:?}");
    text
}

fn unsupported(sql: &str) -> (String, usize, usize) {
    match parse(sql) {
        Err(ParseError::Unsupported { production, span }) => {
            (production, span.start.offset, span.end.offset)
        }
        other => panic!("expected Unsupported for {sql:?}, got {other:?}"),
    }
}

fn subquery(e: &Expr) -> &dendro_parse::dialect::my::ast::SubqueryExpr {
    match e {
        Expr::SubqueryExpr(s) => s,
        other => panic!("expected SubqueryExpr, got {other:?}"),
    }
}

// ---------------------------------------------------------------- WITH / CTE

#[test]
fn cte_select_shape_and_roundtrip() {
    let sql = "WITH x AS (SELECT 1) SELECT * FROM x";
    let t = parse_ok(sql);
    let sel = only_select(&t);
    let w = sel.with.as_ref().expect("WITH clause");
    assert_eq!(w.ctes.len(), 1);
    assert_eq!(w.ctes[0].name, "x");
    assert!(w.ctes[0].col_name_list.is_empty());
    assert!(!w.is_recursive);
    assert_eq!(w.ctes[0].offset, 5);
    match w.ctes[0].query.query.as_ref() {
        ResultSetNode::Select(inner) => assert_eq!(inner.fields.fields.len(), 1),
        other => panic!("expected Select CTE query, got {other:?}"),
    }
    assert_roundtrip(sql);
}

#[test]
fn cte_column_list_and_chain() {
    let sql = "WITH c1(a, b) AS (SELECT 1, 2), c2 AS (SELECT * FROM c1) SELECT * FROM c2";
    let t = parse_ok(sql);
    let w = only_select(&t).with.as_ref().expect("WITH clause");
    assert_eq!(w.ctes.len(), 2);
    assert_eq!(w.ctes[0].name, "c1");
    assert_eq!(w.ctes[0].col_name_list, vec!["a".to_string(), "b".to_string()]);
    assert_eq!(w.ctes[1].name, "c2");
    assert!(w.ctes[1].col_name_list.is_empty());
    assert_roundtrip(sql);
}

#[test]
fn cte_recursive_is_structural_only() {
    let sql = "WITH RECURSIVE x AS (SELECT 1) SELECT * FROM x";
    let t = parse_ok(sql);
    let w = only_select(&t).with.as_ref().expect("WITH clause");
    assert!(w.is_recursive);
    assert!(w.ctes[0].is_recursive);
    assert_roundtrip(sql);

    // 自引用递归体只验证语法结构（不执行、不校验终止条件）。
    let sql = "WITH RECURSIVE x AS (SELECT 1 UNION ALL SELECT n + 1 FROM x) SELECT * FROM x";
    let t = parse_ok(sql);
    let w = only_select(&t).with.as_ref().expect("WITH clause");
    assert!(w.is_recursive);
    assert_roundtrip(sql);
}

#[test]
fn cte_with_set_operation_and_braces() {
    assert_roundtrip("WITH x AS (SELECT 1 UNION ALL SELECT 2) SELECT * FROM x");
    assert_roundtrip("WITH x AS (SELECT 1) SELECT * FROM x UNION ALL SELECT 2");
    // `WITH … (SELECT …)`：WITH 在括号外（WithBeforeBraces）。
    assert_roundtrip("WITH x AS (SELECT 1) (SELECT * FROM x)");
    // `(WITH … SELECT …)`：WITH 在括号内。
    assert_roundtrip("SELECT * FROM t WHERE a = (WITH x AS (SELECT 1) SELECT * FROM x)");
}

#[test]
fn cte_in_update_and_delete() {
    assert_roundtrip("WITH x AS (SELECT 1) UPDATE t SET a = 1");
    let t = parse_ok("WITH x AS (SELECT 1) UPDATE t SET a = 1");
    assert!(only_update(&t).with.is_some());

    assert_roundtrip("WITH x AS (SELECT 1) DELETE FROM t WHERE a IN (SELECT a FROM x)");
    assert_roundtrip("WITH RECURSIVE x AS (SELECT 1) DELETE FROM t");
}

#[test]
fn cte_in_insert_select() {
    // TiDB 语法把 WITH 放在 INSERT 的查询操作数位置（`INSERT INTO t WITH …`）。
    assert_roundtrip("INSERT INTO t WITH x AS (SELECT 1) SELECT * FROM x");
    assert_roundtrip("INSERT INTO t (a) WITH x AS (SELECT 1) SELECT * FROM x");
}

// ------------------------------------------------------------- derived tables

#[test]
fn derived_table_with_alias() {
    let sql = "SELECT * FROM (SELECT 1 AS a) AS d";
    let t = parse_ok(sql);
    let from = only_select(&t).from.as_ref().expect("FROM");
    let left = from.table_refs.left.as_deref().expect("left");
    match left {
        ResultSetNode::TableSource(ts) => {
            assert_eq!(ts.as_name, "d");
            assert_eq!(ts.offset, 14);
            match ts.source.as_ref() {
                ResultSetNode::Select(inner) => {
                    assert_eq!(inner.fields.fields[0].as_name, "a");
                }
                other => panic!("expected derived Select, got {other:?}"),
            }
        }
        other => panic!("expected TableSource, got {other:?}"),
    }
    assert_roundtrip(sql);
    // 省略 AS 的别名会规范化为 AS。
    assert_eq!(
        assert_reparse_stable("SELECT * FROM (SELECT 1 AS a) d"),
        "SELECT * FROM (SELECT 1 AS a) AS d"
    );
}

#[test]
fn joined_derived_tables() {
    assert_roundtrip(
        "SELECT * FROM t JOIN (SELECT a FROM u) AS d ON t.a = d.a",
    );
    assert_roundtrip(
        "SELECT * FROM (SELECT 1 AS a) AS x, (SELECT 2 AS b) AS y",
    );
    assert_roundtrip(
        "SELECT * FROM (SELECT 1 UNION SELECT 2) AS d",
    );
    assert_roundtrip(
        "SELECT * FROM t LEFT JOIN (SELECT * FROM u WHERE a IN (SELECT b FROM v)) AS d ON t.a = d.a",
    );
}

#[test]
fn derived_table_alias_opt_is_upstream_faithful() {
    // 上游 `TableAsNameOpt` 可选：无别名派生表自聚合/JOIN 剩余片起直译
    // （AST `as_name` 为空串，canonical 保持无别名形态；不再拒绝）。
    assert_roundtrip("SELECT * FROM (SELECT 1)");
    assert_roundtrip("SELECT * FROM t JOIN (SELECT 1) ON TRUE");
    // 片 38：括号表引用 `(t1)` 直译（`Join.explicit_parens`）；MySQL 不接受
    // `(t1) AS a`（括号表引用无别名位）。
    assert_roundtrip("SELECT * FROM (t1)");
    assert_roundtrip("SELECT * FROM (t1, t2)");
    assert_roundtrip("SELECT * FROM (t1 JOIN t2 ON TRUE)");
    assert!(matches!(parse("SELECT * FROM (t1) AS a"), Err(ParseError::Syntax { .. })));
}

// ------------------------------------------------------- subquery expressions

#[test]
fn scalar_subquery_expressions() {
    assert_roundtrip("SELECT (SELECT 1)");
    let t = parse_ok("SELECT (SELECT 1)");
    let s = subquery(field_expr(&t));
    assert_eq!(s.offset, 7);
    match s.query.as_ref() {
        ResultSetNode::Select(inner) => assert_eq!(inner.fields.fields.len(), 1),
        other => panic!("expected Select, got {other:?}"),
    }

    assert_roundtrip("SELECT a FROM t WHERE a = (SELECT 1)");
    assert_roundtrip("SELECT a FROM t WHERE (SELECT 1) = a");
    assert_roundtrip("SELECT (SELECT COUNT(*) FROM t) AS c");
    assert_roundtrip("SELECT (SELECT (SELECT 1))");
}

#[test]
fn in_and_not_in_subquery() {
    let sql = "SELECT a FROM t WHERE a IN (SELECT b FROM u)";
    let t = parse_ok(sql);
    match where_expr(&t) {
        Expr::PatternInExpr(p) => {
            assert!(!p.not);
            assert!(p.list.is_empty());
            assert!(p.sel.is_some());
        }
        other => panic!("expected PatternInExpr, got {other:?}"),
    }
    assert_roundtrip(sql);

    let sql = "SELECT a FROM t WHERE a NOT IN (SELECT b FROM u)";
    match where_expr(&parse_ok(sql)) {
        Expr::PatternInExpr(p) => assert!(p.not),
        other => panic!("expected PatternInExpr, got {other:?}"),
    }
    assert_roundtrip(sql);
}

#[test]
fn exists_and_not_exists() {
    let sql = "SELECT a FROM t WHERE EXISTS (SELECT 1)";
    match where_expr(&parse_ok(sql)) {
        Expr::ExistsSubqueryExpr(e) => {
            assert!(!e.not);
            assert_eq!(e.offset, 22);
        }
        other => panic!("expected ExistsSubqueryExpr, got {other:?}"),
    }
    assert_roundtrip(sql);

    let sql = "SELECT a FROM t WHERE NOT EXISTS (SELECT 1)";
    match where_expr(&parse_ok(sql)) {
        Expr::ExistsSubqueryExpr(e) => assert!(e.not),
        other => panic!("expected ExistsSubqueryExpr with not=true, got {other:?}"),
    }
    assert_roundtrip(sql);
}

#[test]
fn any_some_all_comparison_subqueries() {
    assert_roundtrip("SELECT a FROM t WHERE a = ANY (SELECT b FROM u)");
    // SOME 与 ANY 同 AST，canonical 输出 ANY。
    assert_eq!(
        assert_reparse_stable("SELECT a FROM t WHERE a = SOME (SELECT b FROM u)"),
        "SELECT a FROM t WHERE a = ANY (SELECT b FROM u)"
    );
    let sql = "SELECT a FROM t WHERE a > ALL (SELECT b FROM u)";
    match where_expr(&parse_ok(sql)) {
        Expr::CompareSubqueryExpr(c) => {
            assert_eq!(c.op, Op::Gt);
            assert!(c.all);
        }
        other => panic!("expected CompareSubqueryExpr, got {other:?}"),
    }
    assert_roundtrip(sql);
    assert_roundtrip("SELECT a FROM t WHERE a <> ANY (SELECT b FROM u)");
    assert_roundtrip("SELECT a FROM t WHERE a <=> ALL (SELECT b FROM u)");
}

#[test]
fn nested_query_composition() {
    assert_roundtrip(
        "SELECT * FROM (SELECT a FROM t WHERE a IN (SELECT b FROM u WHERE EXISTS (SELECT 1))) AS d",
    );
    assert_roundtrip(
        "WITH c AS (SELECT a FROM t WHERE EXISTS (SELECT b FROM u)) SELECT * FROM (SELECT * FROM c) AS d",
    );
    assert_roundtrip(
        "SELECT a FROM t WHERE a = ANY (SELECT b FROM u WHERE b IN (WITH c AS (SELECT 1) SELECT * FROM c))",
    );
}

#[test]
fn invalid_composition_forms_stay_loud() {
    // 缺 alias 的派生表（见上）；再覆盖几个结构性语法错误。
    for sql in [
        "SELECT * FROM (SELECT 1) AS",
        "WITH x AS SELECT 1 SELECT * FROM x",
        "WITH x AS (SELECT 1) SELECT * FROM x WHERE a = ANY SELECT 1",
    ] {
        match parse(sql) {
            Err(ParseError::Syntax { .. }) | Err(ParseError::Unsupported { .. }) => {}
            other => panic!("expected parse error for {sql:?}, got {other:?}"),
        }
    }
}
