//! PP10b 第十二片 golden：窗口规格 / 命名窗口 / `FILTER` / 聚合
//! `DISTINCT`/`ALL` / `WITHIN GROUP`。
//!
//! 断言口径（与上游 PG 16 `gram.y`/`parsenodes.h` 对齐）：
//! - `WindowDef`：`name`（`WINDOW w AS` / `OVER w`）、`refname`（`OVER (w …)`）、
//!   `partition_clause` / `order_clause`（`SortBy` 列表）、`frame_options`
//!   （`FRAMEOPTION_*` 位掩码）、`start_offset` / `end_offset`、`location`
//!   （`OVER (` / `WINDOW … AS (` 的左括号；`OVER w` 为标识符位置）；
//! - `FuncCall`：`agg_distinct`（`DISTINCT`，`ALL` 与默认同形）、
//!   `agg_within_group` + `agg_order`、`agg_filter`、`over`；
//! - roundtrip：canonical 文本 `parse -> unparse -> parse` 的 `ParseTree`
//!   （含字节位置）与第一次完全同构，且 unparse 不动点；
//! - 负例：语法错误 / 非法 frame 组合 / 互斥装饰子句，带明确文案；
//!   `VARIADIC` / 命名实参自第三十六片起直译。

use dendro_parse::pg::ast::{
    CoercionForm, Node, ParseTree, ResTarget, SelectStmt, SortBy, WindowDef,
    FRAMEOPTION_BETWEEN, FRAMEOPTION_DEFAULTS, FRAMEOPTION_EXCLUDE_CURRENT_ROW,
    FRAMEOPTION_EXCLUDE_GROUP, FRAMEOPTION_EXCLUDE_TIES, FRAMEOPTION_GROUPS,
    FRAMEOPTION_NONDEFAULT, FRAMEOPTION_RANGE, FRAMEOPTION_ROWS,
    FRAMEOPTION_START_CURRENT_ROW, FRAMEOPTION_START_OFFSET_FOLLOWING,
    FRAMEOPTION_START_OFFSET_PRECEDING, FRAMEOPTION_START_UNBOUNDED_PRECEDING,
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
        other => panic!("expected SelectStmt, got {other:?}"),
    }
}

fn func(node: &Node) -> &dendro_parse::pg::ast::FuncCall {
    match node {
        Node::ResTarget(rt) => func(&rt.val),
        Node::FuncCall(f) => f,
        other => panic!("expected FuncCall, got {other:?}"),
    }
}

fn target_func(src: &str) -> dendro_parse::pg::ast::FuncCall {
    let tree = parse(src).unwrap_or_else(|e| panic!("{src:?} should parse: {e}"));
    func(&select(&tree).target_list[0]).clone()
}

fn sort_by(node: &Node) -> &SortBy {
    let Node::SortBy(sb) = node else {
        panic!("expected SortBy, got {node:?}");
    };
    sb
}

fn window_def(node: &Node) -> &WindowDef {
    let Node::WindowDef(w) = node else {
        panic!("expected WindowDef, got {node:?}");
    };
    w
}

/// canonical 文本 roundtrip：AST（含位置）同构 + unparse 不动点。
fn roundtrip(src: &str) -> (ParseTree, String) {
    let first = parse(src).unwrap_or_else(|e| panic!("{src:?} should parse: {e}"));
    let sql1 = unparse(&first);
    assert!(!sql1.contains("/* unsupported"), "{src:?} -> {sql1:?}");
    assert_eq!(sql1, src, "canonical text mismatch for {src:?}");
    let second = parse(&sql1).unwrap_or_else(|e| panic!("reparse {sql1:?}: {e}"));
    assert_eq!(second, first, "AST drift for {src:?}");
    assert_eq!(unparse(&second), sql1, "not idempotent for {src:?}");
    (first, sql1)
}

fn syntax_error(src: &str) -> (String, usize) {
    let err = parse(src).expect_err("expected error");
    match err {
        ParseError::Syntax { message, span } => (message, span.start.offset),
        other => panic!("expected Syntax, got {other:?}"),
    }
}

#[test]
fn over_empty_spec_ast() {
    let tree = parse("SELECT count(*) OVER () FROM t").unwrap();
    let f = func(&select(&tree).target_list[0]);
    assert!(f.agg_star);
    let over = f.over.as_ref().expect("OVER");
    assert_eq!(over.name, None);
    assert_eq!(over.refname, None);
    assert!(over.partition_clause.is_empty());
    assert!(over.order_clause.is_empty());
    assert_eq!(over.frame_options, FRAMEOPTION_DEFAULTS);
    assert_eq!(over.location, 21); // '(' after OVER
    roundtrip("SELECT count(*) OVER () FROM t");
}

#[test]
fn over_partition_order_ast() {
    let src = "SELECT sum(x) OVER (PARTITION BY a, b ORDER BY c DESC NULLS LAST) FROM t";
    let (tree, _) = roundtrip(src);
    let f = func(&select(&tree).target_list[0]);
    let over = f.over.as_ref().expect("OVER");
    assert_eq!(over.location, 19);
    assert_eq!(over.partition_clause.len(), 2);
    assert_eq!(over.order_clause.len(), 1);
    let sb = sort_by(&over.order_clause[0]);
    assert_eq!(sb.sortby_dir, dendro_parse::pg::ast::SortByDir::Desc);
    assert_eq!(sb.sortby_nulls, dendro_parse::pg::ast::SortByNulls::Last);
}

#[test]
fn frame_rows_all_bounds() {
    let cases = [
        ("SELECT sum(x) OVER (ROWS UNBOUNDED PRECEDING) FROM t", FRAMEOPTION_START_UNBOUNDED_PRECEDING),
        ("SELECT sum(x) OVER (ROWS 1 PRECEDING) FROM t", FRAMEOPTION_START_OFFSET_PRECEDING),
        ("SELECT sum(x) OVER (ROWS CURRENT ROW) FROM t", FRAMEOPTION_START_CURRENT_ROW),
    ];
    for (src, start_bit) in cases {
        let (tree, _) = roundtrip(src);
        let f = func(&select(&tree).target_list[0]);
        let over = f.over.as_ref().expect("OVER");
        assert!(over.frame_options & FRAMEOPTION_NONDEFAULT != 0, "{src}");
        assert!(over.frame_options & FRAMEOPTION_ROWS != 0, "{src}");
        assert!(over.frame_options & start_bit != 0, "{src}");
        if start_bit == FRAMEOPTION_START_OFFSET_PRECEDING
            || start_bit == FRAMEOPTION_START_OFFSET_FOLLOWING
        {
            assert!(!over.start_offset.is_empty(), "{src}");
        }
    }
}

#[test]
fn frame_between_and_modes() {
    let cases = [
        (
            "SELECT sum(x) OVER (ROWS BETWEEN 1 PRECEDING AND 1 FOLLOWING) FROM t",
            FRAMEOPTION_ROWS,
        ),
        (
            "SELECT sum(x) OVER (RANGE BETWEEN UNBOUNDED PRECEDING AND CURRENT ROW) FROM t",
            FRAMEOPTION_RANGE,
        ),
        (
            "SELECT sum(x) OVER (GROUPS BETWEEN CURRENT ROW AND UNBOUNDED FOLLOWING) FROM t",
            FRAMEOPTION_GROUPS,
        ),
    ];
    for (src, mode) in cases {
        let (tree, _) = roundtrip(src);
        let f = func(&select(&tree).target_list[0]);
        let over = f.over.as_ref().unwrap();
        assert!(over.frame_options & FRAMEOPTION_BETWEEN != 0, "{src}");
        assert!(over.frame_options & mode != 0, "{src}");
    }
    // 起点为 OFFSET FOLLOWING 的合法组合（终点也必须 FOLLOWING）。
    let src = "SELECT sum(x) OVER (ROWS BETWEEN 1 FOLLOWING AND 2 FOLLOWING) FROM t";
    let (tree, _) = roundtrip(src);
    let over = func(&select(&tree).target_list[0]).over.clone().unwrap();
    assert!(over.frame_options & FRAMEOPTION_START_OFFSET_FOLLOWING != 0);
    assert!(!over.start_offset.is_empty());
}

#[test]
fn frame_exclusions() {
    let cases = [
        (
            "SELECT sum(x) OVER (ROWS BETWEEN UNBOUNDED PRECEDING AND CURRENT ROW EXCLUDE CURRENT ROW) FROM t",
            FRAMEOPTION_EXCLUDE_CURRENT_ROW,
        ),
        (
            "SELECT sum(x) OVER (ROWS BETWEEN UNBOUNDED PRECEDING AND CURRENT ROW EXCLUDE GROUP) FROM t",
            FRAMEOPTION_EXCLUDE_GROUP,
        ),
        (
            "SELECT sum(x) OVER (ROWS BETWEEN UNBOUNDED PRECEDING AND CURRENT ROW EXCLUDE TIES) FROM t",
            FRAMEOPTION_EXCLUDE_TIES,
        ),
    ];
    for (src, bit) in cases {
        let (tree, _) = roundtrip(src);
        let f = func(&select(&tree).target_list[0]);
        let over = f.over.as_ref().unwrap();
        assert_eq!(
            over.frame_options
                & (FRAMEOPTION_EXCLUDE_CURRENT_ROW
                    | FRAMEOPTION_EXCLUDE_GROUP
                    | FRAMEOPTION_EXCLUDE_TIES),
            bit,
            "{src}"
        );
    }
    // `EXCLUDE NO OTHERS` 与缺省同为 0 位，canonical 化时省略。
    let tree = parse(
        "SELECT sum(x) OVER (ROWS BETWEEN UNBOUNDED PRECEDING AND CURRENT ROW EXCLUDE NO OTHERS) FROM t",
    )
    .unwrap();
    let over = func(&select(&tree).target_list[0]).over.clone().unwrap();
    assert_eq!(
        over.frame_options
            & (FRAMEOPTION_EXCLUDE_CURRENT_ROW
                | FRAMEOPTION_EXCLUDE_GROUP
                | FRAMEOPTION_EXCLUDE_TIES),
        0
    );
    assert_eq!(
        unparse(&tree),
        "SELECT sum(x) OVER (ROWS BETWEEN UNBOUNDED PRECEDING AND CURRENT ROW) FROM t"
    );
}

#[test]
fn named_window_definition_and_over_name() {
    let src = "SELECT sum(x) OVER w FROM t WINDOW w AS (PARTITION BY a)";
    let (tree, _) = roundtrip(src);
    let sel = select(&tree);
    let over = func(&sel.target_list[0]).over.as_ref().unwrap();
    assert_eq!(over.name.as_deref(), Some("w"));
    assert_eq!(over.refname, None);
    assert_eq!(over.frame_options, FRAMEOPTION_DEFAULTS);
    assert_eq!(over.location, 19); // w
    assert_eq!(sel.window_clause.len(), 1);
    let def = window_def(&sel.window_clause[0]);
    assert_eq!(def.name.as_deref(), Some("w"));
    assert_eq!(def.partition_clause.len(), 1);
    assert_eq!(def.location, 40); // '(' in AS (
}

#[test]
fn named_window_inheritance() {
    let src = "SELECT sum(x) OVER (w ORDER BY b) FROM t WINDOW w AS (PARTITION BY a)";
    let (tree, _) = roundtrip(src);
    let sel = select(&tree);
    let over = func(&sel.target_list[0]).over.as_ref().unwrap();
    assert_eq!(over.name, None);
    assert_eq!(over.refname.as_deref(), Some("w"));
    assert_eq!(over.order_clause.len(), 1);
    assert_eq!(over.location, 19); // '(' after OVER
}

#[test]
fn multiple_named_windows() {
    let src = "SELECT sum(x) OVER w1, sum(y) OVER w2 FROM t WINDOW w1 AS (PARTITION BY a), w2 AS (ORDER BY b)";
    let (tree, _) = roundtrip(src);
    let sel = select(&tree);
    assert_eq!(sel.window_clause.len(), 2);
    assert_eq!(
        window_def(&sel.window_clause[0]).name.as_deref(),
        Some("w1")
    );
    assert_eq!(
        window_def(&sel.window_clause[1]).name.as_deref(),
        Some("w2")
    );
}

#[test]
fn filter_and_distinct() {
    let f = target_func("SELECT count(*) FILTER (WHERE a > 0) FROM t");
    assert!(f.agg_star);
    assert!(!f.agg_filter.is_empty());
    roundtrip("SELECT count(*) FILTER (WHERE a > 0) FROM t");

    let f = target_func("SELECT count(DISTINCT a) FROM t");
    assert!(f.agg_distinct);
    assert_eq!(f.args.len(), 1);
    roundtrip("SELECT count(DISTINCT a) FROM t");

    // ALL 与默认同形（上游不置位）；canonical unparse 省略 ALL。
    let tree = parse("SELECT count(ALL a) FROM t").unwrap();
    let f = func(&select(&tree).target_list[0]);
    assert!(!f.agg_distinct);
    assert_eq!(unparse(&tree), "SELECT count(a) FROM t");
}

#[test]
fn within_group_ordered_set() {
    let src = "SELECT percentile_cont(0.5) WITHIN GROUP (ORDER BY a) FROM t";
    let (tree, _) = roundtrip(src);
    let f = func(&select(&tree).target_list[0]);
    assert!(f.agg_within_group);
    assert_eq!(f.agg_order.len(), 1);
    assert_eq!(f.args.len(), 1);
    assert!(!f.agg_distinct);
}

#[test]
fn combined_decorations() {
    let src = "SELECT count(*) FILTER (WHERE a > 0) OVER (PARTITION BY b ORDER BY c ROWS BETWEEN 1 PRECEDING AND CURRENT ROW) FROM t";
    let (tree, _) = roundtrip(src);
    let f = func(&select(&tree).target_list[0]);
    assert!(!f.agg_filter.is_empty());
    let over = f.over.as_ref().unwrap();
    assert_eq!(over.partition_clause.len(), 1);
    assert_eq!(over.order_clause.len(), 1);
    assert!(over.frame_options & FRAMEOPTION_ROWS != 0);
}

#[test]
fn window_function_in_order_by() {
    let src = "SELECT a FROM t ORDER BY row_number() OVER (ORDER BY b)";
    let (tree, _) = roundtrip(src);
    let sel = select(&tree);
    let sb = sort_by(&sel.sort_clause[0]);
    let f = func(&sb.node);
    assert!(f.over.is_some());
}

#[test]
fn names_quoted_when_needed() {
    // 关键字/非常规标识符走 ColId 引号口径。
    roundtrip("SELECT sum(x) OVER \"select\" FROM t WINDOW \"select\" AS ()");
}

#[test]
fn negative_invalid_frames() {
    let cases = [
        (
            "SELECT sum(x) OVER (ROWS BETWEEN UNBOUNDED FOLLOWING AND CURRENT ROW) FROM t",
            "frame start cannot be UNBOUNDED FOLLOWING",
        ),
        (
            "SELECT sum(x) OVER (ROWS UNBOUNDED FOLLOWING) FROM t",
            "frame start cannot be UNBOUNDED FOLLOWING",
        ),
        (
            "SELECT sum(x) OVER (ROWS 1 FOLLOWING) FROM t",
            "frame starting from following row cannot end with current row",
        ),
        (
            "SELECT sum(x) OVER (ROWS BETWEEN CURRENT ROW AND 1 PRECEDING) FROM t",
            "frame starting from current row cannot have preceding rows",
        ),
        (
            "SELECT sum(x) OVER (ROWS BETWEEN 1 FOLLOWING AND CURRENT ROW) FROM t",
            "frame starting from following row cannot have preceding rows",
        ),
        (
            "SELECT sum(x) OVER (ROWS BETWEEN UNBOUNDED PRECEDING AND UNBOUNDED PRECEDING) FROM t",
            "frame end cannot be UNBOUNDED PRECEDING",
        ),
    ];
    for (src, msg) in cases {
        let (actual, _) = syntax_error(src);
        assert!(actual.contains(msg), "{src}: {actual}");
    }
}

#[test]
fn negative_decoration_conflicts() {
    let cases = [
        (
            "SELECT percentile_cont(0.5 ORDER BY x) WITHIN GROUP (ORDER BY y) FROM t",
            "cannot use multiple ORDER BY clauses with WITHIN GROUP",
        ),
        (
            "SELECT percentile_cont(DISTINCT x) WITHIN GROUP (ORDER BY y) FROM t",
            "cannot use DISTINCT with WITHIN GROUP",
        ),
    ];
    for (src, msg) in cases {
        let (actual, _) = syntax_error(src);
        assert!(actual.contains(msg), "{src}: {actual}");
    }
}

#[test]
fn variadic_and_named_args_now_supported() {
    // VARIADIC / 命名实参自第三十六片起直译（正例见
    // tests/pg_oracle_gaps_pa8_roundtrip.rs）。
    parse("SELECT f(VARIADIC x)").expect("VARIADIC should parse");
    parse("SELECT f(a => 1)").expect("named arg should parse");
}

#[test]
fn manual_func_variadic_rendered() {
    // 手工构造的 VARIADIC 节点 unparse 渲染末位 `VARIADIC` 实参；空实参
    // 形态仍显式标记（不静默丢标志）。
    let mut cr = dendro_parse::pg::ast::ColumnRef::default();
    cr.fields = vec![Node::String("x".to_string())];
    cr.location = -1;
    let mut f = dendro_parse::pg::ast::make_func_call(
        vec![Node::String("f".to_string())],
        vec![Node::ColumnRef(cr)],
        CoercionForm::ExplicitCall,
        0,
    );
    f.func_variadic = true;
    let tree = ParseTree {
        stmts: vec![Node::RawStmt(dendro_parse::pg::ast::RawStmt::new(
            Node::SelectStmt(Box::new(SelectStmt {
                target_list: vec![Node::ResTarget(ResTarget {
                    val: Box::new(Node::FuncCall(f)),
                    location: 7,
                    ..Default::default()
                })],
                ..Default::default()
            })),
            0,
        ))],
    };
    assert_eq!(unparse(&tree), "SELECT f(VARIADIC x)");
}
