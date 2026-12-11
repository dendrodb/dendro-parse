//! MySQL DML 片 golden：`INSERT` / `UPDATE` / `DELETE` 的 AST 形状、字节位置、
//! 多行 `VALUES`、`INSERT … SELECT`、canonical unparse、`parse -> unparse ->
//! parse` 同构，以及负例 span / 显式拒绝（REPLACE、ON DUPLICATE KEY UPDATE、
//! IGNORE、LOW_PRIORITY/DELAYED、PARTITION、QUICK、多表 UPDATE/DELETE、
//! UPDATE/DELETE 的 ORDER BY/LIMIT、`INSERT … SET`、`VALUES (DEFAULT)`、
//! `WITH`/CTE）。
//!
//! 账本：`docs/ACTION-TRANSLATION-MYSQL.md`（yyn 235–237、250–256、531–537、
//! 767–768、1347–1377、1647–1651、1663–1664、1826–1827、1856–1857、2489–2491）。

use dendro_parse::dialect::my::ast::{
    ColumnName, Expr, ParseTree, ResultSetNode, SelectStmt, Statement, UpdateStmt, Value,
};
use dendro_parse::dialect::my::{parse, unparse};
use dendro_parse::ParseError;

fn parse_ok(sql: &str) -> ParseTree {
    match parse(sql) {
        Ok(t) => t,
        Err(e) => panic!("expected parse OK for {sql:?}, got {e:?}"),
    }
}

fn only_insert(tree: &ParseTree) -> &dendro_parse::dialect::my::ast::InsertStmt {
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

fn only_delete(tree: &ParseTree) -> &dendro_parse::dialect::my::ast::DeleteStmt {
    assert_eq!(tree.stmts.len(), 1, "expected one statement: {tree:?}");
    match &tree.stmts[0] {
        Statement::Delete(s) => s,
        other => panic!("expected Delete, got {other:?}"),
    }
}

fn only_select(tree: &ParseTree) -> &SelectStmt {
    assert_eq!(tree.stmts.len(), 1, "expected one statement: {tree:?}");
    match &tree.stmts[0] {
        Statement::Select(s) => s,
        other => panic!("expected Select, got {other:?}"),
    }
}

/// `InsertStmt` / `DeleteStmt` 的单表 `Join{left: TableSource}` 包装。
fn table_name_of_insert(ins: &dendro_parse::dialect::my::ast::InsertStmt) -> (&str, usize) {
    match ins.table.table_refs.left.as_deref() {
        Some(ResultSetNode::TableSource(ts)) => (&ts.source.name, ts.offset),
        other => panic!("expected TableSource, got {other:?}"),
    }
}

fn value(e: &Expr) -> (&Value, usize) {
    match e {
        Expr::ValueExpr(v) => (&v.value, v.offset),
        other => panic!("expected ValueExpr, got {other:?}"),
    }
}

fn column(e: &Expr) -> (&str, usize) {
    match e {
        Expr::ColumnNameExpr(c) => (&c.name.name, c.offset),
        other => panic!("expected ColumnNameExpr, got {other:?}"),
    }
}

fn col(name: &str) -> ColumnName {
    ColumnName { schema: String::new(), table: String::new(), name: name.to_string() }
}

/// canonical 输入：unparse 输出必须逐字节相同，且再解析 AST（含 offset）同构。
fn assert_roundtrip(canonical: &str) {
    let a = parse_ok(canonical);
    let text = unparse(&a);
    assert_eq!(text, canonical, "canonical unparse mismatch");
    let b = parse_ok(&text);
    assert_eq!(a, b, "AST changed across parse->unparse->parse for {canonical:?}");
}

/// 非 canonical 输入：只保证规范化后是稳定不动点。
fn assert_reparse_stable(sql: &str) -> String {
    let a = parse_ok(sql);
    let text = unparse(&a);
    let b = parse_ok(&text);
    let text2 = unparse(&b);
    assert_eq!(text, text2, "unparse is not a fixed point for {sql:?}");
    assert_eq!(b, parse_ok(&text2), "canonical AST unstable for {sql:?}");
    text
}

#[test]
fn insert_values_shapes_and_offsets() {
    // INSERT INTO t VALUES (1)
    let t = parse_ok("INSERT INTO t VALUES (1)");
    let ins = only_insert(&t);
    assert_eq!(ins.offset, 0, "INSERT keyword offset");
    assert!(!ins.is_replace);
    assert!(!ins.ignore_err);
    assert!(!ins.setlist);
    assert_eq!(table_name_of_insert(ins), ("t", 12));
    assert_eq!(ins.columns, None, "no column list");
    assert!(ins.select.is_none());
    assert_eq!(ins.lists.len(), 1);
    assert_eq!(ins.lists[0].len(), 1);
    assert_eq!(value(&ins.lists[0][0]), (&Value::Int(1), 22));
    assert_roundtrip("INSERT INTO t VALUES (1)");

    // 列清单 + 多值（字符串）。
    let t = parse_ok("INSERT INTO t (a, b) VALUES (1, 'x')");
    let ins = only_insert(&t);
    assert_eq!(ins.columns, Some(vec![col("a"), col("b")]));
    assert_eq!(ins.lists.len(), 1);
    assert_eq!(ins.lists[0].len(), 2);
    assert_eq!(value(&ins.lists[0][0]), (&Value::Int(1), 29));
    assert_eq!(value(&ins.lists[0][1]), (&Value::Str("x".into()), 32));
    assert_roundtrip("INSERT INTO t (a, b) VALUES (1, 'x')");

    // 显式空列清单 / 空行：上游 `Columns` 非 nil、`Lists` 为 `[[]]`。
    let t = parse_ok("INSERT INTO t () VALUES ()");
    let ins = only_insert(&t);
    assert_eq!(ins.columns, Some(vec![]));
    assert_eq!(ins.lists, vec![vec![]]);
    assert_roundtrip("INSERT INTO t () VALUES ()");

    // 多行 VALUES：`Lists` 逐行保留。
    let t = parse_ok("INSERT INTO t VALUES (1, 2), (3, 4)");
    let ins = only_insert(&t);
    assert_eq!(ins.lists.len(), 2);
    assert_eq!(value(&ins.lists[0][0]), (&Value::Int(1), 22));
    assert_eq!(value(&ins.lists[0][1]), (&Value::Int(2), 25));
    assert_eq!(value(&ins.lists[1][0]), (&Value::Int(3), 30));
    assert_eq!(value(&ins.lists[1][1]), (&Value::Int(4), 33));
    assert_roundtrip("INSERT INTO t VALUES (1, 2), (3, 4)");

    // 表达式值（WHERE 片节点）。
    let t = parse_ok("INSERT INTO t VALUES (a = 1), (b < 2)");
    let ins = only_insert(&t);
    assert!(matches!(ins.lists[0][0], Expr::BinaryOperationExpr(_)));
    assert!(matches!(ins.lists[1][0], Expr::BinaryOperationExpr(_)));
    assert_roundtrip("INSERT INTO t VALUES (a = 1), (b < 2)");

    // 三元表达式值（括号）。
    assert_roundtrip("INSERT INTO t VALUES ((1))");
}

#[test]
fn insert_select_forms() {
    // 无列清单：InsertValues: SelectStmt。
    let t = parse_ok("INSERT INTO t SELECT a FROM t");
    let ins = only_insert(&t);
    assert_eq!(ins.columns, None);
    assert!(ins.lists.is_empty());
    match ins.select.as_deref() {
        Some(ResultSetNode::Select(s)) => {
            assert!(!s.is_in_braces);
            assert_eq!(column(s.fields.fields[0].expr.as_ref().unwrap()), ("a", 21));
        }
        other => panic!("expected Select query, got {other:?}"),
    }
    assert_roundtrip("INSERT INTO t SELECT a FROM t");

    // 带列清单。
    let t = parse_ok("INSERT INTO t (a) SELECT 1");
    let ins = only_insert(&t);
    assert_eq!(ins.columns, Some(vec![col("a")]));
    assert!(matches!(ins.select.as_deref(), Some(ResultSetNode::Select(_))));
    assert_roundtrip("INSERT INTO t (a) SELECT 1");

    // 集合运算查询。
    let t = parse_ok("INSERT INTO t SELECT 1 UNION SELECT 2");
    let ins = only_insert(&t);
    assert!(matches!(ins.select.as_deref(), Some(ResultSetNode::SetOpr(_))));
    assert_roundtrip("INSERT INTO t SELECT 1 UNION SELECT 2");

    // 括号化子查询：上游 `IsInBraces = true`，canonical 重建括号。
    let t = parse_ok("INSERT INTO t (SELECT 1)");
    let ins = only_insert(&t);
    match ins.select.as_deref() {
        Some(ResultSetNode::Select(s)) => assert!(s.is_in_braces),
        other => panic!("expected Select query, got {other:?}"),
    }
    assert_roundtrip("INSERT INTO t (SELECT 1)");

    let t = parse_ok("INSERT INTO t (a) (SELECT 1)");
    let ins = only_insert(&t);
    assert_eq!(ins.columns, Some(vec![col("a")]));
    match ins.select.as_deref() {
        Some(ResultSetNode::Select(s)) => assert!(s.is_in_braces),
        other => panic!("expected Select query, got {other:?}"),
    }
    assert_roundtrip("INSERT INTO t (a) (SELECT 1)");
}

#[test]
fn update_shapes_and_offsets() {
    // UPDATE t SET a = 1, b = 2 WHERE c = 3
    let t = parse_ok("UPDATE t SET a = 1, b = 2 WHERE c = 3");
    let u = only_update(&t);
    assert_eq!(u.offset, 0, "UPDATE keyword offset");
    match u.table_refs.table_refs.left.as_deref() {
        Some(ResultSetNode::TableSource(ts)) => {
            assert_eq!(ts.source.name, "t");
            assert_eq!(ts.offset, 7);
        }
        other => panic!("expected TableSource, got {other:?}"),
    }
    assert_eq!(u.list.len(), 2);
    assert_eq!(u.list[0].column, col("a"));
    assert_eq!(u.list[0].offset, 13, "assignment column offset");
    assert_eq!(value(&u.list[0].expr), (&Value::Int(1), 17));
    assert_eq!(u.list[1].column, col("b"));
    assert_eq!(u.list[1].offset, 20);
    assert_eq!(value(&u.list[1].expr), (&Value::Int(2), 24));
    let w = u.where_clause.as_ref().expect("WHERE");
    match w {
        Expr::BinaryOperationExpr(b) => {
            assert_eq!(b.offset, 32);
            assert_eq!(column(&b.l), ("c", 32));
            assert_eq!(value(&b.r), (&Value::Int(3), 36));
        }
        other => panic!("expected BinaryOperationExpr, got {other:?}"),
    }
    assert_roundtrip("UPDATE t SET a = 1, b = 2 WHERE c = 3");

    // 无 WHERE。
    let t = parse_ok("UPDATE t SET a = 1");
    assert!(only_update(&t).where_clause.is_none());
    assert_roundtrip("UPDATE t SET a = 1");

    // 表别名 + 限定列名。
    let t = parse_ok("UPDATE t AS x SET a = x.a");
    let u = only_update(&t);
    match u.table_refs.table_refs.left.as_deref() {
        Some(ResultSetNode::TableSource(ts)) => assert_eq!(ts.as_name, "x"),
        other => panic!("expected TableSource, got {other:?}"),
    }
    match &u.list[0].expr {
        Expr::ColumnNameExpr(c) => {
            assert_eq!(c.name.table, "x");
            assert_eq!(c.name.name, "a");
        }
        other => panic!("expected ColumnNameExpr, got {other:?}"),
    }
    assert_roundtrip("UPDATE t AS x SET a = x.a");

    // 裸别名（canonical 补 AS）。
    let canon = assert_reparse_stable("UPDATE t x SET a = 1");
    assert_eq!(canon, "UPDATE t AS x SET a = 1");

    // WHERE 复杂表达式（AND + 括号）。
    assert_roundtrip("UPDATE t SET a = 1 WHERE (a = 1) AND (b < 2)");
}

#[test]
fn delete_shapes_and_offsets() {
    // DELETE FROM t WHERE a = 1
    let t = parse_ok("DELETE FROM t WHERE a = 1");
    let d = only_delete(&t);
    assert_eq!(d.offset, 0, "DELETE keyword offset");
    assert!(!d.is_multi_table);
    assert!(!d.quick);
    match d.table_refs.table_refs.left.as_deref() {
        Some(ResultSetNode::TableSource(ts)) => {
            assert_eq!(ts.source.name, "t");
            assert_eq!(ts.offset, 12);
        }
        other => panic!("expected TableSource, got {other:?}"),
    }
    let w = d.where_clause.as_ref().expect("WHERE");
    match w {
        Expr::BinaryOperationExpr(b) => {
            assert_eq!(b.offset, 20);
            assert_eq!(column(&b.l), ("a", 20));
            assert_eq!(value(&b.r), (&Value::Int(1), 24));
        }
        other => panic!("expected BinaryOperationExpr, got {other:?}"),
    }
    assert_roundtrip("DELETE FROM t WHERE a = 1");

    // 无 WHERE。
    let t = parse_ok("DELETE FROM t");
    assert!(only_delete(&t).where_clause.is_none());
    assert_roundtrip("DELETE FROM t");

    // 表别名。
    let t = parse_ok("DELETE FROM t AS x WHERE a = 1");
    match only_delete(&t).table_refs.table_refs.left.as_deref() {
        Some(ResultSetNode::TableSource(ts)) => assert_eq!(ts.as_name, "x"),
        other => panic!("expected TableSource, got {other:?}"),
    }
    assert_roundtrip("DELETE FROM t AS x WHERE a = 1");

    // 多语句（DML 与 SELECT 混排）。
    let t = parse_ok("DELETE FROM t; INSERT INTO t VALUES (1); SELECT 1");
    assert_eq!(t.stmts.len(), 3);
    assert!(matches!(t.stmts[0], Statement::Delete(_)));
    assert!(matches!(t.stmts[1], Statement::Insert(_)));
    assert!(matches!(t.stmts[2], Statement::Select(_)));
    assert_roundtrip("DELETE FROM t; INSERT INTO t VALUES (1); SELECT 1");
}

#[test]
fn canonical_roundtrips() {
    for sql in [
        "INSERT INTO t VALUES (1)",
        "INSERT INTO t (a, b) VALUES (1, 'x')",
        "INSERT INTO t () VALUES ()",
        "INSERT INTO t () VALUES (1)",
        "INSERT INTO t VALUES (1, 2), (3, 4)",
        "INSERT INTO t (a) VALUES (1), (2), (3)",
        "INSERT INTO s.t (a) VALUES (1)",
        "INSERT INTO t SELECT 1",
        "INSERT INTO t (a) SELECT a FROM t WHERE a > 1",
        "INSERT INTO t SELECT 1 UNION SELECT 2",
        "UPDATE t SET a = 1",
        "UPDATE t SET a = 1, b = 2 WHERE c = 3",
        "UPDATE s.t SET a = 1 WHERE b = 2",
        "DELETE FROM t",
        "DELETE FROM t WHERE a = 1",
        "DELETE FROM s.t WHERE a = 1",
    ] {
        assert_roundtrip(sql);
    }
}

#[test]
fn non_canonical_forms_normalize() {
    // 小写关键字 + 省略 INTO：规范化后稳定。
    assert_eq!(
        assert_reparse_stable("insert t values (1)"),
        "INSERT INTO t VALUES (1)"
    );
    // 小写 DML 关键字。
    assert_eq!(
        assert_reparse_stable("update t set a = 1 where b = 2"),
        "UPDATE t SET a = 1 WHERE b = 2"
    );
    assert_eq!(
        assert_reparse_stable("delete from t where a = 1"),
        "DELETE FROM t WHERE a = 1"
    );
    // `<>` 与 `!=` 同 AST，canonical 统一 `<>`。
    assert_eq!(
        assert_reparse_stable("UPDATE t SET a = 1 WHERE b != 2"),
        "UPDATE t SET a = 1 WHERE b <> 2"
    );
}

#[test]
fn keyword_identifiers_need_backticks() {
    // 新增保留字裸写不再是列名（MySQL 保留字）。
    for sql in [
        "SELECT insert FROM t",
        "SELECT into FROM t",
        "SELECT update FROM t",
        "SELECT set FROM t",
        "SELECT delete FROM t",
        "SELECT replace FROM t",
        "SELECT key FROM t",
        "SELECT default FROM t",
        "SELECT partition FROM t",
        // `IGNORE` 是 MySQL/TiDB 保留字（不在 UnReservedKeyword 中）。
        "SELECT ignore FROM t",
    ] {
        assert!(parse(sql).is_err(), "expected error for {sql:?}");
    }
    // 非保留字（UnReservedKeyword）：裸写仍是合法列名，名字不能是空串。
    for (sql, name, canonical) in [
        ("SELECT duplicate FROM t", "duplicate", "SELECT `duplicate` FROM t"),
        ("SELECT quick FROM t", "quick", "SELECT `quick` FROM t"),
        ("SELECT value FROM t", "value", "SELECT `value` FROM t"),
    ] {
        let t = parse_ok(sql);
        let f = &only_select(&t).fields.fields[0];
        assert_eq!(column(f.expr.as_ref().expect("expr")).0, name);
        // canonical unparse 对关键字加反引号；反引号形式再解析仍是标识符。
        assert_eq!(unparse(&t), canonical);
        assert_roundtrip(canonical);
    }
    // 反引号形式的 DML 关键字作标识符。
    assert_roundtrip("SELECT `insert`, `update`, `delete`, `set` FROM t");
    // DML 里同样可用反引号列名。
    assert_roundtrip("INSERT INTO t (`insert`, `set`) VALUES (1, 2)");
    assert_roundtrip("UPDATE t SET `set` = 1 WHERE `insert` = 2");
}

#[test]
fn negative_syntax_spans() {
    // (SQL, span start, span end)：缺失片段的报错位置（当前 token / EOF 前一个
    // token）由 bison 定位；这里锁定实测值，防止回归成静默接受。
    for (sql, start, end) in [
        // INSERT 后缺少表名与 INSERT VALUES。
        ("INSERT INTO", 7, 11),
        // 缺少 VALUES 之后的括号。
        ("INSERT INTO t VALUES", 14, 20),
        // 列清单缺右括号。
        ("INSERT INTO t (a VALUES (1)", 17, 23),
        // UPDATE 缺 SET。
        ("UPDATE t", 7, 8),
        // SET 后缺赋值。
        ("UPDATE t SET", 9, 12),
        // DELETE 缺 FROM（`t` 被当成表别名位置的错误 token）。
        ("DELETE t", 7, 8),
        // WHERE 后缺表达式。
        ("DELETE FROM t WHERE", 14, 19),
    ] {
        match parse(sql) {
            Err(ParseError::Syntax { span, .. }) => {
                assert_eq!(
                    (span.start.offset, span.end.offset),
                    (start, end),
                    "wrong span for {sql:?}: {span:?}"
                );
            }
            other => panic!("expected Syntax error for {sql:?}, got {other:?}"),
        }
    }
}

#[test]
fn explicit_rejects_for_unsupported_dml_forms() {
    // (SQL, 产生式名, span start, span end)
    for (sql, production, start, end) in [
        // REPLACE INTO
        ("REPLACE INTO t VALUES (1)", "REPLACE statement", 0, 7),
        // ON DUPLICATE KEY UPDATE
        (
            "INSERT INTO t VALUES (1) ON DUPLICATE KEY UPDATE a = 2",
            "INSERT ... ON DUPLICATE KEY UPDATE",
            25,
            27,
        ),
        // INSERT IGNORE
        (
            "INSERT IGNORE INTO t VALUES (1)",
            "IGNORE modifier",
            7,
            13,
        ),
        // LOW_PRIORITY / DELAYED / HIGH_PRIORITY
        (
            "INSERT LOW_PRIORITY INTO t VALUES (1)",
            "statement priority",
            7,
            19,
        ),
        (
            "INSERT DELAYED INTO t VALUES (1)",
            "statement priority",
            7,
            14,
        ),
        (
            "UPDATE HIGH_PRIORITY t SET a = 1",
            "statement priority",
            7,
            20,
        ),
        // PARTITION 选择（INSERT 与 DELETE 两处）。
        (
            "INSERT INTO t PARTITION (p) VALUES (1)",
            "PARTITION selection",
            14,
            23,
        ),
        (
            "DELETE FROM t PARTITION (p) WHERE a = 1",
            "PARTITION selection",
            14,
            23,
        ),
        // DELETE QUICK
        (
            "DELETE QUICK FROM t WHERE a = 1",
            "QUICK modifier",
            7,
            12,
        ),
        // 多表 UPDATE / DELETE
        (
            "UPDATE t1 JOIN t2 ON a = b SET x = 1",
            "multi-table UPDATE",
            7,
            26,
        ),
        (
            "UPDATE t1, t2 SET x = 1",
            "multi-table UPDATE",
            0,
            6,
        ),
        (
            "DELETE t1 FROM t1 JOIN t2 ON a = b",
            "multi-table DELETE",
            0,
            6,
        ),
        (
            "DELETE FROM t1 USING t1 JOIN t2 ON a = b",
            "multi-table DELETE (USING)",
            0,
            6,
        ),
        // UPDATE/DELETE 的 ORDER BY / LIMIT
        (
            "UPDATE t SET a = 1 ORDER BY a",
            "ORDER BY in UPDATE",
            19,
            29,
        ),
        (
            "UPDATE t SET a = 1 LIMIT 1",
            "LIMIT clause (UPDATE/DELETE)",
            19,
            24,
        ),
        (
            "DELETE FROM t ORDER BY a",
            "ORDER BY in DELETE",
            14,
            24,
        ),
        (
            "DELETE FROM t LIMIT 1",
            "LIMIT clause (UPDATE/DELETE)",
            14,
            19,
        ),
        // INSERT … SET（拒绝发生在 ColumnSetValueList 归约时，位置是列名）。
        ("INSERT INTO t SET a = 1", "INSERT ... SET", 18, 19),
        // VALUES (DEFAULT)
        (
            "INSERT INTO t VALUES (DEFAULT)",
            "DEFAULT value",
            22,
            29,
        ),
        ("UPDATE t SET a = DEFAULT", "DEFAULT value", 17, 24),
        // WITH / CTE
        (
            "WITH x AS (SELECT 1) DELETE FROM t",
            "WITH clause (CTE)",
            0,
            20,
        ),
        (
            "WITH x AS (SELECT 1) UPDATE t SET a = 1",
            "WITH clause (CTE)",
            0,
            20,
        ),
        (
            "INSERT INTO t WITH x AS (SELECT 1) SELECT 1",
            "WITH clause (CTE)",
            14,
            34,
        ),
    ] {
        match parse(sql) {
            Err(ParseError::Unsupported { production: got, span }) => {
                assert_eq!(got, production, "wrong production for {sql:?}");
                assert_eq!(
                    (span.start.offset, span.end.offset),
                    (start, end),
                    "wrong span for {sql:?}: {span:?}"
                );
            }
            other => panic!("expected Unsupported for {sql:?}, got {other:?}"),
        }
    }
}

#[test]
fn other_unsupported_dml_forms_are_errors() {
    // 未词法化的 DML 修饰（未显式拒绝，但绝不能静默接受）。
    for sql in [
        "INSERT INTO t (a) VALUES (1) ON CONFLICT (a) DO NOTHING",
        "UPDATE t SET a = 1, ",
        "DELETE FROM t WHERE",
        "INSERT INTO t VALUES",
        "INSERT INTO t VALUES (1) ON DUPLICATE",
    ] {
        assert!(parse(sql).is_err(), "expected error for {sql:?}");
    }
}

#[test]
fn dml_keyword_tokens() {
    use dendro_parse::dialect::my::lexer::MyLexer;
    use dendro_parse::dialect::my::parser_gen::{
        defaultKwd_, delayed_, deleteKwd_, duplicate_, from_, highPriority_, identifier_, ignore_,
        insert_, into_, key_, lowPriority_, on_, partition_, quick_, replace_, set_, update_,
        value_, values_,
    };

    let mut lx = MyLexer::new(
        "INSERT INTO t VALUES (1) UPDATE SET DELETE REPLACE DUPLICATE KEY ON \
         IGNORE QUICK LOW_PRIORITY HIGH_PRIORITY DELAYED VALUE DEFAULT PARTITION",
    );
    let mut syms = Vec::new();
    while let Some(t) = lx.next_token() {
        syms.push(t.sym);
    }
    let expected = vec![
        insert_,
        into_,
        identifier_,
        values_,
        b'(' as i32,
        dendro_parse::dialect::my::parser_gen::intLit_,
        b')' as i32,
        update_,
        set_,
        deleteKwd_,
        replace_,
        duplicate_,
        key_,
        on_,
        ignore_,
        quick_,
        lowPriority_,
        highPriority_,
        delayed_,
        value_,
        defaultKwd_,
        partition_,
    ];
    assert_eq!(syms, expected);
    // FROM 仍可用（DML 依赖）。
    let mut lx = MyLexer::new("FROM");
    assert_eq!(lx.next_token().map(|t| t.sym), Some(from_));
}

