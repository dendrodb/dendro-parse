//! PP10b 第五片 golden：FROM 的 JOIN 族（`CROSS JOIN` / `[INNER] JOIN … ON` /
//! `LEFT|RIGHT|FULL [OUTER] JOIN … ON`），含括号连接树、连接别名、链式连接、
//! `parse -> unparse -> parse` AST（含字节位置）同构，以及 `NATURAL`/`USING`
//! /`LATERAL`/`TABLESAMPLE`/函数表/子查询的显式拒绝。
//!
//! 断言口径（与上游 `parsenodes.h` 对齐）：
//! - `JoinExpr`：`jointype` / `is_natural` / `larg` / `rarg` / `quals` / `alias`；
//!   上游 `JoinExpr` **没有** `location` 字段，区间由子节点携带——
//!   `larg`/`rarg` 是 `RangeVar`（`location` = 关系名起点）或内层 `JoinExpr`，
//!   `quals` 是 `ON` 谓词的 `a_expr`（运算符位置即 `A_Expr.location`）；
//! - `CROSS JOIN` 在上游归 `JOIN_INNER`；本镜像保留 `JoinType::Cross` 以区分
//!   书写形态（unparse 需要），语义等价（见 `ast::JoinType` 注释）；
//! - 括号连接树不产生额外 AST 节点（`$$ = $2`），只允许通过
//!   `'(' joined_table ')' alias_clause` 挂连接别名；
//! - 关键字 `INNER`/`OUTER` 是噪音词，AST 不记录，canonical unparse 省去。

use dendro_parse::pg::ast::{JoinExpr, JoinType, Node, ParseTree, RangeVar, SelectStmt};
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

fn join(sel: &SelectStmt, i: usize) -> &JoinExpr {
    match &sel.from_clause[i] {
        Node::JoinExpr(j) => j,
        other => panic!("expected JoinExpr, got {:?}", other),
    }
}

fn range_var(node: &Node) -> &RangeVar {
    match node {
        Node::RangeVar(rv) => rv,
        other => panic!("expected RangeVar, got {:?}", other),
    }
}

fn syntax_error(src: &str) -> (String, usize, usize) {
    let err = parse(src).expect_err("expected syntax error");
    match err {
        ParseError::Syntax { message, span } => (message, span.start.offset, span.end.offset),
        other => panic!("expected Syntax, got {:?}", other),
    }
}

/// 递归给节点内所有 `location` 加 `delta`（用于比较“同一谓词出现在不同
/// 语法位置”时的结构等价）。
fn bump_locations(node: &mut Node, delta: i32) {
    match node {
        Node::AExpr(e) => {
            e.location += delta;
            bump_locations(&mut e.lexpr, delta);
            bump_locations(&mut e.rexpr, delta);
        }
        Node::ColumnRef(c) => c.location += delta,
        Node::AConst(c) => c.location += delta,
        Node::ResTarget(t) => {
            t.location += delta;
            bump_locations(&mut t.val, delta);
        }
        _ => {}
    }
}

#[test]
fn inner_join_ast_and_locations() {
    let tree = parse("SELECT * FROM t JOIN u ON t.a = u.a").expect("JOIN should parse");
    let sel = select(&tree);
    assert_eq!(sel.from_clause.len(), 1);
    let j = join(sel, 0);
    assert_eq!(j.jointype, JoinType::Inner);
    assert!(!j.is_natural);
    assert_eq!(j.alias, None);
    assert!(j.using_clause.is_empty());
    assert!(j.join_using_alias.is_none());
    assert_eq!(j.rtindex, 0);

    let left = range_var(&j.larg);
    assert_eq!(left.relname, "t");
    assert_eq!(left.location, 14, "larg 起点（t）");
    let right = range_var(&j.rarg);
    assert_eq!(right.relname, "u");
    assert_eq!(right.location, 21, "rarg 起点（u）");

    // JOIN 自身无 location：ON 谓词定位由 A_Expr 携带。
    let Node::AExpr(q) = j.quals.as_ref() else {
        panic!("expected AExpr quals, got {:?}", j.quals);
    };
    assert_eq!(q.name, vec![Node::String("=".into())]);
    assert_eq!(q.location, 30, "ON 谓词运算符起点");
    let Node::ColumnRef(l) = q.lexpr.as_ref() else {
        panic!("expected ColumnRef lexpr");
    };
    assert_eq!(l.location, 26);
    assert_eq!(
        l.fields,
        vec![Node::String("t".into()), Node::String("a".into())]
    );
    let Node::ColumnRef(r) = q.rexpr.as_ref() else {
        panic!("expected ColumnRef rexpr");
    };
    assert_eq!(r.location, 32);
}

#[test]
fn each_join_type() {
    // (SQL 前缀, 期望 jointype, larg 偏移, rarg 偏移, quals 字面量偏移)
    let cases = [
        (
            "SELECT * FROM t CROSS JOIN u",
            JoinType::Cross,
            14,
            27,
            None,
        ),
        (
            "SELECT * FROM t JOIN u ON TRUE",
            JoinType::Inner,
            14,
            21,
            Some(26),
        ),
        (
            "SELECT * FROM t INNER JOIN u ON TRUE",
            JoinType::Inner,
            14,
            27,
            Some(32),
        ),
        (
            "SELECT * FROM t LEFT JOIN u ON TRUE",
            JoinType::Left,
            14,
            26,
            Some(31),
        ),
        (
            "SELECT * FROM t LEFT OUTER JOIN u ON TRUE",
            JoinType::Left,
            14,
            32,
            Some(37),
        ),
        (
            "SELECT * FROM t RIGHT JOIN u ON TRUE",
            JoinType::Right,
            14,
            27,
            Some(32),
        ),
        (
            "SELECT * FROM t RIGHT OUTER JOIN u ON TRUE",
            JoinType::Right,
            14,
            33,
            Some(38),
        ),
        (
            "SELECT * FROM t FULL JOIN u ON TRUE",
            JoinType::Full,
            14,
            26,
            Some(31),
        ),
        (
            "SELECT * FROM t FULL OUTER JOIN u ON TRUE",
            JoinType::Full,
            14,
            32,
            Some(37),
        ),
    ];
    for (src, want, left_off, right_off, true_off) in cases {
        let tree = parse(src).unwrap_or_else(|e| panic!("{src:?}: {e}"));
        let j = join(select(&tree), 0);
        assert_eq!(j.jointype, want, "{src:?}");
        assert!(!j.is_natural, "{src:?}");
        assert_eq!(range_var(&j.larg).location, left_off, "{src:?} larg");
        assert_eq!(range_var(&j.rarg).location, right_off, "{src:?} rarg");
        match true_off {
            None => assert!(
                j.quals.is_empty(),
                "{src:?}: CROSS JOIN 的 quals 应为 NULL（Node::Empty）"
            ),
            Some(off) => {
                let Node::AConst(c) = j.quals.as_ref() else {
                    panic!("{src:?}: expected AConst quals, got {:?}", j.quals);
                };
                assert_eq!(c.bool, Some(true), "{src:?}");
                assert_eq!(c.location, off, "{src:?} ON TRUE 位置");
            }
        }
    }
}

#[test]
fn join_table_aliases() {
    let tree = parse("SELECT * FROM t AS a JOIN u AS b ON a.x = b.x").expect("aliases");
    let j = join(select(&tree), 0);
    assert_eq!(j.alias, None, "连接本身没有别名");
    let left = range_var(&j.larg);
    assert_eq!(left.location, 14);
    assert_eq!(left.alias.as_ref().unwrap().aliasname, "a");
    let right = range_var(&j.rarg);
    assert_eq!(right.location, 26);
    assert_eq!(right.alias.as_ref().unwrap().aliasname, "b");
    let Node::AExpr(q) = j.quals.as_ref() else {
        panic!("expected AExpr quals");
    };
    assert_eq!(q.location, 40, "ON 谓词运算符起点");

    // 裸表别名与 AS 等价（canonical 统一 AS）。
    let bare = parse("SELECT * FROM t a JOIN u b ON TRUE").expect("bare aliases");
    assert_eq!(unparse(&bare), "SELECT * FROM t AS a JOIN u AS b ON TRUE");
}

#[test]
fn parenthesized_join_with_alias() {
    let tree = parse("SELECT * FROM (t JOIN u ON TRUE) AS j").expect("parenthesized join");
    let j = join(select(&tree), 0);
    assert_eq!(j.jointype, JoinType::Inner);
    let alias = j.alias.as_ref().expect("join alias");
    assert_eq!(alias.aliasname, "j");
    assert_eq!(range_var(&j.larg).location, 15);
    assert_eq!(range_var(&j.rarg).location, 22);
    let Node::AConst(c) = j.quals.as_ref() else {
        panic!("expected AConst quals");
    };
    assert_eq!(c.location, 27);
}

#[test]
fn parenthesized_right_operand() {
    let tree = parse("SELECT * FROM t JOIN (u JOIN v ON TRUE) ON TRUE").expect("nested right");
    let j = join(select(&tree), 0);
    assert_eq!(range_var(&j.larg).relname, "t");
    let Node::JoinExpr(inner) = j.rarg.as_ref() else {
        panic!("expected inner JoinExpr, got {:?}", j.rarg);
    };
    assert_eq!(range_var(&inner.larg).relname, "u");
    assert_eq!(range_var(&inner.rarg).relname, "v");
    let Node::AConst(c) = inner.quals.as_ref() else {
        panic!("expected inner AConst quals");
    };
    assert_eq!(c.location, 34);
    let Node::AConst(c) = j.quals.as_ref() else {
        panic!("expected outer AConst quals");
    };
    assert_eq!(c.location, 43);
}

#[test]
fn chained_joins_are_left_deep() {
    let tree = parse("SELECT * FROM t JOIN u ON TRUE JOIN v ON TRUE").expect("chained");
    let outer = join(select(&tree), 0);
    // 内层：t JOIN u
    let Node::JoinExpr(inner) = outer.larg.as_ref() else {
        panic!("expected inner JoinExpr, got {:?}", outer.larg);
    };
    assert_eq!(range_var(&inner.larg).relname, "t");
    assert_eq!(range_var(&inner.rarg).relname, "u");
    let Node::AConst(c) = inner.quals.as_ref() else {
        panic!("expected inner quals");
    };
    assert_eq!(c.location, 26);
    // 外层：… JOIN v
    assert_eq!(range_var(&outer.rarg).relname, "v");
    assert_eq!(range_var(&outer.rarg).location, 36);
    let Node::AConst(c) = outer.quals.as_ref() else {
        panic!("expected outer quals");
    };
    assert_eq!(c.location, 41);
}

#[test]
fn on_predicate_reuses_where_a_expr() {
    // ON 谓词与 WHERE 谓词走同一 `a_expr` 动作（join_qual: ON a_expr）。
    let join_tree = parse("SELECT * FROM t JOIN u ON t.a = u.a").expect("ON predicate");
    let where_tree = parse("SELECT * FROM t WHERE t.a = u.a").expect("WHERE predicate");
    let j = join(select(&join_tree), 0);
    let sel = select(&where_tree);

    let mut on_qual = j.quals.as_ref().clone();
    let mut where_qual = sel.where_clause.as_ref().clone();
    // "ON " 与 "WHERE " 的起点差 4 字节；归一后应逐字段相同。
    bump_locations(&mut where_qual, 4);
    assert_eq!(on_qual, where_qual);
    // 归一前的原始节点不能相同（位置不同），确保上面的比较确实做了平移。
    on_qual = j.quals.as_ref().clone();
    where_qual = sel.where_clause.as_ref().clone();
    assert_ne!(on_qual, where_qual);
}

#[test]
fn unparse_canonical_text() {
    let cases = [
        // INNER/OUTER 噪音词 canonical 化。
        (
            "SELECT * FROM t INNER JOIN u ON TRUE",
            "SELECT * FROM t JOIN u ON TRUE",
        ),
        (
            "SELECT * FROM t LEFT OUTER JOIN u ON TRUE",
            "SELECT * FROM t LEFT JOIN u ON TRUE",
        ),
        (
            "SELECT * FROM t RIGHT OUTER JOIN u ON TRUE",
            "SELECT * FROM t RIGHT JOIN u ON TRUE",
        ),
        (
            "SELECT * FROM t FULL OUTER JOIN u ON TRUE",
            "SELECT * FROM t FULL JOIN u ON TRUE",
        ),
        // 括号只影响语法分组；无别名的括号在 AST 中无痕迹。
        (
            "SELECT * FROM (t JOIN u ON TRUE)",
            "SELECT * FROM t JOIN u ON TRUE",
        ),
        (
            "SELECT * FROM (t JOIN u ON TRUE) JOIN v ON TRUE",
            "SELECT * FROM t JOIN u ON TRUE JOIN v ON TRUE",
        ),
        // ON 谓词的括号不产生节点。
        (
            "SELECT * FROM t JOIN u ON (t.a = u.a)",
            "SELECT * FROM t JOIN u ON t.a = u.a",
        ),
        // 连接别名必须保留括号。
        (
            "SELECT * FROM (t JOIN u ON TRUE) AS j",
            "SELECT * FROM (t JOIN u ON TRUE) AS j",
        ),
        // 右子树是连接树时必须括号（JOIN 左结合）。
        (
            "SELECT * FROM t JOIN (u JOIN v ON TRUE) ON TRUE",
            "SELECT * FROM t JOIN (u JOIN v ON TRUE) ON TRUE",
        ),
        // FROM 列表中的连接项。
        (
            "SELECT * FROM t, u JOIN v ON TRUE",
            "SELECT * FROM t, u JOIN v ON TRUE",
        ),
        // 与 WHERE 组合。
        (
            "SELECT * FROM t LEFT JOIN u ON t.a = u.a WHERE u.b = 1",
            "SELECT * FROM t LEFT JOIN u ON t.a = u.a WHERE u.b = 1",
        ),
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
        "SELECT * FROM t JOIN u ON TRUE",
        "SELECT * FROM t JOIN u ON t.a = u.a",
        "SELECT * FROM t LEFT JOIN u ON TRUE",
        "SELECT * FROM t RIGHT JOIN u ON TRUE",
        "SELECT * FROM t FULL JOIN u ON TRUE",
        "SELECT * FROM t CROSS JOIN u",
        "SELECT * FROM t AS a JOIN u AS b ON a.x = b.x",
        "SELECT * FROM t JOIN u ON TRUE JOIN v ON TRUE",
        "SELECT * FROM t LEFT JOIN u ON TRUE RIGHT JOIN v ON TRUE",
        "SELECT * FROM (t JOIN u ON TRUE) AS j",
        "SELECT * FROM (t JOIN u ON TRUE) AS j JOIN v ON j.a = v.a",
        "SELECT * FROM t JOIN (u JOIN v ON TRUE) ON TRUE",
        "SELECT * FROM t, u JOIN v ON TRUE",
        "SELECT * FROM t LEFT JOIN u ON t.a = u.a WHERE u.b = 1",
        "SELECT * FROM t CROSS JOIN u CROSS JOIN v",
    ];
    for src in cases {
        let first = parse(src).unwrap_or_else(|e| panic!("{src:?} should parse: {e}"));
        let sql = unparse(&first);
        assert_eq!(sql, src, "canonical input should be stable: {src:?}");
        let second = parse(&sql)
            .unwrap_or_else(|e| panic!("unparse output {sql:?} (from {src:?}) should parse: {e}"));
        assert_eq!(first, second, "roundtrip AST mismatch: {src:?}");
    }
}

#[test]
fn join_rejects_are_explicit() {
    // NATURAL / USING 自第十三片起支持（见 tests/pg_dml_join_ext_roundtrip.rs）；
    // 这里只保留仍未建模的 ON 谓词族与非法 USING 形态
    // （IS [NOT] DISTINCT FROM 自第十六片起直译，现为正例）。
    parse("SELECT * FROM t JOIN u ON a IS DISTINCT FROM b")
        .expect("IS DISTINCT FROM in ON should parse");
    // IS JSON 谓词自第二十二片起直译（可出现在 ON 谓词）。
    let tree = parse("SELECT * FROM t JOIN u ON a IS JSON").expect("ON IS JSON should parse");
    assert_eq!(unparse(&tree), "SELECT * FROM t JOIN u ON a IS JSON");
    parse("SELECT * FROM t JOIN u ON a AND b").expect("AND in ON should be supported");

    // USING 必须有列名（空列表 / 缺括号直接语法错误，不静默接受）。
    let (msg, _, _) = syntax_error("SELECT * FROM t JOIN u USING ()");
    assert_eq!(msg, "syntax error");
    let (msg, _, _) = syntax_error("SELECT * FROM t JOIN u USING");
    assert_eq!(msg, "syntax error");
}

#[test]
fn unsupported_from_forms_stay_rejected_inside_joins() {
    // TABLESAMPLE 自第三十一片起直译；XMLTABLE 自第三十二片起直译；
    // LATERAL 子查询/函数表自第十九片起直译（见
    // tests/pg_query_misc_roundtrip.rs），FROM 子查询自第九片起支持
    // （细节见 tests/pg_cte_subquery_roundtrip.rs）。
    parse("SELECT * FROM t TABLESAMPLE system (1)").expect("TABLESAMPLE should parse");
    parse("SELECT * FROM t JOIN XMLTABLE('/r' PASSING 1 COLUMNS a TEXT) x ON TRUE")
        .expect("XMLTABLE join operand should parse");
    let t = parse("SELECT * FROM t JOIN f() AS x (a INTEGER COLLATE c) ON TRUE")
        .expect("function table column COLLATE should parse");
    assert_eq!(
        unparse(&t),
        "SELECT * FROM t JOIN f() AS x (a INTEGER COLLATE c) ON TRUE"
    );

    parse("SELECT * FROM (SELECT 1) s").expect("FROM subquery should parse");
    parse("SELECT * FROM t JOIN (SELECT 1) s ON TRUE")
        .expect("FROM subquery as join operand should parse");
    parse("SELECT * FROM t JOIN LATERAL (SELECT 1) x ON TRUE")
        .expect("LATERAL subquery as join operand should parse");
    parse("SELECT * FROM t JOIN LATERAL f() x ON TRUE")
        .expect("LATERAL function table as join operand should parse");
}

#[test]
fn malformed_join_spans() {
    // 缺 JOIN 右表：错误锚在最后一个 token（JOIN）。
    let (msg, start, end) = syntax_error("SELECT * FROM t JOIN");
    assert_eq!(msg, "syntax error");
    assert_eq!((start, end), (16, 20));

    // 缺 ON 谓词：锚在最后一个 token（ON / TRUE 之后）。
    let (msg, start, end) = syntax_error("SELECT * FROM t JOIN u ON");
    assert_eq!(msg, "syntax error");
    assert_eq!((start, end), (23, 25));

    let (msg, start, end) = syntax_error("SELECT * FROM t LEFT JOIN u");
    assert_eq!(msg, "syntax error");
    assert_eq!((start, end), (26, 27), "缺少 join_qual：锚在 u");

    // 缺右表（CROSS JOIN 之后）。
    let (msg, start, end) = syntax_error("SELECT * FROM t CROSS JOIN");
    assert_eq!(msg, "syntax error");
    assert_eq!((start, end), (22, 26), "缺少 table_ref：锚在 JOIN");

    // 括号连接树未闭合。
    let (msg, start, end) = syntax_error("SELECT * FROM (t JOIN u ON TRUE");
    assert_eq!(msg, "syntax error");
    assert_eq!((start, end), (27, 31), "锚在最后一个 token（TRUE）");
}
