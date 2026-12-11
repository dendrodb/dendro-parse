//! PP10b 第八片 golden：PG DML —— `INSERT` / `UPDATE` / `DELETE`。
//!
//! 断言口径（与上游 PG 16 `parsenodes.h` / `gram.y` 对齐）：
//! - AST 形状：`InsertStmt`（`relation`/`cols`/`selectStmt`/`onConflictClause`/
//!   `returningList`/`withClause`/`override`）、`UpdateStmt`（`relation`/
//!   `targetList`/`whereClause`/`fromClause`/`returningList`/`withClause`）、
//!   `DeleteStmt`（`relation`/`usingClause`/`whereClause`/`returningList`/
//!   `withClause`）；`INSERT … VALUES` 的源查询是
//!   `SelectStmt { valuesLists }`（与上游复用同一节点）；
//! - 位置：`RangeVar.location` = 表名起点，`ResTarget.location` = 列名 /
//!   表达式起点，`A_Const.location` = 字面量起点；均为字节偏移；
//! - canonical unparse：`INSERT INTO t [(cols)] VALUES …/SELECT … [RETURNING …]`、
//!   `UPDATE t SET col = expr, … [WHERE …] [RETURNING …]`、
//!   `DELETE FROM t [WHERE …] [RETURNING …]`；
//! - 显式拒绝：`ON CONFLICT`、`OVERRIDING`、`DEFAULT VALUES`、
//!   `UPDATE … FROM`、`DELETE … USING`、`WHERE CURRENT OF`、多列赋值、
//!   目标列下标、以及多表书写形态（语法错误），均 `yyerror` + `YYERROR`
//!   （或 bison 语法错误），不静默丢语义。

use dendro_parse::pg::ast::{
    AConst, AExprKind, DeleteStmt, InsertStmt, Node, OverridingKind, ParseTree, ResTarget,
    SelectStmt, UpdateStmt,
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

fn source_select(ins: &InsertStmt) -> &SelectStmt {
    match ins.select_stmt.as_ref() {
        Node::SelectStmt(sel) => sel,
        other => panic!("expected SelectStmt source, got {other:?}"),
    }
}

fn as_target(node: &Node) -> &ResTarget {
    match node {
        Node::ResTarget(rt) => rt,
        other => panic!("expected ResTarget, got {other:?}"),
    }
}

fn as_const(node: &Node) -> &AConst {
    match node {
        Node::AConst(c) => c,
        other => panic!("expected A_Const, got {other:?}"),
    }
}

fn as_row(node: &Node) -> &[Node] {
    match node {
        Node::List(items) => items,
        other => panic!("expected row List, got {other:?}"),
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

// ------------------------------------------------- INSERT … VALUES / AST / 位置

#[test]
fn insert_values_ast_and_locations() {
    let tree = reparse_ok("INSERT INTO t VALUES (1)");
    let raw = raw(&tree);
    assert_eq!((raw.stmt_location, raw.stmt_len), (0, 0));

    let ins = insert(&tree);
    let rv = &ins.relation;
    assert_eq!(rv.catalogname, None);
    assert_eq!(rv.schemaname, None);
    assert_eq!(rv.relname, "t");
    assert!(rv.inh, "上游 makeRangeVar 置 inh = true");
    assert_eq!(rv.relpersistence, 'p');
    assert_eq!(rv.alias, None);
    assert_eq!(rv.location, 12);

    // 未写列名：cols = NIL；其余 DML 子句为空。
    assert!(ins.cols.is_empty());
    assert!(ins.returning_list.is_empty());
    assert!(ins.on_conflict_clause.is_empty());
    assert!(ins.with_clause.is_empty());
    assert_eq!(ins.override_kind, OverridingKind::None);

    let sel = source_select(ins);
    assert!(sel.target_list.is_empty());
    assert!(sel.from_clause.is_empty());
    assert_eq!(sel.values_lists.len(), 1);
    let row = as_row(&sel.values_lists[0]);
    assert_eq!(row.len(), 1);
    let c = as_const(&row[0]);
    assert_eq!((c.ival, c.location), (1, 22));
}

#[test]
fn insert_schema_alias_and_columns() {
    let tree = reparse_ok("INSERT INTO s.t AS x (a, b) VALUES (1, 2)");
    let ins = insert(&tree);
    let rv = &ins.relation;
    assert_eq!(rv.schemaname.as_deref(), Some("s"));
    assert_eq!(rv.relname, "t");
    assert_eq!(rv.location, 12);
    assert_eq!(rv.alias.as_ref().map(|a| a.aliasname.as_str()), Some("x"));

    assert_eq!(ins.cols.len(), 2);
    let a = as_target(&ins.cols[0]);
    assert_eq!(a.name.as_deref(), Some("a"));
    assert_eq!(a.location, 22);
    assert!(a.val.is_empty(), "上游 insert_column_item 的 val = NULL");
    let b = as_target(&ins.cols[1]);
    assert_eq!(b.name.as_deref(), Some("b"));
    assert_eq!(b.location, 25);

    let sel = source_select(ins);
    let row = as_row(&sel.values_lists[0]);
    assert_eq!(as_const(&row[0]).location, 36);
    assert_eq!(as_const(&row[1]).location, 39);
}

#[test]
fn insert_multi_row_values() {
    let tree = reparse_ok("INSERT INTO t VALUES (1, 'x'), (2, 'y')");
    let sel = source_select(insert(&tree));
    assert_eq!(sel.values_lists.len(), 2);

    let row0 = as_row(&sel.values_lists[0]);
    assert_eq!(row0.len(), 2);
    let c0 = as_const(&row0[0]);
    assert_eq!((c0.ival, c0.location), (1, 22));
    let s0 = as_const(&row0[1]);
    assert_eq!(s0.sval.as_deref(), Some("x"));
    assert_eq!(s0.location, 25);

    let row1 = as_row(&sel.values_lists[1]);
    assert_eq!(row1.len(), 2);
    let c1 = as_const(&row1[0]);
    assert_eq!((c1.ival, c1.location), (2, 32));
    let s1 = as_const(&row1[1]);
    assert_eq!(s1.sval.as_deref(), Some("y"));
    assert_eq!(s1.location, 35);
}

#[test]
fn insert_select_ast() {
    let tree = reparse_ok("INSERT INTO t (a) SELECT a FROM u WHERE b = 1");
    let ins = insert(&tree);
    assert_eq!(ins.cols.len(), 1);
    assert_eq!(as_target(&ins.cols[0]).name.as_deref(), Some("a"));
    assert_eq!(as_target(&ins.cols[0]).location, 15);

    let sel = source_select(ins);
    assert!(sel.values_lists.is_empty());
    assert_eq!(sel.target_list.len(), 1);
    let target = as_target(&sel.target_list[0]);
    assert!(target.name.is_none());
    assert_eq!(target.location, 25);
    match target.val.as_ref() {
        Node::ColumnRef(c) => {
            assert_eq!(c.fields.len(), 1);
            assert!(matches!(&c.fields[0], Node::String(s) if s == "a"));
            assert_eq!(c.location, 25);
        }
        other => panic!("expected ColumnRef, got {other:?}"),
    }

    assert_eq!(sel.from_clause.len(), 1);
    match &sel.from_clause[0] {
        Node::RangeVar(rv) => {
            assert_eq!(rv.relname, "u");
            assert_eq!(rv.location, 32);
        }
        other => panic!("expected RangeVar, got {other:?}"),
    }

    match sel.where_clause.as_ref() {
        Node::AExpr(e) => {
            assert_eq!(e.kind, AExprKind::Op);
            assert_eq!(e.location, 42);
            assert!(matches!(&e.name[0], Node::String(s) if s == "="));
            match e.lexpr.as_ref() {
                Node::ColumnRef(c) => assert_eq!(c.location, 40),
                other => panic!("expected ColumnRef, got {other:?}"),
            }
            assert_eq!(as_const(&e.rexpr).location, 44);
        }
        other => panic!("expected A_Expr, got {other:?}"),
    }
}

// ------------------------------------------------------ UPDATE / DELETE AST / 位置

#[test]
fn update_set_where_returning_ast() {
    let tree = reparse_ok("UPDATE t SET a = 1, b = b + 1 WHERE c = 2 RETURNING *");
    let upd = update(&tree);
    assert_eq!(upd.relation.relname, "t");
    assert_eq!(upd.relation.location, 7);
    assert!(upd.from_clause.is_empty());
    assert!(upd.with_clause.is_empty());

    assert_eq!(upd.target_list.len(), 2);
    let a = as_target(&upd.target_list[0]);
    assert_eq!(a.name.as_deref(), Some("a"));
    assert_eq!(a.location, 13);
    assert_eq!(as_const(&a.val).location, 17);

    let b = as_target(&upd.target_list[1]);
    assert_eq!(b.name.as_deref(), Some("b"));
    assert_eq!(b.location, 20);
    match b.val.as_ref() {
        Node::AExpr(e) => {
            assert_eq!(e.kind, AExprKind::Op);
            assert_eq!(e.location, 26);
            assert!(matches!(&e.name[0], Node::String(s) if s == "+"));
        }
        other => panic!("expected A_Expr, got {other:?}"),
    }

    match upd.where_clause.as_ref() {
        Node::AExpr(e) => {
            assert_eq!(e.location, 38);
            assert!(matches!(&e.name[0], Node::String(s) if s == "="));
        }
        other => panic!("expected A_Expr, got {other:?}"),
    }

    assert_eq!(upd.returning_list.len(), 1);
    let rt = as_target(&upd.returning_list[0]);
    assert!(rt.name.is_none());
    assert_eq!(rt.location, 52);
    match rt.val.as_ref() {
        Node::ColumnRef(c) => {
            assert!(matches!(&c.fields[0], Node::AStar));
            assert_eq!(c.location, 52);
        }
        other => panic!("expected ColumnRef *, got {other:?}"),
    }
}

#[test]
fn update_alias_and_plain_set() {
    let tree = reparse_ok("UPDATE t AS x SET a = 1");
    let upd = update(&tree);
    assert_eq!(upd.relation.relname, "t");
    assert_eq!(
        upd.relation.alias.as_ref().map(|a| a.aliasname.as_str()),
        Some("x")
    );
    assert_eq!(upd.relation.location, 7);
    assert!(upd.where_clause.is_empty());
    assert!(upd.returning_list.is_empty());
    let a = as_target(&upd.target_list[0]);
    assert_eq!(a.name.as_deref(), Some("a"));
    assert_eq!(a.location, 18);
    assert_eq!(as_const(&a.val).location, 22);
}

#[test]
fn delete_where_and_returning_ast() {
    let tree = reparse_ok("DELETE FROM t WHERE a = 1 RETURNING a");
    let del = delete(&tree);
    assert_eq!(del.relation.relname, "t");
    assert_eq!(del.relation.location, 12);
    assert!(del.using_clause.is_empty());
    assert!(del.with_clause.is_empty());

    match del.where_clause.as_ref() {
        Node::AExpr(e) => {
            assert_eq!(e.kind, AExprKind::Op);
            assert_eq!(e.location, 22);
            assert!(matches!(&e.name[0], Node::String(s) if s == "="));
            match e.lexpr.as_ref() {
                Node::ColumnRef(c) => assert_eq!(c.location, 20),
                other => panic!("expected ColumnRef, got {other:?}"),
            }
            assert_eq!(as_const(&e.rexpr).location, 24);
        }
        other => panic!("expected A_Expr, got {other:?}"),
    }

    assert_eq!(del.returning_list.len(), 1);
    let rt = as_target(&del.returning_list[0]);
    assert_eq!(rt.location, 36);
    match rt.val.as_ref() {
        Node::ColumnRef(c) => assert_eq!(c.location, 36),
        other => panic!("expected ColumnRef, got {other:?}"),
    }
}

#[test]
fn delete_without_where() {
    let tree = reparse_ok("DELETE FROM t");
    let del = delete(&tree);
    assert_eq!(del.relation.relname, "t");
    assert!(del.where_clause.is_empty());
    assert!(del.returning_list.is_empty());
    assert!(del.using_clause.is_empty());
}

// ------------------------------------------------------ canonical unparse 文本

#[test]
fn unparse_canonical_text() {
    let cases = [
        ("INSERT INTO t VALUES (1)", "INSERT INTO t VALUES (1)"),
        ("INSERT INTO t(a)VALUES(1)", "INSERT INTO t (a) VALUES (1)"),
        (
            "INSERT INTO t (a, b) VALUES (1, 2)",
            "INSERT INTO t (a, b) VALUES (1, 2)",
        ),
        (
            "INSERT INTO s.t AS x (a) VALUES (1)",
            "INSERT INTO s.t AS x (a) VALUES (1)",
        ),
        // 多行 VALUES 与逗号后的规范空白。
        (
            "INSERT INTO t VALUES(1),(2)",
            "INSERT INTO t VALUES (1), (2)",
        ),
        (
            "INSERT INTO t VALUES (1, 'x'), (2, 'y')",
            "INSERT INTO t VALUES (1, 'x'), (2, 'y')",
        ),
        // INSERT … SELECT。
        (
            "INSERT INTO t (a) SELECT a FROM u WHERE b = 1",
            "INSERT INTO t (a) SELECT a FROM u WHERE b = 1",
        ),
        (
            "INSERT INTO t SELECT a FROM u",
            "INSERT INTO t SELECT a FROM u",
        ),
        (
            "INSERT INTO t VALUES (1) RETURNING a, b",
            "INSERT INTO t VALUES (1) RETURNING a, b",
        ),
        // UPDATE SET / WHERE / RETURNING（运算符空白规范化）。
        ("UPDATE t SET a=1", "UPDATE t SET a = 1"),
        (
            "UPDATE t SET a = 1, b = b + 1 WHERE c = 2 RETURNING *",
            "UPDATE t SET a = 1, b = b + 1 WHERE c = 2 RETURNING *",
        ),
        ("UPDATE t AS x SET a = 1", "UPDATE t AS x SET a = 1"),
        // DELETE WHERE / RETURNING。
        ("DELETE FROM t WHERE a=1", "DELETE FROM t WHERE a = 1"),
        (
            "DELETE FROM t WHERE a = 1 RETURNING a",
            "DELETE FROM t WHERE a = 1 RETURNING a",
        ),
        ("DELETE FROM t RETURNING *", "DELETE FROM t RETURNING *"),
        // VALUES 作为独立语句（DML 切片起建模 valuesLists）。
        ("VALUES (1)", "VALUES (1)"),
        ("VALUES(1, 2),(3, 4)", "VALUES (1, 2), (3, 4)"),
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
        "INSERT INTO t VALUES (1)",
        "INSERT INTO t (a, b) VALUES (1, 2)",
        "INSERT INTO s.t AS x (a) VALUES (1)",
        "INSERT INTO t VALUES (1, 'x'), (2, 'y')",
        "INSERT INTO t (a) SELECT a FROM u WHERE b = 1",
        "INSERT INTO t SELECT a FROM u",
        "INSERT INTO t VALUES (1) RETURNING a, b",
        "INSERT INTO t SELECT a FROM u ORDER BY a LIMIT 1",
        "UPDATE t SET a = 1",
        "UPDATE t SET a = 1, b = b + 1 WHERE c = 2 RETURNING *",
        "UPDATE t AS x SET a = 1 WHERE b IS NULL",
        "DELETE FROM t",
        "DELETE FROM t WHERE a = 1",
        "DELETE FROM t WHERE a = 1 RETURNING a",
        "DELETE FROM t WHERE a IN (1, 2) AND b LIKE 'x%'",
        "VALUES (1)",
        "VALUES (1, 2), (3, 4)",
        "INSERT INTO t VALUES (1); DELETE FROM t",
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
fn malformed_dml_spans() {
    // INSERT 缺口：锚在最后一个 token。
    let (msg, start, end) = syntax_error("INSERT INTO");
    assert_eq!(msg, "syntax error");
    assert_eq!((start, end), (7, 11));

    let (msg, start, end) = syntax_error("INSERT INTO t VALUES");
    assert_eq!(msg, "syntax error");
    assert_eq!((start, end), (14, 20));

    let (msg, start, end) = syntax_error("INSERT INTO t VALUES ()");
    assert_eq!(msg, "syntax error");
    assert_eq!((start, end), (22, 23));

    let (msg, start, end) = syntax_error("INSERT INTO t VALUES (1) RETURNING");
    assert_eq!(msg, "syntax error");
    assert_eq!((start, end), (25, 34));

    // UPDATE 缺口。
    let (msg, start, end) = syntax_error("UPDATE t SET a =");
    assert_eq!(msg, "syntax error");
    assert_eq!((start, end), (15, 16));

    let (msg, start, end) = syntax_error("UPDATE t SET a = 1 WHERE");
    assert_eq!(msg, "syntax error");
    assert_eq!((start, end), (19, 24));

    // DELETE 缺口。
    let (msg, start, end) = syntax_error("DELETE FROM");
    assert_eq!(msg, "syntax error");
    assert_eq!((start, end), (7, 11));

    let (msg, start, end) = syntax_error("DELETE FROM t WHERE");
    assert_eq!(msg, "syntax error");
    assert_eq!((start, end), (14, 19));
}

// ------------------------------------------------------ 显式拒绝（不静默）

#[test]
fn unsupported_dml_forms_are_explicit() {
    // WITH / CTE 自第九片起支持（细节见 tests/pg_cte_subquery_roundtrip.rs）；
    // 这里验证三个 DML 入口不再拒绝，且 CTE 挂在 DML 节点上。
    let tree = parse("WITH x AS (SELECT 1) INSERT INTO t SELECT 1").expect("WITH INSERT");
    assert!(matches!(
        raw(&tree).stmt.as_ref(),
        Node::InsertStmt(ins) if !ins.with_clause.is_empty()
    ));
    assert!(parse("WITH x AS (SELECT 1) UPDATE t SET a = 1").is_ok());
    assert!(parse("WITH x AS (SELECT 1) DELETE FROM t").is_ok());

    // ON CONFLICT：两种动作均拒绝（锚在 ON）。
    let (msg, start, end) = syntax_error("INSERT INTO t VALUES (1) ON CONFLICT DO NOTHING");
    assert_eq!(msg, "ON CONFLICT is not supported");
    assert_eq!((start, end), (25, 27));

    let (msg, start, end) =
        syntax_error("INSERT INTO t VALUES (1) ON CONFLICT (a) DO UPDATE SET a = 1");
    assert_eq!(msg, "ON CONFLICT is not supported");
    assert_eq!((start, end), (25, 27));

    // OVERRIDING：锚在 OVERRIDING。
    let (msg, start, end) = syntax_error("INSERT INTO t OVERRIDING USER VALUE VALUES (1)");
    assert_eq!(msg, "OVERRIDING is not supported");
    assert_eq!((start, end), (14, 24));

    // DEFAULT VALUES：未实现（selectStmt = NULL 未建模）。
    let (msg, start, end) = syntax_error("INSERT INTO t DEFAULT VALUES");
    assert_eq!(msg, "DEFAULT VALUES is not supported");
    assert_eq!((start, end), (14, 21));

    // UPDATE … FROM：锚在 FROM 子句起点。
    let (msg, start, end) = syntax_error("UPDATE t SET a = 1 FROM u");
    assert_eq!(msg, "UPDATE ... FROM is not supported");
    assert_eq!((start, end), (19, 25));

    let (msg, start, end) = syntax_error("UPDATE t SET a = 1 FROM u, v");
    assert_eq!(msg, "UPDATE ... FROM is not supported");
    assert_eq!((start, end), (19, 28));

    // DELETE … USING：锚在 USING。
    let (msg, start, end) = syntax_error("DELETE FROM t USING u");
    assert_eq!(msg, "DELETE ... USING is not supported");
    assert_eq!((start, end), (14, 19));

    // 多列赋值（MultiAssignRef 未建模）：锚在 '('。
    let (msg, start, end) = syntax_error("UPDATE t SET (a, b) = 1");
    assert_eq!(msg, "multi-column UPDATE SET is not supported");
    assert_eq!((start, end), (13, 14));

    // WHERE CURRENT OF（CurrentOfExpr 未建模）。
    let (msg, start, end) = syntax_error("UPDATE t SET a = 1 WHERE CURRENT OF c");
    assert_eq!(msg, "WHERE CURRENT OF is not supported");
    assert_eq!((start, end), (19, 24));

    let (msg, start, end) = syntax_error("DELETE FROM t WHERE CURRENT OF c");
    assert_eq!(msg, "WHERE CURRENT OF is not supported");
    assert_eq!((start, end), (14, 19));

    // 目标列下标（indirection 未建模）：锚在列名。
    let (msg, start, end) = syntax_error("INSERT INTO t (a[1]) VALUES (1)");
    assert_eq!(msg, "column indirection in INSERT is not supported");
    assert_eq!((start, end), (15, 16));

    // 多表书写形态：不是 PG 语法，bison 直接报 syntax error（不静默接受）。
    let (msg, _, _) = syntax_error("UPDATE t1, t2 SET a = 1");
    assert_eq!(msg, "syntax error");
    let (msg, _, _) = syntax_error("DELETE t1 FROM t1");
    assert_eq!(msg, "syntax error");
}
