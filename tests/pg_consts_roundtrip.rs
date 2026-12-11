//! PP10b 第二片 golden：非整数常量（SCONST/FCONST/BCONST/XCONST/TRUE/FALSE/
//! NULL）、列引用（`col` / `schema.col` / `col.*`）与 target 别名（`AS`/裸写）；
//! 外加 `parse -> unparse -> parse` 的 AST 同构（“解析与重建”）与负例 span。
//!
//! 断言口径（与上游 parsenodes.h 对齐）：
//! - `A_Const` 的值字段至多一个为 Some；NULL 用 `isnull`；位置均为 token 起点；
//! - `ColumnRef.fields` 元素是 `Node::String`（字段名）或 `Node::AStar`；
//! - `ResTarget.name` 为别名（`AS ColLabel` / BareColLabel 等价）。

use dendro_parse::pg::ast::{AConst, Node, ParseTree, ResTarget, SelectStmt};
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

fn aconst<'a>(rt: &'a ResTarget) -> &'a AConst {
    match rt.val.as_ref() {
        Node::AConst(c) => c,
        other => panic!("expected AConst, got {:?}", other),
    }
}

#[test]
fn string_const_fields_and_location() {
    let tree = parse("SELECT 'x'").expect("string literal should parse");
    let sel = select(&tree);
    let rt = target(sel, 0);
    assert_eq!(rt.location, 7);
    assert_eq!(rt.name, None);
    let c = aconst(rt);
    assert_eq!(c.sval.as_deref(), Some("x"));
    assert_eq!(c.location, 7);
    assert_eq!(c.fval, None);
    assert_eq!(c.bool, None);
    assert_eq!(c.bsval, None);
    assert!(!c.isnull);
    assert_eq!(c.ival, 0, "ival 只在整数形态下有效");
}

#[test]
fn float_const_keeps_source_spelling() {
    let tree = parse("SELECT 1.5").expect("float literal should parse");
    let sel = select(&tree);
    let c = aconst(target(sel, 0));
    assert_eq!(c.fval.as_deref(), Some("1.5"));
    assert_eq!(c.location, 7);
    assert_eq!(c.sval, None);
    assert!(!c.isnull);
}

#[test]
fn bool_and_null_consts_fields_and_locations() {
    let tree = parse("SELECT TRUE, FALSE, NULL").expect("bool/null literals should parse");
    let sel = select(&tree);
    assert_eq!(sel.target_list.len(), 3);

    let t = aconst(target(sel, 0));
    assert_eq!(t.bool, Some(true));
    assert_eq!(t.location, 7);

    let f = aconst(target(sel, 1));
    assert_eq!(f.bool, Some(false));
    assert_eq!(f.location, 13);

    let n = aconst(target(sel, 2));
    assert!(n.isnull);
    assert_eq!(n.bool, None);
    assert_eq!(n.sval, None);
    assert_eq!(n.fval, None);
    assert_eq!(n.location, 20);
}

#[test]
fn bit_string_consts_keep_literal_text() {
    let tree = parse("SELECT B'1010', X'1f'").expect("bit strings should parse");
    let sel = select(&tree);
    let b = aconst(target(sel, 0));
    assert_eq!(b.bsval.as_deref(), Some("b1010"));
    assert_eq!(b.location, 7);
    let x = aconst(target(sel, 1));
    assert_eq!(x.bsval.as_deref(), Some("x1f"));
    assert_eq!(x.location, 16);
}

#[test]
fn simple_column_ref() {
    let tree = parse("SELECT col").expect("column ref should parse");
    let sel = select(&tree);
    let rt = target(sel, 0);
    assert_eq!(rt.location, 7);
    match rt.val.as_ref() {
        Node::ColumnRef(c) => {
            assert_eq!(c.fields, vec![Node::String("col".to_string())]);
            assert_eq!(c.location, 7);
        }
        other => panic!("expected ColumnRef, got {:?}", other),
    }
}

#[test]
fn qualified_column_ref_and_star() {
    let tree = parse("SELECT schema.col, t.*").expect("qualified refs should parse");
    let sel = select(&tree);
    let Node::ColumnRef(c) = target(sel, 0).val.as_ref() else {
        panic!("expected ColumnRef");
    };
    assert_eq!(
        c.fields,
        vec![Node::String("schema".into()), Node::String("col".into())]
    );
    let Node::ColumnRef(s) = target(sel, 1).val.as_ref() else {
        panic!("expected ColumnRef");
    };
    assert_eq!(s.fields, vec![Node::String("t".into()), Node::AStar]);
}

#[test]
fn alias_as_and_bare_forms() {
    let tree = parse("SELECT 1 AS one, 'x' two").expect("aliases should parse");
    let sel = select(&tree);
    let a = target(sel, 0);
    assert_eq!(a.name.as_deref(), Some("one"));
    assert_eq!(aconst(a).ival, 1);
    let b = target(sel, 1);
    assert_eq!(b.name.as_deref(), Some("two"));
    assert_eq!(aconst(b).sval.as_deref(), Some("x"));
}

#[test]
fn keyword_words_work_as_names() {
    // unreserved / col_name / reserved / type_func_name 四类关键字走
    // ColId/ColLabel 的关键字分支（值 = kwlist 规范小写拼写）。
    let tree = parse("SELECT value, bigint").expect("unreserved/col_name keywords as cols");
    let sel = select(&tree);
    let Node::ColumnRef(v) = target(sel, 0).val.as_ref() else {
        panic!("expected ColumnRef");
    };
    assert_eq!(v.fields, vec![Node::String("value".into())]);
    let Node::ColumnRef(b) = target(sel, 1).val.as_ref() else {
        panic!("expected ColumnRef");
    };
    assert_eq!(b.fields, vec![Node::String("bigint".into())]);

    let tree = parse("SELECT 1 AS select, 2 AS authorization")
        .expect("reserved/type_func_name keywords as aliases");
    let sel = select(&tree);
    assert_eq!(target(sel, 0).name.as_deref(), Some("select"));
    assert_eq!(target(sel, 1).name.as_deref(), Some("authorization"));
}

#[test]
fn unparse_canonical_text() {
    let cases = [
        ("SELECT 1", "SELECT 1"),
        ("SELECT 'it''s'", "SELECT 'it''s'"),
        ("SELECT 1.5", "SELECT 1.5"),
        ("SELECT TRUE, FALSE, NULL", "SELECT TRUE, FALSE, NULL"),
        ("SELECT B'1010'", "SELECT B'1010'"),
        ("SELECT X'1f'", "SELECT X'1f'"),
        ("SELECT schema.col", "SELECT schema.col"),
        ("SELECT t.*", "SELECT t.*"),
        ("SELECT 1 AS one", "SELECT 1 AS one"),
        // 裸别名 canonical 化为 AS；ColLabel 接受的关键字裸写（不改变 AST）。
        ("SELECT 1 select", "SELECT 1 AS select"),
        ("SELECT value", "SELECT value"),
        ("SELECT 1; SELECT 'x'", "SELECT 1; SELECT 'x'"),
    ];
    for (src, want) in cases {
        let tree = parse(src).unwrap_or_else(|e| panic!("{src:?} should parse: {e}"));
        assert_eq!(unparse(&tree), want, "unparse({src:?})");
    }
}

#[test]
fn parse_unparse_parse_ast_isomorphic() {
    let cases = [
        "SELECT 1",
        "SELECT 'x'",
        "SELECT 'it''s'",
        "SELECT 1.5",
        "SELECT TRUE, FALSE, NULL",
        "SELECT B'1010'",
        "SELECT X'1f'",
        "SELECT col",
        "SELECT schema.col",
        "SELECT t.*",
        "SELECT 1 AS one",
        "SELECT 'x' two",
        "SELECT value, bigint",
        "SELECT 1 AS select, 2 AS authorization",
        "SELECT 1; SELECT 'x'",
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
fn unterminated_string_keeps_eof_span() {
    let err = parse("SELECT 'x").expect_err("unterminated string must fail");
    match err {
        ParseError::Syntax { message, span } => {
            assert!(message.contains("unterminated quoted string"), "{message}");
            // EOF 位置（9 字节后）作为零宽区间。
            assert_eq!((span.start.offset, span.end.offset), (9, 9));
            assert_eq!((span.start.line, span.start.col), (1, 10));
        }
        other => panic!("expected Syntax, got {:?}", other),
    }
}

#[test]
fn unsupported_subscript_is_explicitly_rejected() {
    // `a[1]` 的 indirection_el 下标族动作未翻译：columnref 动作显式 YYERROR，
    // 不允许产出“丢了 [1]”的静默 ColumnRef。
    let err = parse("SELECT a[1]").expect_err("subscript is outside the supported slice");
    match err {
        ParseError::Syntax { message, span } => {
            assert_eq!(message, "subscripting is not supported");
            // 位置锚在列引用起点（ColId `a`，偏移 7..8），不是 START 哨兵。
            assert_eq!((span.start.offset, span.end.offset), (7, 8));
        }
        other => panic!("expected Syntax, got {:?}", other),
    }
}

#[test]
fn trailing_as_without_label_is_syntax_error() {
    let err = parse("SELECT 1 AS").expect_err("AS needs a label");
    match err {
        ParseError::Syntax { span, .. } => {
            // EOF 处报错，yylloc 仍指向最后一个 token（AS，偏移 9..11）。
            assert_eq!((span.start.offset, span.end.offset), (9, 11));
        }
        other => panic!("expected Syntax, got {:?}", other),
    }
}
