//! PP10b 第三十四片 golden：DROP TYPE/DOMAIN / 表级 WITH (reloptions) /
//! VIEW WITH CHECK OPTION（PA8，regress 缺口收口微片）。
//!
//! 覆盖：
//! - `DROP TYPE [IF EXISTS] type_name_list [CASCADE|RESTRICT]` 与
//!   `DROP DOMAIN [IF EXISTS] type_name_list [CASCADE|RESTRICT]`
//!   （`type_name_list` → `DropStmt.objects` 的 `Node::TypeName` 列表，
//!   `removeType = OBJECT_TYPE | OBJECT_DOMAIN`）；
//! - `CREATE TABLE … WITH (reloptions)`（`OptWith: WITH reloptions` →
//!   `CreateStmt.options: List<DefElem>`，含 `toast.*` 命名空间项与
//!   `ON COMMIT`/`TABLESPACE` 组合；CTAS/`OF type`/`PARTITION OF` 同规则）；
//! - `CREATE VIEW … [WITH [LOCAL] CHECK OPTION]`（`opt_check_option` →
//!   `ViewStmt.withCheckOption`：`NO_CHECK_OPTION=0` / `LOCAL=1` /
//!   `CASCADED=2`；含 regress `WHERE (subquery)` 形态）；recursive 视图的
//!   WITH CHECK OPTION 维持上游同文案精确拒绝；
//! - 负例 span 与保留拒绝面（约束 WITH / INDEX WITH / TABLESPACE WITH）；
//! - PA9 帧恒定 64 KiB 栈探针（`PROBE_CASE=drop_rest`）。
//!
//! canonical 化要点：`RESTRICT` 省略；`WITH CASCADED CHECK OPTION` 归一
//! `WITH CHECK OPTION`；reloptions 字符串实参按字符串字面量渲染
//! （`'false'`）；多语句以 `; ` 连接。

use dendro_parse::pg::ast::{
    CreateStmt, DropBehavior, DropStmt, Node, ObjectType, ParseTree, ViewStmt,
    CASCADED_CHECK_OPTION, LOCAL_CHECK_OPTION, NO_CHECK_OPTION,
};
use dendro_parse::pg::{parse, unparse};
use dendro_parse::ParseError;

fn stmt(tree: &ParseTree) -> &Node {
    assert_eq!(tree.stmts.len(), 1, "expected one statement");
    let Node::RawStmt(raw) = &tree.stmts[0] else {
        panic!("expected RawStmt, got {:?}", tree.stmts[0]);
    };
    &raw.stmt
}

fn drop_of(tree: &ParseTree) -> &DropStmt {
    let Node::DropStmt(n) = stmt(tree) else {
        panic!("expected DropStmt, got {:?}", stmt(tree));
    };
    n
}

fn create_of(tree: &ParseTree) -> &CreateStmt {
    let Node::CreateStmt(n) = stmt(tree) else {
        panic!("expected CreateStmt, got {:?}", stmt(tree));
    };
    n
}

fn view_of(tree: &ParseTree) -> &ViewStmt {
    let Node::ViewStmt(n) = stmt(tree) else {
        panic!("expected ViewStmt, got {:?}", stmt(tree));
    };
    n
}

fn syntax_error(src: &str) -> (String, usize, usize) {
    let err = parse(src).expect_err(&format!("expected parse error for {src:?}"));
    match err {
        ParseError::Syntax { message, span } => (message, span.start.offset, span.end.offset),
        other => panic!("expected Syntax for {src:?}, got {other:?}"),
    }
}

fn roundtrip_canonical(src: &str) -> ParseTree {
    let first = parse(src).unwrap_or_else(|e| panic!("parse failed for {src:?}: {e}"));
    let rendered = unparse(&first);
    assert_eq!(
        rendered, src,
        "canonical unparse mismatch for {src:?}: got {rendered:?}"
    );
    let second = parse(&rendered).unwrap_or_else(|e| panic!("reparse failed for {rendered:?}: {e}"));
    assert_eq!(second, first, "AST drift after roundtrip for {src:?}");
    assert_eq!(unparse(&second), rendered, "unparse not idempotent");
    first
}

fn assert_canonical(src: &str, want: &str) -> ParseTree {
    let first = parse(src).unwrap_or_else(|e| panic!("parse failed for {src:?}: {e}"));
    let rendered = unparse(&first);
    assert_eq!(rendered, want, "canonical form for {src:?}");
    let second = parse(&rendered).unwrap_or_else(|e| panic!("reparse failed for {rendered:?}: {e}"));
    assert_eq!(unparse(&second), rendered, "canonical not idempotent");
    first
}

// ------------------------------------------------------------ DROP TYPE / DOMAIN

#[test]
fn drop_type_domain_roundtrip() {
    for sql in [
        "DROP TYPE _comptype",
        "DROP TYPE comptype",
        "DROP TYPE textandtext",
        "DROP TYPE IF EXISTS s.ty",
        "DROP TYPE a, b, c CASCADE",
        "DROP DOMAIN insert_pos_ints",
        "DROP DOMAIN insert_test_domain",
        "DROP DOMAIN insert_nnarray",
        "DROP DOMAIN IF EXISTS d1, s.d2 CASCADE",
    ] {
        roundtrip_canonical(sql);
    }

    assert_canonical(
        "drop type insert_test_type cascade;",
        "DROP TYPE insert_test_type CASCADE",
    );
    assert_canonical("DROP TYPE IF EXISTS s.ty RESTRICT", "DROP TYPE IF EXISTS s.ty");
    assert_canonical(
        "DROP DOMAIN IF EXISTS s.d1, d2 RESTRICT",
        "DROP DOMAIN IF EXISTS s.d1, d2",
    );
}

#[test]
fn drop_type_domain_ast() {
    let src = "DROP TYPE a, s.b CASCADE";
    let tree = roundtrip_canonical(src);
    let n = drop_of(&tree);
    assert_eq!(n.remove_type, ObjectType::Type);
    assert_eq!(n.behavior, DropBehavior::Cascade);
    assert!(!n.missing_ok);
    assert!(!n.concurrent);
    assert_eq!(n.objects.len(), 2);
    let Node::TypeName(t0) = &n.objects[0] else {
        panic!("expected TypeName, got {:?}", n.objects[0]);
    };
    assert_eq!(t0.name_parts(), Some(vec!["a"]));
    assert_eq!(t0.location, src.find("a").unwrap() as i32);
    let Node::TypeName(t1) = &n.objects[1] else {
        panic!("expected TypeName, got {:?}", n.objects[1]);
    };
    assert_eq!(t1.name_parts(), Some(vec!["s", "b"]));
    assert_eq!(t1.location, src.find("s.b").unwrap() as i32);

    let src = "DROP DOMAIN IF EXISTS d1, s.d2";
    let tree = roundtrip_canonical(src);
    let n = drop_of(&tree);
    assert_eq!(n.remove_type, ObjectType::Domain);
    assert_eq!(n.behavior, DropBehavior::Restrict);
    assert!(n.missing_ok);
    assert!(!n.concurrent);
    assert_eq!(n.objects.len(), 2);
    let Node::TypeName(t0) = &n.objects[0] else {
        panic!("expected TypeName");
    };
    assert_eq!(t0.name_parts(), Some(vec!["d1"]));
    assert_eq!(t0.location, src.find("d1").unwrap() as i32);
    let Node::TypeName(t1) = &n.objects[1] else {
        panic!("expected TypeName");
    };
    assert_eq!(t1.name_parts(), Some(vec!["s", "d2"]));
}

// ------------------------------------------------------ table-level WITH reloptions

#[test]
fn table_with_reloptions_roundtrip() {
    for sql in [
        "CREATE TABLE large_tuple_test (a INTEGER, b TEXT) WITH (fillfactor = 10)",
        "CREATE TABLE t (a INTEGER) WITH (fillfactor = 70)",
        "CREATE TABLE IF NOT EXISTS s.t (a INTEGER) WITH (fillfactor = 70, autovacuum_vacuum_threshold = 50)",
        "CREATE TABLE t (a INTEGER) WITH (autovacuum_enabled)",
        "CREATE TABLE t (a INTEGER) WITH (fillfactor = 70) ON COMMIT DELETE ROWS TABLESPACE ts",
        "CREATE TEMP TABLE t (a INTEGER) WITH (fillfactor = 10)",
        "CREATE TABLE t WITH (fillfactor = 10) AS SELECT 1",
        "CREATE TABLE t OF s.typ WITH (fillfactor = 10)",
        "CREATE TABLE t PARTITION OF p DEFAULT WITH (fillfactor = 10)",
    ] {
        roundtrip_canonical(sql);
    }

    assert_canonical(
        "create table large_tuple_test (a int, b text) with (fillfactor = 10);",
        "CREATE TABLE large_tuple_test (a INTEGER, b TEXT) WITH (fillfactor = 10)",
    );
}

#[test]
fn table_with_reloptions_ast() {
    let src =
        "CREATE TABLE t (a INTEGER) WITH (fillfactor = 70, toast.autovacuum_enabled = 'false')";
    let tree = roundtrip_canonical(src);
    let n = create_of(&tree);
    assert_eq!(n.options.len(), 2);
    let Node::DefElem(d0) = &n.options[0] else {
        panic!("expected DefElem, got {:?}", n.options[0]);
    };
    assert_eq!(d0.defnamespace, None);
    assert_eq!(d0.defname, "fillfactor");
    assert_eq!(d0.location, src.find("fillfactor").unwrap() as i32);
    let Node::AConst(c) = d0.arg.as_ref() else {
        panic!("expected AConst arg, got {:?}", d0.arg);
    };
    assert_eq!(c.ival, 70);
    let Node::DefElem(d1) = &n.options[1] else {
        panic!("expected DefElem, got {:?}", n.options[1]);
    };
    assert_eq!(d1.defnamespace.as_deref(), Some("toast"));
    assert_eq!(d1.defname, "autovacuum_enabled");
    assert_eq!(d1.location, src.find("toast").unwrap() as i32);
    assert!(matches!(d1.arg.as_ref(), Node::String(s) if s == "false"));

    let src = "CREATE TABLE t (a INTEGER) WITH (autovacuum_enabled)";
    let tree = roundtrip_canonical(src);
    let n = create_of(&tree);
    let Node::DefElem(d) = &n.options[0] else {
        panic!("expected DefElem");
    };
    assert_eq!(d.defname, "autovacuum_enabled");
    assert!(d.arg.is_empty());
}

// ------------------------------------------------------- VIEW WITH CHECK OPTION

#[test]
fn view_check_option_roundtrip() {
    for sql in [
        "CREATE VIEW v3 AS SELECT 1 WITH CHECK OPTION",
        "CREATE VIEW upview AS SELECT * FROM range_parted WHERE (SELECT c > c1 FROM mintab) WITH CHECK OPTION",
        "CREATE OR REPLACE VIEW v AS SELECT 1 WITH LOCAL CHECK OPTION",
        "CREATE TEMP VIEW v (a) AS SELECT 1 WITH CHECK OPTION",
        "CREATE UNLOGGED VIEW s.v AS SELECT 1 WITH LOCAL CHECK OPTION",
    ] {
        roundtrip_canonical(sql);
    }

    assert_canonical(
        "CREATE VIEW v AS SELECT 1 WITH CASCADED CHECK OPTION",
        "CREATE VIEW v AS SELECT 1 WITH CHECK OPTION",
    );
    assert_canonical(
        "CREATE VIEW upview AS SELECT * FROM range_parted WHERE (select c > c1 FROM mintab) WITH CHECK OPTION;",
        "CREATE VIEW upview AS SELECT * FROM range_parted WHERE (SELECT c > c1 FROM mintab) WITH CHECK OPTION",
    );
}

#[test]
fn view_check_option_ast() {
    assert_eq!(NO_CHECK_OPTION, 0);
    assert_eq!(LOCAL_CHECK_OPTION, 1);
    assert_eq!(CASCADED_CHECK_OPTION, 2);

    let tree = roundtrip_canonical("CREATE VIEW v3 AS SELECT 1 WITH CHECK OPTION");
    let v = view_of(&tree);
    assert_eq!(v.with_check_option, CASCADED_CHECK_OPTION);
    assert!(v.options.is_empty());
    assert!(!v.replace);
    assert!(!v.recursive);

    let tree = roundtrip_canonical("CREATE OR REPLACE VIEW v AS SELECT 1 WITH LOCAL CHECK OPTION");
    let v = view_of(&tree);
    assert_eq!(v.with_check_option, LOCAL_CHECK_OPTION);
    assert!(v.replace);

    let tree = roundtrip_canonical(
        "CREATE VIEW upview AS SELECT * FROM range_parted WHERE (SELECT c > c1 FROM mintab) WITH CHECK OPTION",
    );
    let v = view_of(&tree);
    assert_eq!(v.with_check_option, CASCADED_CHECK_OPTION);
    let Node::SelectStmt(sel) = v.query.as_ref() else {
        panic!("expected SelectStmt query");
    };
    assert!(
        matches!(sel.where_clause.as_ref(), Node::SubLink(_)),
        "expected WHERE (subquery) SubLink, got {:?}",
        sel.where_clause
    );
}

// ------------------------------------------------------------ negatives / spans

#[test]
fn negative_spans_and_retained_rejects() {
    for (src, s, e) in [
        ("DROP TYPE", 5, 9),
        ("DROP TYPE IF EXISTS", 13, 19),
        ("DROP DOMAIN", 5, 11),
        ("DROP TYPE a,", 11, 12),
        ("DROP TYPE a WITH", 12, 16),
        ("DROP DOMAIN d1 CASCADE RESTRICT", 23, 31),
        ("DROP TYPE ty1 EXTRA", 14, 19),
        ("DROP DOMAIN d1 EXTRA", 15, 20),
        ("CREATE TABLE t (a INTEGER) WITH", 27, 31),
        ("CREATE TABLE t (a INTEGER) WITH ()", 33, 34),
        ("CREATE TABLE t (a INTEGER) WITH (fillfactor = 10,)", 49, 50),
        ("CREATE TABLE t (a INTEGER) WITH (fillfactor = )", 46, 47),
        ("CREATE TABLE t (a INTEGER) WITH (fillfactor = 10", 46, 48),
        (
            "CREATE TABLE t (a INTEGER) WITH (fillfactor = 10) WITH (fillfactor = 20)",
            50,
            54,
        ),
        ("CREATE VIEW v AS SELECT 1 WITH", 26, 30),
        ("CREATE VIEW v AS SELECT 1 WITH CHECK", 31, 36),
        ("CREATE VIEW v AS SELECT 1 WITH LOCAL", 31, 36),
        ("CREATE VIEW v AS SELECT 1 WITH CHECK OPTION EXTRA", 44, 49),
    ] {
        let (msg, got_s, got_e) = syntax_error(src);
        assert_eq!(msg, "syntax error", "message for {src:?}");
        assert_eq!((got_s, got_e), (s, e), "span for {src:?}");
    }

    // recursive 视图的 WITH CHECK OPTION：上游语义层专属文案（位置为
    // opt_check_option 首 token）。
    let (msg, s, e) =
        syntax_error("CREATE RECURSIVE VIEW v (a) AS SELECT 1 WITH CHECK OPTION");
    assert_eq!(msg, "WITH CHECK OPTION not supported on recursive views");
    assert_eq!((s, e), (40, 57));
    let (msg, s, e) = syntax_error(
        "CREATE OR REPLACE TEMP RECURSIVE VIEW v (a) AS SELECT 1 WITH LOCAL CHECK OPTION",
    );
    assert_eq!(msg, "WITH CHECK OPTION not supported on recursive views");
    assert_eq!((s, e), (56, 79));

    // 保留拒绝面：约束级 WITH (opt_definition 约束动作门) / INDEX 与
    // TABLESPACE 的 opt_reloptions 仍维持原精确拒绝。
    let (msg, s, e) =
        syntax_error("CREATE TABLE t (a INTEGER, UNIQUE (a) WITH (fillfactor = 80))");
    assert_eq!(msg, "WITH storage parameters are not supported");
    assert_eq!((s, e), (38, 60));
    let (msg, s, e) = syntax_error("CREATE INDEX i ON t (a) WITH (fillfactor = 70)");
    assert_eq!(msg, "WITH storage parameters are not supported");
    assert_eq!((s, e), (24, 28));
    let (msg, s, e) =
        syntax_error("CREATE TABLESPACE ts1 LOCATION '/data/ts1' WITH (fillfactor = 70)");
    assert_eq!(msg, "WITH storage parameters are not supported");
    assert_eq!((s, e), (43, 47));
}

// ------------------------------------------------------------ 栈探针（PA9）

#[test]
#[ignore = "stack probe: run with PROBE_CASE=drop_rest PROBE_KB=<n> -- --ignored"]
fn stack_frame_probe() {
    let kb: usize = std::env::var("PROBE_KB")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(64);
    let case = std::env::var("PROBE_CASE").unwrap_or_else(|_| "drop_rest".into());
    let sql = match case.as_str() {
        "drop_rest" => {
            let names: Vec<String> = (0..20).map(|i| format!("ty{i}")).collect();
            let opts: Vec<String> = (0..10)
                .map(|i| format!("opt{i} = {i}"))
                .collect();
            format!(
                "DROP TYPE {} CASCADE; CREATE TABLE t (a INTEGER) WITH ({}) ON COMMIT DELETE ROWS; CREATE VIEW v AS SELECT * FROM t WHERE (SELECT true) WITH CHECK OPTION",
                names.join(", "),
                opts.join(", ")
            )
        }
        other => panic!("unknown PROBE_CASE={other}"),
    };
    let handle = std::thread::Builder::new()
        .stack_size(kb * 1024)
        .spawn(move || {
            let tree = parse(&sql).expect("probe SQL should parse");
            assert_eq!(tree.stmts.len(), 3);
        })
        .expect("spawn");
    handle.join().expect("probe thread panicked");
}
