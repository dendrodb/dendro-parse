//! PP10b 第四片 golden：`SELECT DISTINCT [ON]`、`ORDER BY`（ASC/DESC、
//! NULLS FIRST/LAST、默认方向）、`LIMIT`/`OFFSET`（含 `LIMIT ALL`、
//! `FETCH FIRST … ONLY/WITH TIES`）以及 `GROUP BY`/`HAVING` 的 AST、
//! canonical unparse、`parse -> unparse -> parse` 同构（含字节位置）与
//! 未支持形态的显式拒绝。
//!
//! 断言口径（与上游 `parsenodes.h` / `gram.y` 对齐）：
//! - `DISTINCT` → `distinct_clause = [Node::Empty]`（上游 `list_make1(NIL)`，
//!   表示“所有目标列”）；`DISTINCT ON (…)` → 表达式列表；
//! - `SortBy.location`：上游 `a_expr opt_asc_desc opt_nulls_order` 恒为 -1
//!   （没有运算符）；`use_op` 恒为空；
//! - `LIMIT`/`OFFSET` 由 `insertSelectOptions` 写进 `limit_count` /
//!   `limit_offset` / `limit_option`；`LIMIT ALL` 是 `isnull` 常量；
//!   无计数的 `FETCH FIRST ROW ONLY` 是 `makeIntConst(1, -1)`；
//! - 其余位置均为 token/表达式起点的字节偏移。

use dendro_parse::pg::ast::{
    AConst, LimitOption, Node, ParseTree, SelectStmt, SortBy, SortByDir, SortByNulls,
};
use dendro_parse::pg::{parse, unparse};
use dendro_parse::ParseError;

fn select(tree: &ParseTree) -> &SelectStmt {
    assert_eq!(tree.stmts.len(), 1, "expected one statement");
    let Node::RawStmt(raw) = &tree.stmts[0] else {
        panic!("expected RawStmt, got {:?}", tree.stmts[0]);
    };
    match raw.stmt.as_ref() {
        Node::SelectStmt(sel) => sel,
        other => panic!("expected SelectStmt, got {:?}", other),
    }
}

fn error(src: &str) -> (String, usize, usize) {
    let err = parse(src).expect_err("expected parse error");
    match err {
        ParseError::Syntax { message, span } => (message, span.start.offset, span.end.offset),
        other => panic!("expected Syntax, got {:?}", other),
    }
}

fn sortby(sel: &SelectStmt, i: usize) -> &SortBy {
    match &sel.sort_clause[i] {
        Node::SortBy(sb) => sb,
        other => panic!("expected SortBy, got {:?}", other),
    }
}

fn ival(node: &Node) -> &AConst {
    match node {
        Node::AConst(c) => c,
        other => panic!("expected AConst, got {:?}", other),
    }
}

fn column(node: &Node) -> Vec<String> {
    let Node::ColumnRef(c) = node else {
        panic!("expected ColumnRef, got {:?}", node);
    };
    c.fields
        .iter()
        .map(|f| match f {
            Node::String(s) => s.clone(),
            other => panic!("expected String field, got {:?}", other),
        })
        .collect()
}

// ---------------------------------------------------------------- DISTINCT

#[test]
fn select_distinct_ast() {
    let tree = parse("SELECT DISTINCT 1").expect("SELECT DISTINCT 1 should parse");
    let sel = select(&tree);
    // 上游 distinct_clause: DISTINCT -> list_make1(NIL)。
    assert_eq!(sel.distinct_clause, vec![Node::Empty]);
    let Node::ResTarget(rt) = &sel.target_list[0] else {
        panic!("expected ResTarget");
    };
    let c = ival(rt.val.as_ref());
    assert_eq!((c.ival, c.location), (1, 16));
    assert!(sel.sort_clause.is_empty());
    assert_eq!(sel.limit_option, LimitOption::Default);
}

#[test]
fn select_distinct_on_ast_and_locations() {
    let tree = parse("SELECT DISTINCT ON (col, 2) 1").expect("DISTINCT ON should parse");
    let sel = select(&tree);
    assert_eq!(sel.distinct_clause.len(), 2);
    assert_eq!(column(&sel.distinct_clause[0]), vec!["col".to_string()]);
    let Node::ColumnRef(c) = &sel.distinct_clause[0] else {
        panic!("expected ColumnRef");
    };
    assert_eq!(c.location, 20);
    let second = ival(&sel.distinct_clause[1]);
    assert_eq!((second.ival, second.location), (2, 25));
    let Node::ResTarget(rt) = &sel.target_list[0] else {
        panic!("expected ResTarget");
    };
    assert_eq!(ival(rt.val.as_ref()).location, 28);
}

// ---------------------------------------------------------------- ORDER BY

#[test]
fn order_by_default_direction_and_location() {
    let tree = parse("SELECT 1 ORDER BY 1").expect("ORDER BY should parse");
    let sel = select(&tree);
    assert_eq!(sel.sort_clause.len(), 1);
    let sb = sortby(sel, 0);
    let c = ival(&sb.node);
    assert_eq!((c.ival, c.location), (1, 18));
    assert_eq!(sb.sortby_dir, SortByDir::Default);
    assert_eq!(sb.sortby_nulls, SortByNulls::Default);
    assert!(sb.use_op.is_empty());
    // 上游该形态恒写 -1（no operator）。
    assert_eq!(sb.location, -1);
}

#[test]
fn order_by_direction_and_nulls_ast() {
    let tree = parse("SELECT 1 ORDER BY 1 ASC, 2 DESC").expect("ASC/DESC should parse");
    let sel = select(&tree);
    assert_eq!(sel.sort_clause.len(), 2);
    assert_eq!(sortby(sel, 0).sortby_dir, SortByDir::Asc);
    assert_eq!(ival(&sortby(sel, 0).node).location, 18);
    assert_eq!(sortby(sel, 1).sortby_dir, SortByDir::Desc);
    let second = ival(&sortby(sel, 1).node);
    assert_eq!((second.ival, second.location), (2, 25));

    let tree = parse("SELECT 1 ORDER BY 1 NULLS FIRST").expect("NULLS FIRST should parse");
    let sb = sortby(select(&tree), 0);
    assert_eq!(sb.sortby_dir, SortByDir::Default);
    assert_eq!(sb.sortby_nulls, SortByNulls::First);
    assert_eq!(sb.location, -1);

    let tree =
        parse("SELECT 1 ORDER BY col DESC NULLS LAST").expect("DESC NULLS LAST should parse");
    let sb = sortby(select(&tree), 0);
    assert_eq!(column(&sb.node), vec!["col".to_string()]);
    assert_eq!(sb.sortby_dir, SortByDir::Desc);
    assert_eq!(sb.sortby_nulls, SortByNulls::Last);
    let Node::ColumnRef(c) = sb.node.as_ref() else {
        panic!("expected ColumnRef");
    };
    assert_eq!(c.location, 18);
}

// ------------------------------------------------------------ LIMIT/OFFSET

#[test]
fn limit_ast() {
    let tree = parse("SELECT 1 LIMIT 5").expect("LIMIT should parse");
    let sel = select(&tree);
    let c = ival(&sel.limit_count);
    assert_eq!((c.ival, c.location), (5, 15));
    assert!(sel.limit_offset.is_empty());
    assert_eq!(sel.limit_option, LimitOption::Count);
}

#[test]
fn limit_all_is_null_constant() {
    let tree = parse("SELECT 1 LIMIT ALL").expect("LIMIT ALL should parse");
    let sel = select(&tree);
    let c = ival(&sel.limit_count);
    // 上游 select_limit_value: ALL -> makeNullAConst(@1)。
    assert!(c.isnull);
    assert_eq!(c.location, 15);
    assert_eq!(sel.limit_option, LimitOption::Count);
    // canonical：LIMIT ALL 与 LIMIT NULL 在 AST 上同形（都是 isnull 常量）。
    assert_eq!(unparse(&tree), "SELECT 1 LIMIT NULL");
    let null_tree = parse("SELECT 1 LIMIT NULL").expect("LIMIT NULL should parse");
    assert_eq!(tree, null_tree, "LIMIT ALL 与 LIMIT NULL 的 AST 必须同形");
}

#[test]
fn offset_only_ast() {
    let tree = parse("SELECT 1 OFFSET 2").expect("OFFSET should parse");
    let sel = select(&tree);
    assert!(sel.limit_count.is_empty());
    let c = ival(&sel.limit_offset);
    assert_eq!((c.ival, c.location), (2, 16));
    // 上游 select_limit: offset_clause 单独出现时 limitOption = COUNT。
    assert_eq!(sel.limit_option, LimitOption::Count);
}

#[test]
fn limit_and_offset_both_orders() {
    let a = parse("SELECT 1 LIMIT 5 OFFSET 2").expect("LIMIT then OFFSET");
    let sa = select(&a);
    assert_eq!(ival(&sa.limit_count).location, 15);
    assert_eq!(ival(&sa.limit_offset).location, 24);
    assert_eq!(sa.limit_option, LimitOption::Count);

    let b = parse("SELECT 1 OFFSET 2 LIMIT 5").expect("OFFSET then LIMIT");
    let sb = select(&b);
    assert_eq!(ival(&sb.limit_count).location, 24);
    assert_eq!(ival(&sb.limit_offset).location, 16);
    // 书写顺序不进 AST；canonical 统一 LIMIT 在前。
    assert_eq!(unparse(&b), "SELECT 1 LIMIT 5 OFFSET 2");
    let reparsed = parse(&unparse(&b)).expect("canonical output should parse");
    assert_eq!(reparsed, a, "canonical 化后应与 LIMIT-first 输入同构");
}

#[test]
fn fetch_first_with_value_canonicalizes_to_limit() {
    let tree = parse("SELECT 1 FETCH FIRST 5 ROWS ONLY").expect("FETCH FIRST n should parse");
    let sel = select(&tree);
    let c = ival(&sel.limit_count);
    assert_eq!((c.ival, c.location), (5, 21));
    assert!(sel.limit_offset.is_empty());
    assert_eq!(sel.limit_option, LimitOption::Count);
    assert_eq!(unparse(&tree), "SELECT 1 LIMIT 5");
}

#[test]
fn fetch_first_without_value_keeps_untracked_one() {
    let src = "SELECT 1 FETCH FIRST ROW ONLY";
    let tree = parse(src).expect("FETCH FIRST ROW ONLY should parse");
    let sel = select(&tree);
    let c = ival(&sel.limit_count);
    // 上游 makeIntConst(1, -1)：位置为 -1，不同于字面量 1 的实际偏移。
    assert_eq!((c.ival, c.location), (1, -1));
    assert_eq!(sel.limit_option, LimitOption::Count);
    // 保留 FETCH 形态才能把 location=-1 再解析回来。
    assert_eq!(unparse(&tree), src);
    assert_eq!(parse(&unparse(&tree)).unwrap(), tree);
}

#[test]
fn fetch_with_ties_ast_and_unparse() {
    let src = "SELECT 1 ORDER BY 1 FETCH FIRST 5 ROWS WITH TIES";
    let tree = parse(src).expect("WITH TIES should parse");
    let sel = select(&tree);
    assert_eq!(sel.limit_option, LimitOption::WithTies);
    assert_eq!(ival(&sel.limit_count).location, 32);
    assert_eq!(unparse(&tree), src);
    assert_eq!(parse(&unparse(&tree)).unwrap(), tree);
}

// --------------------------------------------------------- GROUP BY/HAVING

#[test]
fn group_by_ast() {
    let tree = parse("SELECT 1 GROUP BY col, 2").expect("GROUP BY should parse");
    let sel = select(&tree);
    assert_eq!(sel.group_clause.len(), 2);
    assert!(!sel.group_distinct);
    assert_eq!(column(&sel.group_clause[0]), vec!["col".to_string()]);
    let Node::ColumnRef(c) = &sel.group_clause[0] else {
        panic!("expected ColumnRef");
    };
    assert_eq!(c.location, 18);
    let second = ival(&sel.group_clause[1]);
    assert_eq!((second.ival, second.location), (2, 23));

    let tree = parse("SELECT 1 GROUP BY DISTINCT 1").expect("GROUP BY DISTINCT should parse");
    let sel = select(&tree);
    assert!(sel.group_distinct);
    assert_eq!(ival(&sel.group_clause[0]).location, 27);

    // GROUP BY ALL 语义 = 默认（distinct=false），canonical 不带 ALL。
    let tree = parse("SELECT 1 GROUP BY ALL 1").expect("GROUP BY ALL should parse");
    let sel = select(&tree);
    assert!(!sel.group_distinct);
    assert_eq!(unparse(&tree), "SELECT 1 GROUP BY 1");
}

#[test]
fn having_ast() {
    let tree = parse("SELECT 1 GROUP BY 1 HAVING 1 = 1").expect("HAVING should parse");
    let sel = select(&tree);
    let Node::AExpr(e) = sel.having_clause.as_ref() else {
        panic!("expected AExpr in HAVING, got {:?}", sel.having_clause);
    };
    assert_eq!(e.name, vec![Node::String("=".into())]);
    assert_eq!(e.location, 29);
    assert_eq!(ival(&e.lexpr).location, 27);
    assert_eq!(ival(&e.rexpr).location, 31);
}

#[test]
fn full_clause_chain_ast() {
    let tree = parse(
        "SELECT DISTINCT ON (col) col, 1 FROM t WHERE col = 1 \
         GROUP BY col HAVING TRUE ORDER BY col DESC NULLS LAST LIMIT 5 OFFSET 2",
    )
    .expect("full clause chain should parse");
    let sel = select(&tree);
    assert_eq!(sel.distinct_clause.len(), 1);
    assert_eq!(sel.group_clause.len(), 1);
    assert!(!sel.having_clause.is_empty());
    assert_eq!(sel.sort_clause.len(), 1);
    assert_eq!(sortby(sel, 0).sortby_dir, SortByDir::Desc);
    assert_eq!(sortby(sel, 0).sortby_nulls, SortByNulls::Last);
    assert_eq!(sel.limit_option, LimitOption::Count);
    assert_eq!(ival(&sel.limit_count).ival, 5);
    assert_eq!(ival(&sel.limit_offset).ival, 2);
    let sql = unparse(&tree);
    assert_eq!(
        sql,
        "SELECT DISTINCT ON (col) col, 1 FROM t WHERE col = 1 \
         GROUP BY col HAVING TRUE ORDER BY col DESC NULLS LAST LIMIT 5 OFFSET 2"
    );
    assert_eq!(parse(&sql).unwrap(), tree);
}

// ------------------------------------------------------------- canonical 文本

#[test]
fn unparse_canonical_text() {
    let cases = [
        ("SELECT DISTINCT 1", "SELECT DISTINCT 1"),
        ("SELECT DISTINCT ON (col, 2) 1", "SELECT DISTINCT ON (col, 2) 1"),
        ("SELECT 1 ORDER BY 1", "SELECT 1 ORDER BY 1"),
        ("SELECT 1 ORDER BY 1 ASC, 2 DESC", "SELECT 1 ORDER BY 1 ASC, 2 DESC"),
        ("SELECT 1 ORDER BY 1 NULLS FIRST", "SELECT 1 ORDER BY 1 NULLS FIRST"),
        (
            "SELECT 1 ORDER BY col DESC NULLS LAST",
            "SELECT 1 ORDER BY col DESC NULLS LAST",
        ),
        ("SELECT 1 LIMIT 5", "SELECT 1 LIMIT 5"),
        ("SELECT 1 LIMIT ALL", "SELECT 1 LIMIT NULL"),
        ("SELECT 1 LIMIT NULL", "SELECT 1 LIMIT NULL"),
        ("SELECT 1 OFFSET 2", "SELECT 1 OFFSET 2"),
        ("SELECT 1 LIMIT 5 OFFSET 2", "SELECT 1 LIMIT 5 OFFSET 2"),
        ("SELECT 1 OFFSET 2 LIMIT 5", "SELECT 1 LIMIT 5 OFFSET 2"),
        ("SELECT 1 OFFSET 2 ROWS", "SELECT 1 OFFSET 2"),
        ("SELECT 1 FETCH FIRST 5 ROWS ONLY", "SELECT 1 LIMIT 5"),
        ("SELECT 1 FETCH FIRST ROW ONLY", "SELECT 1 FETCH FIRST ROW ONLY"),
        (
            "SELECT 1 ORDER BY 1 FETCH FIRST 5 ROWS WITH TIES",
            "SELECT 1 ORDER BY 1 FETCH FIRST 5 ROWS WITH TIES",
        ),
        (
            "SELECT 1 ORDER BY 1 FETCH FIRST ROW WITH TIES",
            "SELECT 1 ORDER BY 1 FETCH FIRST ROW WITH TIES",
        ),
        ("SELECT 1 GROUP BY 1", "SELECT 1 GROUP BY 1"),
        ("SELECT 1 GROUP BY ALL 1", "SELECT 1 GROUP BY 1"),
        ("SELECT 1 GROUP BY DISTINCT 1", "SELECT 1 GROUP BY DISTINCT 1"),
        ("SELECT 1 GROUP BY col, 2", "SELECT 1 GROUP BY col, 2"),
        ("SELECT 1 HAVING TRUE", "SELECT 1 HAVING TRUE"),
        ("SELECT 1 GROUP BY 1 HAVING 1 = 1", "SELECT 1 GROUP BY 1 HAVING 1 = 1"),
        // FOR READ ONLY 上游同样只是 NIL（无锁定子句），重建时省略。
        ("SELECT 1 FROM t FOR READ ONLY", "SELECT 1 FROM t"),
    ];
    for (src, want) in cases {
        let tree = parse(src).unwrap_or_else(|e| panic!("{src:?} should parse: {e}"));
        assert_eq!(unparse(&tree), want, "unparse({src:?})");
    }
}

#[test]
fn parse_unparse_parse_ast_isomorphic() {
    // canonical 输入：unparse 输出与输入逐字节一致，因此 AST（含字节位置）
    // 必须完全同构。
    let cases = [
        "SELECT DISTINCT 1",
        "SELECT DISTINCT ON (col, 2) 1",
        "SELECT 1 ORDER BY 1",
        "SELECT 1 ORDER BY 1 ASC, 2 DESC",
        "SELECT 1 ORDER BY 1 NULLS FIRST",
        "SELECT 1 ORDER BY col DESC NULLS LAST",
        "SELECT 1 LIMIT 5",
        "SELECT 1 LIMIT NULL",
        "SELECT 1 OFFSET 2",
        "SELECT 1 LIMIT 5 OFFSET 2",
        "SELECT 1 FETCH FIRST ROW ONLY",
        "SELECT 1 ORDER BY 1 FETCH FIRST 5 ROWS WITH TIES",
        "SELECT 1 GROUP BY 1",
        "SELECT 1 GROUP BY DISTINCT 1",
        "SELECT 1 GROUP BY col, 2",
        "SELECT 1 HAVING TRUE",
        "SELECT 1 GROUP BY 1 HAVING 1 = 1",
        "SELECT DISTINCT ON (col) col, 1 FROM t WHERE col = 1 \
         GROUP BY col HAVING TRUE ORDER BY col DESC NULLS LAST LIMIT 5 OFFSET 2",
    ];
    for src in cases {
        let first = parse(src).unwrap_or_else(|e| panic!("{src:?} should parse: {e}"));
        let sql = unparse(&first);
        assert_eq!(sql, src, "canonical 输出应与输入逐字节一致: {src:?}");
        let second = parse(&sql)
            .unwrap_or_else(|e| panic!("unparse output {sql:?} (from {src:?}) should parse: {e}"));
        assert_eq!(first, second, "roundtrip AST mismatch: {src:?} -> {sql:?}");
    }
}

// --------------------------------------------------------------- 负例 span

#[test]
fn malformed_clause_spans() {
    // 缺目标列：错误锚在 DISTINCT（7..15）。
    let (msg, start, end) = error("SELECT DISTINCT");
    assert_eq!(msg, "syntax error");
    assert_eq!((start, end), (7, 15));

    // 缺排序表达式：锚在最后一个 token BY（15..17）。
    let (msg, start, end) = error("SELECT 1 ORDER BY");
    assert_eq!(msg, "syntax error");
    assert_eq!((start, end), (15, 17));

    // 缺 OFFSET 值：锚在 OFFSET（9..15）。
    let (msg, start, end) = error("SELECT 1 OFFSET");
    assert_eq!(msg, "syntax error");
    assert_eq!((start, end), (9, 15));

    // 缺 GROUP BY 项：锚在 BY（15..17）。
    let (msg, start, end) = error("SELECT 1 GROUP BY");
    assert_eq!(msg, "syntax error");
    assert_eq!((start, end), (15, 17));
}

// ----------------------------------------------------------- 显式拒绝路径

#[test]
fn explicit_rejects() {
    // LIMIT #,# 上游同一文案（parser_errposition(@1) -> LIMIT）。
    let (msg, start, end) = error("SELECT 1 LIMIT 1, 2");
    assert_eq!(msg, "LIMIT #,# syntax is not supported");
    assert_eq!((start, end), (9, 14));

    // ORDER BY ... USING <op>（qual_all_Op 未译）锚在 USING。
    let (msg, start, end) = error("SELECT 1 ORDER BY 1 USING <");
    assert_eq!(msg, "ORDER BY USING operator is not supported");
    assert_eq!((start, end), (20, 25));

    // 带符号的 FETCH 值（一元 +/- 未译）锚在符号。
    let (msg, start, end) = error("SELECT 1 FETCH FIRST -1 ROWS ONLY");
    assert_eq!(msg, "signed FETCH/OFFSET value is not supported");
    assert_eq!((start, end), (21, 22));

    // WITH TIES 必须带 ORDER BY（上游 insertSelectOptions 同一文案）。
    let (msg, start, _) = error("SELECT 1 FETCH FIRST 5 ROWS WITH TIES");
    assert_eq!(msg, "WITH TIES cannot be specified without ORDER BY clause");
    assert_eq!(start, 0);

    // GROUP BY 的 grouping set 族未译：逐形态显式拒绝。
    let cases = [
        ("SELECT 1 GROUP BY ()", "empty grouping set in GROUP BY is not supported", 18, 19),
        ("SELECT 1 GROUP BY CUBE (1)", "CUBE in GROUP BY is not supported", 18, 22),
        ("SELECT 1 GROUP BY ROLLUP (1)", "ROLLUP in GROUP BY is not supported", 18, 24),
        (
            "SELECT 1 GROUP BY GROUPING SETS (1)",
            "GROUPING SETS in GROUP BY is not supported",
            18,
            26,
        ),
    ];
    for (src, want_msg, want_start, want_end) in cases {
        let (msg, start, end) = error(src);
        assert_eq!(msg, want_msg, "message for {src:?}");
        assert_eq!((start, end), (want_start, want_end), "span for {src:?}");
    }

    // WINDOW / INTO / FOR UPDATE / WITH 子句未译：显式拒绝。
    let (msg, start, end) = error("SELECT 1 WINDOW w AS ()");
    assert_eq!(msg, "WINDOW clause is not supported");
    assert_eq!((start, end), (9, 15));

    let (msg, start, end) = error("SELECT 1 INTO t");
    assert_eq!(msg, "INTO clause in SELECT is not supported");
    assert_eq!((start, end), (9, 13));

    let (msg, start, end) = error("SELECT 1 FROM t FOR UPDATE");
    assert_eq!(msg, "FOR UPDATE/SHARE is not supported");
    assert_eq!((start, end), (16, 26));

    // WITH/CTE 自第九片起支持（此处只验证入口不再拒绝；细节见
    // tests/pg_cte_subquery_roundtrip.rs）。
    parse("WITH x AS (SELECT 1) SELECT 1").expect("WITH should parse");

    // ORDER BY / LIMIT 的算术表达式自第六片起已支持；`^` 自第十一片起直译；
    // 仍未译的运算符族（IS DISTINCT FROM / SIMILAR 等）继续由 a_expr 显式拒绝。
    parse("SELECT 1 ORDER BY 1 + 1").expect("arithmetic in ORDER BY");
    parse("SELECT 1 LIMIT 1 + 1").expect("arithmetic in LIMIT");
    parse("SELECT 1 ORDER BY 1 ^ 2").expect("exponent in ORDER BY");
    let (msg, _, _) = error("SELECT 1 ORDER BY 1 IS DISTINCT FROM 2");
    assert_eq!(msg, "a_expr form is not supported");
}

#[test]
fn for_read_only_is_a_noop() {
    // 上游 for_locking_clause: FOR READ ONLY -> NIL（无锁定子句）。
    let tree = parse("SELECT 1 FROM t FOR READ ONLY").expect("FOR READ ONLY should parse");
    assert_eq!(tree, parse("SELECT 1 FROM t").unwrap());
}
