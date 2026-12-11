//! PP10b 首片 golden：`SELECT <integer-literal>` 的 AST 形状与源位置；
//! 外加负例 `SELEC 1` 的语法错误位置。
//!
//! 断言口径（与上游 `parsenodes.h` 对齐）：
//! - `RawStmt.stmt_location/stmt_len` 为字节偏移（分号补齐 stmt_len）；
//! - `ResTarget.location` / `A_Const.location` 为 token 起始字节偏移；
//! - 错误 span 为出错 token 的字节区间（半开）。

use dendro_parse::pg::ast::{Node, ParseTree};
use dendro_parse::pg::parse;
use dendro_parse::ParseError;

fn select_stmt(tree: &ParseTree) -> (&Node, &dendro_parse::pg::ast::SelectStmt) {
    assert_eq!(tree.stmts.len(), 1, "expected exactly one statement");
    let raw = match &tree.stmts[0] {
        Node::RawStmt(raw) => raw,
        other => panic!("expected RawStmt, got {:?}", other),
    };
    match raw.stmt.as_ref() {
        Node::SelectStmt(sel) => (&tree.stmts[0], sel),
        other => panic!("expected SelectStmt, got {:?}", other),
    }
}

#[test]
fn select_integer_ast_no_semicolon() {
    let tree = parse("SELECT 1").expect("SELECT 1 should parse");
    let (node, sel) = select_stmt(&tree);
    let Node::RawStmt(raw) = node else { unreachable!() };
    // 无分号：上游不跑 updateRawStmtEnd，stmt_len 保持 0。
    assert_eq!((raw.stmt_location, raw.stmt_len), (0, 0));

    assert_eq!(sel.target_list.len(), 1);
    let Node::ResTarget(rt) = &sel.target_list[0] else {
        panic!("expected ResTarget, got {:?}", sel.target_list[0]);
    };
    assert_eq!(rt.name, None);
    assert_eq!(rt.location, 7); // "SELECT " 之后
    match rt.val.as_ref() {
        Node::AConst(c) => {
            assert_eq!(c.ival, 1);
            assert_eq!(c.location, 7);
        }
        other => panic!("expected AConst, got {:?}", other),
    }
    // 首片未构造的子句保持上游默认（NULL / NIL / false）。
    assert!(sel.distinct_clause.is_empty());
    assert!(sel.from_clause.is_empty());
    assert!(sel.group_clause.is_empty());
    assert!(sel.window_clause.is_empty());
    assert!(sel.into_clause.is_empty());
    assert!(sel.where_clause.is_empty());
    assert!(sel.having_clause.is_empty());
    assert!(!sel.group_distinct);
}

#[test]
fn select_integer_ast_with_semicolon_gets_stmt_len() {
    let tree = parse("SELECT 1;").expect("SELECT 1; should parse");
    let (node, sel) = select_stmt(&tree);
    let Node::RawStmt(raw) = node else { unreachable!() };
    // ';' 位于偏移 8：stmt_len = 8 - 0。
    assert_eq!((raw.stmt_location, raw.stmt_len), (0, 8));
    assert_eq!(sel.target_list.len(), 1);
}

#[test]
fn select_two_integers_keeps_target_order_and_locations() {
    let tree = parse("SELECT 1, 2;").expect("SELECT 1, 2; should parse");
    let (_, sel) = select_stmt(&tree);
    assert_eq!(sel.target_list.len(), 2);
    let mut got = Vec::new();
    for t in &sel.target_list {
        let Node::ResTarget(rt) = t else { panic!("expected ResTarget") };
        let Node::AConst(c) = rt.val.as_ref() else { panic!("expected AConst") };
        got.push((c.ival, c.location, rt.location));
    }
    // "SELECT 1, 2;" -> 1 @7, 2 @10；ResTarget location = 表达式起点。
    assert_eq!(got, vec![(1, 7, 7), (2, 10, 10)]);
}

#[test]
fn two_statements_append_and_fix_previous_length() {
    let tree = parse("SELECT 1; SELECT 2;").expect("two selects should parse");
    assert_eq!(tree.stmts.len(), 2);
    let spans: Vec<(i32, i32)> = tree
        .stmts
        .iter()
        .map(|n| match n {
            Node::RawStmt(raw) => (raw.stmt_location, raw.stmt_len),
            other => panic!("expected RawStmt, got {:?}", other),
        })
        .collect();
    // 第一条在分号 @2=8 处补齐长度 8；第二条从 @2+1=9 起（含前导空格，
    // 与上游 makeRawStmt($3, @2+1) 一致），尾分号 18 处补 9。
    assert_eq!(spans, vec![(0, 8), (9, 9)]);
}

#[test]
fn misspelled_select_is_syntax_error_with_position() {
    let err = parse("SELEC 1").expect_err("SELEC must not parse");
    match err {
        ParseError::Syntax { message, span } => {
            assert_eq!(message, "syntax error");
            // 出错 lookahead 是 IDENT "SELEC"：偏移 [0, 5)，行列 1:1-1:6。
            assert_eq!((span.start.offset, span.end.offset), (0, 5));
            assert_eq!((span.start.line, span.start.col), (1, 1));
            assert_eq!((span.end.line, span.end.col), (1, 6));
        }
        other => panic!("expected Syntax, got {:?}", other),
    }
}
