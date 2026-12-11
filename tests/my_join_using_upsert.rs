//! MySQL JOIN / DML 扩展片 golden：`NATURAL [LEFT|RIGHT] JOIN`、
//! `JOIN … USING (col, …)`、`FULL [OUTER] JOIN … ON|USING`、
//! `STRAIGHT_JOIN`、`REPLACE [INTO] …`、`ON DUPLICATE KEY UPDATE`、
//! `INSERT/UPDATE IGNORE`、`UPDATE/DELETE … [ORDER BY] [LIMIT]`。
//!
//! 断言 canonical unparse 与 `parse -> unparse -> parse` 的 AST（含字节
//! offset）同构；负例覆盖显式 Unsupported（多表 DML / DELETE IGNORE）与
//! 语法拒绝（FULL JOIN 缺 ON/USING、NATURAL JOIN 带 ON、USING 空清单）。
//!
//! 账本：`docs/ACTION-TRANSLATION-MYSQL.md`（JOIN 扩展与 DML 扩展）。

use dendro_parse::dialect::my::ast::{
    ColumnName, DeleteStmt, Expr, InsertStmt, Join, JoinType, ParseTree, ResultSetNode, SelectStmt,
    Statement, TableSource, UpdateStmt, Value,
};
use dendro_parse::dialect::my::{parse, unparse};
use dendro_parse::ParseError;

fn parse_ok(sql: &str) -> ParseTree {
    match parse(sql) {
        Ok(t) => t,
        Err(e) => panic!("expected parse OK for {sql:?}, got {e:?}"),
    }
}

fn only_select(tree: &ParseTree) -> &SelectStmt {
    assert_eq!(tree.stmts.len(), 1, "expected one statement: {tree:?}");
    match &tree.stmts[0] {
        Statement::Select(s) => s,
        other => panic!("expected Select, got {other:?}"),
    }
}

fn only_insert(tree: &ParseTree) -> &InsertStmt {
    assert_eq!(tree.stmts.len(), 1, "expected one statement: {tree:?}");
    match &tree.stmts[0] {
        Statement::Insert(s) => s,
        other => panic!("expected Insert, got {other:?}"),
    }
}

fn only_update(tree: &ParseTree) -> &UpdateStmt {
    assert_eq!(tree.stmts.len(), 1, "expected one statement: {tree:?}");
    match &tree.stmts[0] {
        Statement::Update(s) => s,
        other => panic!("expected Update, got {other:?}"),
    }
}

fn only_delete(tree: &ParseTree) -> &DeleteStmt {
    assert_eq!(tree.stmts.len(), 1, "expected one statement: {tree:?}");
    match &tree.stmts[0] {
        Statement::Delete(s) => s,
        other => panic!("expected Delete, got {other:?}"),
    }
}

fn from_join(tree: &ParseTree) -> &Join {
    &only_select(tree).from.as_ref().expect("FROM clause").table_refs
}

fn join_of(node: &ResultSetNode) -> &Join {
    match node {
        ResultSetNode::Join(j) => j,
        other => panic!("expected nested Join, got {other:?}"),
    }
}

fn table_source(node: &ResultSetNode) -> (&str, &str) {
    match node {
        ResultSetNode::TableSource(TableSource { source, as_name, .. }) => {
            let t = match source.as_ref() {
                ResultSetNode::TableName(t) => t,
                other => panic!("expected TableName, got {other:?}"),
            };
            (t.name.as_str(), as_name.as_str())
        }
        other => panic!("expected TableSource, got {other:?}"),
    }
}

fn col(name: &str) -> ColumnName {
    ColumnName { schema: String::new(), table: String::new(), name: name.to_string() }
}

fn value(e: &Expr) -> (&Value, usize) {
    match e {
        Expr::ValueExpr(v) => (&v.value, v.offset),
        other => panic!("expected ValueExpr, got {other:?}"),
    }
}

/// canonical 输入：unparse 输出必须逐字节相同，且再解析 AST（含 offset）同构。
fn assert_roundtrip(canonical: &str) {
    let a = parse_ok(canonical);
    let text = unparse(&a);
    assert_eq!(text, canonical, "canonical unparse mismatch");
    let b = parse_ok(&text);
    assert_eq!(a, b, "AST changed across parse->unparse->parse for {canonical:?}");
}

/// 非 canonical 输入：规范化后必须是稳定不动点，并返回 canonical 文本。
fn assert_reparse_stable(sql: &str) -> String {
    let a = parse_ok(sql);
    let text = unparse(&a);
    let b = parse_ok(&text);
    let text2 = unparse(&b);
    assert_eq!(text, text2, "unparse is not a fixed point for {sql:?}");
    assert_eq!(b, parse_ok(&text2), "canonical AST unstable for {sql:?}");
    text
}

fn unsupported(sql: &str) -> (String, usize, usize) {
    match parse(sql) {
        Err(ParseError::Unsupported { production, span }) => {
            (production, span.start.offset, span.end.offset)
        }
        other => panic!("expected Unsupported for {sql:?}, got {other:?}"),
    }
}

fn assert_syntax_error(sql: &str) {
    match parse(sql) {
        Err(ParseError::Syntax { .. }) => {}
        other => panic!("expected Syntax error for {sql:?}, got {other:?}"),
    }
}

#[test]
fn natural_join_variants() {
    let canonical = "SELECT * FROM t1 NATURAL JOIN t2";
    let t = parse_ok(canonical);
    let j = from_join(&t);
    assert_eq!(j.tp, JoinType::CrossJoin);
    assert!(j.natural_join);
    assert!(!j.straight_join);
    assert!(j.on.is_none());
    assert!(j.r#using.is_empty());
    assert_eq!(j.offset, 14);
    assert_eq!(table_source(j.left.as_deref().unwrap()), ("t1", ""));
    assert_eq!(table_source(j.right.as_deref().unwrap()), ("t2", ""));
    assert_roundtrip(canonical);

    // LEFT/RIGHT [OUTER] 方向；canonical 省略 OUTER。
    for (sql, tp, canonical) in [
        (
            "SELECT * FROM t1 NATURAL LEFT JOIN t2",
            JoinType::LeftJoin,
            "SELECT * FROM t1 NATURAL LEFT JOIN t2",
        ),
        (
            "SELECT * FROM t1 NATURAL LEFT OUTER JOIN t2",
            JoinType::LeftJoin,
            "SELECT * FROM t1 NATURAL LEFT JOIN t2",
        ),
        (
            "SELECT * FROM t1 NATURAL RIGHT JOIN t2",
            JoinType::RightJoin,
            "SELECT * FROM t1 NATURAL RIGHT JOIN t2",
        ),
        (
            "SELECT * FROM t1 NATURAL RIGHT OUTER JOIN t2",
            JoinType::RightJoin,
            "SELECT * FROM t1 NATURAL RIGHT JOIN t2",
        ),
    ] {
        let t = parse_ok(sql);
        let j = from_join(&t);
        assert_eq!(j.tp, tp, "{sql}");
        assert!(j.natural_join, "{sql}");
        assert_eq!(unparse(&t), canonical, "{sql}");
        assert_roundtrip(canonical);
    }

    // 链式：NATURAL JOIN 左结合，可与普通 JOIN 混排。
    let t = parse_ok("SELECT * FROM t1 NATURAL JOIN t2 LEFT JOIN t3 ON t2.b = t3.b");
    let outer = from_join(&t);
    assert_eq!(outer.tp, JoinType::LeftJoin);
    let inner = join_of(outer.left.as_deref().unwrap());
    assert!(inner.natural_join);
    assert_eq!(inner.tp, JoinType::CrossJoin);
    assert_roundtrip("SELECT * FROM t1 NATURAL JOIN t2 LEFT JOIN t3 ON t2.b = t3.b");

    let t = parse_ok("SELECT * FROM t1 NATURAL JOIN t2 NATURAL LEFT JOIN t3");
    let outer = from_join(&t);
    assert_eq!((outer.tp, outer.natural_join), (JoinType::LeftJoin, true));
    assert!(join_of(outer.left.as_deref().unwrap()).natural_join);
    assert_roundtrip("SELECT * FROM t1 NATURAL JOIN t2 NATURAL LEFT JOIN t3");
}

#[test]
fn using_join_variants() {
    // 多列 USING 顺序保留。
    let sql = "SELECT * FROM t1 JOIN t2 USING (a, b)";
    let t = parse_ok(sql);
    let j = from_join(&t);
    assert_eq!(j.tp, JoinType::CrossJoin);
    assert!(!j.natural_join);
    assert!(j.on.is_none());
    assert_eq!(j.r#using, vec![col("a"), col("b")]);
    assert_eq!(j.offset, 14);
    assert_eq!(table_source(j.right.as_deref().unwrap()), ("t2", ""));
    assert_roundtrip(sql);

    // 单列 + 方向。
    let sql = "SELECT * FROM t1 LEFT JOIN t2 USING (a)";
    let t = parse_ok(sql);
    let j = from_join(&t);
    assert_eq!(j.tp, JoinType::LeftJoin);
    assert_eq!(j.r#using, vec![col("a")]);
    assert_roundtrip(sql);

    // RIGHT OUTER 规范化省略 OUTER。
    assert_eq!(
        assert_reparse_stable("SELECT * FROM t1 RIGHT OUTER JOIN t2 USING (a, b)"),
        "SELECT * FROM t1 RIGHT JOIN t2 USING (a, b)"
    );
    assert_roundtrip("SELECT * FROM t1 RIGHT JOIN t2 USING (a, b)");

    // 链式 USING。
    assert_roundtrip("SELECT * FROM t1 JOIN t2 USING (a) LEFT JOIN t3 USING (b)");
}

#[test]
fn full_join_variants() {
    let canonical = "SELECT * FROM t1 FULL JOIN t2 ON t1.a = t2.a";
    let t = parse_ok(canonical);
    let j = from_join(&t);
    assert_eq!(j.tp, JoinType::FullJoin);
    assert!(!j.natural_join && !j.straight_join);
    assert!(j.on.is_some());
    assert_eq!(j.offset, 14);
    assert_eq!(j.on.as_ref().unwrap().offset, 30);
    assert_eq!(table_source(j.right.as_deref().unwrap()), ("t2", ""));
    assert_roundtrip(canonical);

    // OUTER 省略。
    assert_eq!(
        assert_reparse_stable("SELECT * FROM t1 FULL OUTER JOIN t2 ON t1.a = t2.a"),
        canonical
    );

    // USING 形态。
    let canonical = "SELECT * FROM t1 FULL JOIN t2 USING (a, b)";
    let t = parse_ok(canonical);
    let j = from_join(&t);
    assert_eq!(j.tp, JoinType::FullJoin);
    assert_eq!(j.r#using, vec![col("a"), col("b")]);
    assert!(j.on.is_none());
    assert_roundtrip(canonical);
    assert_eq!(
        assert_reparse_stable("SELECT * FROM t1 FULL OUTER JOIN t2 USING (a)"),
        "SELECT * FROM t1 FULL JOIN t2 USING (a)"
    );

    // 链式：与普通 JOIN 左结合。
    let t = parse_ok("SELECT * FROM t1 JOIN t2 ON t1.a = t2.a FULL JOIN t3 ON t2.b = t3.b");
    let outer = from_join(&t);
    assert_eq!(outer.tp, JoinType::FullJoin);
    assert_eq!(join_of(outer.left.as_deref().unwrap()).tp, JoinType::CrossJoin);
    assert_roundtrip("SELECT * FROM t1 JOIN t2 ON t1.a = t2.a FULL JOIN t3 ON t2.b = t3.b");
}

#[test]
fn straight_join_variants() {
    // 无条件。
    let sql = "SELECT * FROM t1 STRAIGHT_JOIN t2";
    let t = parse_ok(sql);
    let j = from_join(&t);
    assert!(j.straight_join);
    assert_eq!(j.tp, JoinType::CrossJoin);
    assert!(j.on.is_none() && j.r#using.is_empty());
    assert_eq!(j.offset, 14);
    assert_eq!(table_source(j.right.as_deref().unwrap()), ("t2", ""));
    assert_roundtrip(sql);

    // ON / USING。
    assert_roundtrip("SELECT * FROM t1 STRAIGHT_JOIN t2 ON t1.a = t2.a");
    let t = parse_ok("SELECT * FROM t1 STRAIGHT_JOIN t2 USING (a, b)");
    let j = from_join(&t);
    assert!(j.straight_join);
    assert_eq!(j.r#using, vec![col("a"), col("b")]);
    assert_roundtrip("SELECT * FROM t1 STRAIGHT_JOIN t2 USING (a, b)");

    // 链式 STRAIGHT_JOIN 仍左结合。
    assert_roundtrip("SELECT * FROM t1 STRAIGHT_JOIN t2 STRAIGHT_JOIN t3");
}

#[test]
fn replace_forms() {
    // VALUES（无列清单 / 带列清单 / 多行）。
    let t = parse_ok("REPLACE INTO t VALUES (1)");
    let ins = only_insert(&t);
    assert!(ins.is_replace);
    assert!(!ins.ignore_err);
    assert_eq!(ins.offset, 0);
    assert!(ins.on_duplicate.is_empty());
    assert_eq!(table_source(ins.table.table_refs.left.as_deref().unwrap()), ("t", ""));
    assert_eq!(value(&ins.lists[0][0]), (&Value::Int(1), 23));
    assert_roundtrip("REPLACE INTO t VALUES (1)");

    let t = parse_ok("REPLACE INTO t (a, b) VALUES (1, 'x')");
    let ins = only_insert(&t);
    assert!(ins.is_replace);
    assert_eq!(ins.columns, Some(vec![col("a"), col("b")]));
    assert_roundtrip("REPLACE INTO t (a, b) VALUES (1, 'x')");

    assert_roundtrip("REPLACE INTO t VALUES (1, 2), (3, 4)");
    assert_roundtrip("REPLACE INTO s.t (a) VALUES (1)");

    // SELECT 形态。
    let t = parse_ok("REPLACE INTO t SELECT a FROM t");
    let ins = only_insert(&t);
    assert!(ins.is_replace);
    assert!(matches!(ins.select.as_deref(), Some(ResultSetNode::Select(_))));
    assert_roundtrip("REPLACE INTO t SELECT a FROM t");

    // 省略 INTO 的输入规范化为 `REPLACE INTO`。
    assert_eq!(
        assert_reparse_stable("REPLACE t VALUES (1)"),
        "REPLACE INTO t VALUES (1)"
    );
    assert_roundtrip("REPLACE INTO t VALUES (1)");
}

#[test]
fn on_duplicate_key_update() {
    let sql = "INSERT INTO t VALUES (1) ON DUPLICATE KEY UPDATE a = 2";
    let t = parse_ok(sql);
    let ins = only_insert(&t);
    assert_eq!(ins.on_duplicate.len(), 1);
    assert_eq!(ins.on_duplicate[0].column, col("a"));
    assert_eq!(ins.on_duplicate[0].offset, 49);
    assert_eq!(value(&ins.on_duplicate[0].expr), (&Value::Int(2), 53));
    assert_roundtrip(sql);

    // 多赋值（含表达式）。
    let sql = "INSERT INTO t (a) VALUES (1) ON DUPLICATE KEY UPDATE a = 1, b = b + 1";
    let t = parse_ok(sql);
    let ins = only_insert(&t);
    assert_eq!(ins.on_duplicate.len(), 2);
    assert_eq!(ins.on_duplicate[1].column, col("b"));
    assert!(matches!(ins.on_duplicate[1].expr, Expr::BinaryOperationExpr(_)));
    assert_roundtrip(sql);

    // SELECT 形态 + upsert。
    let sql = "INSERT INTO t SELECT 1 ON DUPLICATE KEY UPDATE a = 2";
    let t = parse_ok(sql);
    let ins = only_insert(&t);
    assert!(ins.select.is_some());
    assert_eq!(ins.on_duplicate.len(), 1);
    assert_roundtrip(sql);

    // 无 ON DUPLICATE 时列表为空。
    assert!(only_insert(&parse_ok("INSERT INTO t VALUES (1)")).on_duplicate.is_empty());
}

#[test]
fn ignore_modifiers() {
    // INSERT IGNORE。
    let sql = "INSERT IGNORE INTO t VALUES (1)";
    let t = parse_ok(sql);
    let ins = only_insert(&t);
    assert!(ins.ignore_err);
    assert!(!ins.is_replace);
    assert_roundtrip(sql);

    // UPDATE IGNORE。
    let sql = "UPDATE IGNORE t SET a = 1 WHERE b = 2";
    let t = parse_ok(sql);
    let u = only_update(&t);
    assert!(u.ignore_err);
    assert_roundtrip(sql);

    // IGNORE + upsert 组合（canonical 顺序：INSERT IGNORE … ON DUPLICATE）。
    let sql = "INSERT IGNORE INTO t VALUES (1) ON DUPLICATE KEY UPDATE a = 2";
    let t = parse_ok(sql);
    let ins = only_insert(&t);
    assert!(ins.ignore_err);
    assert_eq!(ins.on_duplicate.len(), 1);
    assert_roundtrip(sql);

    // 小写形式规范化。
    assert_eq!(
        assert_reparse_stable("insert ignore into t values (1)"),
        "INSERT IGNORE INTO t VALUES (1)"
    );
}

#[test]
fn update_order_limit() {
    let sql = "UPDATE t SET a = 1 ORDER BY a DESC LIMIT 10";
    let t = parse_ok(sql);
    let u = only_update(&t);
    assert_eq!(u.offset, 0);
    let order = u.order.as_ref().expect("ORDER BY");
    assert_eq!(order.pos, 19);
    assert_eq!(order.items.len(), 1);
    assert!(order.items[0].desc);
    assert_eq!(order.items[0].pos, 28);
    let limit = u.limit.as_ref().expect("LIMIT");
    assert_eq!(limit.pos, 35);
    assert_eq!(value(limit.count.as_deref().unwrap()), (&Value::Int(10), 41));
    assert!(limit.offset.is_none());
    assert_roundtrip(sql);

    // WHERE + ORDER BY + LIMIT。
    assert_roundtrip("UPDATE t SET a = 1 WHERE b = 2 ORDER BY a LIMIT 1");
    // ORDER BY 位置整数改写为 PositionExpr。
    assert_roundtrip("UPDATE t SET a = 1 ORDER BY 1 LIMIT 1");
    // IGNORE 与 ORDER/LIMIT 组合。
    assert_roundtrip("UPDATE IGNORE t SET a = 1 ORDER BY a DESC LIMIT 2");
    // WITH + ORDER/LIMIT。
    assert_roundtrip("WITH x AS (SELECT 1) UPDATE t SET a = 1 ORDER BY a LIMIT 1");
}

#[test]
fn delete_order_limit() {
    let sql = "DELETE FROM t WHERE a = 1 ORDER BY a LIMIT 1";
    let t = parse_ok(sql);
    let d = only_delete(&t);
    assert_eq!(d.offset, 0);
    let order = d.order.as_ref().expect("ORDER BY");
    assert_eq!(order.pos, 26);
    assert_eq!(order.items[0].pos, 35);
    let limit = d.limit.as_ref().expect("LIMIT");
    assert_eq!(limit.pos, 37);
    assert_eq!(value(limit.count.as_deref().unwrap()), (&Value::Int(1), 43));
    assert_roundtrip(sql);

    assert_roundtrip("DELETE FROM t ORDER BY a DESC LIMIT 2");
    assert_roundtrip("DELETE FROM s.t ORDER BY a LIMIT 10");
    // 只 ORDER BY / 只 LIMIT。
    assert_roundtrip("DELETE FROM t ORDER BY a");
    assert_roundtrip("DELETE FROM t LIMIT 1");
    // WITH + ORDER/LIMIT。
    assert_roundtrip("WITH x AS (SELECT 1) DELETE FROM t ORDER BY a LIMIT 1");
}

#[test]
fn canonical_end_to_end() {
    for sql in [
        "SELECT * FROM t1 NATURAL JOIN t2",
        "SELECT * FROM t1 NATURAL LEFT JOIN t2",
        "SELECT * FROM t1 NATURAL RIGHT JOIN t2",
        "SELECT * FROM t1 JOIN t2 USING (a)",
        "SELECT * FROM t1 JOIN t2 USING (a, b)",
        "SELECT * FROM t1 LEFT JOIN t2 USING (a)",
        "SELECT * FROM t1 RIGHT JOIN t2 USING (a)",
        "SELECT * FROM t1 FULL JOIN t2 ON t1.a = t2.a",
        "SELECT * FROM t1 FULL JOIN t2 USING (a)",
        "SELECT * FROM t1 STRAIGHT_JOIN t2",
        "SELECT * FROM t1 STRAIGHT_JOIN t2 ON t1.a = t2.a",
        "SELECT * FROM t1 STRAIGHT_JOIN t2 USING (a)",
        "SELECT * FROM t1 NATURAL JOIN t2 JOIN t3 USING (a) FULL JOIN t4 ON t3.b = t4.b",
        "REPLACE INTO t VALUES (1)",
        "REPLACE INTO t (a) SELECT a FROM u",
        "INSERT INTO t VALUES (1) ON DUPLICATE KEY UPDATE a = 2",
        "INSERT INTO t (a) VALUES (1) ON DUPLICATE KEY UPDATE a = 2, b = a + 1",
        "INSERT IGNORE INTO t VALUES (1)",
        "INSERT IGNORE INTO t SELECT 1 ON DUPLICATE KEY UPDATE a = 1",
        "UPDATE IGNORE t SET a = 1",
        "UPDATE t SET a = 1 ORDER BY a LIMIT 1",
        "UPDATE t SET a = 1 WHERE b = 2 ORDER BY a DESC, b ASC LIMIT 5",
        "DELETE FROM t ORDER BY a LIMIT 1",
        "DELETE FROM t WHERE a = 1 ORDER BY a DESC LIMIT 2",
    ] {
        assert_roundtrip(sql);
    }
}

#[test]
fn negative_rejects_and_syntax() {
    // 多表 DML 仍显式拒绝。
    assert_eq!(
        unsupported("UPDATE t1, t2 SET x = 1"),
        ("multi-table UPDATE".to_string(), 0, 6)
    );
    assert_eq!(
        unsupported("DELETE t1 FROM t1 JOIN t2 ON a = b"),
        ("multi-table DELETE".to_string(), 0, 6)
    );
    assert_eq!(
        unsupported("DELETE FROM t1 USING t1 JOIN t2 ON a = b"),
        ("multi-table DELETE (USING)".to_string(), 0, 6)
    );
    // DELETE IGNORE 仍显式拒绝。
    assert_eq!(
        unsupported("DELETE IGNORE FROM t"),
        ("DELETE IGNORE".to_string(), 7, 13)
    );

    // FULL JOIN 需要 ON/USING；NATURAL JOIN 不接受 ON；USING 不能为空。
    for sql in [
        "SELECT * FROM t1 FULL JOIN t2",
        "SELECT * FROM t1 FULL OUTER JOIN t2",
        "SELECT * FROM t1 NATURAL JOIN t2 ON TRUE",
        "SELECT * FROM t1 NATURAL LEFT JOIN t2 ON TRUE",
        "SELECT * FROM t1 JOIN t2 USING ()",
        "SELECT * FROM t1 STRAIGHT_JOIN t2 USING ()",
        // UPDATE/DELETE 的 LIMIT 只接受单个计数（无 `offset, count`）。
        "UPDATE t SET a = 1 LIMIT 1, 2",
        "DELETE FROM t LIMIT 1, 2",
        // REPLACE 没有 ON DUPLICATE KEY UPDATE 产生式；TiDB 也无
        // `DEFAULT VALUES` 产生式。
        "REPLACE INTO t VALUES (1) ON DUPLICATE KEY UPDATE a = 2",
        "REPLACE INTO t DEFAULT VALUES",
        // ON DUPLICATE 后必须有赋值列表。
        "INSERT INTO t VALUES (1) ON DUPLICATE KEY UPDATE",
    ] {
        assert_syntax_error(sql);
    }

    // `FULL` 仍是非保留字：别名/表名照旧（裸别名 canonical 补 AS）。
    assert_roundtrip("SELECT * FROM t1 AS `full` JOIN t2 ON TRUE");
    assert_eq!(
        assert_reparse_stable("SELECT * FROM t1 `FULL` JOIN t2 ON TRUE"),
        "SELECT * FROM t1 AS `FULL` JOIN t2 ON TRUE"
    );
}
