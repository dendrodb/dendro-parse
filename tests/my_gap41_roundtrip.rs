//! MySQL 片 41 golden：regress 剩余 200 条缺口逐族转正。
//!
//! 覆盖：字符集 introducer 字面量（`_latin1'…'` / `_koi8r x'…'` / `_utf8mb4 0x…`）、
//! CAST/CONVERT 目标字符集 / `NCHAR` / `BINARY expr`、列类型 charset/binary 与
//! 列 `COLLATE`、`ON UPDATE CURRENT_TIMESTAMP`、`INVISIBLE`/`VISIBLE`；
//! CREATE/DROP DATABASE|SCHEMA、CREATE/DROP USER、CREATE/DROP PROCEDURE|FUNCTION、
//! CREATE TRIGGER；`SQL_SMALL_RESULT`/`SQL_BIG_RESULT`/`SQL_BUFFER_RESULT`/
//! `SQL_CALC_FOUND_ROWS`、`SELECT … INTO`（中置与尾部 OUTFILE/DUMPFILE/@var）、
//! 括号集合运算、`HAVING` 后置、`FOR UPDATE/SHARE` 锁定子句；
//! `ON DUPLICATE KEY UPDATE … VALUES(col)` 与 `VALUES() AS alias`；
//! `@var := expr` 表达式赋值与事务隔离级别 SET；超 i64 整数字面量；
//! 关键字函数（HOUR/MINUTE/SECOND/DATE/IF/INTERVAL/ISNULL）、`DEFAULT(col)`；
//! `ALTER TABLE … DISABLE|ENABLE KEYS`、TEMPORARY 表、索引提示、FULLTEXT 索引、
//! 空间列类型、MERGE `UNION=(…)` 表选项、括号 CTAS、派生表列别名；
//! 以及 MySQL 26.10 拒绝面（非尾集合操作数尾部 INTO、保留字裸写等）。
//!
//! 每个正例断言 canonical unparse 与 `parse -> unparse -> parse` 的 AST
//! （含字节 offset）同构；非 canonical 输入断言规范化后为稳定不动点。
//!
//! 账本：`docs/ACTION-TRANSLATION-MYSQL.md` §3.23 + §4.41。

use dendro_parse::dialect::my::ast::{
    AlterTableSpec, AlterTableType, ColumnOptionType, CreateTableStmt, Expr, FieldTypeTp,
    IndexHintScope, IndexHintType, IndexDef, IndexDefType, ParseTree, SelectIntoType,
    SelectLockType, SelectStmt, SelectStmtKind, SetOprType, Statement, TemporaryKeyword,
    Value,
};
use dendro_parse::dialect::my::{parse, unparse};
use dendro_parse::ParseError;

fn parse_ok(sql: &str) -> ParseTree {
    match parse(sql) {
        Ok(t) => t,
        Err(e) => panic!("expected parse OK for {sql:?}, got {e:?}"),
    }
}

fn only_stmt(tree: &ParseTree) -> &Statement {
    assert_eq!(tree.stmts.len(), 1, "expected one statement: {tree:?}");
    &tree.stmts[0]
}

fn only_select(tree: &ParseTree) -> &SelectStmt {
    match only_stmt(tree) {
        Statement::Select(s) => s,
        other => panic!("expected Select, got {other:?}"),
    }
}

fn only_create_table(tree: &ParseTree) -> &CreateTableStmt {
    match only_stmt(tree) {
        Statement::CreateTable(c) => c,
        other => panic!("expected CreateTable, got {other:?}"),
    }
}

fn field_expr(s: &SelectStmt) -> &Expr {
    s.fields
        .fields
        .first()
        .and_then(|f| f.expr.as_ref())
        .expect("first select field expr")
}

fn assert_roundtrip(canonical: &str) {
    let a = parse_ok(canonical);
    let text = unparse(&a);
    assert_eq!(text, canonical, "canonical unparse mismatch");
    assert!(!text.contains("/* unsupported"), "unexpected marker: {text}");
    let b = parse_ok(&text);
    assert_eq!(a, b, "AST changed across parse->unparse->parse for {canonical:?}");
}

fn assert_reparse_stable(sql: &str) -> String {
    let a = parse_ok(sql);
    let text = unparse(&a);
    assert!(!text.contains("/* unsupported"), "unexpected marker: {text}");
    let b = parse_ok(&text);
    let text2 = unparse(&b);
    assert_eq!(text, text2, "unparse is not a fixed point for {sql:?}");
    assert_eq!(b, parse_ok(&text2), "canonical AST unstable for {sql:?}");
    text
}

fn syntax_error_any(sql: &str) -> ParseError {
    match parse(sql) {
        Err(e @ ParseError::Syntax { .. }) => e,
        other => panic!("expected Syntax error for {sql:?}, got {other:?}"),
    }
}

fn syntax_error_span(sql: &str, start: usize, end: usize) -> ParseError {
    match parse(sql) {
        Err(e @ ParseError::Syntax { .. }) => {
            let span = e.span();
            assert_eq!(
                (span.start.offset, span.end.offset),
                (start, end),
                "wrong span for {sql:?}: {e}"
            );
            e
        }
        other => panic!("expected Syntax error for {sql:?}, got {other:?}"),
    }
}

// ---------------------------------------------------------------------------
// 1. 字符集 introducer / 字面量词法
// ---------------------------------------------------------------------------

#[test]
fn charset_introducers_and_literal_lexing() {
    let sql = "SELECT _latin1'test'";
    let t = parse_ok(sql);
    match field_expr(only_select(&t)) {
        Expr::ValueExpr(v) => {
            assert_eq!(
                v.value,
                Value::Introduced {
                    charset: "latin1".into(),
                    value: Box::new(Value::Str("test".into())),
                }
            );
            assert_eq!(v.offset, 7);
        }
        other => panic!("expected ValueExpr, got {other:?}"),
    }
    assert_roundtrip(sql);

    // introducer 大小写归一、与字面量间允许空白。
    assert_eq!(
        assert_reparse_stable("SELECT _LATIN1 'test'"),
        "SELECT _latin1'test'"
    );
    assert_eq!(assert_reparse_stable("SELECT hex(_latin1 'test')"), "SELECT hex(_latin1'test')");

    // 十六进制字面量 introducer（`x'…'` / `0x…` 同值）。
    let t = parse_ok("SELECT _koi8r x'D4C5D3D4'");
    match field_expr(only_select(&t)) {
        Expr::ValueExpr(v) => {
            assert_eq!(
                v.value,
                Value::Introduced {
                    charset: "koi8r".into(),
                    value: Box::new(Value::Hex("D4C5D3D4".into())),
                }
            );
        }
        other => panic!("expected ValueExpr, got {other:?}"),
    }
    assert_eq!(
        assert_reparse_stable("SELECT _koi8r x'D4C5D3D4'"),
        "SELECT _koi8r 0xD4C5D3D4"
    );
    assert_eq!(assert_reparse_stable("SELECT _binary x'00'"), "SELECT _binary 0x00");
    assert_eq!(assert_reparse_stable("SELECT _utf8mb4 0xC3A6"), "SELECT _utf8mb4 0xC3A6");

    // introducer 后的 COLLATE。
    assert_roundtrip("SELECT _latin1'test' COLLATE latin1_bin");

    // 未知 `_word` 与不带字面量的已知字符集仍是普通标识符。
    for sql in ["SELECT _foo FROM t", "SELECT _latin1 FROM t", "SELECT _binary FROM t"] {
        let t = parse_ok(sql);
        match field_expr(only_select(&t)) {
            Expr::ColumnNameExpr(c) => {
                assert_eq!(c.name.name, sql.split_whitespace().nth(1).unwrap());
                assert_eq!(c.offset, 7);
            }
            other => panic!("expected ColumnNameExpr for {sql:?}, got {other:?}"),
        }
    }
}

// ---------------------------------------------------------------------------
// 2. CAST / CONVERT 字符集、NCHAR、BINARY 运算符
// ---------------------------------------------------------------------------

#[test]
fn cast_charset_binary_and_national() {
    let sql = "SELECT CAST('a' AS CHAR CHARACTER SET ascii)";
    let t = parse_ok(sql);
    match field_expr(only_select(&t)) {
        Expr::FuncCastExpr(c) => {
            assert_eq!(c.tp.tp, FieldTypeTp::VarString);
            assert_eq!(c.tp.charset, "ascii");
            assert!(c.explicit_charset);
            assert_eq!(c.offset, 7);
        }
        other => panic!("expected FuncCastExpr, got {other:?}"),
    }
    assert_roundtrip(sql);
    assert_eq!(
        assert_reparse_stable("SELECT CAST('a' AS CHAR CHARSET 'ascii')"),
        "SELECT CAST('a' AS CHAR CHARACTER SET ascii)"
    );
    assert_eq!(
        assert_reparse_stable("SELECT CAST(1000 AS CHAR(3) CHARSET binary)"),
        "SELECT CAST(1000 AS CHAR(3) CHARACTER SET binary)"
    );
    assert_eq!(
        assert_reparse_stable("SELECT CAST('a' AS NATIONAL CHAR(2))"),
        "SELECT CAST('a' AS CHAR(2))"
    );

    // `BINARY expr` 运算符。
    let sql = "SELECT BINARY 'a'";
    let t = parse_ok(sql);
    match field_expr(only_select(&t)) {
        Expr::FuncCastExpr(c) => {
            assert_eq!(c.function_type, dendro_parse::dialect::my::ast::CastFunctionType::CastBinaryOperator);
            assert!(c.tp.binary);
            assert_eq!(c.offset, 7);
        }
        other => panic!("expected FuncCastExpr, got {other:?}"),
    }
    assert_roundtrip(sql);
    assert_roundtrip("SELECT CAST(BINARY 'a' AS CHAR)");

    // MySQL 26.10 语法层接受 FLOAT(54)（执行层报错）；归一到 DOUBLE。
    let t = parse_ok("SELECT CAST(1/3 AS FLOAT(54))");
    match field_expr(only_select(&t)) {
        Expr::FuncCastExpr(c) => assert_eq!(c.tp.tp, FieldTypeTp::Double),
        other => panic!("expected FuncCastExpr, got {other:?}"),
    }
    assert_eq!(
        assert_reparse_stable("SELECT CAST(1/3 AS FLOAT(54))"),
        "SELECT CAST(1 / 3 AS DOUBLE)"
    );
    assert_roundtrip("SELECT CAST(a AS FLOAT)");
    assert_eq!(
        assert_reparse_stable("SELECT CAST(a AS FLOAT(10))"),
        "SELECT CAST(a AS FLOAT)"
    );
}

// ---------------------------------------------------------------------------
// 3. 列类型 charset/binary、列 COLLATE、ON UPDATE、ENUM charset、默认值
// ---------------------------------------------------------------------------

#[test]
fn ddl_charset_collate_enum_on_update() {
    let sql = "CREATE TABLE t1 (a BINARY(4), b CHAR(4) CHARACTER SET koi8r)";
    let t = parse_ok(sql);
    let c = only_create_table(&t);
    assert!(c.cols[0].tp.binary);
    assert_eq!(c.cols[0].tp.flen, 4);
    assert_eq!(c.cols[1].tp.charset, "koi8r");
    assert_eq!(c.cols[1].tp.flen, 4);
    assert_roundtrip(sql);

    assert_roundtrip("CREATE TABLE t (a CHAR(5) CHARACTER SET latin1 COLLATE latin1_general_ci)");
    let t = parse_ok("CREATE TABLE t (a VARCHAR(1) COLLATE utf8mb4_0900_as_cs)");
    let c = only_create_table(&t);
    assert_eq!(c.cols[0].options.len(), 1);
    assert_eq!(c.cols[0].options[0].tp, ColumnOptionType::Collate);
    assert_eq!(c.cols[0].options[0].str_value, "utf8mb4_0900_as_cs");
    assert_roundtrip("CREATE TABLE t (a VARCHAR(1) COLLATE utf8mb4_0900_as_cs)");

    assert_roundtrip(
        "CREATE TABLE t (a ENUM('a', 'b') CHARACTER SET utf8mb3 NOT NULL DEFAULT 'a')",
    );
    let t = parse_ok("CREATE TABLE t (a ENUM('a', 'b') CHARACTER SET utf8mb3)");
    assert_eq!(only_create_table(&t).cols[0].tp.charset, "utf8mb3");

    let sql = "CREATE TABLE t1 (t TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP ON UPDATE CURRENT_TIMESTAMP, c CHAR(10) DEFAULT 'hello')";
    let t = parse_ok(sql);
    let c = only_create_table(&t);
    let on_update = c.cols[0]
        .options
        .iter()
        .find(|o| o.tp == ColumnOptionType::OnUpdate)
        .expect("ON UPDATE option");
    assert!(matches!(
        on_update.expr.as_ref(),
        Some(Expr::FuncCallExpr(f)) if f.fn_name == "CURRENT_TIMESTAMP"
    ));
    assert_eq!(only_create_table(&parse_ok("CREATE TABLE t (c CHAR(10) DEFAULT \"hello\")")).cols[0]
        .options[0]
        .expr
        .as_ref()
        .map(unparse_expr),
        Some("'hello'".to_string()));
    assert_roundtrip(sql);
    assert_eq!(
        assert_reparse_stable("CREATE TABLE t1 (t TIMESTAMP DEFAULT CURRENT_TIMESTAMP ON UPDATE CURRENT_TIMESTAMP)"),
        "CREATE TABLE t1 (t TIMESTAMP DEFAULT CURRENT_TIMESTAMP ON UPDATE CURRENT_TIMESTAMP)"
    );
}

fn unparse_expr(e: &Expr) -> String {
    let tree = ParseTree {
        stmts: vec![Statement::Select(Box::new(SelectStmt {
            fields: dendro_parse::dialect::my::ast::FieldList {
                fields: vec![dendro_parse::dialect::my::ast::SelectField {
                    expr: Some(e.clone()),
                    ..Default::default()
                }],
            },
            ..Default::default()
        }))],
    };
    unparse(&tree).trim_start_matches("SELECT ").to_string()
}

// ---------------------------------------------------------------------------
// 4. 超 i64 整数字面量
// ---------------------------------------------------------------------------

#[test]
fn big_integer_literals() {
    let sql = "SELECT 18446744073709551615";
    let t = parse_ok(sql);
    match field_expr(only_select(&t)) {
        Expr::ValueExpr(v) => {
            assert_eq!(v.value, Value::BigInt("18446744073709551615".into()));
            assert_eq!(v.offset, sql.find("1844").unwrap());
        }
        other => panic!("expected ValueExpr, got {other:?}"),
    }
    assert_roundtrip(sql);

    let sql = "SELECT -9223372036854775808";
    let t = parse_ok(sql);
    match field_expr(only_select(&t)) {
        Expr::UnaryOperationExpr(u) => {
            assert_eq!(u.offset, 7);
            assert!(matches!(
                u.v.as_ref(),
                Expr::ValueExpr(v) if v.value == Value::BigInt("9223372036854775808".into()) && v.offset == 8
            ));
        }
        other => panic!("expected UnaryOperationExpr, got {other:?}"),
    }
    assert_roundtrip(sql);

    let sql = "SET @a = 14632475938453979136";
    let t = parse_ok(sql);
    match only_stmt(&t) {
        Statement::Set(s) => {
            assert_eq!(s.offset, 0);
            assert_eq!(s.variables.len(), 1);
            assert_eq!(s.variables[0].name, "a");
            match &s.variables[0].value {
                Expr::ValueExpr(v) => {
                    assert_eq!(v.value, Value::BigInt("14632475938453979136".into()));
                    assert_eq!(v.offset, sql.find("146").unwrap());
                }
                other => panic!("expected ValueExpr, got {other:?}"),
            }
        }
        other => panic!("expected Set, got {other:?}"),
    }
    assert_roundtrip(sql);
    assert_roundtrip("SELECT 999999999999999999999999999999");
    assert_roundtrip(
        "INSERT INTO t1 VALUES (-9223372036854775808, 18446744073709551615)",
    );
}

// ---------------------------------------------------------------------------
// 5. CREATE/DROP DATABASE|SCHEMA 与 USER
// ---------------------------------------------------------------------------

#[test]
fn create_drop_database_schema_user() {
    let t = parse_ok("CREATE DATABASE db1");
    match only_stmt(&t) {
        Statement::CreateDatabase(d) => {
            assert_eq!(d.name, "db1");
            assert!(!d.if_not_exists);
            assert!(d.options.is_empty());
            assert_eq!(d.offset, 0);
        }
        other => panic!("expected CreateDatabase, got {other:?}"),
    }
    assert_roundtrip("CREATE DATABASE db1");
    assert_eq!(assert_reparse_stable("CREATE SCHEMA HU"), "CREATE DATABASE HU");
    assert_eq!(
        assert_reparse_stable("CREATE DATABASE IF NOT EXISTS d DEFAULT CHARACTER SET = utf8mb4 DEFAULT COLLATE = utf8mb4_bin"),
        "CREATE DATABASE IF NOT EXISTS d DEFAULT CHARACTER SET = utf8mb4 DEFAULT COLLATE = utf8mb4_bin"
    );

    let t = parse_ok("DROP DATABASE IF EXISTS db1");
    match only_stmt(&t) {
        Statement::DropDatabase(d) => {
            assert!(d.if_exists);
            assert_eq!(d.name, "db1");
            assert_eq!(d.offset, 0);
        }
        other => panic!("expected DropDatabase, got {other:?}"),
    }
    assert_roundtrip("DROP DATABASE IF EXISTS db1");
    assert_eq!(assert_reparse_stable("DROP SCHEMA HU"), "DROP DATABASE HU");

    let sql = "CREATE USER user20989@localhost";
    let t = parse_ok(sql);
    match only_stmt(&t) {
        Statement::CreateUser(u) => {
            assert!(!u.if_not_exists);
            assert_eq!(u.users.len(), 1);
            assert_eq!(u.users[0].user.username, "user20989");
            assert_eq!(u.users[0].user.hostname, "localhost");
            assert_eq!(u.offset, 0);
        }
        other => panic!("expected CreateUser, got {other:?}"),
    }
    assert_eq!(
        assert_reparse_stable(sql),
        "CREATE USER 'user20989'@'localhost'"
    );
    let t = parse_ok("DROP USER IF EXISTS 'user20989'@'localhost'");
    match only_stmt(&t) {
        Statement::DropUser(u) => {
            assert!(u.if_exists);
            assert_eq!(u.users[0].username, "user20989");
            assert_eq!(u.users[0].hostname, "localhost");
            assert_eq!(u.offset, 0);
        }
        other => panic!("expected DropUser, got {other:?}"),
    }
    assert_roundtrip("DROP USER IF EXISTS 'user20989'@'localhost'");
}

// ---------------------------------------------------------------------------
// 6. PROCEDURE / FUNCTION / TRIGGER
// ---------------------------------------------------------------------------

#[test]
fn routines_and_triggers() {
    let sql = "CREATE PROCEDURE p1() DELETE IGNORE FROM t1 WHERE i = 1";
    let t = parse_ok(sql);
    match only_stmt(&t) {
        Statement::CreateProcedure(p) => {
            assert_eq!(p.name.name, "p1");
            assert!(!p.if_not_exists);
            assert!(matches!(p.body.as_ref(), Statement::Delete(_)));
            assert_eq!(p.offset, 0);
        }
        other => panic!("expected CreateProcedure, got {other:?}"),
    }
    assert_roundtrip(sql);

    let sql = "CREATE PROCEDURE p1() SELECT 'foo', 'foo2' UNION SELECT 'bar', 'bar2'";
    let t = parse_ok(sql);
    assert!(matches!(
        only_stmt(&t),
        Statement::CreateProcedure(p) if matches!(p.body.as_ref(), Statement::SetOpr(_))
    ));
    assert_roundtrip(sql);

    let t = parse_ok("DROP PROCEDURE IF EXISTS p1");
    match only_stmt(&t) {
        Statement::DropProcedure(d) => {
            assert!(d.if_exists);
            assert_eq!(d.name.name, "p1");
            assert_eq!(d.offset, 0);
        }
        other => panic!("expected DropProcedure, got {other:?}"),
    }
    assert_roundtrip("DROP PROCEDURE IF EXISTS p1");

    let sql = "CREATE FUNCTION f1() RETURNS INTEGER RETURN 1";
    let t = parse_ok(sql);
    match only_stmt(&t) {
        Statement::CreateFunction(f) => {
            assert_eq!(f.name.name, "f1");
            assert_eq!(f.returns_type.tp, FieldTypeTp::Long);
            assert!(matches!(f.body, Expr::ValueExpr(_)));
            assert_eq!(f.offset, 0);
        }
        other => panic!("expected CreateFunction, got {other:?}"),
    }
    assert_eq!(
        assert_reparse_stable(sql),
        "CREATE FUNCTION f1() RETURNS INT RETURN 1"
    );
    assert_roundtrip("CREATE FUNCTION f1() RETURNS INT RETURN (SELECT 1 FROM not_exists)");
    assert_eq!(
        assert_reparse_stable("DROP FUNCTION IF EXISTS f1"),
        "DROP FUNCTION IF EXISTS f1"
    );

    let sql = "CREATE TRIGGER tr1 BEFORE DELETE ON t2 FOR EACH ROW INSERT INTO no_such_table VALUES (1)";
    let t = parse_ok(sql);
    match only_stmt(&t) {
        Statement::CreateTrigger(tr) => {
            assert_eq!(tr.name.name, "tr1");
            assert_eq!(tr.time, "BEFORE");
            assert_eq!(tr.event, "DELETE");
            assert_eq!(tr.table.name, "t2");
            assert!(matches!(tr.body.as_ref(), Statement::Insert(_)));
            assert_eq!(tr.offset, 0);
        }
        other => panic!("expected CreateTrigger, got {other:?}"),
    }
    assert_roundtrip(sql);
    assert_eq!(
        assert_reparse_stable("CREATE TRIGGER tr1 AFTER DELETE ON t2 FOR EACH ROW DELETE FROM t2 WHERE a = 1"),
        "CREATE TRIGGER tr1 AFTER DELETE ON t2 FOR EACH ROW DELETE FROM t2 WHERE a = 1"
    );

    // MySQL 26.10 regress syntax-error 片段（BEGIN 复合块拆分）保持拒绝。
    let _ = syntax_error_any("CREATE PROCEDURE p1() BEGIN DELETE FROM t1; END");
    let _ = syntax_error_any("CREATE FUNCTION f1() RETURNS INT BEGIN RETURN 1 END");
    let _ = syntax_error_any("CREATE TRIGGER tr1 AFTER DELETE ON t2 FOR EACH ROW BEGIN DELETE FROM t2; END");
}

// ---------------------------------------------------------------------------
// 7. SELECT 选项、INTO、括号集合运算、HAVING
// ---------------------------------------------------------------------------

#[test]
fn select_options_into_and_setop() {
    let t = parse_ok("SELECT SQL_SMALL_RESULT DISTINCT a FROM t");
    let s = only_select(&t);
    assert!(s.select_stmt_opts.sql_small_result);
    assert!(s.distinct);
    assert_roundtrip("SELECT SQL_SMALL_RESULT DISTINCT a FROM t");
    assert_roundtrip("SELECT SQL_BIG_RESULT DISTINCT a FROM t");
    assert_roundtrip("SELECT SQL_BUFFER_RESULT * FROM t");

    let t = parse_ok("SELECT SQL_CALC_FOUND_ROWS * FROM t1 UNION SELECT * FROM t2");
    match only_stmt(&t) {
        Statement::SetOpr(o) => {
            let first = match &o.select_list.selects[0] {
                dendro_parse::dialect::my::ast::SetOprItem::Select(s) => s,
                other => panic!("expected Select, got {other:?}"),
            };
            assert!(first.select_stmt_opts.calc_found_rows);
        }
        other => panic!("expected SetOpr, got {other:?}"),
    }
    assert_roundtrip("SELECT SQL_CALC_FOUND_ROWS * FROM t1 UNION SELECT * FROM t2");
    assert_roundtrip("(SELECT SQL_CALC_FOUND_ROWS * FROM t1 LIMIT 1) UNION SELECT * FROM t2");
    let sql = "SELECT SQL_CALC_FOUND_ROWS * FROM t1 UNION SELECT * FROM t2 LIMIT 2, 2";
    assert_eq!(assert_reparse_stable(sql), "SELECT SQL_CALC_FOUND_ROWS * FROM t1 UNION SELECT * FROM t2 LIMIT 2, 2");

    // 三层括号查询表达式（regress 样本）。
    let sql = "((SELECT SQL_CALC_FOUND_ROWS * FROM r ORDER BY a LIMIT 5) ORDER BY -a LIMIT 4) ORDER BY a LIMIT 3";
    let stable = assert_reparse_stable(sql);
    assert!(stable.contains("SQL_CALC_FOUND_ROWS") && stable.contains("ORDER BY"));

    // HAVING 后置（无 GROUP BY；`SELECT 1 WHERE TRUE HAVING ...`）。
    let t = parse_ok("SELECT 1 WHERE TRUE HAVING COUNT(*) = 1");
    let s = only_select(&t);
    assert!(s.having.is_some());
    assert_roundtrip("SELECT 1 WHERE TRUE HAVING COUNT(*) = 1");
    assert_roundtrip("SELECT 1 WHERE FALSE HAVING COUNT(*) = 0");

    // SELECT INTO：mid variable / OUTFILE / DUMPFILE。
    let sql = "SELECT a INTO @v FROM t1";
    let t = parse_ok(sql);
    let s = only_select(&t);
    let into = s.select_into.as_ref().expect("INTO");
    assert_eq!(into.tp, SelectIntoType::Variables);
    assert_eq!(into.offset, sql.find("INTO").unwrap());
    assert_eq!(into.vars.len(), 1);
    assert!(matches!(&into.vars[0], Expr::VariableExpr(v) if v.name == "v" && v.offset == sql.find("@v").unwrap()));
    assert!(!s.select_into_trailing);
    assert_roundtrip(sql);

    let sql = "SELECT a INTO OUTFILE 'x' FROM t1";
    let t = parse_ok(sql);
    let into = only_select(&t).select_into.as_ref().unwrap();
    assert_eq!(into.tp, SelectIntoType::Outfile);
    assert_eq!(into.file_name, "x");
    assert_eq!(into.offset, sql.find("INTO").unwrap());
    assert_roundtrip(sql);

    let sql = "SELECT a INTO DUMPFILE 'x' FROM t1";
    let t = parse_ok(sql);
    let into = only_select(&t).select_into.as_ref().unwrap();
    assert_eq!(into.tp, SelectIntoType::Dumpfile);
    assert_roundtrip(sql);

    // 尾部 INTO（FROM 之后）标记 trailing = true。
    let sql = "SELECT a FROM t1 INTO @v";
    let t = parse_ok(sql);
    let s = only_select(&t);
    assert!(s.select_into_trailing);
    assert_eq!(s.select_into.as_ref().unwrap().tp, SelectIntoType::Variables);
    assert_roundtrip(sql);

    // 裸标识符变量（`SELECT val INTO next_val FROM series`）。
    let t = parse_ok("SELECT val INTO next_var FROM series");
    let s = only_select(&t);
    assert!(matches!(
        s.select_into.as_ref().unwrap().vars.as_slice(),
        [Expr::ColumnNameExpr(c)] if c.name.name == "next_var"
    ));
    assert_roundtrip("SELECT val INTO next_var FROM series");

    // 派生表 / 子查询中的集合运算与 INTO。
    assert_roundtrip("SELECT a INTO @v FROM (SELECT a FROM t1 UNION SELECT a FROM t1) AS alias");
    assert_roundtrip("SELECT (SELECT a UNION SELECT a) INTO @v FROM t1");
    assert_roundtrip("SELECT a FROM t1 UNION SELECT a INTO @v FROM t1");
}

// ---------------------------------------------------------------------------
// 8. FOR UPDATE/SHARE 锁定子句
// ---------------------------------------------------------------------------

#[test]
fn select_lock_clause() {
    let sql = "SELECT a FROM t FOR UPDATE";
    let t = parse_ok(sql);
    let lock = only_select(&t).lock_info.as_ref().expect("lock");
    assert_eq!(lock.lock_type, SelectLockType::ForUpdate);
    assert_eq!(lock.offset, sql.find("FOR").unwrap());
    assert_roundtrip(sql);
    assert_roundtrip("SELECT a FROM t FOR SHARE");
    assert_roundtrip("SELECT a FROM t FOR UPDATE NOWAIT");
    assert_roundtrip("SELECT a FROM t FOR UPDATE WAIT 5");
    assert_roundtrip("SELECT a FROM t FOR SHARE SKIP LOCKED");

    let sql = "UPDATE t SET a = 1 WHERE EXISTS (SELECT b FROM g WHERE 1 NOT LIKE c FOR UPDATE)";
    let t = parse_ok(sql);
    match only_stmt(&t) {
        Statement::Update(u) => {
            assert!(matches!(u.where_clause, Some(Expr::ExistsSubqueryExpr(_))));
        }
        other => panic!("expected Update, got {other:?}"),
    }
    assert_roundtrip(sql);
    assert_eq!(
        assert_reparse_stable("UPDATE t SET a=1 WHERE EXISTS(SELECT b FROM g WHERE 1 NOT LIKE c FOR UPDATE)"),
        sql
    );
}

// ---------------------------------------------------------------------------
// 9. VALUES(col) / ON DUPLICATE / row alias
// ---------------------------------------------------------------------------

#[test]
fn values_expr_upsert_and_row_alias() {
    let sql = "INSERT INTO t VALUES (0, 0) ON DUPLICATE KEY UPDATE x = VALUES(x) + 1";
    let t = parse_ok(sql);
    match only_stmt(&t) {
        Statement::Insert(ins) => {
            let ondup = &ins.on_duplicate[0];
            assert!(matches!(
                ondup.expr,
                Expr::BinaryOperationExpr(_)
            ));
        }
        other => panic!("expected Insert, got {other:?}"),
    }
    assert_roundtrip(sql);
    assert_roundtrip("INSERT INTO t VALUES (1, VALUES(x))");
    assert_roundtrip("SELECT VALUES(x) FROM t");
    assert_roundtrip("INSERT INTO t1 (a) SELECT 0 ON DUPLICATE KEY UPDATE a = a + VALUES(a)");
    assert_roundtrip("INSERT INTO t VALUES (0, 0) ON DUPLICATE KEY UPDATE x = (SELECT VALUES(x) + 1 FROM t AS t1)");
    let sql = "SELECT VALUES(x) FROM t";
    match field_expr(only_select(&parse_ok(sql))) {
        Expr::ValuesExpr(v) => {
            assert_eq!(v.column.name.name, "x");
            assert_eq!(v.offset, 7);
        }
        other => panic!("expected ValuesExpr, got {other:?}"),
    }

    let sql = "INSERT INTO t1 VALUES () AS f2 ON DUPLICATE KEY UPDATE f1 = 1";
    let t = parse_ok(sql);
    match only_stmt(&t) {
        Statement::Insert(ins) => {
            assert_eq!(ins.row_alias, "f2");
            assert_eq!(ins.lists, vec![Vec::new()]);
            assert_eq!(ins.offset, 0);
        }
        other => panic!("expected Insert, got {other:?}"),
    }
    assert_roundtrip(sql);
    let sql = "INSERT INTO v1 VALUES () AS f2 ON DUPLICATE KEY UPDATE f1 = 1";
    assert_roundtrip(sql);
}

// ---------------------------------------------------------------------------
// 10. @var := 表达式赋值与事务隔离级别
// ---------------------------------------------------------------------------

#[test]
fn variable_assignment_expressions() {
    let sql = "SET @a = st_aswkb(st_astext(@b := log10(0.0)))";
    let t = parse_ok(sql);
    match only_stmt(&t) {
        Statement::Set(s) => {
            assert_eq!(s.variables[0].name, "a");
            match &s.variables[0].value {
                Expr::FuncCallExpr(f) => {
                    let inner = match f.args.first() {
                        Some(Expr::FuncCallExpr(g)) => g,
                        other => panic!("expected nested call, got {other:?}"),
                    };
                    match &inner.args[0] {
                        Expr::VariableExpr(v) => {
                            assert_eq!(v.name, "b");
                            assert!(v.value.is_some());
                            assert_eq!(v.offset, sql.find("@b").unwrap());
                        }
                        other => panic!("expected VariableExpr, got {other:?}"),
                    }
                }
                other => panic!("expected FuncCallExpr, got {other:?}"),
            }
        }
        other => panic!("expected Set, got {other:?}"),
    }
    assert_roundtrip(sql);

    assert_roundtrip("UPDATE t SET b = (@tmp := @tmp + 1) ORDER BY a");
    assert_roundtrip("DELETE FROM t WHERE (@a := f1) ORDER BY f1 LIMIT 1");
    assert_eq!(
        assert_reparse_stable("INSERT INTO t1 (a) SELECT @newA := 1 + a FROM t1 WHERE a <= 0.1"),
        "INSERT INTO t1 (a) SELECT @newA := 1 + a FROM t1 WHERE a <= 0.1"
    );
    assert_eq!(
        assert_reparse_stable("SELECT DISTINCT @v5:= fruit_id, @v6:= fruit_name INTO @v7, @v8 FROM t1 WHERE fruit_name = 'APPLE'"),
        "SELECT DISTINCT @v5 := fruit_id, @v6 := fruit_name INTO @v7, @v8 FROM t1 WHERE fruit_name = 'APPLE'"
    );
    assert_roundtrip("SELECT @a := 1 UNION SELECT @a := @a + 1");
    assert_roundtrip("INSERT INTO t2 SELECT @v := A.a + 10 * B.a, @v FROM t1 AS A, t1 AS B");
}

#[test]
fn set_transaction_isolation() {
    for (sql, level) in [
        (
            "SET SESSION TRANSACTION ISOLATION LEVEL READ COMMITTED",
            "READ-COMMITTED",
        ),
        (
            "SET SESSION TRANSACTION ISOLATION LEVEL SERIALIZABLE",
            "SERIALIZABLE",
        ),
        (
            "SET SESSION TRANSACTION ISOLATION LEVEL REPEATABLE READ",
            "REPEATABLE-READ",
        ),
    ] {
        let t = parse_ok(sql);
        match only_stmt(&t) {
            Statement::Set(s) => {
                assert_eq!(s.variables.len(), 1);
                assert_eq!(s.variables[0].name, "tx_isolation");
                assert!(s.variables[0].is_system);
                assert_eq!(
                    s.variables[0].value,
                    Expr::ValueExpr(dendro_parse::dialect::my::ast::ValueExpr {
                        value: Value::Str(level.into()),
                        offset: sql.find("LEVEL").unwrap() + 6
                    })
                );
            }
            other => panic!("expected Set for {sql:?}, got {other:?}"),
        }
        assert_eq!(
            assert_reparse_stable(sql),
            format!("SET tx_isolation = '{level}'")
        );
    }
    assert_eq!(
        assert_reparse_stable("SET TRANSACTION ISOLATION LEVEL READ COMMITTED"),
        "SET tx_isolation_one_shot = 'READ-COMMITTED'"
    );
    assert_eq!(
        assert_reparse_stable("SET GLOBAL TRANSACTION ISOLATION LEVEL SERIALIZABLE"),
        "SET GLOBAL tx_isolation = 'SERIALIZABLE'"
    );
    assert_eq!(
        assert_reparse_stable("SET SESSION TRANSACTION READ ONLY"),
        "SET tx_read_only = '1'"
    );
    assert_eq!(
        assert_reparse_stable("SET SESSION TRANSACTION READ WRITE"),
        "SET tx_read_only = '0'"
    );
}

// ---------------------------------------------------------------------------
// 11. 关键字函数 / DEFAULT(col)
// ---------------------------------------------------------------------------

#[test]
fn keyword_functions_and_default_expr() {
    assert_roundtrip("SELECT HOUR(NOW()), MINUTE(NOW()), SECOND(NOW())");
    assert_roundtrip("SELECT DATE('2020-01-01'), ISNULL(NULL), IF(TRUE, NULL, 1)");
    assert_roundtrip("SELECT HOUR(CAST('2007-07-19' AS DATE))");
    assert_roundtrip("SELECT INTERVAL(1, 2)");
    assert_roundtrip("SELECT INTERVAL(f1, f2) <= 5 FROM t");

    let sql = "SELECT DEFAULT(a) FROM t";
    let t = parse_ok(sql);
    match field_expr(only_select(&t)) {
        Expr::DefaultExpr(d) => {
            assert_eq!(d.name.as_ref().map(|c| c.name.as_str()), Some("a"));
            assert_eq!(d.offset, 7);
        }
        other => panic!("expected DefaultExpr, got {other:?}"),
    }
    assert_roundtrip(sql);

    let t = parse_ok("SELECT DATE('2020-01-01')");
    match field_expr(only_select(&t)) {
        Expr::FuncCallExpr(f) => {
            assert_eq!(f.tp, dendro_parse::dialect::my::ast::FuncCallExprType::Keyword);
            assert_eq!(f.fn_name, "DATE");
        }
        other => panic!("expected FuncCallExpr, got {other:?}"),
    }
}

// ---------------------------------------------------------------------------
// 12. ALTER KEYS / TEMPORARY / INDEX HINTS
// ---------------------------------------------------------------------------

#[test]
fn alter_keys_temporary_table_index_hints() {
    for (sql, tp) in [
        ("ALTER TABLE t1 DISABLE KEYS", AlterTableType::DisableKeys),
        ("ALTER TABLE t1 ENABLE KEYS", AlterTableType::EnableKeys),
    ] {
        let t = parse_ok(sql);
        match only_stmt(&t) {
            Statement::AlterTable(a) => {
                assert_eq!(a.specs.len(), 1);
                assert_eq!(a.specs[0].tp, tp);
                assert_eq!(a.specs[0].offset, 15);
            }
            other => panic!("expected AlterTable, got {other:?}"),
        }
        assert_roundtrip(sql);
    }

    let t = parse_ok("CREATE TEMPORARY TABLE t1 (i INT)");
    let c = only_create_table(&t);
    assert_eq!(c.temporary, TemporaryKeyword::Local);
    assert_eq!(c.offset, 0);
    assert_roundtrip("CREATE TEMPORARY TABLE t1 (i INT)");
    assert_eq!(
        assert_reparse_stable("CREATE TEMPORARY TABLE t2 AS SELECT * FROM t1"),
        "CREATE TEMPORARY TABLE t2 SELECT * FROM t1"
    );
    assert!(only_create_table(&parse_ok("CREATE TEMPORARY TABLE t2 AS SELECT * FROM t1"))
        .select
        .is_some());
    assert_roundtrip("DROP TEMPORARY TABLE t1");
    assert_eq!(
        only_stmt(&parse_ok("DROP TEMPORARY TABLE t1")),
        &Statement::DropTable(Box::new(dendro_parse::dialect::my::ast::DropTableStmt {
            temporary: TemporaryKeyword::Local,
            if_exists: false,
            tables: vec![dendro_parse::dialect::my::ast::TableName {
                schema: String::new(),
                name: "t1".into(),
                partition_names: Vec::new(),
                index_hints: Vec::new(),
            }],
            is_view: false,
            offset: 0,
        }))
    );

    let sql = "SELECT * FROM t1 FORCE INDEX (t1)";
    let t = parse_ok(sql);
    let s = only_select(&t);
    let join = &s.from.as_ref().unwrap().table_refs;
    match join.left.as_deref() {
        Some(dendro_parse::dialect::my::ast::ResultSetNode::TableSource(ts)) => {
            let tn = ts.table_name().unwrap();
            assert_eq!(tn.index_hints.len(), 1);
            let h = &tn.index_hints[0];
            assert_eq!(h.hint_type, IndexHintType::Force);
            assert_eq!(h.hint_scope, IndexHintScope::Scan);
            assert_eq!(h.index_names, vec!["t1"]);
            assert_eq!(h.offset, sql.find("FORCE").unwrap());
        }
        other => panic!("expected TableSource, got {other:?}"),
    }
    assert_roundtrip(sql);

    let stable = assert_reparse_stable(
        "SELECT * FROM t1 a, t2 b IGNORE INDEX (primary) WHERE a.x = b.x",
    );
    assert_eq!(
        stable,
        "SELECT * FROM t1 AS a, t2 AS b IGNORE INDEX (PRIMARY) WHERE a.x = b.x"
    );
    let stable = assert_reparse_stable("SELECT * FROM t USE INDEX FOR JOIN (i)");
    assert_eq!(stable, "SELECT * FROM t USE INDEX FOR JOIN (i)");
    let t = parse_ok("SELECT * FROM t USE INDEX FOR JOIN (i)");
    let join = &only_select(&t).from.as_ref().unwrap().table_refs;
    match join.left.as_deref() {
        Some(dendro_parse::dialect::my::ast::ResultSetNode::TableSource(ts)) => {
            let h = &ts.table_name().unwrap().index_hints[0];
            assert_eq!(h.hint_type, IndexHintType::Use);
            assert_eq!(h.hint_scope, IndexHintScope::Join);
        }
        other => panic!("expected TableSource, got {other:?}"),
    }
}

// ---------------------------------------------------------------------------
// 13. FULLTEXT / 空间列 / MERGE UNION / INVISIBLE 生成列
// ---------------------------------------------------------------------------

#[test]
fn fulltext_geometry_union_option_invisible_generated() {
    assert_roundtrip("CREATE TABLE t (a TEXT, FULLTEXT (a))");
    let t = parse_ok("CREATE TABLE t (a TEXT, FULLTEXT (a))");
    let c = only_create_table(&t);
    assert_eq!(c.constraints.len(), 1);
    assert_eq!(c.constraints[0].tp, IndexDefType::Fulltext);
    assert_eq!(c.constraints[0].name, "");
    assert_eq!(c.constraints[0].keys.len(), 1);

    let sql = "CREATE TABLE t1 (a VARCHAR(10), FULLTEXT KEY a (a))";
    let t = parse_ok(sql);
    let ft: &IndexDef = &only_create_table(&t).constraints[0];
    assert_eq!(ft.tp, IndexDefType::Fulltext);
    assert_eq!(ft.name, "a");
    assert_roundtrip(sql);

    let sql = "CREATE TABLE t1 (g GEOMETRY, p POINT, l LINESTRING, py POLYGON, mpt MULTIPOINT, mls MULTILINESTRING, mpy MULTIPOLYGON, gc GEOMETRYCOLLECTION)";
    let t = parse_ok(sql);
    let c = only_create_table(&t);
    assert_eq!(
        c.cols.iter().map(|c| c.tp.tp).collect::<Vec<_>>(),
        vec![
            FieldTypeTp::Geometry,
            FieldTypeTp::Point,
            FieldTypeTp::LineString,
            FieldTypeTp::Polygon,
            FieldTypeTp::MultiPoint,
            FieldTypeTp::MultiLineString,
            FieldTypeTp::MultiPolygon,
            FieldTypeTp::GeometryCollection,
        ]
    );
    assert_roundtrip(sql);

    let stable = assert_reparse_stable(
        "CREATE TABLE mm1 (a CHAR(9), b INT) ENGINE=MERGE UNION=(t1,t2)",
    );
    assert_eq!(
        stable,
        "CREATE TABLE mm1 (a CHAR(9), b INT) ENGINE = 'MERGE' UNION = (t1, t2)"
    );
    let t = parse_ok("CREATE TABLE mm1 (a CHAR(9), b INT) ENGINE=MERGE UNION=(t1,t2)");
    let c = only_create_table(&t);
    let opt = c
        .options
        .iter()
        .find(|o| o.tp == dendro_parse::dialect::my::ast::TableOptionType::Union)
        .expect("UNION option");
    assert_eq!(
        opt.table_names.iter().map(|t| t.name.as_str()).collect::<Vec<_>>(),
        vec!["t1", "t2"]
    );

    let stable = assert_reparse_stable(
        "CREATE TABLE t1 (f1 INTEGER, b INTEGER AS ((1)) INVISIBLE, KEY k1(b))",
    );
    assert_eq!(
        stable,
        "CREATE TABLE t1 (f1 INT, b INT GENERATED ALWAYS AS ((1)) VIRTUAL INVISIBLE, KEY k1 (b))"
    );
    let t = parse_ok("CREATE TABLE t1 (f1 INTEGER, b INTEGER AS ((1)) INVISIBLE, KEY k1(b))");
    let c = only_create_table(&t);
    assert!(c.cols[1]
        .options
        .iter()
        .any(|o| o.tp == ColumnOptionType::Invisible));
    assert!(c.cols[1]
        .options
        .iter()
        .any(|o| o.tp == ColumnOptionType::Generated));
}

// ---------------------------------------------------------------------------
// 14. 括号 CTAS / 派生表列别名
// ---------------------------------------------------------------------------

#[test]
fn ctas_parenthesized_and_derived_alias_columns() {
    let sql = "CREATE TABLE t4 (SELECT a FROM t1) UNION (SELECT a FROM t2) LIMIT 2";
    let t = parse_ok(sql);
    let c = only_create_table(&t);
    assert!(matches!(c.select.as_deref(), Some(dendro_parse::dialect::my::ast::ResultSetNode::SetOpr(_))));
    let stable = assert_reparse_stable(sql);
    assert_eq!(
        stable,
        "CREATE TABLE t4 AS (SELECT a FROM t1) UNION (SELECT a FROM t2) LIMIT 2"
    );

    let sql = "CREATE TABLE t1 AS (SELECT a FROM t1) UNION (SELECT a FROM t2) UNION (SELECT a FROM t3)";
    let stable = assert_reparse_stable(sql);
    assert_eq!(stable, sql);

    let sql = "SELECT CAST(y AS SIGNED) FROM (SELECT CAST(1.9 AS DOUBLE)) AS der(y)";
    let t = parse_ok(sql);
    let s = only_select(&t);
    let join = &s.from.as_ref().unwrap().table_refs;
    match join.left.as_deref() {
        Some(dendro_parse::dialect::my::ast::ResultSetNode::TableSource(ts)) => {
            assert_eq!(ts.as_name, "der");
            assert_eq!(ts.as_col_names, vec!["y"]);
        }
        other => panic!("expected TableSource, got {other:?}"),
    }
    assert_roundtrip(sql);
    let stable = assert_reparse_stable(
        "SELECT CAST(y AS SIGNED) FROM (SELECT CAST(1.9 AS DOUBLE)) der(y)",
    );
    assert_eq!(stable, sql);
}

// ---------------------------------------------------------------------------
// 15. LIKE ESCAPE 表达式 / 时间默认值 / 表选项边界
// ---------------------------------------------------------------------------

#[test]
fn like_escape_expression_and_datetime_defaults() {
    let sql = "SELECT * FROM v0 WHERE v1 LIKE v1 ESCAPE CONVERT(TRUE, DATETIME(100))";
    let t = parse_ok(sql);
    let s = only_select(&t);
    let cond = s.where_clause.as_ref().expect("WHERE");
    match cond {
        Expr::PatternLikeOrIlikeExpr(l) => {
            assert!(l.escape_expr.is_some());
            assert!(matches!(
                l.escape_expr.as_deref(),
                Some(Expr::FuncCastExpr(_))
            ));
        }
        other => panic!("expected PatternLikeOrIlikeExpr, got {other:?}"),
    }
    assert_roundtrip(sql);
    assert_roundtrip("SELECT a NOT LIKE 'x%' ESCAPE '!'");

    let sql = "CREATE TABLE t (c CHAR(10) DEFAULT \"hello\")";
    assert_eq!(
        assert_reparse_stable(sql),
        "CREATE TABLE t (c CHAR(10) DEFAULT 'hello')"
    );
    assert_roundtrip("CREATE TABLE t (c TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP ON UPDATE CURRENT_TIMESTAMP)");
}

// ---------------------------------------------------------------------------
// 16. 关键字冲突 / MySQL 26.10 拒绝面
// ---------------------------------------------------------------------------

#[test]
fn keyword_and_introducer_conflicts_and_rejections() {
    // MySQL 26.10 保留字：裸写为列名是语法错误；非保留字仍可裸写。
    for (sql, word) in [
        ("SELECT return FROM t", "return"),
        ("SELECT before FROM t", "before"),
        ("SELECT each FROM t", "each"),
        ("SELECT fulltext FROM t", "fulltext"),
    ] {
        let start = sql.find(word).unwrap();
        let _ = syntax_error_span(sql, start, start + word.len());
    }
    for sql in [
        "SELECT returns FROM t",
        "SELECT geometry FROM t",
        "SELECT point FROM t",
        "SELECT isolation FROM t",
        "SELECT level FROM t",
        "SELECT committed FROM t",
    ] {
        assert!(matches!(parse(sql), Ok(_)), "expected OK for {sql:?}");
    }

    // 反引号形式的保留字/新词法化关键字仍可作标识符，canonical 保持反引号。
    assert_roundtrip("SELECT `return`, `before`, `each`, `fulltext` FROM t");

    // introducer 不是保留字前缀：未知 `_foo` 仍是普通标识符。
    assert!(parse("SELECT _foo FROM t").is_ok());
    assert!(parse("SELECT _latin1 FROM t").is_ok());

    // 硬边界：非尾集合操作数不得携带 ORDER BY/LIMIT，尾部 INTO 同理。
    for (sql, end) in [
        (
            "SELECT SQL_CALC_FOUND_ROWS * FROM t1 LIMIT 1 UNION SELECT * FROM t2",
            50,
        ),
        ("SELECT a FROM t1 ORDER BY a UNION SELECT a FROM t2", 33),
        ("SELECT a FROM t1 INTO OUTFILE 'x' UNION SELECT a FROM t2", 39),
        ("SELECT a FROM t1 INTO @v UNION SELECT a FROM t2", 24),
    ] {
        let _ = syntax_error_span(sql, 0, end);
    }

    // 其他既有边界保持拒绝。
    let _ = syntax_error_span("SELECT CAST(a AS FLOAT(10, 2))", 25, 26);
    assert!(matches!(
        parse("SELECT CAST(a AS VECTOR(3))"),
        Err(ParseError::Unsupported { .. })
    ));
    let _ = syntax_error_span("DROP TABLE", 5, 10);
}

#[test]
fn unordered_ast_guard() {
    // 占位：确保 imports 中未使用类型在扩展测试时可编译（不参与语义）。
    let _ = (SelectStmtKind::Select, SetOprType::Union, AlterTableSpec::default());
}
