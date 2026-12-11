//! PP10b 第十三片 golden：DML + JOIN 扩展。
//!
//! 覆盖（与上游 PG 16 `gram.y` / `parsenodes.h` 对齐）：
//! - `NATURAL [INNER|LEFT|RIGHT|FULL] [OUTER] JOIN`（`JoinExpr.is_natural`）；
//! - `JOIN … USING (cols) [AS alias]`（`JoinExpr.using_clause` /
//!   `join_using_alias`）；
//! - `UPDATE … SET (a, b) = row`（`MultiAssignRef` 列映射）与 `UPDATE … FROM`；
//! - `DELETE FROM … USING …`；
//! - `INSERT … ON CONFLICT [target] DO NOTHING | DO UPDATE SET … [WHERE …]`
//!   （`OnConflictClause` / `InferClause`）、`DEFAULT VALUES`、
//!   `OVERRIDING {USER|SYSTEM} VALUE`；
//! - `DROP INDEX [CONCURRENTLY] [IF EXISTS]`、`DROP VIEW [IF EXISTS]`。
//!
//! 断言口径：canonical 输入的 `parse -> unparse -> parse` AST（含字节位置）
//! 逐字段同构；非 canonical 输入单独断言 canonical 文本。负例（缺列名的
//! `USING`、缺 `DO` 的 `ON CONFLICT` 等）必须显式语法错误，不得静默接受。

use dendro_parse::pg::ast::{
    DeleteStmt, InferClause, InsertStmt, JoinExpr, JoinType, MultiAssignRef, Node, ObjectType,
    OnConflictAction, OnConflictClause, OverridingKind, ParseTree, ResTarget, SelectStmt,
    UpdateStmt,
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

fn join(sel: &SelectStmt, i: usize) -> &JoinExpr {
    match &sel.from_clause[i] {
        Node::JoinExpr(j) => j,
        other => panic!("expected JoinExpr, got {other:?}"),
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

fn as_target(node: &Node) -> &ResTarget {
    match node {
        Node::ResTarget(rt) => rt,
        other => panic!("expected ResTarget, got {other:?}"),
    }
}

fn as_multi(node: &Node) -> &MultiAssignRef {
    match node {
        Node::MultiAssignRef(r) => r,
        other => panic!("expected MultiAssignRef, got {other:?}"),
    }
}

fn on_conflict(ins: &InsertStmt) -> &OnConflictClause {
    match ins.on_conflict_clause.as_ref() {
        Node::OnConflictClause(oc) => oc,
        other => panic!("expected OnConflictClause, got {other:?}"),
    }
}

fn infer(oc: &OnConflictClause) -> &InferClause {
    oc.infer.as_ref().expect("expected ON CONFLICT target")
}

fn drop_(tree: &ParseTree) -> &dendro_parse::pg::ast::DropStmt {
    match raw(tree).stmt.as_ref() {
        Node::DropStmt(n) => n,
        other => panic!("expected DropStmt, got {other:?}"),
    }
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

// ----------------------------------------------------------- NATURAL / USING

#[test]
fn natural_join_ast() {
    let tree = reparse_ok("SELECT * FROM t NATURAL JOIN u");
    let j = join(select(&tree), 0);
    assert!(j.is_natural);
    assert_eq!(j.jointype, JoinType::Inner);
    assert!(j.using_clause.is_empty());
    assert!(j.join_using_alias.is_none());
    assert!(j.quals.is_empty());
    let Node::RangeVar(left) = j.larg.as_ref() else {
        panic!("expected larg RangeVar");
    };
    assert_eq!((left.relname.as_str(), left.location), ("t", 14));
    let Node::RangeVar(right) = j.rarg.as_ref() else {
        panic!("expected rarg RangeVar");
    };
    assert_eq!((right.relname.as_str(), right.location), ("u", 29));

    for (src, want) in [
        ("SELECT * FROM t NATURAL LEFT JOIN u", JoinType::Left),
        (
            "SELECT * FROM t NATURAL RIGHT OUTER JOIN u",
            JoinType::Right,
        ),
        ("SELECT * FROM t NATURAL FULL JOIN u", JoinType::Full),
        ("SELECT * FROM t NATURAL INNER JOIN u", JoinType::Inner),
    ] {
        let tree = reparse_ok(src);
        let j = join(select(&tree), 0);
        assert!(j.is_natural, "{src}");
        assert_eq!(j.jointype, want, "{src}");
        assert!(j.quals.is_empty(), "{src}");
    }
}

#[test]
fn join_using_ast() {
    let tree = reparse_ok("SELECT * FROM t JOIN u USING (a, b)");
    let j = join(select(&tree), 0);
    assert!(!j.is_natural);
    assert_eq!(j.jointype, JoinType::Inner);
    assert!(j.quals.is_empty());
    assert!(j.join_using_alias.is_none());
    let cols: Vec<&str> = j
        .using_clause
        .iter()
        .map(|n| match n {
            Node::String(s) => s.as_str(),
            other => panic!("expected String column, got {other:?}"),
        })
        .collect();
    assert_eq!(cols, ["a", "b"]);

    let tree = reparse_ok("SELECT * FROM t LEFT JOIN u USING (a) AS j");
    let j = join(select(&tree), 0);
    assert_eq!(j.jointype, JoinType::Left);
    assert_eq!(j.using_clause.len(), 1);
    assert_eq!(
        j.join_using_alias.as_ref().map(|a| a.aliasname.as_str()),
        Some("j")
    );
}

#[test]
fn join_ext_unparse_canonical_text() {
    let cases = [
        // NATURAL：INNER/OUTER 是噪音词，canonical 化。
        (
            "SELECT * FROM t NATURAL INNER JOIN u",
            "SELECT * FROM t NATURAL JOIN u",
        ),
        (
            "SELECT * FROM t NATURAL LEFT OUTER JOIN u",
            "SELECT * FROM t NATURAL LEFT JOIN u",
        ),
        (
            "SELECT * FROM t NATURAL RIGHT JOIN u",
            "SELECT * FROM t NATURAL RIGHT JOIN u",
        ),
        (
            "SELECT * FROM t NATURAL FULL OUTER JOIN u",
            "SELECT * FROM t NATURAL FULL JOIN u",
        ),
        // USING。
        (
            "SELECT * FROM t JOIN u USING(a,b)",
            "SELECT * FROM t JOIN u USING (a, b)",
        ),
        (
            "SELECT * FROM t LEFT OUTER JOIN u USING (a) AS j",
            "SELECT * FROM t LEFT JOIN u USING (a) AS j",
        ),
        // 链式：NATURAL/USING 与 ON 混排，右子树连接树保留括号。
        (
            "SELECT * FROM t NATURAL JOIN u JOIN v USING (a)",
            "SELECT * FROM t NATURAL JOIN u JOIN v USING (a)",
        ),
        (
            "SELECT * FROM t JOIN (u NATURAL JOIN v) ON TRUE",
            "SELECT * FROM t JOIN (u NATURAL JOIN v) ON TRUE",
        ),
    ];
    for (src, want) in cases {
        let tree = reparse_ok(src);
        assert_eq!(unparse(&tree), want, "unparse({src:?})");
    }
}

// ------------------------------------------------------- UPDATE / DELETE 扩展

#[test]
fn update_row_assignment_ast() {
    let tree = reparse_ok("UPDATE t SET (a, b) = (1, 2)");
    let upd = update(&tree);
    assert_eq!(upd.target_list.len(), 2);
    let a = as_target(&upd.target_list[0]);
    assert_eq!(a.name.as_deref(), Some("a"));
    assert_eq!(a.location, 14);
    let ra = as_multi(&a.val);
    assert_eq!((ra.colno, ra.ncolumns), (1, 2));
    let b = as_target(&upd.target_list[1]);
    assert_eq!(b.name.as_deref(), Some("b"));
    assert_eq!(b.location, 17);
    let rb = as_multi(&b.val);
    assert_eq!((rb.colno, rb.ncolumns), (2, 2));
    assert_eq!(ra.source, rb.source, "同一 RHS 行表达式");

    let Node::RowExpr(row) = ra.source.as_ref() else {
        panic!("expected RowExpr source, got {:?}", ra.source);
    };
    assert_eq!(row.location, 22);
    assert_eq!(row.args.len(), 2);
    match &row.args[0] {
        Node::AConst(c) => assert_eq!((c.ival, c.location), (1, 23)),
        other => panic!("expected AConst, got {other:?}"),
    }
    match &row.args[1] {
        Node::AConst(c) => assert_eq!((c.ival, c.location), (2, 26)),
        other => panic!("expected AConst, got {other:?}"),
    }
}

#[test]
fn update_from_and_mixed_assignments_ast() {
    let tree = reparse_ok("UPDATE t SET (a, b) = (1, 2), c = 3 FROM u, v WHERE t.a = u.a");
    let upd = update(&tree);
    assert_eq!(upd.target_list.len(), 3);
    assert_eq!(as_target(&upd.target_list[2]).name.as_deref(), Some("c"));
    assert_eq!(upd.from_clause.len(), 2);
    let Node::RangeVar(u) = &upd.from_clause[0] else {
        panic!("expected RangeVar u");
    };
    assert_eq!((u.relname.as_str(), u.location), ("u", 41));
    let Node::RangeVar(v) = &upd.from_clause[1] else {
        panic!("expected RangeVar v");
    };
    assert_eq!((v.relname.as_str(), v.location), ("v", 44));
    match upd.where_clause.as_ref() {
        Node::AExpr(e) => assert_eq!(e.location, 56),
        other => panic!("expected AExpr where, got {other:?}"),
    }
}

#[test]
fn delete_using_ast() {
    let tree = reparse_ok("DELETE FROM t USING u, v WHERE t.a = u.a");
    let del = delete(&tree);
    assert_eq!(del.relation.relname, "t");
    assert_eq!(del.using_clause.len(), 2);
    let Node::RangeVar(u) = &del.using_clause[0] else {
        panic!("expected RangeVar u");
    };
    assert_eq!((u.relname.as_str(), u.location), ("u", 20));
    let Node::RangeVar(v) = &del.using_clause[1] else {
        panic!("expected RangeVar v");
    };
    assert_eq!((v.relname.as_str(), v.location), ("v", 23));
    match del.where_clause.as_ref() {
        Node::AExpr(e) => assert_eq!(e.location, 35),
        other => panic!("expected AExpr where, got {other:?}"),
    }
}

// ----------------------------------------------------------- INSERT 扩展

#[test]
fn insert_on_conflict_do_nothing_ast() {
    let tree = reparse_ok("INSERT INTO t VALUES (1) ON CONFLICT DO NOTHING");
    let ins = insert(&tree);
    let oc = on_conflict(ins);
    assert_eq!(oc.action, OnConflictAction::Nothing);
    assert!(oc.infer.is_none());
    assert!(oc.target_list.is_empty());
    assert!(oc.where_clause.is_empty());
    assert_eq!(oc.location, 25);

    let tree = reparse_ok("INSERT INTO t VALUES (1) ON CONFLICT (a) DO NOTHING");
    let oc = on_conflict(insert(&tree));
    assert_eq!(oc.action, OnConflictAction::Nothing);
    let inf = infer(oc);
    assert_eq!(inf.location, 37);
    assert!(inf.conname.is_none());
    assert!(inf.where_clause.is_empty());
    assert_eq!(inf.index_elems.len(), 1);
    let Node::IndexElem(e) = &inf.index_elems[0] else {
        panic!("expected IndexElem");
    };
    assert_eq!(e.name.as_deref(), Some("a"));

    let tree = reparse_ok("INSERT INTO t VALUES (1) ON CONFLICT ON CONSTRAINT c DO NOTHING");
    let oc = on_conflict(insert(&tree));
    let inf = infer(oc);
    assert_eq!(inf.conname.as_deref(), Some("c"));
    assert!(inf.index_elems.is_empty());
    assert_eq!(inf.location, 37);
}

#[test]
fn insert_on_conflict_do_update_ast() {
    let tree = reparse_ok(
        "INSERT INTO t VALUES (1) ON CONFLICT (a) WHERE a > 0 DO UPDATE SET b = 1 WHERE c = 2",
    );
    let ins = insert(&tree);
    let oc = on_conflict(ins);
    assert_eq!(oc.action, OnConflictAction::Update);
    assert_eq!(oc.target_list.len(), 1);
    assert_eq!(as_target(&oc.target_list[0]).name.as_deref(), Some("b"));
    let inf = infer(oc);
    match inf.where_clause.as_ref() {
        Node::AExpr(e) => assert_eq!(e.location, 49),
        other => panic!("expected inference WHERE, got {other:?}"),
    }
    match oc.where_clause.as_ref() {
        Node::AExpr(e) => assert_eq!(e.location, 81),
        other => panic!("expected DO UPDATE WHERE, got {other:?}"),
    }
}

#[test]
fn insert_default_values_and_overriding_ast() {
    let tree = reparse_ok("INSERT INTO t DEFAULT VALUES");
    let ins = insert(&tree);
    assert!(ins.select_stmt.is_empty());
    assert!(ins.cols.is_empty());
    assert_eq!(ins.override_kind, OverridingKind::None);

    let tree = reparse_ok("INSERT INTO t OVERRIDING USER VALUE VALUES (1)");
    assert_eq!(insert(&tree).override_kind, OverridingKind::User);

    let tree = reparse_ok("INSERT INTO t (a) OVERRIDING SYSTEM VALUE VALUES (1)");
    assert_eq!(insert(&tree).override_kind, OverridingKind::System);
    assert_eq!(insert(&tree).cols.len(), 1);
}

// ------------------------------------------------------------- DROP 扩展

#[test]
fn drop_index_and_view_ast() {
    let tree = reparse_ok("DROP INDEX i");
    let n = drop_(&tree);
    assert_eq!(n.remove_type, ObjectType::Index);
    assert!(!n.concurrent);
    assert!(!n.missing_ok);

    let tree = reparse_ok("DROP INDEX CONCURRENTLY IF EXISTS a, s.b CASCADE");
    let n = drop_(&tree);
    assert_eq!(n.remove_type, ObjectType::Index);
    assert!(n.concurrent);
    assert!(n.missing_ok);
    assert_eq!(n.objects.len(), 2);

    let tree = reparse_ok("DROP VIEW IF EXISTS v");
    let n = drop_(&tree);
    assert_eq!(n.remove_type, ObjectType::View);
    assert!(n.missing_ok);
    assert!(!n.concurrent);
}

// --------------------------------------------------- canonical unparse 文本

#[test]
fn dml_join_ext_unparse_canonical_text() {
    let cases = [
        ("UPDATE t SET(a,b)=(1,2)", "UPDATE t SET (a, b) = (1, 2)"),
        (
            "UPDATE t SET (a, b) = (1, 2), c = 3",
            "UPDATE t SET (a, b) = (1, 2), c = 3",
        ),
        (
            "UPDATE t SET a = u.a FROM u, v WHERE t.a = u.a",
            "UPDATE t SET a = u.a FROM u, v WHERE t.a = u.a",
        ),
        (
            "DELETE FROM t USING u, v WHERE t.a = u.a",
            "DELETE FROM t USING u, v WHERE t.a = u.a",
        ),
        (
            "INSERT INTO t VALUES (1) ON CONFLICT DO NOTHING",
            "INSERT INTO t VALUES (1) ON CONFLICT DO NOTHING",
        ),
        (
            "INSERT INTO t VALUES(1) ON CONFLICT(a,b) DO NOTHING",
            "INSERT INTO t VALUES (1) ON CONFLICT (a, b) DO NOTHING",
        ),
        (
            "INSERT INTO t VALUES (1) ON CONFLICT ON CONSTRAINT c DO NOTHING",
            "INSERT INTO t VALUES (1) ON CONFLICT ON CONSTRAINT c DO NOTHING",
        ),
        (
            "INSERT INTO t VALUES (1) ON CONFLICT (a) WHERE a > 0 DO UPDATE SET b = 1 WHERE c = 2",
            "INSERT INTO t VALUES (1) ON CONFLICT (a) WHERE a > 0 DO UPDATE SET b = 1 WHERE c = 2",
        ),
        (
            "INSERT INTO t DEFAULT VALUES",
            "INSERT INTO t DEFAULT VALUES",
        ),
        (
            "INSERT INTO t OVERRIDING USER VALUE VALUES (1) RETURNING a",
            "INSERT INTO t OVERRIDING USER VALUE VALUES (1) RETURNING a",
        ),
        (
            "INSERT INTO t(a) OVERRIDING SYSTEM VALUE VALUES(1)",
            "INSERT INTO t (a) OVERRIDING SYSTEM VALUE VALUES (1)",
        ),
        ("DROP INDEX i", "DROP INDEX i"),
        (
            "DROP INDEX CONCURRENTLY IF EXISTS a, s.b CASCADE",
            "DROP INDEX CONCURRENTLY IF EXISTS a, s.b CASCADE",
        ),
        ("DROP VIEW IF EXISTS v", "DROP VIEW IF EXISTS v"),
        ("DROP VIEW v", "DROP VIEW v"),
    ];
    for (src, want) in cases {
        let tree = reparse_ok(src);
        assert_eq!(unparse(&tree), want, "unparse({src:?})");
    }
}

// ------------------------------------------ parse -> unparse -> parse 同构

#[test]
fn parse_unparse_parse_ast_isomorphic_with_spans() {
    // canonical 输入：unparse 输出与输入逐字节一致，因此 AST（含字节位置）
    // 必须完全同构。
    let cases = [
        "SELECT * FROM t NATURAL JOIN u",
        "SELECT * FROM t NATURAL LEFT JOIN u",
        "SELECT * FROM t NATURAL RIGHT JOIN u",
        "SELECT * FROM t NATURAL FULL JOIN u",
        "SELECT * FROM t JOIN u USING (a, b)",
        "SELECT * FROM t LEFT JOIN u USING (a) AS j",
        "SELECT * FROM t NATURAL JOIN u JOIN v USING (a)",
        "SELECT * FROM t JOIN (u NATURAL JOIN v) ON TRUE",
        "UPDATE t SET (a, b) = (1, 2)",
        "UPDATE t SET (a, b) = (1, 2), c = 3",
        "UPDATE t SET a = u.a FROM u, v WHERE t.a = u.a",
        "UPDATE t SET (a, b) = (1, 2) FROM u WHERE t.a = u.a RETURNING a",
        "DELETE FROM t USING u, v WHERE t.a = u.a",
        "DELETE FROM t USING u WHERE a = 1 RETURNING a",
        "INSERT INTO t VALUES (1) ON CONFLICT DO NOTHING",
        "INSERT INTO t VALUES (1) ON CONFLICT (a, b) DO NOTHING",
        "INSERT INTO t VALUES (1) ON CONFLICT ON CONSTRAINT c DO NOTHING",
        "INSERT INTO t VALUES (1) ON CONFLICT (a) WHERE a > 0 DO UPDATE SET b = 1 WHERE c = 2",
        "INSERT INTO t DEFAULT VALUES",
        "INSERT INTO t DEFAULT VALUES RETURNING *",
        "INSERT INTO t OVERRIDING USER VALUE VALUES (1) RETURNING a",
        "INSERT INTO t (a) OVERRIDING SYSTEM VALUE VALUES (1)",
        "DROP INDEX i",
        "DROP INDEX CONCURRENTLY IF EXISTS a, s.b CASCADE",
        "DROP VIEW v",
        "DROP VIEW IF EXISTS s.v CASCADE",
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
fn malformed_join_and_dml_extensions() {
    // USING 必须有非空列名列表。
    let (msg, _, _) = syntax_error("SELECT * FROM t JOIN u USING ()");
    assert_eq!(msg, "syntax error");
    let (msg, _, _) = syntax_error("SELECT * FROM t JOIN u USING");
    assert_eq!(msg, "syntax error");
    let (msg, _, _) = syntax_error("SELECT * FROM t NATURAL");
    assert_eq!(msg, "syntax error");
    let (msg, _, _) = syntax_error("SELECT * FROM t NATURAL CROSS JOIN u");
    assert_eq!(msg, "syntax error");

    // ON CONFLICT 必须带 DO 动作；DO UPDATE 必须带 SET。
    let (msg, _, _) = syntax_error("INSERT INTO t VALUES (1) ON CONFLICT (a)");
    assert_eq!(msg, "syntax error");
    let (msg, _, _) = syntax_error("INSERT INTO t VALUES (1) ON CONFLICT DO");
    assert_eq!(msg, "syntax error");
    let (msg, _, _) = syntax_error("INSERT INTO t VALUES (1) ON CONFLICT (a) DO UPDATE");
    assert_eq!(msg, "syntax error");
    let (msg, _, _) = syntax_error("INSERT INTO t VALUES (1) ON CONFLICT (a) DO UPDATE SET b =");
    assert_eq!(msg, "syntax error");
    let (msg, _, _) =
        syntax_error("INSERT INTO t VALUES (1) ON CONFLICT (a) DO NOTHING WHERE b = 1");
    assert_eq!(msg, "syntax error");
    let (msg, _, _) = syntax_error("INSERT INTO t VALUES (1) ON CONFLICT ON CONSTRAINT DO NOTHING");
    assert_eq!(msg, "syntax error");
    let (msg, _, _) = syntax_error("INSERT INTO t VALUES (1) ON CONFLICT () DO NOTHING");
    assert_eq!(msg, "syntax error");

    // DEFAULT VALUES 不接受目标列清单；OVERRIDING 必须带 VALUE。
    let (msg, _, _) = syntax_error("INSERT INTO t (a) DEFAULT VALUES");
    assert_eq!(msg, "syntax error");
    let (msg, _, _) = syntax_error("INSERT INTO t OVERRIDING USER VALUES (1)");
    assert_eq!(msg, "syntax error");

    // 行赋值右侧缺失。
    let (msg, _, _) = syntax_error("UPDATE t SET (a, b) =");
    assert_eq!(msg, "syntax error");

    // DROP 名称缺失。
    let (msg, _, _) = syntax_error("DROP INDEX");
    assert_eq!(msg, "syntax error");
    let (msg, _, _) = syntax_error("DROP VIEW IF EXISTS");
    assert_eq!(msg, "syntax error");
}
