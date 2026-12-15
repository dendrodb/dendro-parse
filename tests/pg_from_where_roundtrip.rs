//! PP10b 第三片 golden：`SELECT *`、基础 FROM（表/别名/schema.table）与
//! `WHERE <bool 常量 / 列比较>`；含 `parse -> unparse -> parse` AST 同构
//! 与畸形 FROM/WHERE 的负例 span。
//!
//! 断言口径（与上游 parsenodes.h 对齐）：
//! - `target_el: '*'` → `ResTarget.val = ColumnRef { fields: [A_Star] }`
//!   （上游同一形态），`location` 为 `*` 的字节偏移；
//! - `RangeVar`：`inh = true`（`relation_expr`），`ONLY` 为 `false`；
//!   `alias` 是 `AS ColId` / 裸 `ColId` 的 `Alias`；
//! - `A_Expr`：`kind = Op`，`name = ["="]` 等，`location` 为运算符起点。

use dendro_parse::pg::ast::{AExprKind, Node, ParseTree, RangeVar, ResTarget, SelectStmt};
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

fn target<'a>(sel: &'a SelectStmt, i: usize) -> &'a ResTarget {
    match &sel.target_list[i] {
        Node::ResTarget(rt) => rt,
        other => panic!("expected ResTarget, got {:?}", other),
    }
}

fn from_var(sel: &SelectStmt, i: usize) -> &RangeVar {
    match &sel.from_clause[i] {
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

#[test]
fn select_star_ast_and_location() {
    let tree = parse("SELECT *").expect("SELECT * should parse");
    let sel = select(&tree);
    assert_eq!(sel.target_list.len(), 1);
    let rt = target(sel, 0);
    assert_eq!(rt.name, None);
    assert_eq!(rt.location, 7);
    match rt.val.as_ref() {
        Node::ColumnRef(c) => {
            // 上游 target_el '*'：fields = list_make1(makeNode(A_Star))。
            assert_eq!(c.fields, vec![Node::AStar]);
            assert_eq!(c.location, 7);
        }
        other => panic!("expected ColumnRef, got {:?}", other),
    }
    assert!(sel.from_clause.is_empty());
    assert!(sel.where_clause.is_empty());
}

#[test]
fn select_star_and_column() {
    let tree = parse("SELECT *, col").expect("SELECT *, col should parse");
    let sel = select(&tree);
    assert_eq!(sel.target_list.len(), 2);
    assert_eq!(target(sel, 0).location, 7);
    assert_eq!(target(sel, 1).location, 10);
    let Node::ColumnRef(c) = target(sel, 0).val.as_ref() else {
        panic!("expected ColumnRef for *");
    };
    assert_eq!(c.fields, vec![Node::AStar]);
    let Node::ColumnRef(c) = target(sel, 1).val.as_ref() else {
        panic!("expected ColumnRef for col");
    };
    assert_eq!(c.fields, vec![Node::String("col".into())]);
}

#[test]
fn from_plain_table_ast_and_location() {
    let tree = parse("SELECT * FROM t").expect("FROM t should parse");
    let sel = select(&tree);
    assert_eq!(sel.from_clause.len(), 1);
    let rv = from_var(sel, 0);
    assert_eq!(rv.catalogname, None);
    assert_eq!(rv.schemaname, None);
    assert_eq!(rv.relname, "t");
    assert_eq!(rv.inh, true, "relation_expr sets inh = true");
    assert_eq!(rv.relpersistence, 'p');
    assert_eq!(rv.alias, None);
    assert_eq!(rv.location, 14); // "SELECT * FROM " 之后
    assert!(sel.where_clause.is_empty());
}

#[test]
fn from_alias_as_and_bare_are_equivalent() {
    let as_tree = parse("SELECT * FROM t AS x").expect("AS alias should parse");
    let bare_tree = parse("SELECT * FROM t x").expect("bare alias should parse");
    assert_eq!(as_tree, bare_tree, "AS ColId 与 ColId 语义等价");

    let sel = select(&as_tree);
    let rv = from_var(sel, 0);
    assert_eq!(rv.location, 14);
    let alias = rv.alias.as_ref().expect("alias");
    assert_eq!(alias.aliasname, "x");
    assert!(alias.colnames.is_empty());
}

#[test]
fn from_qualified_names() {
    let tree = parse("SELECT * FROM s.t").expect("schema.table should parse");
    let rv = from_var(select(&tree), 0);
    assert_eq!(rv.catalogname, None);
    assert_eq!(rv.schemaname.as_deref(), Some("s"));
    assert_eq!(rv.relname, "t");
    assert_eq!(rv.location, 14);

    let tree = parse("SELECT * FROM db.s.t").expect("catalog.schema.table should parse");
    let rv = from_var(select(&tree), 0);
    assert_eq!(rv.catalogname.as_deref(), Some("db"));
    assert_eq!(rv.schemaname.as_deref(), Some("s"));
    assert_eq!(rv.relname, "t");
    assert_eq!(rv.location, 14);
}

#[test]
fn from_only_sets_inh_false() {
    let tree = parse("SELECT * FROM ONLY s.t").expect("ONLY should parse");
    let rv = from_var(select(&tree), 0);
    assert_eq!(rv.inh, false);
    assert_eq!(rv.schemaname.as_deref(), Some("s"));
    assert_eq!(rv.relname, "t");
    assert_eq!(rv.location, 19); // ONLY 之后
}

#[test]
fn from_list_multiple_tables() {
    let tree = parse("SELECT * FROM t, u AS v").expect("from list should parse");
    let sel = select(&tree);
    assert_eq!(sel.from_clause.len(), 2);
    assert_eq!(from_var(sel, 0).relname, "t");
    assert_eq!(from_var(sel, 0).location, 14);
    let u = from_var(sel, 1);
    assert_eq!(u.relname, "u");
    assert_eq!(u.location, 17);
    assert_eq!(u.alias.as_ref().unwrap().aliasname, "v");
}

#[test]
fn where_bool_constant() {
    let tree = parse("SELECT * FROM t WHERE TRUE").expect("WHERE TRUE should parse");
    let sel = select(&tree);
    let Node::AConst(c) = sel.where_clause.as_ref() else {
        panic!("expected AConst, got {:?}", sel.where_clause);
    };
    assert_eq!(c.bool, Some(true));
    assert_eq!(c.location, 22);
}

#[test]
fn where_column_comparisons() {
    let cases = [
        ("SELECT * FROM t WHERE col = 1", "=", 26, 22, 28),
        ("SELECT * FROM t WHERE col <> 1", "<>", 26, 22, 29),
        ("SELECT * FROM t WHERE col < 1", "<", 26, 22, 28),
        ("SELECT * FROM t WHERE col > 1", ">", 26, 22, 28),
        ("SELECT * FROM t WHERE col <= 1", "<=", 26, 22, 29),
        ("SELECT * FROM t WHERE col >= 1", ">=", 26, 22, 29),
    ];
    for (src, op, op_off, lhs_off, rhs_off) in cases {
        let tree = parse(src).unwrap_or_else(|e| panic!("{src:?}: {e}"));
        let sel = select(&tree);
        let Node::AExpr(e) = sel.where_clause.as_ref() else {
            panic!("expected AExpr for {src:?}, got {:?}", sel.where_clause);
        };
        assert_eq!(e.kind, AExprKind::Op);
        assert_eq!(e.name, vec![Node::String(op.into())]);
        assert_eq!(e.location, op_off, "operator location for {src:?}");
        let Node::ColumnRef(l) = e.lexpr.as_ref() else {
            panic!("expected lexpr ColumnRef for {src:?}");
        };
        assert_eq!(l.fields, vec![Node::String("col".into())]);
        assert_eq!(l.location, lhs_off);
        let Node::AConst(r) = e.rexpr.as_ref() else {
            panic!("expected rexpr AConst for {src:?}");
        };
        assert_eq!(r.ival, 1);
        assert_eq!(r.location, rhs_off);
    }
}

#[test]
fn where_qualified_column_comparison() {
    let tree = parse("SELECT * FROM t WHERE a.b >= 2").expect("qualified where column");
    let sel = select(&tree);
    let Node::AExpr(e) = sel.where_clause.as_ref() else {
        panic!("expected AExpr");
    };
    assert_eq!(e.name, vec![Node::String(">=".into())]);
    let Node::ColumnRef(l) = e.lexpr.as_ref() else {
        panic!("expected ColumnRef");
    };
    assert_eq!(
        l.fields,
        vec![Node::String("a".into()), Node::String("b".into())]
    );
    let Node::AConst(r) = e.rexpr.as_ref() else {
        panic!("expected AConst");
    };
    assert_eq!(r.ival, 2);
}

#[test]
fn parenthesized_where_expression_keeps_semantics() {
    // `c_expr: '(' a_expr ')'` 直译：括号不产生 AST 节点（与上游同）。
    let tree = parse("SELECT * FROM t WHERE (col = 1)").expect("parenthesized pred");
    let sel = select(&tree);
    let Node::AExpr(e) = sel.where_clause.as_ref() else {
        panic!("expected AExpr");
    };
    assert_eq!(e.name, vec![Node::String("=".into())]);
    let Node::ColumnRef(l) = e.lexpr.as_ref() else {
        panic!("expected ColumnRef");
    };
    assert_eq!(l.location, 23); // 括号之后
}

#[test]
fn unparse_canonical_text() {
    let cases = [
        ("SELECT *", "SELECT *"),
        ("SELECT *, col", "SELECT *, col"),
        ("SELECT * FROM t", "SELECT * FROM t"),
        ("SELECT * FROM t AS x", "SELECT * FROM t AS x"),
        // 裸别名 canonical 化为 AS。
        ("SELECT * FROM t x", "SELECT * FROM t AS x"),
        ("SELECT * FROM s.t", "SELECT * FROM s.t"),
        ("SELECT * FROM db.s.t", "SELECT * FROM db.s.t"),
        ("SELECT * FROM ONLY t", "SELECT * FROM ONLY t"),
        ("SELECT * FROM t, u AS v", "SELECT * FROM t, u AS v"),
        ("SELECT * FROM t WHERE TRUE", "SELECT * FROM t WHERE TRUE"),
        (
            "SELECT * FROM t WHERE col = 1",
            "SELECT * FROM t WHERE col = 1",
        ),
        (
            "SELECT * FROM t WHERE col <> 'x'",
            "SELECT * FROM t WHERE col <> 'x'",
        ),
        // 括号在 AST 中无节点，canonical 重建去掉。
        (
            "SELECT * FROM t WHERE (col = 1)",
            "SELECT * FROM t WHERE col = 1",
        ),
        (
            "SELECT * FROM t WHERE col = 1; SELECT * FROM u",
            "SELECT * FROM t WHERE col = 1; SELECT * FROM u",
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
        "SELECT *",
        "SELECT *, col",
        "SELECT * FROM t",
        "SELECT * FROM t AS x",
        "SELECT * FROM s.t",
        "SELECT * FROM db.s.t",
        "SELECT * FROM ONLY t",
        "SELECT * FROM t, u AS v",
        "SELECT * FROM t WHERE TRUE",
        "SELECT * FROM t WHERE col = 1",
        "SELECT * FROM t WHERE col <= 1",
        "SELECT * FROM t WHERE t.col <> 'x'",
        "SELECT * FROM t WHERE col = 1; SELECT * FROM u",
    ];
    for src in cases {
        let first = parse(src).unwrap_or_else(|e| panic!("{src:?} should parse: {e}"));
        let sql = unparse(&first);
        let second = parse(&sql)
            .unwrap_or_else(|e| panic!("unparse output {sql:?} (from {src:?}) should parse: {e}"));
        assert_eq!(first, second, "roundtrip AST mismatch: {src:?} -> {sql:?}");
    }
}

#[test]
fn malformed_from_spans() {
    // EOF 处仍指向最后一个 token（FROM，偏移 9..13）。
    let (msg, start, end) = syntax_error("SELECT * FROM");
    assert_eq!(msg, "syntax error");
    assert_eq!((start, end), (9, 13));

    // 关系名位置给了常量 -> 语法错误锚在 `1`。
    let (msg, start, end) = syntax_error("SELECT * FROM 1");
    assert_eq!(msg, "syntax error");
    assert_eq!((start, end), (14, 15));
}

#[test]
fn malformed_where_spans() {
    // 缺 a_expr：错误锚在 WHERE（16..21）。
    let (msg, start, end) = syntax_error("SELECT * FROM t WHERE");
    assert_eq!(msg, "syntax error");
    assert_eq!((start, end), (16, 21));

    // 运算符后缺右操作数：错误锚在 `=`（26..27）。
    let (msg, start, end) = syntax_error("SELECT * FROM t WHERE col =");
    assert_eq!(msg, "syntax error");
    assert_eq!((start, end), (26, 27));
}

#[test]
fn unsupported_from_and_where_forms_are_explicit() {
    // 未翻译的 FROM 形态必须响亮拒绝，不允许静默产出空 FROM 项。
    // （JOIN 自第五片起支持；LATERAL 子查询/函数表、列别名表与函数表
    // `RangeFunction` 自第十九片起直译，见 tests/pg_query_misc_roundtrip.rs；
    // TABLESAMPLE 自第三十一片起直译；XMLTABLE 自第三十二片起直译。）
    parse("SELECT * FROM t TABLESAMPLE system (1)").expect("TABLESAMPLE should parse");
    parse("SELECT * FROM XMLTABLE('/r' PASSING 1 COLUMNS a TEXT)")
        .expect("XMLTABLE should parse");

    let src = "SELECT * FROM f() AS (a INTEGER COLLATE \"C\")";
    let (msg, start, _) = syntax_error(src);
    assert_eq!(msg, "ALTER COLUMN TYPE COLLATE is not supported");
    assert_eq!(start, src.find("COLLATE").unwrap());

    // IS [NOT] DISTINCT FROM 自第十六片直译；IS [NOT] DOCUMENT 自第十八片
    // 直译（见 tests/pg_value_funcs_roundtrip.rs）；IS [NOT] JSON 自
    // 第二十二片直译（谓词可出现在 WHERE，见
    // tests/pg_expr_pa8_roundtrip.rs）。
    let tree = parse("SELECT * FROM t WHERE a IS JSON").expect("WHERE IS JSON should parse");
    assert_eq!(unparse(&tree), "SELECT * FROM t WHERE a IS JSON");
    // AND/OR/NOT 自第六片起已支持（不再是拒绝面）。
    parse("SELECT * FROM t WHERE a AND b").expect("AND should be supported");
}
