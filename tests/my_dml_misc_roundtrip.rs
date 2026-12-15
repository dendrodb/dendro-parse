//! MySQL DML/查询杂项片 golden（2026-12-12）：多表 `DELETE`/`UPDATE`、
//! `DELETE` 修饰（`LOW_PRIORITY`/`QUICK`/`IGNORE`）、`INSERT … SET`、
//! `SELECT … FROM DUAL`、十六进制字面量、行构造器、`TABLE t` 语句与
//! `GROUP_CONCAT` 的聚合内 `ORDER BY`/`SEPARATOR`。
//!
//! 每个正例都断言 canonical unparse 与 `parse -> unparse -> parse` 的 AST
//! （含字节 offset）同构；非 canonical 输入（`X'…'`、`ROW(…)`、`t.*`、
//! `FROM DUAL`）只要求规范化后是不动点。负例断言仍不支持的形态保持显式
//! Unsupported / Syntax（不静默丢修饰）。
//!
//! 账本：`docs/ACTION-TRANSLATION-MYSQL.md` §3.14。

use dendro_parse::dialect::my::ast::{
    DeleteStmt, Expr, InsertStmt, JoinType, ParseTree, Priority, ResultSetNode, SelectStmt,
    SelectStmtKind, Statement, UpdateStmt, Value, ValueExpr,
};
use dendro_parse::dialect::my::{parse, unparse};
use dendro_parse::ParseError;

fn parse_ok(sql: &str) -> ParseTree {
    match parse(sql) {
        Ok(t) => t,
        Err(e) => panic!("expected parse OK for {sql:?}, got {e:?}"),
    }
}

fn syntax_error_span(sql: &str) -> (usize, usize) {
    match parse(sql) {
        Err(ParseError::Syntax { span, .. }) => (span.start.offset, span.end.offset),
        other => panic!("expected Syntax error for {sql:?}, got {other:?}"),
    }
}

fn only_delete(tree: &ParseTree) -> &DeleteStmt {
    assert_eq!(tree.stmts.len(), 1, "expected one statement: {tree:?}");
    match &tree.stmts[0] {
        Statement::Delete(d) => d,
        other => panic!("expected Delete, got {other:?}"),
    }
}

fn only_update(tree: &ParseTree) -> &UpdateStmt {
    assert_eq!(tree.stmts.len(), 1, "expected one statement: {tree:?}");
    match &tree.stmts[0] {
        Statement::Update(u) => u,
        other => panic!("expected Update, got {other:?}"),
    }
}

fn only_insert(tree: &ParseTree) -> &InsertStmt {
    assert_eq!(tree.stmts.len(), 1, "expected one statement: {tree:?}");
    match &tree.stmts[0] {
        Statement::Insert(i) => i,
        other => panic!("expected Insert, got {other:?}"),
    }
}

fn only_select(tree: &ParseTree) -> &SelectStmt {
    assert_eq!(tree.stmts.len(), 1, "expected one statement: {tree:?}");
    match &tree.stmts[0] {
        Statement::Select(s) => s,
        other => panic!("expected Select, got {other:?}"),
    }
}

fn table_names(list: &[dendro_parse::dialect::my::ast::TableName]) -> Vec<&str> {
    list.iter().map(|t| t.name.as_str()).collect()
}

/// canonical 输入：unparse 输出逐字节相同，再解析 AST（含 offset）同构。
fn assert_roundtrip(canonical: &str) {
    let a = parse_ok(canonical);
    let text = unparse(&a);
    assert_eq!(text, canonical, "canonical unparse mismatch");
    let b = parse_ok(&text);
    assert_eq!(a, b, "AST changed across parse->unparse->parse for {canonical:?}");
}

/// 非 canonical 输入：规范化后是稳定不动点（文本与 AST 均不动）。
fn assert_reparse_stable(sql: &str) -> String {
    let a = parse_ok(sql);
    let text = unparse(&a);
    assert!(!text.contains("/* unsupported"), "unexpected unsupported marker: {text}");
    let b = parse_ok(&text);
    let text2 = unparse(&b);
    assert_eq!(text, text2, "unparse is not a fixed point for {sql:?}");
    assert_eq!(b, parse_ok(&text2), "canonical AST unstable for {sql:?}");
    text
}

// ---------------------------------------------------------------------------
// 多表 DELETE
// ---------------------------------------------------------------------------

#[test]
fn multi_table_delete_before_from() {
    // DELETE t1, t2 FROM t1 JOIN t2 ON t1.a = t2.a WHERE t1.b = 1
    let sql = "DELETE t1, t2 FROM t1 JOIN t2 ON t1.a = t2.a WHERE t1.b = 1";
    let t = parse_ok(sql);
    let d = only_delete(&t);
    assert_eq!(d.offset, 0, "DELETE offset");
    assert!(d.is_multi_table);
    assert!(d.before_from, "tbl_list FROM refs");
    assert!(!d.quick && !d.ignore_err);
    assert_eq!(d.priority, Priority::NoPriority);
    let tables = d.tables.as_ref().expect("multi-table list");
    assert_eq!(table_names(&tables.tables), vec!["t1", "t2"]);
    let join = &d.table_refs.table_refs;
    assert_eq!(join.tp, JoinType::CrossJoin);
    assert!(join.right.is_some());
    assert!(join.on.is_some());
    assert!(d.where_clause.is_some());
    assert!(d.order.is_none() && d.limit.is_none());
    assert_eq!(d.offset, 0);
    assert_roundtrip(sql);

    // `USING` 形态：BeforeFrom = false。
    let sql = "DELETE FROM t1 USING t1 JOIN t2 ON t1.a = t2.a";
    let tree = parse_ok(sql);
    let d = only_delete(&tree);
    assert!(d.is_multi_table);
    assert!(!d.before_from);
    assert_eq!(table_names(&d.tables.as_ref().unwrap().tables), vec!["t1"]);
    assert_roundtrip(sql);

    // 逗号表引用 + schema 限定左值表。
    assert_roundtrip("DELETE db.t1, t2 FROM db.t1, t2 WHERE db.t1.a = t2.a");
}

#[test]
fn delete_modifiers_are_kept() {
    // 单表：LOW_PRIORITY / QUICK / IGNORE。
    let tree = parse_ok("DELETE LOW_PRIORITY QUICK IGNORE FROM t WHERE a = 1");
    let d = only_delete(&tree);
    assert_eq!(d.priority, Priority::LowPriority);
    assert!(d.quick);
    assert!(d.ignore_err);
    assert!(!d.is_multi_table);
    assert_roundtrip("DELETE LOW_PRIORITY QUICK IGNORE FROM t WHERE a = 1");

    // 多表（before-from）：修饰词位于 DELETE 与表清单之间（MySQL 26.10
    // DELETE 接受 LOW_PRIORITY/QUICK/IGNORE 组合）。
    let tree = parse_ok("DELETE LOW_PRIORITY QUICK IGNORE t1 FROM t1, t2");
    let d = only_delete(&tree);
    assert_eq!(d.priority, Priority::LowPriority);
    assert!(d.quick && d.ignore_err && d.is_multi_table && d.before_from);
    assert_roundtrip("DELETE LOW_PRIORITY QUICK IGNORE t1 FROM t1, t2");

    // 片 37 MySQL 对齐：HIGH_PRIORITY/DELAYED 不是 MySQL 26.10 DELETE
    // 修饰词（1064；span = 优先级 token）。
    assert_eq!(
        syntax_error_span("DELETE HIGH_PRIORITY QUICK IGNORE t1 FROM t1, t2"),
        (7, 20)
    );
    assert_eq!(
        syntax_error_span("DELETE DELAYED IGNORE FROM t1 USING t1, t2"),
        (7, 14)
    );

    // `t.*` 左值拼写只做语法占位（上游 AST 不记录），canonical 省略。
    assert_eq!(assert_reparse_stable("DELETE t1.* FROM t1"), "DELETE t1 FROM t1");
}

// ---------------------------------------------------------------------------
// 多表 UPDATE
// ---------------------------------------------------------------------------

#[test]
fn multi_table_update() {
    let sql = "UPDATE t1, t2 SET x = 1 WHERE t1.a = t2.a";
    let tree = parse_ok(sql);
    let u = only_update(&tree);
    assert_eq!(u.offset, 0);
    let join = &u.table_refs.table_refs;
    assert_eq!(join.tp, JoinType::CrossJoin);
    assert!(join.left.is_some() && join.right.is_some());
    assert_eq!(u.list.len(), 1);
    assert_eq!(u.list[0].column.name, "x");
    assert!(u.where_clause.is_some());
    assert!(u.order.is_none() && u.limit.is_none());
    assert_roundtrip(sql);

    // 连接形态（TableRef 路径）+ ORDER BY/LIMIT。
    let sql = "UPDATE t1 JOIN t2 ON t1.a = t2.a SET x = 1 ORDER BY x LIMIT 2";
    let tree = parse_ok(sql);
    let u = only_update(&tree);
    assert!(u.table_refs.table_refs.right.is_some());
    assert!(u.order.is_some() && u.limit.is_some());
    assert_roundtrip(sql);

    // IGNORE 修饰与多表可组合。
    assert_roundtrip("UPDATE IGNORE t1, t2 SET x = 1");
}

// ---------------------------------------------------------------------------
// INSERT … SET
// ---------------------------------------------------------------------------

#[test]
fn insert_set_form() {
    let sql = "INSERT INTO t SET a = 1, b = 2";
    let tree = parse_ok(sql);
    let ins = only_insert(&tree);
    assert!(ins.setlist);
    assert_eq!(ins.offset, 0);
    let cols = ins.columns.as_ref().expect("columns");
    assert_eq!(cols.iter().map(|c| c.name.as_str()).collect::<Vec<_>>(), vec!["a", "b"]);
    assert_eq!(ins.lists.len(), 1);
    assert_eq!(ins.lists[0].len(), 2);
    assert_roundtrip(sql);

    // REPLACE … SET 走同一 `InsertValues` 产生式。
    let tree = parse_ok("REPLACE INTO t SET a = 1");
    let ins = only_insert(&tree);
    assert!(ins.is_replace && ins.setlist);
    assert_roundtrip("REPLACE INTO t SET a = 1");

    // SET + ON DUPLICATE KEY UPDATE。
    assert_roundtrip("INSERT INTO t SET a = 1 ON DUPLICATE KEY UPDATE b = 2");

    // IGNORE + SET。
    assert_roundtrip("INSERT IGNORE INTO t SET a = 1, b = b + 1");
}

// ---------------------------------------------------------------------------
// SELECT … FROM DUAL
// ---------------------------------------------------------------------------

#[test]
fn select_from_dual() {
    // DUAL 不进 AST（上游 `From` 保持 nil），canonical 省略 `FROM DUAL`。
    assert_eq!(assert_reparse_stable("SELECT 1 FROM DUAL"), "SELECT 1");
    assert_eq!(
        assert_reparse_stable("SELECT 1 FROM DUAL WHERE 1 = 1"),
        "SELECT 1 WHERE 1 = 1"
    );
    // 注意：TiDB 语法的 DUAL 形态没有“GROUP BY 后 HAVING”产生式。
    assert_eq!(
        assert_reparse_stable("SELECT a FROM DUAL GROUP BY a"),
        "SELECT a GROUP BY a"
    );
    assert_eq!(
        assert_reparse_stable("SELECT 1 FROM DUAL ORDER BY 1 LIMIT 1"),
        "SELECT 1 ORDER BY 1 LIMIT 1"
    );
}

// ---------------------------------------------------------------------------
// 十六进制字面量
// ---------------------------------------------------------------------------

#[test]
fn hex_literals() {
    let t = parse_ok("SELECT 0x1f");
    match only_select(&t).fields.fields[0].expr.as_ref().expect("expr") {
        Expr::ValueExpr(ValueExpr { value: Value::Hex(d), offset }) => {
            assert_eq!(d, "1F");
            assert_eq!(*offset, 7);
        }
        other => panic!("expected ValueExpr(Hex), got {other:?}"),
    }
    assert_roundtrip("SELECT 0x1F");
    // `X'…'` 归一为 `0x…`（同值）；`_` 分隔符按 MySQL 语义忽略。
    assert_eq!(assert_reparse_stable("SELECT X'1f'"), "SELECT 0x1F");
    assert_eq!(assert_reparse_stable("SELECT 0x1_f"), "SELECT 0x1F");
    let t = parse_ok("SELECT 0x00, 0xDEADBEEF");
    let fields = &only_select(&t).fields.fields;
    assert!(matches!(
        fields[0].expr.as_ref().expect("expr"),
        Expr::ValueExpr(ValueExpr { value: Value::Hex(d), .. }) if d == "00"
    ));
    assert!(matches!(
        fields[1].expr.as_ref().expect("expr"),
        Expr::ValueExpr(ValueExpr { value: Value::Hex(d), .. }) if d == "DEADBEEF"
    ));
    assert_roundtrip("SELECT 0x00, 0xDEADBEEF");
}

// ---------------------------------------------------------------------------
// 行构造器
// ---------------------------------------------------------------------------

#[test]
fn row_constructors() {
    let t = parse_ok("SELECT (1, 2)");
    match only_select(&t).fields.fields[0].expr.as_ref().expect("expr") {
        Expr::RowExpr(r) => {
            assert_eq!(r.values.len(), 2);
            assert_eq!(r.offset, 7);
            assert!(matches!(
                &r.values[0],
                Expr::ValueExpr(ValueExpr { value: Value::Int(1), offset: 8 })
            ));
        }
        other => panic!("expected RowExpr, got {other:?}"),
    }
    assert_roundtrip("SELECT (1, 2)");
    assert_roundtrip("SELECT (a, b, c) FROM t");

    // `IN` 列表里的行构造器。
    let sql = "SELECT (a, b) IN ((1, 2), (3, 4)) FROM t";
    let t = parse_ok(sql);
    match only_select(&t).fields.fields[0].expr.as_ref().expect("expr") {
        Expr::PatternInExpr(p) => {
            assert_eq!(p.list.len(), 2);
            assert!(matches!(&p.list[0], Expr::RowExpr(r) if r.values.len() == 2));
            assert!(matches!(&p.list[1], Expr::RowExpr(r) if r.values.len() == 2));
        }
        other => panic!("expected PatternInExpr, got {other:?}"),
    }
    assert_roundtrip(sql);

    // `ROW(…)` 与括号形态同构；canonical 改为括号（内部 offset 平移，
    // 只保证不动点）。
    assert_eq!(assert_reparse_stable("SELECT ROW(1, 2)"), "SELECT (1, 2)");
}

// ---------------------------------------------------------------------------
// TABLE t
// ---------------------------------------------------------------------------

#[test]
fn table_statement() {
    let t = parse_ok("TABLE t");
    let sel = only_select(&t);
    assert_eq!(sel.kind, SelectStmtKind::Table);
    assert!(sel.distinct == false && sel.from.is_some());
    assert_eq!(sel.fields.fields.len(), 1);
    assert!(sel.fields.fields[0].wild_card.is_some());
    match sel.from.as_ref().unwrap().table_refs.left.as_deref() {
        Some(ResultSetNode::TableSource(ts)) => {
            assert_eq!(ts.table_name().expect("table").name, "t");
            assert_eq!(ts.offset, 6);
        }
        other => panic!("expected TableSource, got {other:?}"),
    }
    assert_roundtrip("TABLE t");
    assert_roundtrip("TABLE db.t ORDER BY a DESC LIMIT 3");

    // 作为集合运算操作数。
    assert_roundtrip("TABLE t UNION TABLE u");
    assert_roundtrip("SELECT 1 UNION TABLE t");
    assert_roundtrip("TABLE t UNION SELECT 1");

    // WITH 前置（与 SELECT 同一 wrapper）。
    assert_roundtrip("WITH c AS (SELECT 1) TABLE t");
}

// ---------------------------------------------------------------------------
// GROUP_CONCAT 聚合内 ORDER BY / SEPARATOR
// ---------------------------------------------------------------------------

fn aggregate(e: &Expr) -> &dendro_parse::dialect::my::ast::AggregateFuncExpr {
    match e {
        Expr::AggregateFuncExpr(a) => a,
        other => panic!("expected AggregateFuncExpr, got {other:?}"),
    }
}

#[test]
fn group_concat_order_and_separator() {
    let sql = "SELECT GROUP_CONCAT(a ORDER BY b) FROM t";
    let tree = parse_ok(sql);
    let a = aggregate(only_select(&tree).fields.fields[0].expr.as_ref().unwrap());
    assert_eq!(a.f, "group_concat");
    // 实参 = 表达式 + 分隔符（缺省合成 `,`）。
    assert_eq!(a.args.len(), 2);
    assert!(a.order.is_some());
    assert!(matches!(
        &a.args[1],
        Expr::ValueExpr(ValueExpr { value: Value::Str(s), offset: 0 }) if s == ","
    ));
    assert_roundtrip(sql);

    let sql = "SELECT GROUP_CONCAT(DISTINCT a, b ORDER BY c DESC SEPARATOR ';') FROM t";
    let tree = parse_ok(sql);
    let a = aggregate(only_select(&tree).fields.fields[0].expr.as_ref().unwrap());
    assert!(a.distinct);
    assert_eq!(a.args.len(), 3);
    assert!(matches!(
        &a.args[2],
        Expr::ValueExpr(ValueExpr { value: Value::Str(s), offset: 0 }) if s == ";"
    ));
    assert_roundtrip(sql);

    // 缺省分隔符省略 `SEPARATOR`（再解析仍合成同一 AST）。
    assert_eq!(
        assert_reparse_stable("SELECT GROUP_CONCAT(a SEPARATOR ',') FROM t"),
        "SELECT GROUP_CONCAT(a) FROM t"
    );
    // 显式表达式与默认分隔符共存时同样稳定。
    assert_roundtrip("SELECT GROUP_CONCAT(a, ',') FROM t");

    // 作为 GROUP BY 的投影。
    assert_roundtrip("SELECT b, GROUP_CONCAT(a ORDER BY a) FROM t GROUP BY b");
}

// ---------------------------------------------------------------------------
// 负例：仍显式拒绝 / 语法错误
// ---------------------------------------------------------------------------

#[test]
fn explicit_rejects_remain() {
    // (SQL, 产生式名)
    for (sql, production) in [
        // DDL 剩余片：INSERT/UPDATE/REPLACE 优先级转直译（正例见
        // `my_dml_ddl_rest_roundtrip.rs`）；optimizer hint 仍显式拒绝。
        ("SELECT /*+ USE_INDEX(t) */ 1", "table optimizer hint (/*+ ... */)"),
        // GROUP_CONCAT 的窗口形态上游会丢 ORDER BY，本片显式拒绝。
        (
            "SELECT GROUP_CONCAT(a ORDER BY b) OVER (ORDER BY c) FROM t",
            "GROUP_CONCAT ... OVER",
        ),
        // 位字面量仍不支持。
        ("SELECT 0b101", "bit literal"),
    ] {
        match parse(sql) {
            Err(ParseError::Unsupported { production: got, .. }) => {
                assert_eq!(got, production, "wrong production for {sql:?}");
            }
            other => panic!("expected Unsupported for {sql:?}, got {other:?}"),
        }
    }
}

#[test]
fn syntax_errors_remain() {
    for sql in [
        // 多表 DELETE 不接受 ORDER BY / LIMIT。
        "DELETE t1 FROM t1, t2 ORDER BY a",
        "DELETE FROM t1 USING t1, t2 LIMIT 1",
        // 行构造器至少两项（`(1)` 是普通括号表达式，不是行构造器）。
        "SELECT ROW(1)",
        // 多表 UPDATE 的逗号形态没有 ORDER BY/LIMIT。
        "UPDATE t1, t2 SET x = 1 LIMIT 1",
        // TABLE 语句只接受单个表名。
        "TABLE t1, t2",
        // 十六进制字符串必须是偶数位十六进制数字。
        "SELECT X'1'",
        "SELECT X'zz'",
    ] {
        assert!(parse(sql).is_err(), "expected error for {sql:?}");
    }
    // 奇数位 / 非十六进制给出明确词法错误。
    match parse("SELECT X'1'") {
        Err(ParseError::Syntax { message, .. }) => {
            assert!(message.contains("even number of digits"), "{message}");
        }
        other => panic!("expected Syntax, got {other:?}"),
    }
}
