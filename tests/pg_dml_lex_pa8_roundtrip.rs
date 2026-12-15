//! PP10b 第三十三片 golden：DML/词法收尾（DEFAULT / 目标列 indirection /
//! U& 字面量与 UESCAPE / TEMP CTAS·VIEW）。
//!
//! 覆盖：
//! - `a_expr: DEFAULT` → `SetToDefault{location}`：INSERT VALUES、UPDATE SET、
//!   `SET (a, b, c) = (…, DEFAULT)` 行赋值与 SELECT 表达式语境；
//! - INSERT 列清单 / UPDATE SET 目标列 indirection：`ResTarget.indirection`
//!   复用 `A_Indices`/`A_Indirection` 基础（下标/切片/字段链/链式多段），
//!   canonical 忠实还原 `a[1:5]`/`e[0]`/`b[:2][:2]`/`f4[1].if2[1]`；
//! - `U&'…'`/`U&"…"` 解码（`\XXXX`、`\+XXXXXX`、`\\`、默认 `\` 与自定义
//!   UESCAPE 字符；代理对）；canonical 输出**解码后的普通字符串/标识符**
//!   （上游 AST 只保留解码值）；非法转义/代理对/非法 UESCAPE 字符镜像
//!   parser.c/scan.l 文案与 span；
//! - `CREATE TEMP|UNLOGGED TABLE … AS SELECT|EXECUTE`（`IntoClause.rel.
//!   relpersistence`）与 `CREATE TEMP|UNLOGGED [OR REPLACE] [RECURSIVE]
//!   VIEW`（`ViewStmt.view.relpersistence`）；
//! - PA9 帧恒定 64 KiB 栈探针（select / dml_lex）。
//!
//! canonical 化要点：U& 原文解码为普通字面量/标识符（`U&'d\0061t'` →
//! `'dat'`；`U&"d\0061t"` → `data`）；`TEMPORARY`/`LOCAL TEMP`/`GLOBAL TEMP`
//! 归一 `TEMP`；TEMP/UNLOGGED 视图与 CTAS 在 `CREATE` 后按 AST 持久性还原。

use dendro_parse::pg::ast::{
    AIndices, AConst, CreateTableAsStmt, InsertStmt, IntoClause, Node, ParseTree, ResTarget,
    RowExpr, SelectStmt, SetToDefault, UpdateStmt,
};
use dendro_parse::pg::lexer::tokenize;
use dendro_parse::pg::{parse, unparse};
use dendro_parse::ParseError;

fn stmt(tree: &ParseTree) -> &Node {
    assert_eq!(tree.stmts.len(), 1, "expected one statement");
    let Node::RawStmt(raw) = &tree.stmts[0] else {
        panic!("expected RawStmt, got {:?}", tree.stmts[0]);
    };
    &raw.stmt
}

fn insert_of(tree: &ParseTree) -> &InsertStmt {
    let Node::InsertStmt(n) = stmt(tree) else {
        panic!("expected InsertStmt, got {:?}", stmt(tree));
    };
    n
}

fn update_of(tree: &ParseTree) -> &UpdateStmt {
    let Node::UpdateStmt(n) = stmt(tree) else {
        panic!("expected UpdateStmt, got {:?}", stmt(tree));
    };
    n
}

fn select_of(tree: &ParseTree) -> &SelectStmt {
    let Node::SelectStmt(n) = stmt(tree) else {
        panic!("expected SelectStmt, got {:?}", stmt(tree));
    };
    n
}

fn as_target(node: &Node) -> &ResTarget {
    let Node::ResTarget(t) = node else {
        panic!("expected ResTarget, got {node:?}");
    };
    t
}

fn as_set_to_default(node: &Node) -> &SetToDefault {
    let Node::SetToDefault(d) = node else {
        panic!("expected SetToDefault, got {node:?}");
    };
    d
}

fn as_indices(node: &Node) -> &AIndices {
    let Node::AIndices(i) = node else {
        panic!("expected AIndices, got {node:?}");
    };
    i
}

fn as_const(node: &Node) -> &AConst {
    let Node::AConst(c) = node else {
        panic!("expected AConst, got {node:?}");
    };
    c
}

fn syntax_error(src: &str) -> (String, usize, usize) {
    let err = parse(src).expect_err(&format!("expected parse error for {src:?}"));
    match err {
        ParseError::Syntax { message, span } => (message, span.start.offset, span.end.offset),
        other => panic!("expected Syntax for {src:?}, got {other:?}"),
    }
}

fn reparse_ok(src: &str) -> ParseTree {
    parse(src).unwrap_or_else(|e| panic!("{src:?} should parse: {e}"))
}

/// canonical 输入：unparse 逐字节一致 + parse→unparse→parse AST 同构 +
/// 第二次 unparse 不动点。
fn assert_canonical_roundtrip(src: &str) -> ParseTree {
    let first = reparse_ok(src);
    let rendered = unparse(&first);
    assert_eq!(rendered, src, "canonical unparse mismatch for {src:?}");
    let second = reparse_ok(&rendered);
    assert_eq!(second, first, "AST drift after roundtrip for {src:?}");
    assert_eq!(unparse(&second), rendered, "unparse not idempotent");
    first
}

/// 非 canonical 输入：断言 canonical 输出，并验证该输出是 reparse 不动点。
fn assert_canonicalizes(src: &str, canonical: &str) -> ParseTree {
    let first = reparse_ok(src);
    let rendered = unparse(&first);
    assert_eq!(rendered, canonical, "canonical form of {src:?}");
    let second = reparse_ok(canonical);
    assert_eq!(unparse(&second), canonical, "canonical not a fixed point");
    first
}

// ----------------------------------------------------------- DEFAULT 值

#[test]
fn default_in_insert_values() {
    let src = "INSERT INTO t (a, b, c) VALUES (DEFAULT, DEFAULT, DEFAULT)";
    let tree = assert_canonical_roundtrip(src);
    let ins = insert_of(&tree);
    let Node::SelectStmt(sel) = ins.select_stmt.as_ref() else {
        panic!("expected VALUES SelectStmt");
    };
    let Node::List(row) = &sel.values_lists[0] else {
        panic!("expected row List");
    };
    assert_eq!(row.len(), 3);
    let first = src.find("DEFAULT").unwrap();
    let last = src.rfind("DEFAULT").unwrap();
    assert_eq!(as_set_to_default(&row[0]).location as usize, first);
    assert_eq!(as_set_to_default(&row[2]).location as usize, last);

    let tree = assert_canonical_roundtrip(
        "INSERT INTO t VALUES (DEFAULT, 5, 'x'), (DEFAULT, DEFAULT)",
    );
    let ins = insert_of(&tree);
    let Node::SelectStmt(sel) = ins.select_stmt.as_ref() else {
        panic!("expected VALUES SelectStmt");
    };
    assert_eq!(sel.values_lists.len(), 2);
    let Node::List(row0) = &sel.values_lists[0] else {
        panic!("row 0");
    };
    let Node::List(row1) = &sel.values_lists[1] else {
        panic!("row 1");
    };
    assert!(matches!(row0[0], Node::SetToDefault(_)));
    assert!(matches!(row1[0], Node::SetToDefault(_)));
    assert!(matches!(row1[1], Node::SetToDefault(_)));

    let tree = reparse_ok("INSERT INTO t (a[1]) VALUES (DEFAULT)");
    let ins = insert_of(&tree);
    let Node::SelectStmt(sel) = ins.select_stmt.as_ref() else {
        panic!("expected VALUES SelectStmt");
    };
    let Node::List(row) = &sel.values_lists[0] else {
        panic!("row");
    };
    assert!(matches!(row[0], Node::SetToDefault(_)));
}

#[test]
fn default_in_update_and_select() {
    let src = "UPDATE t SET a = DEFAULT, b = DEFAULT WHERE c = 1";
    let tree = assert_canonical_roundtrip(src);
    let upd = update_of(&tree);
    let first = src.find("DEFAULT").unwrap();
    let last = src.rfind("DEFAULT").unwrap();
    assert_eq!(as_set_to_default(as_target(&upd.target_list[0]).val.as_ref()).location as usize, first);
    assert_eq!(as_set_to_default(as_target(&upd.target_list[1]).val.as_ref()).location as usize, last);

    // DEFAULT 是通用 a_expr 臂：SELECT 语境同样构造 SetToDefault。
    let tree = assert_canonical_roundtrip("SELECT DEFAULT");
    let sel = select_of(&tree);
    let rt = as_target(&sel.target_list[0]);
    assert_eq!(as_set_to_default(rt.val.as_ref()).location, 7);
}

#[test]
fn default_in_row_assignment() {
    let src = "UPDATE t SET (c, b, a) = ('bugle', b + 11, DEFAULT) WHERE c = 'foo'";
    let tree = assert_canonical_roundtrip(src);
    let upd = update_of(&tree);
    assert_eq!(upd.target_list.len(), 3);
    for (i, item) in upd.target_list.iter().enumerate() {
        let rt = as_target(item);
        assert_eq!(rt.name.as_deref(), Some(["c", "b", "a"][i]));
        let Node::MultiAssignRef(r) = rt.val.as_ref() else {
            panic!("expected MultiAssignRef");
        };
        assert_eq!((r.colno, r.ncolumns), (i as i32 + 1, 3));
        let Node::RowExpr(row) = r.source.as_ref() else {
            panic!("expected RowExpr source");
        };
        assert_eq!(row.args.len(), 3);
        if i == 0 {
            assert!(matches!(row.args[2], Node::SetToDefault(_)));
        }
    }

    let tree = assert_canonical_roundtrip("UPDATE t SET (a, b) = (DEFAULT, 1)");
    let upd = update_of(&tree);
    let rt = as_target(&upd.target_list[0]);
    let Node::MultiAssignRef(r) = rt.val.as_ref() else {
        panic!("expected MultiAssignRef");
    };
    let Node::RowExpr(row) = r.source.as_ref() else {
        panic!("expected RowExpr");
    };
    assert!(matches!(row.args[0], Node::SetToDefault(_)));
}

// --------------------------------------------------- DML 目标列 indirection

#[test]
fn insert_target_indirection_forms() {
    let src = "INSERT INTO arrtest (a[1:5], b[1:2]) VALUES ('{1}', '{2}')";
    let tree = assert_canonical_roundtrip(src);
    let ins = insert_of(&tree);
    assert_eq!(ins.cols.len(), 2);
    let a = as_target(&ins.cols[0]);
    assert_eq!(a.name.as_deref(), Some("a"));
    assert_eq!(a.indirection.len(), 1);
    let ai = as_indices(&a.indirection[0]);
    assert!(ai.is_slice);
    assert!(matches!(&*ai.lidx, Node::AConst(c) if c.ival == 1));
    assert!(matches!(&*ai.uidx, Node::AConst(c) if c.ival == 5));
    let b = as_target(&ins.cols[1]);
    assert_eq!(b.name.as_deref(), Some("b"));
    let bi = as_indices(&b.indirection[0]);
    assert!(bi.is_slice && matches!(&*bi.lidx, Node::AConst(c) if c.ival == 1));
    assert!(matches!(&*bi.uidx, Node::AConst(c) if c.ival == 2));

    // 多段下标 / 字段链 / 混合链。
    let tree = assert_canonical_roundtrip("INSERT INTO t (a[1], b[2][3]) VALUES (1, 2)");
    let ins = insert_of(&tree);
    assert_eq!(as_target(&ins.cols[0]).indirection.len(), 1);
    assert_eq!(as_target(&ins.cols[1]).indirection.len(), 2);

    let tree = assert_canonical_roundtrip("INSERT INTO t (f3.if1, f3.if2) VALUES (1, 2)");
    let ins = insert_of(&tree);
    let c0 = as_target(&ins.cols[0]);
    assert_eq!(c0.name.as_deref(), Some("f3"));
    assert!(matches!(&c0.indirection[0], Node::String(s) if s == "if1"));

    let tree = assert_canonical_roundtrip(
        "INSERT INTO t (f4[1].if2[1], f4[1].if2[2]) VALUES (1, 2)",
    );
    let ins = insert_of(&tree);
    let c0 = as_target(&ins.cols[0]);
    assert_eq!(c0.indirection.len(), 3);
    assert!(matches!(c0.indirection[0], Node::AIndices(_)));
    assert!(matches!(&c0.indirection[1], Node::String(s) if s == "if2"));
    assert!(matches!(c0.indirection[2], Node::AIndices(_)));

    // INSERT ... SELECT 形态同样携带 indirection。
    assert_canonical_roundtrip("INSERT INTO t (a[1:2]) SELECT x FROM u");
}

#[test]
fn update_target_indirection_forms() {
    let src = "UPDATE arrtest SET e[0] = '1.1'";
    let tree = assert_canonical_roundtrip(src);
    let upd = update_of(&tree);
    let rt = as_target(&upd.target_list[0]);
    assert_eq!(rt.name.as_deref(), Some("e"));
    assert_eq!(rt.indirection.len(), 1);
    let ai = as_indices(&rt.indirection[0]);
    assert!(!ai.is_slice);
    assert!(matches!(&*ai.uidx, Node::AConst(c) if c.ival == 0));
    assert!(matches!(rt.val.as_ref(), Node::AConst(c) if c.sval.as_deref() == Some("1.1")));

    assert_canonical_roundtrip("UPDATE arrtest SET a[:3] = '{11, 12, 13}'");
    assert_canonical_roundtrip("UPDATE arrtest SET b[:2][:2] = '{}'");
    assert_canonical_roundtrip("UPDATE t SET f3.if1 = 1, f4[1].if2[2] = 2");
    assert_canonical_roundtrip("UPDATE t SET a[1] = DEFAULT, b[2:3] = DEFAULT");

    // 行赋值目标带 indirection：每个 ResTarget 保留自己的 indirection。
    let tree = assert_canonical_roundtrip("UPDATE t SET (a[1], b[2:3]) = (1, DEFAULT)");
    let upd = update_of(&tree);
    assert_eq!(upd.target_list.len(), 2);
    for (i, item) in upd.target_list.iter().enumerate() {
        let rt = as_target(item);
        assert_eq!(rt.indirection.len(), 1);
        let r = match rt.val.as_ref() {
            Node::MultiAssignRef(r) => r,
            other => panic!("expected MultiAssignRef, got {other:?}"),
        };
        assert_eq!((r.colno, r.ncolumns), (i as i32 + 1, 2));
    }
    let _: &RowExpr = match as_target(&upd.target_list[0]).val.as_ref() {
        Node::MultiAssignRef(r) => match r.source.as_ref() {
            Node::RowExpr(row) => row,
            other => panic!("expected RowExpr, got {other:?}"),
        },
        other => panic!("expected MultiAssignRef, got {other:?}"),
    };
}

// ------------------------------------------------------- U& 字面量/标识符

#[test]
fn ustring_decode_default_escape() {
    let tree = assert_canonicalizes(
        r"SELECT U&'d\0061t\+000061'",
        "SELECT 'data'",
    );
    let sel = select_of(&tree);
    let rt = as_target(&sel.target_list[0]);
    let Node::AConst(c) = rt.val.as_ref() else {
        panic!("expected AConst");
    };
    assert_eq!(c.sval.as_deref(), Some("data"));

    // \\ → 字面反斜杠；\+XXXXXX 解码与 UTF-8 输出。
    let tree = assert_canonicalizes(r"SELECT U&'a\\b'", r"SELECT 'a\b'");
    let sel = select_of(&tree);
    let rt = as_target(&sel.target_list[0]);
    let Node::AConst(c) = rt.val.as_ref() else {
        panic!("expected AConst");
    };
    assert_eq!(c.sval.as_deref(), Some("a\\b"));

    let tree = assert_canonicalizes(r"SELECT U&'\+01F600'", "SELECT '😀'");
    let sel = select_of(&tree);
    assert_eq!(as_const(as_target(&sel.target_list[0]).val.as_ref()).sval.as_deref(), Some("😀"));

    // 代理对（\uD83D\uDE00 = U+1F600）。
    let tree = assert_canonicalizes(r"SELECT U&'\D83D\DE00'", "SELECT '😀'");
    let sel = select_of(&tree);
    assert_eq!(as_const(as_target(&sel.target_list[0]).val.as_ref()).sval.as_deref(), Some("😀"));
}

#[test]
fn ustring_custom_uescape() {
    let tree = assert_canonicalizes(
        "SELECT U&'d!0061t\\+000061' UESCAPE '!'",
        r"SELECT 'dat\+000061'",
    );
    let sel = select_of(&tree);
    assert_eq!(
        as_const(as_target(&sel.target_list[0]).val.as_ref()).sval.as_deref(),
        Some(r"dat\+000061")
    );

    assert_canonicalizes("SELECT U&'d!0061t' UESCAPE '!'", "SELECT 'dat'");
    assert_canonicalizes("SELECT U&'x' UESCAPE 'g'", "SELECT 'x'");
    // 非反斜杠转义符：反斜杠按普通字符保留。
    assert_canonicalizes(r"SELECT U&'a\0061' UESCAPE '!'", r"SELECT 'a\0061'");
    // 字符串与标识符可各自携带不同 UESCAPE。
    let tree = assert_canonicalizes(
        "SELECT U&'d!0061t' UESCAPE '!' AS U&\"d*0061t\" UESCAPE '*'",
        "SELECT 'dat' AS dat",
    );
    let sel = select_of(&tree);
    let rt = as_target(&sel.target_list[0]);
    assert!(matches!(rt.val.as_ref(), Node::AConst(AConst { sval: Some(s), .. }) if s == "dat"));
    assert_eq!(rt.name.as_deref(), Some("dat"));
}

#[test]
fn uident_decode() {
    let tree = assert_canonicalizes(r#"SELECT U&"d\0061t\+000061""#, "SELECT data");
    let sel = select_of(&tree);
    let rt = as_target(&sel.target_list[0]);
    let Node::ColumnRef(c) = rt.val.as_ref() else {
        panic!("expected ColumnRef");
    };
    assert_eq!(c.fields, vec![Node::String("data".to_string())]);

    // 标识符解码后含空格 → canonical 引号化。
    assert_canonicalizes(
        "SELECT U&\"a!0020b\" UESCAPE '!' FROM t",
        "SELECT \"a b\" FROM t",
    );
    // 别名位置。
    assert_canonicalizes("SELECT 1 AS U&\"d\\0061t\"", "SELECT 1 AS dat");
    // 标识符含反斜杠。
    assert_canonicalizes(
        "SELECT 'tricky' AS U&\"\\\" UESCAPE '!'",
        "SELECT 'tricky' AS \"\\\"",
    );
    // 词法层查询：UIDENT 先产出原始 259，再经 base_yylex 归约为 IDENT。
    let toks = tokenize(r#"SELECT U&"d\0061t\+000061""#).unwrap();
    assert_eq!(toks[1].sym, dendro_parse::pg::parser_gen::IDENT_);
    assert_eq!(toks[1].sval.as_deref(), Some("data"));
}

#[test]
fn ustring_truncates_uident_to_63_bytes() {
    // UIDENT 解码后按 NAMEDATALEN-1 截断（不折叠大小写）。
    let mut payload = String::new();
    for _ in 0..80 {
        payload.push_str(r"\0061");
    }
    let src = format!("SELECT U&\"{payload}\"");
    let tree = reparse_ok(&src);
    let sel = select_of(&tree);
    let Node::ColumnRef(c) = as_target(&sel.target_list[0]).val.as_ref() else {
        panic!("expected ColumnRef");
    };
    let Node::String(name) = &c.fields[0] else {
        panic!("expected String");
    };
    assert_eq!(name.len(), 63);
    assert_eq!(name, &"a".repeat(63));
}

// ------------------------------------------------------- TEMP CTAS / VIEW

#[test]
fn temp_ctas_forms() {
    let tree = assert_canonical_roundtrip("CREATE TEMP TABLE q1 AS SELECT 1");
    let Node::CreateTableAsStmt(n) = stmt(&tree) else {
        panic!("expected CreateTableAsStmt");
    };
    let Node::IntoClause(into) = n.into.as_ref() else {
        panic!("expected IntoClause");
    };
    assert_eq!(into.rel.relpersistence, 't');
    assert!(!n.if_not_exists && !into.skip_data);

    let tree = assert_canonical_roundtrip("CREATE UNLOGGED TABLE q2 AS SELECT 1");
    let CreateTableAsStmt { into, .. } = match stmt(&tree) {
        Node::CreateTableAsStmt(b) => b.as_ref(),
        other => panic!("expected CreateTableAsStmt, got {other:?}"),
    };
    let IntoClause { rel, .. } = match into.as_ref() {
        Node::IntoClause(b) => b.as_ref(),
        other => panic!("expected IntoClause, got {other:?}"),
    };
    assert_eq!(rel.relpersistence, 'u');

    let tree = assert_canonical_roundtrip(
        "CREATE TEMP TABLE IF NOT EXISTS q3 (a) AS SELECT 1 WITH NO DATA",
    );
    let Node::CreateTableAsStmt(n) = stmt(&tree) else {
        panic!("expected CreateTableAsStmt");
    };
    let Node::IntoClause(into) = n.into.as_ref() else {
        panic!("expected IntoClause");
    };
    assert!(n.if_not_exists);
    assert!(into.skip_data);
    assert_eq!(into.rel.relpersistence, 't');
    assert_eq!(into.col_names.len(), 1);

    let tree = assert_canonical_roundtrip("CREATE TEMP TABLE q4 AS EXECUTE p1");
    let Node::CreateTableAsStmt(n) = stmt(&tree) else {
        panic!("expected CreateTableAsStmt");
    };
    let Node::ExecuteStmt(ex) = n.query.as_ref() else {
        panic!("expected ExecuteStmt");
    };
    assert_eq!(ex.name, "p1");
    assert!(ex.params.is_empty());
    let Node::IntoClause(into) = n.into.as_ref() else {
        panic!("expected IntoClause");
    };
    assert_eq!(into.rel.relpersistence, 't');

    assert_canonicalizes(
        "CREATE TEMPORARY TABLE q5 AS SELECT 1",
        "CREATE TEMP TABLE q5 AS SELECT 1",
    );
    assert_canonicalizes(
        "CREATE GLOBAL TEMP TABLE q6 AS SELECT 1",
        "CREATE TEMP TABLE q6 AS SELECT 1",
    );
    assert_canonicalizes(
        "CREATE LOCAL TEMPORARY TABLE q7 AS SELECT 1",
        "CREATE TEMP TABLE q7 AS SELECT 1",
    );
}

#[test]
fn temp_view_forms() {
    let tree = assert_canonical_roundtrip("CREATE TEMP VIEW v1 AS SELECT 1");
    let Node::ViewStmt(v) = stmt(&tree) else {
        panic!("expected ViewStmt");
    };
    assert_eq!(v.view.relpersistence, 't');
    assert!(!v.replace && !v.recursive);

    let tree = assert_canonical_roundtrip(
        "CREATE OR REPLACE TEMP VIEW v2 (a) AS SELECT 1",
    );
    let Node::ViewStmt(v) = stmt(&tree) else {
        panic!("expected ViewStmt");
    };
    assert_eq!(v.view.relpersistence, 't');
    assert!(v.replace);
    assert_eq!(v.aliases.len(), 1);

    let tree = assert_canonical_roundtrip("CREATE TEMP RECURSIVE VIEW v3 (a) AS SELECT 1");
    let Node::ViewStmt(v) = stmt(&tree) else {
        panic!("expected ViewStmt");
    };
    assert_eq!(v.view.relpersistence, 't');
    assert!(v.recursive);

    let tree = assert_canonical_roundtrip(
        "CREATE OR REPLACE UNLOGGED RECURSIVE VIEW v4 (a) AS SELECT 1",
    );
    let Node::ViewStmt(v) = stmt(&tree) else {
        panic!("expected ViewStmt");
    };
    assert_eq!(v.view.relpersistence, 'u');
    assert!(v.replace && v.recursive);

    let tree = assert_canonical_roundtrip("CREATE UNLOGGED VIEW v5 AS SELECT 1");
    let Node::ViewStmt(v) = stmt(&tree) else {
        panic!("expected ViewStmt");
    };
    assert_eq!(v.view.relpersistence, 'u');

    assert_canonicalizes(
        "CREATE TEMPORARY VIEW v6 AS SELECT 1",
        "CREATE TEMP VIEW v6 AS SELECT 1",
    );
    assert_canonicalizes(
        "CREATE LOCAL TEMPORARY VIEW v7 AS SELECT 1",
        "CREATE TEMP VIEW v7 AS SELECT 1",
    );
}

// ------------------------------------------------------------- 负例 span

#[test]
fn uescape_error_spans() {
    // 非法 4/6 位转义：span 零宽锚在转义符（parser.c scanner_errposition）。
    let src = r"SELECT U&'wrong: \061';";
    let (msg, s, e) = syntax_error(src);
    assert_eq!(msg, "invalid Unicode escape");
    let idx = src.find('\\').unwrap();
    assert_eq!((s, e), (idx, idx));

    let src = r"SELECT U&'wrong: \+0061';";
    let (msg, s, e) = syntax_error(src);
    assert_eq!(msg, "invalid Unicode escape");
    let idx = src.find('\\').unwrap();
    assert_eq!((s, e), (idx, idx));

    // \0 / >0x10FFFF → invalid Unicode escape value。
    let src = r"SELECT U&'\+2FFFFF';";
    let (msg, s, e) = syntax_error(src);
    assert_eq!(msg, "invalid Unicode escape value");
    let idx = src.find('\\').unwrap();
    assert_eq!((s, e), (idx, idx));

    let src = r"SELECT U&'\0000';";
    let (msg, s, e) = syntax_error(src);
    assert_eq!(msg, "invalid Unicode escape value");
    let idx = src.find('\\').unwrap();
    assert_eq!((s, e), (idx, idx));

    // 代理对：孤立低代理、首位后接普通字符/非低代理/末尾未配对。
    let src = r"SELECT U&'wrong: \db99';";
    let (msg, s, e) = syntax_error(src);
    assert_eq!(msg, "invalid Unicode surrogate pair");
    // 首位代理后字符串结束：上游 in 指向内容末尾 NUL（= 闭引号偏移）。
    let idx = src.rfind('\'').unwrap();
    assert_eq!((s, e), (idx, idx));

    let src = r"SELECT U&'wrong: \db99xy';";
    let (msg, s, e) = syntax_error(src);
    assert_eq!(msg, "invalid Unicode surrogate pair");
    let idx = src.find("xy").unwrap();
    assert_eq!((s, e), (idx, idx));

    let src = r"SELECT U&'wrong: \db99\0061';";
    let (msg, s, e) = syntax_error(src);
    assert_eq!(msg, "invalid Unicode surrogate pair");
    let idx = src.rfind('\\').unwrap();
    assert_eq!((s, e), (idx, idx));

    let src = r"SELECT U&'\D800';";
    let (msg, s, e) = syntax_error(src);
    assert_eq!(msg, "invalid Unicode surrogate pair");
    let idx = src.find('\'').unwrap() + 1 + r"\D800".len();
    assert_eq!((s, e), (idx, idx));

    // UESCAPE 第三 token 校验（span 为第三 token 全串）。
    let src = "SELECT U&'wrong: +0061' UESCAPE '+';";
    let (msg, s, e) = syntax_error(src);
    assert_eq!(msg, "invalid Unicode escape character");
    let idx = src.find("'+'").unwrap();
    assert_eq!((s, e), (idx, idx + 3));

    let src = "SELECT U&'wrong: +0061' UESCAPE +;";
    let (msg, s, e) = syntax_error(src);
    assert_eq!(msg, "UESCAPE must be followed by a simple string literal");
    let idx = src.rfind('+').unwrap();
    assert_eq!((s, e), (idx, idx + 1));

    // 非法转义字符：十六进制数字 / 空白 / 空串 / 多字符。
    for (src, tok) in [
        ("SELECT U&'x' UESCAPE 'a'", "'a'"),
        ("SELECT U&'x' UESCAPE ' '", "' '"),
        ("SELECT U&'x' UESCAPE ''", "''"),
        ("SELECT U&'x' UESCAPE 'ab'", "'ab'"),
    ] {
        let (msg, s, e) = syntax_error(src);
        assert_eq!(msg, "invalid Unicode escape character", "{src}");
        let idx = src.rfind(tok).unwrap();
        assert_eq!((s, e), (idx, idx + tok.len()), "{src}");
    }

    // UESCAPE 后 EOF。
    let src = "SELECT U&'x' UESCAPE";
    let (msg, s, e) = syntax_error(src);
    assert_eq!(msg, "UESCAPE must be followed by a simple string literal");
    assert_eq!((s, e), (src.len(), src.len()));
}

#[test]
fn e_string_unicode_error_spans() {
    let src = r"SELECT E'wrong: \u061';";
    let (msg, s, e) = syntax_error(src);
    assert_eq!(msg, "invalid Unicode escape");
    let idx = src.find(r"\u061").unwrap();
    assert_eq!((s, e), (idx, idx + 5));

    let src = r"SELECT E'wrong: \U002FFFFF';";
    let (msg, s, e) = syntax_error(src);
    assert_eq!(msg, "invalid Unicode escape value");
    let idx = src.find(r"\U002FFFFF").unwrap();
    assert_eq!((s, e), (idx, idx + 10));

    let src = r"SELECT E'wrong: \uD800';";
    let (msg, s, e) = syntax_error(src);
    assert_eq!(msg, "invalid Unicode surrogate pair");
    let idx = src.find(r"\uD800").unwrap() + 6;
    assert_eq!((s, e), (idx, idx + 1));

    let src = r"SELECT E'wrong: \uD800x';";
    let (msg, s, e) = syntax_error(src);
    assert_eq!(msg, "invalid Unicode surrogate pair");
    let idx = src.find("x").unwrap();
    assert_eq!((s, e), (idx, idx + 1));

    let src = r"SELECT E'wrong: \uD800\u0061';";
    let (msg, s, e) = syntax_error(src);
    assert_eq!(msg, "invalid Unicode surrogate pair");
    let idx = src.find(r"\u0061").unwrap();
    assert_eq!((s, e), (idx, idx + 6));

    // xeu 状态下的非法转义（xeunicodefail）是 invalid Unicode escape。
    let src = r"SELECT E'wrong: \uD800\u12';";
    let (msg, s, e) = syntax_error(src);
    assert_eq!(msg, "invalid Unicode escape");
    let idx = src.find(r"\u12").unwrap();
    assert_eq!((s, e), (idx, idx + 4));
}

#[test]
fn malformed_target_indirection_spans() {
    // check_indirection：`*` 只能出现在链尾（锚在目标列名起点）。
    let src = "INSERT INTO t (b.*.a) VALUES (1)";
    let (msg, s, e) = syntax_error(src);
    assert_eq!(msg, "improper use of \"*\"");
    let idx = src.find("b.*").unwrap();
    assert_eq!((s, e), (idx, idx + 1));

    let src = "UPDATE t SET a.*.b = 1";
    let (msg, s, e) = syntax_error(src);
    assert_eq!(msg, "improper use of \"*\"");
    let idx = src.find("a.*").unwrap();
    assert_eq!((s, e), (idx, idx + 1));

    let src = "UPDATE t SET (a[1], b.*.c) = (1, 2)";
    let (msg, s, e) = syntax_error(src);
    assert_eq!(msg, "improper use of \"*\"");
    let idx = src.find("b.*").unwrap();
    assert_eq!((s, e), (idx, idx + 1));

    // 畸形下标/切片：bison syntax error（带 token span）。
    let src = "INSERT INTO t (a[) VALUES (1)";
    let (msg, s, e) = syntax_error(src);
    assert_eq!(msg, "syntax error");
    let idx = src.find(')').unwrap();
    assert_eq!((s, e), (idx, idx + 1));

    let src = "UPDATE t SET a[0 = 1";
    let (msg, s, e) = syntax_error(src);
    assert_eq!(msg, "syntax error");
    // 缺 `]`：bison 在 EOF 报错，yylloc 停在上一个 token `1`。
    let idx = src.rfind('1').unwrap();
    assert_eq!((s, e), (idx, idx + 1));

    let src = "INSERT INTO t (a[1:2) VALUES (1)";
    let (msg, s, e) = syntax_error(src);
    assert_eq!(msg, "syntax error");
    let idx = src.find(')').unwrap();
    assert_eq!((s, e), (idx, idx + 1));
}

// ------------------------------------------------------------ 栈探针（PA9）

#[test]
#[ignore = "stack probe: run with PROBE_CASE=select|dml_lex PROBE_KB=<n> -- --ignored"]
fn stack_frame_probe() {
    let kb: usize = std::env::var("PROBE_KB")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(64);
    let case = std::env::var("PROBE_CASE").unwrap_or_else(|_| "select".into());
    let sql = match case.as_str() {
        "select" => "SELECT a + b * c FROM t1 JOIN t2 ON t1.id = t2.id WHERE t1.x IN (1, 2, 3) GROUP BY a, b ORDER BY a DESC LIMIT 10".to_string(),
        "dml_lex" => {
            let mut cols = Vec::new();
            let mut vals = Vec::new();
            for i in 0..20 {
                cols.push(format!("c{i}[1:{i}]"));
                vals.push(if i % 2 == 0 { "DEFAULT".to_string() } else { format!("{i}") });
            }
            format!(
                "INSERT INTO t ({}) VALUES ({})",
                cols.join(", "),
                vals.join(", ")
            )
        }
        other => panic!("unknown PROBE_CASE={other}"),
    };
    let handle = std::thread::Builder::new()
        .stack_size(kb * 1024)
        .spawn(move || {
            let tree = parse(&sql).expect("probe SQL should parse");
            assert!(!tree.stmts.is_empty());
        })
        .expect("spawn");
    handle.join().expect("probe thread panicked");
}
