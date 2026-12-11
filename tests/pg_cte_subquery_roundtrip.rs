//! PP10b 第九片 golden：PG CTE（`WITH`）与子查询。
//!
//! 断言口径（与上游 PG 16 `parsenodes.h` / `gram.y` 对齐）：
//! - `WithClause`（`ctes` / `recursive` / `location=@1`）、`CommonTableExpr`
//!   （`ctename` / `aliascolnames` / `ctematerialized` / `ctequery` /
//!   `search_clause` / `cycle_clause` / `location`）挂在 `SelectStmt.with_clause`
//!   或 `Insert/Update/DeleteStmt.with_clause` 上；`WITH` 由
//!   `insertSelectOptions` 等价路径挂载（含“多 WITH”检查）；
//! - FROM 子查询 `table_ref: select_with_parens opt_alias_clause` →
//!   `RangeSubselect { lateral:false, subquery, alias, location }`；
//!   `location` 是本镜像的受控扩展（上游无该字段，见 DEVIATIONS D-36）；
//! - 子查询表达式 `SubLink`：标量子查询 `EXPR_SUBLINK`（`location=@1`）、
//!   `EXISTS (select)`（`location=@1`）、`IN (select)` 与 `NOT IN (select)`
//!   （`ANY_SUBLINK`；`testexpr` = 左值、`operName = NIL`、`location=@2`）；
//! - canonical unparse：`WITH [RECURSIVE] cte [(cols)] AS [MATERIALIZED|NOT
//!   MATERIALIZED] (query), …`、`FROM (select) AS alias`、`(select)` /
//!   `EXISTS (select)` / `<expr> [NOT] IN (select)`；
//! - 显式拒绝（`yyerror` + `YYERROR`）：递归 CTE 体、`SEARCH`/`CYCLE`、
//!   `LATERAL`、`ANY`/`ALL`/`SOME` 子查询、`ARRAY (select)`。
//!
//! `parse -> unparse -> parse` 的 AST（含字节位置）同构只对 canonical 输入断言。

use dendro_parse::pg::ast::{
    AConst, AExprKind, BoolExprOp, CTEMaterialize, ColumnRef, CommonTableExpr, DeleteStmt,
    InsertStmt, Node, ParseTree, RangeSubselect, SelectStmt, SubLink, SubLinkType, UpdateStmt,
    WithClause,
};
use dendro_parse::pg::{parse, unparse};
use dendro_parse::ParseError;

fn single(tree: &ParseTree) -> &Node {
    assert_eq!(tree.stmts.len(), 1, "expected one statement");
    &tree.stmts[0]
}

fn raw(tree: &ParseTree) -> &dendro_parse::pg::ast::RawStmt {
    match single(tree) {
        Node::RawStmt(raw) => raw,
        other => panic!("expected RawStmt, got {other:?}"),
    }
}

fn select(tree: &ParseTree) -> &SelectStmt {
    match raw(tree).stmt.as_ref() {
        Node::SelectStmt(sel) => sel,
        other => panic!("expected SelectStmt, got {other:?}"),
    }
}

fn insert(tree: &ParseTree) -> &InsertStmt {
    match raw(tree).stmt.as_ref() {
        Node::InsertStmt(ins) => ins,
        other => panic!("expected InsertStmt, got {other:?}"),
    }
}

fn update(tree: &ParseTree) -> &UpdateStmt {
    match raw(tree).stmt.as_ref() {
        Node::UpdateStmt(upd) => upd,
        other => panic!("expected UpdateStmt, got {other:?}"),
    }
}

fn delete(tree: &ParseTree) -> &DeleteStmt {
    match raw(tree).stmt.as_ref() {
        Node::DeleteStmt(del) => del,
        other => panic!("expected DeleteStmt, got {other:?}"),
    }
}

fn as_with(node: &Node) -> &WithClause {
    match node {
        Node::WithClause(w) => w,
        other => panic!("expected WithClause, got {other:?}"),
    }
}

fn as_cte(node: &Node) -> &CommonTableExpr {
    let Node::CommonTableExpr(cte) = node else {
        panic!("expected CommonTableExpr, got {node:?}");
    };
    cte
}

fn as_const(node: &Node) -> &AConst {
    match node {
        Node::AConst(c) => c,
        other => panic!("expected A_Const, got {other:?}"),
    }
}

/// CTE 体的第一个目标常量 `(ival, location)`。
fn cte_const(cte: &CommonTableExpr) -> (i64, i32) {
    let Node::SelectStmt(sel) = cte.ctequery.as_ref() else {
        panic!("expected SELECT CTE body, got {:?}", cte.ctequery);
    };
    let Node::ResTarget(rt) = &sel.target_list[0] else {
        panic!("expected ResTarget, got {:?}", sel.target_list[0]);
    };
    let c = as_const(&rt.val);
    (c.ival, c.location)
}

/// 目标列表第 i 项的表达式。
fn target_expr(sel: &SelectStmt, i: usize) -> &Node {
    match &sel.target_list[i] {
        Node::ResTarget(rt) => &rt.val,
        other => panic!("expected ResTarget, got {other:?}"),
    }
}

fn as_sublink(node: &Node, kind: SubLinkType, location: i32) -> &SubLink {
    let Node::SubLink(n) = node else {
        panic!("expected SubLink, got {node:?}");
    };
    assert_eq!(n.sub_link_type, kind);
    assert_eq!(n.location, location, "SubLink location");
    n
}

fn as_range_subselect(node: &Node, location: i32) -> &RangeSubselect {
    let Node::RangeSubselect(n) = node else {
        panic!("expected RangeSubselect, got {node:?}");
    };
    assert!(!n.lateral);
    assert_eq!(n.location, location);
    n
}

fn syntax_error(src: &str) -> (String, usize, usize) {
    let err = parse(src).expect_err("expected parse error");
    match err {
        ParseError::Syntax { message, span } => (message, span.start.offset, span.end.offset),
        other => panic!("expected Syntax, got {other:?}"),
    }
}

fn reparse_ok(src: &str) -> ParseTree {
    parse(src).unwrap_or_else(|e| panic!("{src:?} should parse: {e}"))
}

// ---------------------------------------------------- WithClause / CTE AST

#[test]
fn with_clause_ast_and_locations() {
    let tree = reparse_ok("WITH x AS (SELECT 1) SELECT * FROM x");
    let sel = select(&tree);
    let with = as_with(&sel.with_clause);
    assert!(!with.recursive);
    assert_eq!(with.location, 0, "WITH location");
    assert_eq!(with.ctes.len(), 1);
    let cte = as_cte(&with.ctes[0]);
    assert_eq!(cte.ctename, "x");
    assert_eq!(cte.location, 5, "ctename location");
    assert!(cte.aliascolnames.is_empty());
    assert_eq!(cte.ctematerialized, CTEMaterialize::Default);
    assert!(cte.search_clause.is_empty());
    assert!(cte.cycle_clause.is_empty());
    assert_eq!(cte_const(cte), (1, 18));
    // 主查询仍可正常引用 CTE 名（RangeVar）。
    assert_eq!(sel.from_clause.len(), 1);

    // `WITH RECURSIVE` 记 recursive = true；非递归体不拒绝。
    let tree = reparse_ok("WITH RECURSIVE x AS (SELECT 1) SELECT * FROM x");
    let with = as_with(&select(&tree).with_clause);
    assert!(with.recursive);
    assert_eq!(with.location, 0);
    assert_eq!(as_cte(&with.ctes[0]).location, 15);
}

#[test]
fn multiple_ctes_and_column_lists() {
    let tree = reparse_ok("WITH a AS (SELECT 1), b AS (SELECT 2) SELECT * FROM a, b");
    let with = as_with(&select(&tree).with_clause);
    assert_eq!(with.ctes.len(), 2);
    let a = as_cte(&with.ctes[0]);
    let b = as_cte(&with.ctes[1]);
    assert_eq!((a.ctename.as_str(), a.location), ("a", 5));
    assert_eq!((b.ctename.as_str(), b.location), ("b", 22));
    assert_eq!(cte_const(a), (1, 18));
    assert_eq!(cte_const(b), (2, 35));
    assert_eq!(select(&tree).from_clause.len(), 2);

    // CTE 列名列表（name_list → Node::String 列表）。
    let tree = reparse_ok("WITH x (a, b) AS (SELECT 1, 2) SELECT * FROM x");
    let cte = as_cte(&as_with(&select(&tree).with_clause).ctes[0]);
    assert_eq!(cte.location, 5);
    assert_eq!(
        cte.aliascolnames,
        vec![Node::String("a".into()), Node::String("b".into())]
    );
}

#[test]
fn materialized_flags() {
    for (src, want) in [
        (
            "WITH x AS MATERIALIZED (SELECT 1) SELECT * FROM x",
            CTEMaterialize::Always,
        ),
        (
            "WITH x AS NOT MATERIALIZED (SELECT 1) SELECT * FROM x",
            CTEMaterialize::Never,
        ),
        (
            "WITH x AS (SELECT 1) SELECT * FROM x",
            CTEMaterialize::Default,
        ),
    ] {
        let tree = reparse_ok(src);
        let cte = as_cte(&as_with(&select(&tree).with_clause).ctes[0]);
        assert_eq!(cte.ctematerialized, want, "{src:?}");
    }
}

#[test]
fn with_time_cte_uses_with_la() {
    // `WITH TIME …`：词法器合成 WITH_LA（CTE 可命名为 TIME），语义同 WITH。
    let tree = reparse_ok("WITH time AS (SELECT 1) SELECT * FROM time");
    let with = as_with(&select(&tree).with_clause);
    assert_eq!(with.location, 0);
    assert_eq!(as_cte(&with.ctes[0]).ctename, "time");
}

// ---------------------------------------------------------- FROM subquery

#[test]
fn from_subquery_ast_and_locations() {
    let tree = reparse_ok("SELECT * FROM (SELECT 1) AS s");
    let sel = select(&tree);
    let item = &sel.from_clause[0];
    let sub = as_range_subselect(item, 14);
    assert_eq!(sub.alias.as_ref().map(|a| a.aliasname.as_str()), Some("s"));
    let Node::SelectStmt(inner) = sub.subquery.as_ref() else {
        panic!("expected inner SelectStmt, got {:?}", sub.subquery);
    };
    let Node::ResTarget(rt) = &inner.target_list[0] else {
        panic!("expected ResTarget");
    };
    assert_eq!(as_const(&rt.val).location, 22);

    // 不带别名的 FROM 子查询也是合法语法（与上游 grammar 一致）。
    let tree = reparse_ok("SELECT * FROM (SELECT 1)");
    let sub = as_range_subselect(&select(&tree).from_clause[0], 14);
    assert!(sub.alias.is_none());
}

// ------------------------------------------------------- SubLink 表达式

#[test]
fn scalar_subquery_ast_and_locations() {
    // 目标列表里的标量子查询。
    let tree = reparse_ok("SELECT (SELECT 1)");
    let node = target_expr(select(&tree), 0);
    let sub = as_sublink(node, SubLinkType::Expr, 7);
    assert!(sub.testexpr.is_empty());
    assert!(sub.oper_name.is_empty());
    assert_eq!(sub.sub_link_id, 0);
    let Node::SelectStmt(inner) = sub.subselect.as_ref() else {
        panic!("expected inner SelectStmt");
    };
    let Node::ResTarget(rt) = &inner.target_list[0] else {
        panic!("expected ResTarget");
    };
    assert_eq!(as_const(&rt.val).location, 15);

    // WHERE 里的标量子查询：A_Expr 的右操作数是 SubLink。
    let tree = reparse_ok("SELECT 1 FROM t WHERE a = (SELECT 2)");
    let sel = select(&tree);
    let Node::AExpr(e) = sel.where_clause.as_ref() else {
        panic!("expected A_Expr, got {:?}", sel.where_clause);
    };
    assert_eq!(e.kind, AExprKind::Op);
    let sub = as_sublink(&e.rexpr, SubLinkType::Expr, 26);
    let Node::SelectStmt(inner) = sub.subselect.as_ref() else {
        panic!("expected inner SelectStmt");
    };
    let Node::ResTarget(rt) = &inner.target_list[0] else {
        panic!("expected ResTarget");
    };
    assert_eq!(as_const(&rt.val).location, 34);
}

#[test]
fn exists_subquery_ast_and_locations() {
    let tree = reparse_ok("SELECT EXISTS (SELECT 1)");
    let sub = as_sublink(target_expr(select(&tree), 0), SubLinkType::Exists, 7);
    assert!(sub.testexpr.is_empty());
    assert!(sub.oper_name.is_empty());
    let Node::SelectStmt(inner) = sub.subselect.as_ref() else {
        panic!("expected inner SelectStmt");
    };
    let Node::ResTarget(rt) = &inner.target_list[0] else {
        panic!("expected ResTarget");
    };
    assert_eq!(as_const(&rt.val).location, 22);
}

#[test]
fn in_subquery_ast_and_locations() {
    // IN (subquery) → SubLink ANY，testexpr 为左值，operName 为空。
    let tree = reparse_ok("SELECT a IN (SELECT 1)");
    let sub = as_sublink(target_expr(select(&tree), 0), SubLinkType::Any, 9);
    assert!(sub.oper_name.is_empty());
    assert_eq!(sub.sub_link_id, 0);
    let Node::ColumnRef(ColumnRef { fields, location }) = sub.testexpr.as_ref() else {
        panic!("expected ColumnRef testexpr, got {:?}", sub.testexpr);
    };
    assert_eq!(*location, 7);
    assert_eq!(fields, &vec![Node::String("a".into())]);
    let Node::SelectStmt(inner) = sub.subselect.as_ref() else {
        panic!("expected inner SelectStmt");
    };
    let Node::ResTarget(rt) = &inner.target_list[0] else {
        panic!("expected ResTarget");
    };
    assert_eq!(as_const(&rt.val).location, 20);

    // NOT IN (subquery) → BoolExpr NOT(SubLink)，NOT/SubLink 共用位置 @2。
    let tree = reparse_ok("SELECT a NOT IN (SELECT 1)");
    let node = target_expr(select(&tree), 0);
    let Node::BoolExpr(b) = node else {
        panic!("expected BoolExpr, got {node:?}");
    };
    assert_eq!(b.boolop, BoolExprOp::Not);
    assert_eq!(b.location, 9);
    let sub = as_sublink(&b.args[0], SubLinkType::Any, 9);
    assert!(!sub.testexpr.is_empty());
}

// -------------------------------------------------- CTE 在 SELECT / DML 中

#[test]
fn cte_on_dml_statements() {
    let tree = reparse_ok("WITH x AS (SELECT 1) INSERT INTO t SELECT * FROM x");
    let ins = insert(&tree);
    let with = as_with(&ins.with_clause);
    assert_eq!(with.location, 0);
    assert_eq!(as_cte(&with.ctes[0]).ctename, "x");
    // 源查询的 FROM 引用 CTE。
    let Node::SelectStmt(src) = ins.select_stmt.as_ref() else {
        panic!("expected SELECT source");
    };
    assert_eq!(src.from_clause.len(), 1);

    let tree = reparse_ok("WITH x AS (SELECT 1) UPDATE t SET a = 1 WHERE b IN (SELECT 2)");
    let upd = update(&tree);
    assert_eq!(as_with(&upd.with_clause).ctes.len(), 1);
    let sub = as_sublink(&upd.where_clause, SubLinkType::Any, 48);
    assert!(!sub.testexpr.is_empty());

    let tree = reparse_ok("WITH x AS (SELECT 1) DELETE FROM t WHERE a = (SELECT 2)");
    let del = delete(&tree);
    assert_eq!(as_with(&del.with_clause).ctes.len(), 1);
    let Node::AExpr(e) = del.where_clause.as_ref() else {
        panic!("expected A_Expr WHERE, got {:?}", del.where_clause);
    };
    as_sublink(&e.rexpr, SubLinkType::Expr, 45);
}

#[test]
fn cte_body_can_be_dml() {
    let tree = reparse_ok("WITH x AS (INSERT INTO t VALUES (1) RETURNING a) SELECT * FROM x");
    let cte = as_cte(&as_with(&select(&tree).with_clause).ctes[0]);
    assert_eq!(cte.ctename, "x");
    assert_eq!(cte.location, 5);
    assert!(matches!(cte.ctequery.as_ref(), Node::InsertStmt(_)));
}

// ------------------------------------------------------ canonical unparse

#[test]
fn unparse_canonical_text() {
    let cases = [
        (
            "WITH x AS (SELECT 1) SELECT * FROM x",
            "WITH x AS (SELECT 1) SELECT * FROM x",
        ),
        (
            "WITH x AS (SELECT 1 UNION SELECT 2) SELECT * FROM x",
            "WITH x AS (SELECT 1 UNION SELECT 2) SELECT * FROM x",
        ),
        (
            "WITH x AS (WITH y AS (SELECT 1) SELECT * FROM y) SELECT * FROM x",
            "WITH x AS (WITH y AS (SELECT 1) SELECT * FROM y) SELECT * FROM x",
        ),
        (
            "WITH a AS (SELECT 1), b AS (SELECT 2) SELECT * FROM a, b",
            "WITH a AS (SELECT 1), b AS (SELECT 2) SELECT * FROM a, b",
        ),
        (
            "WITH x (a, b) AS (SELECT 1, 2) SELECT * FROM x",
            "WITH x (a, b) AS (SELECT 1, 2) SELECT * FROM x",
        ),
        (
            "WITH x AS MATERIALIZED (SELECT 1) SELECT * FROM x",
            "WITH x AS MATERIALIZED (SELECT 1) SELECT * FROM x",
        ),
        (
            "WITH x AS NOT MATERIALIZED (SELECT 1) SELECT * FROM x",
            "WITH x AS NOT MATERIALIZED (SELECT 1) SELECT * FROM x",
        ),
        (
            "SELECT * FROM (SELECT 1) AS s",
            "SELECT * FROM (SELECT 1) AS s",
        ),
        ("SELECT (SELECT 1)", "SELECT (SELECT 1)"),
        ("SELECT EXISTS (SELECT 1)", "SELECT EXISTS (SELECT 1)"),
        ("SELECT a IN (SELECT 1)", "SELECT a IN (SELECT 1)"),
        ("SELECT a NOT IN (SELECT 1)", "SELECT a NOT IN (SELECT 1)"),
        (
            "SELECT 1 FROM t WHERE a = (SELECT 2)",
            "SELECT 1 FROM t WHERE a = (SELECT 2)",
        ),
        (
            "WITH x AS (SELECT 1) INSERT INTO t SELECT * FROM x",
            "WITH x AS (SELECT 1) INSERT INTO t SELECT * FROM x",
        ),
        (
            "WITH x AS (SELECT 1) UPDATE t SET a = 1 WHERE b IN (SELECT 2)",
            "WITH x AS (SELECT 1) UPDATE t SET a = 1 WHERE b IN (SELECT 2)",
        ),
        (
            "WITH x AS (SELECT 1) DELETE FROM t WHERE a = (SELECT 2)",
            "WITH x AS (SELECT 1) DELETE FROM t WHERE a = (SELECT 2)",
        ),
        (
            "WITH x AS (INSERT INTO t VALUES (1) RETURNING a) SELECT * FROM x",
            "WITH x AS (INSERT INTO t VALUES (1) RETURNING a) SELECT * FROM x",
        ),
        (
            "WITH RECURSIVE x AS (SELECT 1) SELECT * FROM x",
            "WITH RECURSIVE x AS (SELECT 1) SELECT * FROM x",
        ),
        (
            "WITH time AS (SELECT 1) SELECT * FROM time",
            "WITH time AS (SELECT 1) SELECT * FROM time",
        ),
        (
            "SELECT * FROM (WITH x AS (SELECT 1) SELECT * FROM x) AS s",
            "SELECT * FROM (WITH x AS (SELECT 1) SELECT * FROM x) AS s",
        ),
    ];
    for (src, want) in cases {
        let tree = reparse_ok(src);
        assert_eq!(unparse(&tree), want, "unparse({src:?})");
    }
}

// -------------------------------------------- parse -> unparse -> parse 同构

#[test]
fn parse_unparse_parse_ast_isomorphic_with_spans() {
    let cases = [
        "WITH x AS (SELECT 1) SELECT * FROM x",
        "WITH x AS (SELECT 1 UNION SELECT 2) SELECT * FROM x",
        "WITH x AS (WITH y AS (SELECT 1) SELECT * FROM y) SELECT * FROM x",
        "WITH RECURSIVE x AS (SELECT 1) SELECT * FROM x",
        "WITH time AS (SELECT 1) SELECT * FROM time",
        "WITH a AS (SELECT 1), b AS (SELECT 2) SELECT * FROM a, b",
        "WITH x (a, b) AS (SELECT 1, 2) SELECT * FROM x",
        "WITH x AS MATERIALIZED (SELECT 1) SELECT * FROM x",
        "WITH x AS NOT MATERIALIZED (SELECT 1) SELECT * FROM x",
        "SELECT * FROM (SELECT 1) AS s",
        "SELECT * FROM (WITH x AS (SELECT 1) SELECT * FROM x) AS s",
        "SELECT (SELECT 1)",
        "SELECT EXISTS (SELECT 1)",
        "SELECT a IN (SELECT 1)",
        "SELECT a NOT IN (SELECT 1)",
        "SELECT 1 FROM t WHERE a = (SELECT 2)",
        "WITH x AS (SELECT 1) INSERT INTO t SELECT * FROM x",
        "WITH x AS (SELECT 1) UPDATE t SET a = 1 WHERE b IN (SELECT 2)",
        "WITH x AS (SELECT 1) DELETE FROM t WHERE a = (SELECT 2)",
        "WITH x AS (INSERT INTO t VALUES (1) RETURNING a) SELECT * FROM x",
        "WITH x AS (SELECT 1) SELECT 1 UNION SELECT 2",
        "WITH x AS (SELECT 1) SELECT 1 UNION SELECT 2 ORDER BY 1 LIMIT 1",
    ];
    for src in cases {
        let first = reparse_ok(src);
        let sql = unparse(&first);
        assert_eq!(sql, src, "canonical 输出应与输入逐字节一致: {src:?}");
        let second = parse(&sql)
            .unwrap_or_else(|e| panic!("unparse output {sql:?} (from {src:?}) should parse: {e}"));
        assert_eq!(first, second, "roundtrip AST mismatch: {src:?} -> {sql:?}");
    }
}

// ------------------------------------------------------------- 负例 span

#[test]
fn malformed_cte_and_subquery_spans() {
    // CTE 体缺语句：错误锚在右括号。
    let (msg, _, _) = syntax_error("WITH x AS () SELECT 1");
    assert_eq!(msg, "syntax error");

    // CTE 列名列表未闭合。
    let (msg, _, _) = syntax_error("WITH x (a AS (SELECT 1) SELECT 1");
    assert_eq!(msg, "syntax error");

    // 子查询缺右括号。
    let (msg, _, _) = syntax_error("SELECT (SELECT 1");
    assert_eq!(msg, "syntax error");

    // IN 子查询缺右括号。
    let (msg, _, _) = syntax_error("SELECT a IN (SELECT 1");
    assert_eq!(msg, "syntax error");

    // FROM 子查询缺右括号。
    let (msg, _, _) = syntax_error("SELECT * FROM (SELECT 1");
    assert_eq!(msg, "syntax error");
}

// --------------------------------------------------------- 显式拒绝

#[test]
fn recursive_cte_body_is_explicitly_rejected() {
    let (msg, start, end) = syntax_error("WITH RECURSIVE x AS (SELECT 1 FROM x) SELECT * FROM x");
    assert_eq!(msg, "recursive CTE is not supported");
    assert_eq!((start, end), (5, 14), "锚在 RECURSIVE");

    // 嵌套子查询里的自引用同样检出。
    let (msg, start, end) =
        syntax_error("WITH RECURSIVE x AS (SELECT * FROM (SELECT * FROM x) s) SELECT * FROM x");
    assert_eq!(msg, "recursive CTE is not supported");
    assert_eq!((start, end), (5, 14));

    // 带限定名的表引用不是 CTE 自引用（`s.x` 是真实表）。
    parse("WITH RECURSIVE x AS (SELECT * FROM s.x) SELECT * FROM x")
        .expect("qualified relation is not a recursive CTE reference");
}

#[test]
fn search_and_cycle_clauses_are_explicitly_rejected() {
    let (msg, start, end) =
        syntax_error("WITH x AS (SELECT 1) SEARCH DEPTH FIRST BY a SET b SELECT * FROM x");
    assert_eq!(msg, "SEARCH clause in CTE is not supported");
    assert_eq!((start, end), (21, 27));

    let (msg, start, end) =
        syntax_error("WITH x AS (SELECT 1) CYCLE a SET b USING c SELECT * FROM x");
    assert_eq!(msg, "CYCLE clause in CTE is not supported");
    assert_eq!((start, end), (21, 26));
}

#[test]
fn lateral_is_explicitly_rejected() {
    let (msg, start, end) = syntax_error("SELECT * FROM LATERAL (SELECT 1) x");
    assert_eq!(msg, "LATERAL subquery in FROM is not supported");
    assert_eq!((start, end), (14, 21));

    let (msg, start, end) = syntax_error("SELECT * FROM t JOIN LATERAL (SELECT 1) x ON TRUE");
    assert_eq!(msg, "LATERAL subquery in FROM is not supported");
    assert_eq!((start, end), (21, 28));
}

#[test]
fn any_all_and_array_subqueries_are_explicitly_rejected() {
    for (src, start, end) in [
        ("SELECT a = ANY (SELECT 1)", 11, 14),
        ("SELECT a = SOME (SELECT 1)", 11, 15),
        ("SELECT a = ALL (SELECT 1)", 11, 14),
    ] {
        let (msg, s, e) = syntax_error(src);
        assert_eq!(msg, "ANY/ALL subquery is not supported", "{src:?}");
        assert_eq!((s, e), (start, end), "{src:?}");
    }

    // `= ANY (expr)`（非子查询）同样显式拒绝。
    let (msg, start, end) = syntax_error("SELECT a = ANY (1)");
    assert_eq!(
        msg,
        "ANY/ALL with parenthesized expression is not supported"
    );
    assert_eq!((start, end), (11, 14));

    let (msg, start, end) = syntax_error("SELECT ARRAY (SELECT 1)");
    assert_eq!(msg, "ARRAY subquery is not supported");
    assert_eq!((start, end), (7, 12));
}
