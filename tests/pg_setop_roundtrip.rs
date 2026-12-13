//! PP10b 第七片 golden：集合运算（`UNION` / `INTERSECT` / `EXCEPT`，含
//! `ALL`/`DISTINCT`）与括号 SELECT（`select_with_parens`）。
//!
//! 断言口径（与上游 PG 16 `parsenodes.h` / `gram.y` 对齐）：
//! - 集合运算复用 `SelectStmt`：`op`（`SetOperation::{None,Union,Intersect,Except}`）、
//!   `all`（只有 `ALL` 为 true；`DISTINCT` 与默认都记 false）、`larg`/`rarg`
//!   （左右子 `SelectStmt`）。集合运算节点本身**没有 location 字段**（上游同），
//!   位置由叶子目标列表/表达式携带；
//! - 优先级/结合性来自上游 `%left UNION EXCEPT`（同级、左结合）与
//!   `%left INTERSECT`（更高）：`a UNION b INTERSECT c` = `a UNION (b INTERSECT c)`，
//!   `a UNION b UNION c` = `(a UNION b) UNION c`；
//! - 括号不产生 AST 节点（`select_with_parens: '(' … ')'` → `$$ = $2`），
//!   但会改变树形（如右嵌套集合运算）；
//! - `ORDER BY` / `LIMIT` 由 `insertSelectOptions` 挂到整个集合运算节点
//!   （`select_no_parens: select_clause …`）。
//!
//! 同时覆盖：canonical unparse（优先级/括号最小化）、`parse -> unparse -> parse`
//! span 同构、负例 span，以及 TABLE 相邻形态的显式拒绝（ARRAY/ANY/ALL
//! 子查询自第十七片起直译）
//! （CTE 与子查询自第九片起支持，见 tests/pg_cte_subquery_roundtrip.rs）。

use dendro_parse::pg::ast::{LimitOption, Node, ParseTree, SelectStmt, SetOperation, SortBy};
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

/// 叶子 SELECT 的第一个目标常量（`ival`, `location`）。
fn first_const(sel: &SelectStmt) -> (i64, i32) {
    assert_eq!(sel.op, SetOperation::None, "expected a leaf SELECT");
    let Node::ResTarget(rt) = &sel.target_list[0] else {
        panic!("expected ResTarget, got {:?}", sel.target_list[0]);
    };
    let Node::AConst(c) = rt.val.as_ref() else {
        panic!("expected A_Const, got {:?}", rt.val);
    };
    (c.ival, c.location)
}

fn left(sel: &SelectStmt) -> &SelectStmt {
    sel.larg
        .as_deref()
        .unwrap_or_else(|| panic!("expected larg, got {:?}", sel.op))
}

fn right(sel: &SelectStmt) -> &SelectStmt {
    sel.rarg
        .as_deref()
        .unwrap_or_else(|| panic!("expected rarg, got {:?}", sel.op))
}

fn sortby(sel: &SelectStmt, i: usize) -> &SortBy {
    match &sel.sort_clause[i] {
        Node::SortBy(sb) => sb,
        other => panic!("expected SortBy, got {:?}", other),
    }
}

fn limit_const(sel: &SelectStmt) -> (i64, i32) {
    let Node::AConst(c) = sel.limit_count.as_ref() else {
        panic!("expected AConst limit, got {:?}", sel.limit_count);
    };
    (c.ival, c.location)
}

fn syntax_error(src: &str) -> (String, usize, usize) {
    let err = parse(src).expect_err("expected parse error");
    match err {
        ParseError::Syntax { message, span } => (message, span.start.offset, span.end.offset),
        other => panic!("expected Syntax, got {:?}", other),
    }
}

fn reparse_ok(src: &str) -> ParseTree {
    parse(src).unwrap_or_else(|e| panic!("{src:?} should parse: {e}"))
}

// ------------------------------------------------------- AST / 位置 / 量词

#[test]
fn union_ast_and_locations() {
    let tree = reparse_ok("SELECT 1 UNION SELECT 2");
    let sel = select(&tree);
    assert_eq!(sel.op, SetOperation::Union);
    assert!(!sel.all);
    assert!(sel.sort_clause.is_empty());
    assert!(sel.limit_count.is_empty());
    assert_eq!(sel.limit_option, LimitOption::Default);
    // 集合运算节点自身不带 target/from。
    assert!(sel.target_list.is_empty());
    assert!(sel.from_clause.is_empty());
    assert_eq!(first_const(left(sel)), (1, 7));
    assert_eq!(first_const(right(sel)), (2, 22));
    assert_eq!(left(sel).op, SetOperation::None);
    assert_eq!(right(sel).op, SetOperation::None);
}

#[test]
fn each_set_operation_and_quantifier() {
    // UNION ALL -> all = true。
    let sel = &reparse_ok("SELECT 1 UNION ALL SELECT 2");
    let sel = select(sel);
    assert_eq!(sel.op, SetOperation::Union);
    assert!(sel.all);
    assert_eq!(first_const(right(sel)), (2, 26));

    // UNION DISTINCT 与默认同形：all = false。
    let tree = reparse_ok("SELECT 1 UNION DISTINCT SELECT 2");
    let sel = select(&tree);
    assert_eq!(sel.op, SetOperation::Union);
    assert!(!sel.all);
    assert_eq!(first_const(right(sel)), (2, 31));

    // INTERSECT [ALL]。
    let tree = reparse_ok("SELECT 1 INTERSECT SELECT 2");
    let sel = select(&tree);
    assert_eq!(sel.op, SetOperation::Intersect);
    assert!(!sel.all);
    assert_eq!(first_const(right(sel)), (2, 26));

    let tree = reparse_ok("SELECT 1 INTERSECT ALL SELECT 2");
    let sel = select(&tree);
    assert_eq!(sel.op, SetOperation::Intersect);
    assert!(sel.all);

    // EXCEPT [ALL]。
    let tree = reparse_ok("SELECT 1 EXCEPT SELECT 2");
    let sel = select(&tree);
    assert_eq!(sel.op, SetOperation::Except);
    assert!(!sel.all);
    assert_eq!(first_const(right(sel)), (2, 23));

    let tree = reparse_ok("SELECT 1 EXCEPT ALL SELECT 2");
    let sel = select(&tree);
    assert_eq!(sel.op, SetOperation::Except);
    assert!(sel.all);
}

// ----------------------------------------------------- 优先级 / 结合性

#[test]
fn intersect_binds_tighter_than_union_except() {
    // a UNION b INTERSECT c -> a UNION (b INTERSECT c)。
    let tree = reparse_ok("SELECT 1 UNION SELECT 2 INTERSECT SELECT 3");
    let sel = select(&tree);
    assert_eq!(sel.op, SetOperation::Union);
    assert_eq!(first_const(left(sel)), (1, 7));
    assert_eq!(right(sel).op, SetOperation::Intersect);
    assert_eq!(first_const(left(right(sel))), (2, 22));
    assert_eq!(first_const(right(right(sel))), (3, 41));

    // a INTERSECT b UNION c -> (a INTERSECT b) UNION c。
    let tree = reparse_ok("SELECT 1 INTERSECT SELECT 2 UNION SELECT 3");
    let sel = select(&tree);
    assert_eq!(sel.op, SetOperation::Union);
    assert_eq!(left(sel).op, SetOperation::Intersect);
    assert_eq!(first_const(right(sel)), (3, 41));

    // a UNION b EXCEPT c：UNION/EXCEPT 同级左结合 -> (a UNION b) EXCEPT c。
    let tree = reparse_ok("SELECT 1 UNION SELECT 2 EXCEPT SELECT 3");
    let sel = select(&tree);
    assert_eq!(sel.op, SetOperation::Except);
    assert_eq!(left(sel).op, SetOperation::Union);
    assert_eq!(first_const(right(sel)), (3, 38));
}

#[test]
fn same_precedence_is_left_associative() {
    // a UNION b UNION c -> (a UNION b) UNION c。
    let tree = reparse_ok("SELECT 1 UNION SELECT 2 UNION SELECT 3");
    let sel = select(&tree);
    assert_eq!(sel.op, SetOperation::Union);
    assert_eq!(left(sel).op, SetOperation::Union);
    assert_eq!(right(sel).op, SetOperation::None);
    assert_eq!(first_const(right(left(sel))), (2, 22));
    assert_eq!(first_const(right(sel)), (3, 37));

    // a EXCEPT b EXCEPT c -> (a EXCEPT b) EXCEPT c。
    let tree = reparse_ok("SELECT 1 EXCEPT SELECT 2 EXCEPT SELECT 3");
    let sel = select(&tree);
    assert_eq!(sel.op, SetOperation::Except);
    assert_eq!(left(sel).op, SetOperation::Except);
    assert_eq!(first_const(right(sel)), (3, 39));
}

// ------------------------------------------------------ 括号 SELECT 操作数

#[test]
fn parenthesized_operands_reshape_the_tree() {
    // 右嵌套：a UNION (b UNION c)。括号改变结合性。
    let tree = reparse_ok("SELECT 1 UNION (SELECT 2 UNION SELECT 3)");
    let sel = select(&tree);
    assert_eq!(sel.op, SetOperation::Union);
    assert_eq!(first_const(left(sel)), (1, 7));
    assert_eq!(right(sel).op, SetOperation::Union);
    assert_eq!(first_const(left(right(sel))), (2, 23));
    assert_eq!(first_const(right(right(sel))), (3, 38));

    // 左括号提升优先级：(a UNION b) INTERSECT c。
    let tree = reparse_ok("(SELECT 1 UNION SELECT 2) INTERSECT SELECT 3");
    let sel = select(&tree);
    assert_eq!(sel.op, SetOperation::Intersect);
    assert_eq!(left(sel).op, SetOperation::Union);
    assert_eq!(first_const(left(left(sel))), (1, 8));
    assert_eq!(first_const(right(left(sel))), (2, 23));
    assert_eq!(first_const(right(sel)), (3, 43));

    // 冗余括号不改变 AST（也不产生节点）：(SELECT 1) UNION SELECT 2。
    let tree = reparse_ok("(SELECT 1) UNION SELECT 2");
    let sel = select(&tree);
    assert_eq!(sel.op, SetOperation::Union);
    assert_eq!(first_const(left(sel)), (1, 8));
    assert_eq!(first_const(right(sel)), (2, 24));

    // 多层括号：((SELECT 1))。
    let tree = reparse_ok("((SELECT 1))");
    let sel = select(&tree);
    assert_eq!(sel.op, SetOperation::None);
    assert_eq!(first_const(sel), (1, 9));
}

// ------------------------------------------- ORDER BY / LIMIT 作用于集合运算

#[test]
fn order_and_limit_attach_to_setop_node() {
    let tree = reparse_ok("SELECT 1 UNION SELECT 2 ORDER BY 1 LIMIT 3");
    let sel = select(&tree);
    assert_eq!(sel.op, SetOperation::Union);
    assert_eq!(first_const(left(sel)), (1, 7));
    assert_eq!(first_const(right(sel)), (2, 22));
    // ORDER BY 挂在集合运算节点（不是右操作数）。
    assert_eq!(sel.sort_clause.len(), 1);
    assert_eq!(sortby(sel, 0).location, -1);
    assert!(right(sel).sort_clause.is_empty());
    let Node::AConst(order_expr) = sortby(sel, 0).node.as_ref() else {
        panic!("expected ORDER BY const");
    };
    assert_eq!((order_expr.ival, order_expr.location), (1, 33));
    // LIMIT 挂在集合运算节点。
    assert_eq!(limit_const(sel), (3, 41));
    assert_eq!(sel.limit_option, LimitOption::Count);

    // 括号 SELECT 自带 ORDER BY：留在右操作数里。
    let tree = reparse_ok("SELECT 1 UNION (SELECT 2 ORDER BY 2)");
    let sel = select(&tree);
    assert_eq!(sel.op, SetOperation::Union);
    assert!(sel.sort_clause.is_empty());
    assert_eq!(right(sel).sort_clause.len(), 1);
    assert_eq!(first_const(right(sel)), (2, 23));

    // 括号整体再排序：(a UNION b) ORDER BY …。
    let tree = reparse_ok("(SELECT 1 UNION SELECT 2) ORDER BY 1");
    let sel = select(&tree);
    assert_eq!(sel.op, SetOperation::Union);
    assert_eq!(sel.sort_clause.len(), 1);
    let Node::AConst(order_expr) = sortby(sel, 0).node.as_ref() else {
        panic!("expected ORDER BY const");
    };
    assert_eq!((order_expr.ival, order_expr.location), (1, 35));

    // 括号集合运算右操作数自带 LIMIT。
    let tree = reparse_ok("SELECT 1 UNION (SELECT 2 LIMIT 1)");
    let sel = select(&tree);
    assert!(sel.limit_count.is_empty());
    assert_eq!(limit_const(right(sel)), (1, 31));
    assert_eq!(right(sel).limit_option, LimitOption::Count);
}

// ------------------------------------------------------ canonical unparse 文本

#[test]
fn unparse_canonical_text() {
    let cases = [
        ("SELECT 1 UNION SELECT 2", "SELECT 1 UNION SELECT 2"),
        ("SELECT 1 UNION ALL SELECT 2", "SELECT 1 UNION ALL SELECT 2"),
        // DISTINCT 与默认同形：canonical 去掉 DISTINCT。
        ("SELECT 1 UNION DISTINCT SELECT 2", "SELECT 1 UNION SELECT 2"),
        ("SELECT 1 INTERSECT SELECT 2", "SELECT 1 INTERSECT SELECT 2"),
        ("SELECT 1 INTERSECT ALL SELECT 2", "SELECT 1 INTERSECT ALL SELECT 2"),
        ("SELECT 1 EXCEPT SELECT 2", "SELECT 1 EXCEPT SELECT 2"),
        ("SELECT 1 EXCEPT ALL SELECT 2", "SELECT 1 EXCEPT ALL SELECT 2"),
        // 优先级：INTERSECT 更高，右侧无需括号。
        (
            "SELECT 1 UNION SELECT 2 INTERSECT SELECT 3",
            "SELECT 1 UNION SELECT 2 INTERSECT SELECT 3",
        ),
        // 冗余括号去掉。
        ("(SELECT 1) UNION SELECT 2", "SELECT 1 UNION SELECT 2"),
        ("SELECT 1 UNION (SELECT 2)", "SELECT 1 UNION SELECT 2"),
        // 保住树形需要的括号（右嵌套 / 低优先级子式）。
        (
            "SELECT 1 UNION (SELECT 2 UNION SELECT 3)",
            "SELECT 1 UNION (SELECT 2 UNION SELECT 3)",
        ),
        (
            "(SELECT 1 UNION SELECT 2) INTERSECT SELECT 3",
            "(SELECT 1 UNION SELECT 2) INTERSECT SELECT 3",
        ),
        // ORDER BY / LIMIT 在集合运算尾部。
        (
            "SELECT 1 UNION SELECT 2 ORDER BY 1 LIMIT 3",
            "SELECT 1 UNION SELECT 2 ORDER BY 1 LIMIT 3",
        ),
        (
            "SELECT 1 UNION (SELECT 2 ORDER BY 2)",
            "SELECT 1 UNION (SELECT 2 ORDER BY 2)",
        ),
        (
            // 集合运算整体再排序：括号在外层 ORDER BY 下冗余，canonical 去掉。
            "(SELECT 1 UNION SELECT 2) ORDER BY 1",
            "SELECT 1 UNION SELECT 2 ORDER BY 1",
        ),
        // 左结合同级无需括号。
        (
            "SELECT 1 UNION SELECT 2 UNION SELECT 3",
            "SELECT 1 UNION SELECT 2 UNION SELECT 3",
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
    // canonical 输入：unparse 输出与输入逐字节一致，因此 AST（含字节位置）
    // 必须完全同构。
    let cases = [
        "SELECT 1 UNION SELECT 2",
        "SELECT 1 UNION ALL SELECT 2",
        "SELECT 1 INTERSECT SELECT 2",
        "SELECT 1 INTERSECT ALL SELECT 2",
        "SELECT 1 EXCEPT SELECT 2",
        "SELECT 1 EXCEPT ALL SELECT 2",
        "SELECT 1 UNION SELECT 2 INTERSECT SELECT 3",
        "SELECT 1 INTERSECT SELECT 2 UNION SELECT 3",
        "SELECT 1 UNION SELECT 2 EXCEPT SELECT 3",
        "SELECT 1 UNION SELECT 2 UNION SELECT 3",
        "SELECT 1 EXCEPT SELECT 2 EXCEPT SELECT 3",
        "SELECT 1 UNION (SELECT 2 UNION SELECT 3)",
        "(SELECT 1 UNION SELECT 2) INTERSECT SELECT 3",
        "SELECT 1 UNION ALL SELECT 2 INTERSECT SELECT 3",
        "SELECT 1 UNION SELECT 2 ORDER BY 1 LIMIT 3",
        "SELECT 1 UNION SELECT 2 LIMIT 3",
        "SELECT 1 UNION ALL SELECT 2 ORDER BY 2 DESC LIMIT 1 OFFSET 1",
        "SELECT 1 UNION SELECT 2 ORDER BY 1",
        "SELECT 1 UNION (SELECT 2 ORDER BY 2)",
        "SELECT 1 UNION (SELECT 2 LIMIT 1)",
        "SELECT col FROM t UNION SELECT col FROM u",
        "SELECT col FROM t UNION ALL SELECT col FROM u ORDER BY col LIMIT 2",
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

// --------------------------------------------------------------- 负例 span

#[test]
fn malformed_setop_spans() {
    // 缺右操作数：错误锚在最后一个 token（UNION）。
    let (msg, start, end) = syntax_error("SELECT 1 UNION");
    assert_eq!(msg, "syntax error");
    assert_eq!((start, end), (9, 14));

    // 末尾再挂一个 UNION（缺右操作数）：锚在最后一个 token（第二个 UNION）。
    let (msg, start, end) = syntax_error("SELECT 1 UNION SELECT 2 UNION");
    assert_eq!(msg, "syntax error");
    assert_eq!((start, end), (24, 29));

    // 集合运算右操作数缺表达式：锚在 ALL。
    let (msg, start, end) = syntax_error("SELECT 1 UNION ALL");
    assert_eq!(msg, "syntax error");
    assert_eq!((start, end), (15, 18));

    // 括号未闭合：锚在最后一个 token。
    let (msg, start, end) = syntax_error("SELECT 1 UNION (SELECT 2");
    assert_eq!(msg, "syntax error");
    assert_eq!((start, end), (23, 24));

    // 空括号。
    let (msg, start, end) = syntax_error("SELECT 1 UNION ()");
    assert_eq!(msg, "syntax error");
    assert_eq!((start, end), (16, 17));
}

// ------------------------------------------------------ 相邻形态显式拒绝

#[test]
fn unsupported_select_adjacent_forms_are_explicit() {
    // VALUES 自 DML 切片起已建模（`SelectStmt.values_lists`），不再是拒绝面；
    // `VALUES (1), (2)` 可作为集合运算操作数。
    let tree = reparse_ok("VALUES (1)");
    assert_eq!(select(&tree).values_lists.len(), 1);
    let tree = reparse_ok("VALUES (1), (2)");
    assert_eq!(select(&tree).values_lists.len(), 2);
    let tree = reparse_ok("SELECT 1 UNION VALUES (2)");
    assert_eq!(select(&tree).op, SetOperation::Union);
    assert_eq!(right(select(&tree)).values_lists.len(), 1);

    // `TABLE t` 自第十九片起直译（合成目标列 `*`，location = -1；见
    // tests/pg_query_misc_roundtrip.rs），可作为集合运算操作数。
    let tree = reparse_ok("TABLE t");
    let sel = select(&tree);
    assert_eq!(sel.target_list.len(), 1);
    assert_eq!(sel.from_clause.len(), 1);
    let tree = reparse_ok("SELECT 1 UNION TABLE t");
    assert_eq!(select(&tree).op, SetOperation::Union);
    assert_eq!(
        select(&tree)
            .rarg
            .as_deref()
            .expect("rarg")
            .from_clause
            .len(),
        1
    );

    // CTE / WITH 自第九片起支持（细节见 tests/pg_cte_subquery_roundtrip.rs）；
    // 这里只验证集合运算入口可用。
    parse("WITH x AS (SELECT 1) SELECT 1 UNION SELECT 2").expect("WITH + UNION should parse");

    // 标量子查询自第九片起支持（SubLink EXPR）。
    parse("SELECT (SELECT 1)").expect("scalar subquery should parse");

    // IN (subquery) 自第九片起支持（SubLink ANY）。
    parse("SELECT a IN (SELECT 1)").expect("IN subquery should parse");

    // EXISTS 自第九片起支持；ARRAY (subquery) / 子查询 ANY/ALL 自第十七片起
    // 直译（见 tests/pg_recursive_anyall_roundtrip.rs）。
    parse("SELECT EXISTS (SELECT 1)").expect("EXISTS should parse");
    parse("SELECT ARRAY (SELECT 1)").expect("ARRAY subquery should parse");
    parse("SELECT a = ANY (SELECT 1)").expect("ANY subquery should parse");
    parse("SELECT a = ALL (SELECT 1)").expect("ALL subquery should parse");

    // FROM 子查询自第九片起支持。
    parse("SELECT * FROM (SELECT 1) s").expect("FROM subquery should parse");
}
