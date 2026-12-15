//! MySQL 片 39 golden：regress 缺口中的诊断/元语句族（`EXPLAIN` /
//! `DESCRIBE` / `DESC` / `SHOW`）转正。
//!
//! 覆盖：高频正例与全部 419 条 regress 诊断行（解析 + canonical unparse
//! 往返稳定）、`ExplainStmt`/`ExplainForStmt`/`ShowStmt` AST 形状与字节
//! offset、`FORMAT=<fmt>` / `ANALYZE` / `FOR CONNECTION`、`DESCRIBE`/`DESC
//! tbl [col]`、`SHOW` 目标族与 `[FROM|IN db] [LIKE|WHERE]` 过滤、MySQL 26.10
//! 拒绝面（`FORMAT=ROW`、`SHOW MASTER/SLAVE STATUS`、不完整语句等）的精确
//! span；另含两处同族小项（`SELECT STRAIGHT_JOIN` 选项与
//! `MATCH … AGAINST` 全文谓词，均直接来自 EXPLAIN regress 行）。
//!
//! 账本：`docs/ACTION-TRANSLATION-MYSQL.md` §3.21。

use dendro_parse::dialect::my::ast::{
    Expr, FulltextSearchModifier, ParseTree, ShowStmtType, Statement, Value,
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

/// canonical 输入：unparse 逐字节重建 + 再解析 AST（含 offset）同构。
fn assert_roundtrip(canonical: &str) {
    let a = parse_ok(canonical);
    let text = unparse(&a);
    assert_eq!(text, canonical, "canonical unparse mismatch");
    assert!(!text.contains("/* unsupported"), "unexpected marker: {text}");
    let b = parse_ok(&text);
    assert_eq!(a, b, "AST changed across parse->unparse->parse for {canonical:?}");
    assert_eq!(unparse(&b), text, "unparse is not idempotent for {canonical:?}");
}

/// 非 canonical 输入：规范化后是稳定不动点（返回 canonical 文本）。
fn assert_reparse_stable(sql: &str) -> String {
    let a = parse_ok(sql);
    let text = unparse(&a);
    assert!(!text.contains("/* unsupported"), "unexpected marker: {text}");
    let b = parse_ok(&text);
    assert_eq!(unparse(&b), text, "unparse is not a fixed point for {sql:?}");
    assert_eq!(b, parse_ok(&text), "canonical AST unstable for {sql:?}");
    text
}

fn syntax_error(sql: &str, start: usize, end: usize) -> ParseError {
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

fn unsupported(sql: &str, production: &str, start: usize, end: usize) {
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

// ---------------------------------------------------------------------------
// EXPLAIN / DESCRIBE / DESC AST 形状与偏移
// ---------------------------------------------------------------------------

#[test]
fn explain_statement_shapes_and_offsets() {
    let t = parse_ok("EXPLAIN SELECT 1");
    match only_stmt(&t) {
        Statement::Explain(e) => {
            assert_eq!(e.format, "row");
            assert!(!e.analyze);
            assert_eq!(e.offset, 0, "EXPLAIN keyword start");
            match e.stmt.as_ref() {
                Statement::Select(s) => {
                    assert_eq!(s.fields.fields.len(), 1);
                    assert_eq!(s.fields.fields[0].offset, 15);
                    assert!(matches!(
                        s.fields.fields[0].expr.as_ref(),
                        Some(Expr::ValueExpr(v)) if v.value == Value::Int(1) && v.offset == 15
                    ));
                }
                other => panic!("expected SELECT, got {other:?}"),
            }
        }
        other => panic!("expected Explain, got {other:?}"),
    }
    assert_roundtrip("EXPLAIN SELECT 1");

    // FORMAT=TREE 占位后 SELECT 字段偏移 27。
    let t = parse_ok("EXPLAIN FORMAT=TREE SELECT 1");
    match only_stmt(&t) {
        Statement::Explain(e) => {
            assert_eq!(e.format, "TREE");
            assert!(!e.analyze);
            match e.stmt.as_ref() {
                Statement::Select(s) => assert_eq!(s.fields.fields[0].offset, 27),
                other => panic!("expected SELECT, got {other:?}"),
            }
        }
        other => panic!("expected Explain, got {other:?}"),
    }
    assert_roundtrip("EXPLAIN FORMAT=TREE SELECT 1");

    // ANALYZE 默认格式 row，字段偏移 23。
    let t = parse_ok("EXPLAIN ANALYZE SELECT 1");
    match only_stmt(&t) {
        Statement::Explain(e) => {
            assert_eq!(e.format, "row");
            assert!(e.analyze);
            match e.stmt.as_ref() {
                Statement::Select(s) => assert_eq!(s.fields.fields[0].offset, 23),
                other => panic!("expected SELECT, got {other:?}"),
            }
        }
        other => panic!("expected Explain, got {other:?}"),
    }
    assert_roundtrip("EXPLAIN ANALYZE SELECT 1");

    // DESCRIBE/DESC/EXPLAIN tbl [col] 按上游动作包成 Explain(ShowColumns)。
    for (sql, canonical, table, col) in [
        ("DESCRIBE tbl", "EXPLAIN tbl", ("", "tbl"), None),
        ("DESCRIBE tbl col", "EXPLAIN tbl col", ("", "tbl"), Some("col")),
        ("DESC tbl", "EXPLAIN tbl", ("", "tbl"), None),
        ("DESC tbl col", "EXPLAIN tbl col", ("", "tbl"), Some("col")),
        ("EXPLAIN db.tbl col", "EXPLAIN db.tbl col", ("db", "tbl"), Some("col")),
    ] {
        let t = parse_ok(sql);
        match only_stmt(&t) {
            Statement::Explain(e) => {
                assert_eq!(e.format, "", "upstream leaves Format empty for table form");
                assert!(!e.analyze);
                assert_eq!(e.offset, 0);
                match e.stmt.as_ref() {
                    Statement::Show(s) => {
                        assert_eq!(s.tp, ShowStmtType::ShowColumns);
                        let tn = s.table.as_ref().expect("table");
                        assert_eq!((tn.schema.as_str(), tn.name.as_str()), table);
                        assert_eq!(s.column.as_ref().map(|c| c.name.as_str()), col);
                        assert_eq!(s.offset, 0);
                    }
                    other => panic!("expected inner ShowColumns, got {other:?}"),
                }
            }
            other => panic!("expected Explain, got {other:?}"),
        }
        assert_eq!(assert_reparse_stable(sql), canonical);
        assert_roundtrip(canonical);
    }

    // 可解释语句族：UPDATE/DELETE/INSERT/REPLACE/集合运算 + STRAIGHT_JOIN。
    for (sql, canonical) in [
        ("EXPLAIN UPDATE t SET a = 1", "EXPLAIN UPDATE t SET a = 1"),
        ("EXPLAIN DELETE FROM t", "EXPLAIN DELETE FROM t"),
        ("EXPLAIN INSERT INTO t VALUES (1)", "EXPLAIN INSERT INTO t VALUES (1)"),
        ("EXPLAIN REPLACE INTO t VALUES (1)", "EXPLAIN REPLACE INTO t VALUES (1)"),
        (
            "EXPLAIN (SELECT 1) UNION (SELECT 2)",
            "EXPLAIN (SELECT 1) UNION (SELECT 2)",
        ),
        (
            "EXPLAIN SELECT STRAIGHT_JOIN a FROM t",
            "EXPLAIN SELECT STRAIGHT_JOIN a FROM t",
        ),
    ] {
        let t = parse_ok(sql);
        match only_stmt(&t) {
            Statement::Explain(e) => {
                assert_eq!(e.format, "row");
                assert!(e.stmt.is_explainable_mysql(), "{sql}");
            }
            other => panic!("expected Explain, got {other:?}"),
        }
        assert_roundtrip(canonical);
    }

    // 内层 SELECT 的 STRAIGHT_JOIN 选项落 SelectStmtOpts。
    let t = parse_ok("EXPLAIN SELECT STRAIGHT_JOIN a FROM t");
    match only_stmt(&t) {
        Statement::Explain(e) => match e.stmt.as_ref() {
            Statement::Select(s) => {
                assert!(s.select_stmt_opts.straight_join);
                assert!(!s.distinct);
            }
            other => panic!("expected SELECT, got {other:?}"),
        },
        other => panic!("expected Explain, got {other:?}"),
    }
}

#[test]
fn explain_formats_analyze_and_connection() {
    // 规范格式 + 显式字符串形态。
    for (sql, fmt, analyze) in [
        ("EXPLAIN FORMAT=TREE SELECT 1", "TREE", false),
        ("EXPLAIN FORMAT=JSON SELECT 1", "JSON", false),
        ("EXPLAIN FORMAT=TRADITIONAL SELECT 1", "TRADITIONAL", false),
        ("EXPLAIN FORMAT='ROW' SELECT 1", "ROW", false),
        ("EXPLAIN ANALYZE FORMAT=TREE SELECT 1", "TREE", true),
    ] {
        let t = parse_ok(sql);
        match only_stmt(&t) {
            Statement::Explain(e) => {
                assert_eq!(e.format, fmt, "{sql}");
                assert_eq!(e.analyze, analyze, "{sql}");
            }
            other => panic!("expected Explain, got {other:?}"),
        }
        assert_roundtrip(sql);
    }

    // 非 canonical 的格式拼写归一为大写裸标识符（ROW 保留字回退字符串）。
    assert_eq!(
        assert_reparse_stable("EXPLAIN FORMAT='tree' SELECT 1"),
        "EXPLAIN FORMAT=TREE SELECT 1"
    );
    assert_eq!(
        assert_reparse_stable("EXPLAIN FORMAT=tree SELECT 1"),
        "EXPLAIN FORMAT=TREE SELECT 1"
    );
    assert_eq!(
        assert_reparse_stable("EXPLAIN ANALYZE FORMAT='tree' SELECT 1"),
        "EXPLAIN ANALYZE FORMAT=TREE SELECT 1"
    );
    assert_eq!(
        assert_reparse_stable("EXPLAIN FORMAT=foo SELECT 1"),
        "EXPLAIN FORMAT=FOO SELECT 1"
    );
    assert_eq!(
        assert_reparse_stable("DESCRIBE SELECT 1"),
        "EXPLAIN SELECT 1"
    );
    assert_eq!(
        assert_reparse_stable("DESC SELECT 1"),
        "EXPLAIN SELECT 1"
    );

    // FOR CONNECTION 形态。
    let t = parse_ok("EXPLAIN FOR CONNECTION 42");
    match only_stmt(&t) {
        Statement::ExplainFor(e) => {
            assert_eq!(e.format, "row");
            assert_eq!(e.connection_id, 42);
            assert_eq!(e.offset, 0);
        }
        other => panic!("expected ExplainFor, got {other:?}"),
    }
    assert_roundtrip("EXPLAIN FOR CONNECTION 42");

    let t = parse_ok("EXPLAIN FORMAT=JSON FOR CONNECTION 7");
    match only_stmt(&t) {
        Statement::ExplainFor(e) => {
            assert_eq!(e.format, "JSON");
            assert_eq!(e.connection_id, 7);
        }
        other => panic!("expected ExplainFor, got {other:?}"),
    }
    assert_roundtrip("EXPLAIN FORMAT=JSON FOR CONNECTION 7");
    assert_eq!(
        assert_reparse_stable("explain format=tree for connection 7"),
        "EXPLAIN FORMAT=TREE FOR CONNECTION 7"
    );
}

// ---------------------------------------------------------------------------
// SHOW 目标族 / 过滤 / AST 形状
// ---------------------------------------------------------------------------

#[test]
fn show_target_shapes_and_offsets() {
    let t = parse_ok("SHOW TABLES");
    match only_stmt(&t) {
        Statement::Show(s) => {
            assert_eq!(s.tp, ShowStmtType::ShowTables);
            assert!(!s.full);
            assert_eq!(s.offset, 0);
        }
        other => panic!("expected Show, got {other:?}"),
    }
    assert_roundtrip("SHOW TABLES");

    let sql = "SHOW FULL TABLES FROM db LIKE 'a%'";
    let t = parse_ok(sql);
    match only_stmt(&t) {
        Statement::Show(s) => {
            assert_eq!(s.tp, ShowStmtType::ShowTables);
            assert!(s.full);
            assert_eq!(s.db_name, "db");
            let p = s.pattern.as_ref().expect("pattern");
            assert!(matches!(p.expr.as_ref(), Expr::Empty));
            assert!(p.is_like && !p.not);
            assert_eq!(p.escape, b'\\');
            assert_eq!(p.offset, sql.find("LIKE").unwrap());
            match p.pattern.as_ref() {
                Expr::ValueExpr(v) => {
                    assert_eq!(v.value, Value::Str("a%".to_string()));
                    assert_eq!(v.offset, sql.find("'a%'").unwrap());
                }
                other => panic!("expected string pattern, got {other:?}"),
            }
        }
        other => panic!("expected Show, got {other:?}"),
    }
    assert_roundtrip(sql);

    let sql = "SHOW COLUMNS FROM t FROM db WHERE Field = 'a'";
    let t = parse_ok(sql);
    match only_stmt(&t) {
        Statement::Show(s) => {
            assert_eq!(s.tp, ShowStmtType::ShowColumns);
            assert!(!s.full && !s.extended);
            assert_eq!(s.db_name, "db");
            assert_eq!(s.table.as_ref().unwrap().name, "t");
            assert_eq!(s.table.as_ref().unwrap().schema, "");
            match s.where_clause.as_ref() {
                Some(Expr::BinaryOperationExpr(b)) => match b.l.as_ref() {
                    Expr::ColumnNameExpr(c) => {
                        assert_eq!(c.name.name, "Field");
                        assert_eq!(c.offset, sql.find("Field").unwrap());
                    }
                    other => panic!("expected column lhs, got {other:?}"),
                },
                other => panic!("expected WHERE binary expr, got {other:?}"),
            }
        }
        other => panic!("expected Show, got {other:?}"),
    }
    assert_roundtrip(sql);

    // FULL/EXTENDED/索引/数据库/schema 目标。
    for (sql, tp, full, extended, db, table) in [
        ("SHOW COLUMNS FROM t", ShowStmtType::ShowColumns, false, false, "", Some(("", "t"))),
        (
            "SHOW FULL COLUMNS FROM t FROM db",
            ShowStmtType::ShowColumns,
            true,
            false,
            "db",
            Some(("", "t")),
        ),
        (
            "SHOW EXTENDED FULL COLUMNS FROM t",
            ShowStmtType::ShowColumns,
            true,
            true,
            "",
            Some(("", "t")),
        ),
        (
            "SHOW INDEX FROM db.t",
            ShowStmtType::ShowIndex,
            false,
            false,
            "",
            Some(("db", "t")),
        ),
        ("SHOW DATABASES", ShowStmtType::ShowDatabases, false, false, "", None),
        ("SHOW CHARSET", ShowStmtType::ShowCharset, false, false, "", None),
        ("SHOW ENGINES", ShowStmtType::ShowEngines, false, false, "", None),
        ("SHOW COLLATION", ShowStmtType::ShowCollation, false, false, "", None),
        ("SHOW PLUGINS", ShowStmtType::ShowPlugins, false, false, "", None),
        ("SHOW PRIVILEGES", ShowStmtType::ShowPrivileges, false, false, "", None),
        (
            "SHOW PROCEDURE STATUS",
            ShowStmtType::ShowProcedureStatus,
            false,
            false,
            "",
            None,
        ),
        (
            "SHOW FUNCTION STATUS",
            ShowStmtType::ShowFunctionStatus,
            false,
            false,
            "",
            None,
        ),
        ("SHOW EVENTS", ShowStmtType::ShowEvents, false, false, "", None),
        ("SHOW TRIGGERS", ShowStmtType::ShowTriggers, false, false, "", None),
        ("SHOW TABLE STATUS FROM db", ShowStmtType::ShowTableStatus, false, false, "db", None),
        ("SHOW OPEN TABLES", ShowStmtType::ShowOpenTables, false, false, "", None),
    ] {
        let t = parse_ok(sql);
        match only_stmt(&t) {
            Statement::Show(s) => {
                assert_eq!(s.tp, tp, "{sql}");
                assert_eq!(s.full, full, "{sql}");
                assert_eq!(s.extended, extended, "{sql}");
                assert_eq!(s.db_name, db, "{sql}");
                match table {
                    Some((schema, name)) => {
                        let tn = s.table.as_ref().expect("table");
                        assert_eq!((tn.schema.as_str(), tn.name.as_str()), (schema, name), "{sql}");
                    }
                    None => assert!(s.table.is_none(), "{sql}"),
                }
            }
            other => panic!("expected Show, got {other:?}"),
        }
        assert_roundtrip(sql);
    }

    // INDEX 的 WHERE 过滤（LIKE 被 MySQL 拒绝，见下方拒绝面）。
    assert_roundtrip("SHOW INDEX FROM t WHERE Key_name = 'k'");

    // CREATE 族。
    for (sql, tp, table, db, if_not_exists) in [
        ("SHOW CREATE TABLE t", ShowStmtType::ShowCreateTable, Some(("", "t")), "", false),
        ("SHOW CREATE VIEW db.v", ShowStmtType::ShowCreateView, Some(("db", "v")), "", false),
        (
            "SHOW CREATE DATABASE IF NOT EXISTS db",
            ShowStmtType::ShowCreateDatabase,
            None,
            "db",
            true,
        ),
    ] {
        let t = parse_ok(sql);
        match only_stmt(&t) {
            Statement::Show(s) => {
                assert_eq!(s.tp, tp, "{sql}");
                assert_eq!(s.db_name, db, "{sql}");
                assert_eq!(s.if_not_exists, if_not_exists, "{sql}");
                match table {
                    Some((schema, name)) => {
                        let tn = s.table.as_ref().expect("table");
                        assert_eq!((tn.schema.as_str(), tn.name.as_str()), (schema, name), "{sql}");
                    }
                    None => assert!(s.table.is_none(), "{sql}"),
                }
            }
            other => panic!("expected Show, got {other:?}"),
        }
        assert_roundtrip(sql);
    }

    // COUNT(*) WARNINGS/ERRORS、GLOBAL/SESSION 作用域、PROCESSLIST、日志/副本状态。
    for sql in ["SHOW WARNINGS", "SHOW COUNT(*) WARNINGS", "SHOW ERRORS", "SHOW COUNT(*) ERRORS"] {
        let t = parse_ok(sql);
        match only_stmt(&t) {
            Statement::Show(s) => {
                let count = sql.contains("COUNT(*)");
                assert_eq!(s.count_warnings_or_errors, count, "{sql}");
                assert_eq!(
                    s.tp,
                    if sql.contains("ERRORS") {
                        ShowStmtType::ShowErrors
                    } else {
                        ShowStmtType::ShowWarnings
                    },
                    "{sql}"
                );
            }
            other => panic!("expected Show, got {other:?}"),
        }
        assert_roundtrip(sql);
    }
    for (sql, tp, global) in [
        ("SHOW STATUS", ShowStmtType::ShowStatus, false),
        ("SHOW GLOBAL STATUS", ShowStmtType::ShowStatus, true),
        ("SHOW VARIABLES", ShowStmtType::ShowVariables, false),
        ("SHOW GLOBAL VARIABLES", ShowStmtType::ShowVariables, true),
    ] {
        let t = parse_ok(sql);
        match only_stmt(&t) {
            Statement::Show(s) => {
                assert_eq!(s.tp, tp, "{sql}");
                assert_eq!(s.global_scope, global, "{sql}");
            }
            other => panic!("expected Show, got {other:?}"),
        }
        assert_roundtrip(sql);
    }
    let t = parse_ok("SHOW FULL PROCESSLIST");
    match only_stmt(&t) {
        Statement::Show(s) => {
            assert_eq!(s.tp, ShowStmtType::ShowProcessList);
            assert!(s.full);
        }
        other => panic!("expected Show, got {other:?}"),
    }
    assert_roundtrip("SHOW FULL PROCESSLIST");
    for (sql, tp) in [
        ("SHOW BINARY LOG STATUS", ShowStmtType::ShowBinlogStatus),
        ("SHOW REPLICA STATUS", ShowStmtType::ShowReplicaStatus),
    ] {
        let t = parse_ok(sql);
        match only_stmt(&t) {
            Statement::Show(s) => assert_eq!(s.tp, tp, "{sql}"),
            other => panic!("expected Show, got {other:?}"),
        }
        assert_roundtrip(sql);
    }

    // GRANTS / USER / PROCEDURE / PROFILE 载荷。
    let t = parse_ok("SHOW GRANTS FOR 'u'@'h' USING 'r'@'h'");
    match only_stmt(&t) {
        Statement::Show(s) => {
            assert_eq!(s.tp, ShowStmtType::ShowGrants);
            let u = s.user.as_ref().expect("user");
            assert_eq!((u.username.as_str(), u.hostname.as_str()), ("u", "h"));
            assert!(!u.current_user);
            assert_eq!(s.roles.len(), 1);
            assert_eq!(
                (s.roles[0].username.as_str(), s.roles[0].hostname.as_str()),
                ("r", "h")
            );
        }
        other => panic!("expected Show, got {other:?}"),
    }
    assert_roundtrip("SHOW GRANTS FOR 'u'@'h' USING 'r'@'h'");

    let t = parse_ok("SHOW GRANTS FOR CURRENT_USER");
    match only_stmt(&t) {
        Statement::Show(s) => {
            assert_eq!(s.tp, ShowStmtType::ShowGrants);
            assert!(s.user.as_ref().unwrap().current_user);
            assert!(s.roles.is_empty());
        }
        other => panic!("expected Show, got {other:?}"),
    }
    assert_roundtrip("SHOW GRANTS FOR CURRENT_USER");

    let t = parse_ok("SHOW CREATE USER 'u'@'h'");
    match only_stmt(&t) {
        Statement::Show(s) => {
            assert_eq!(s.tp, ShowStmtType::ShowCreateUser);
            let u = s.user.as_ref().expect("user");
            assert_eq!((u.username.as_str(), u.hostname.as_str()), ("u", "h"));
        }
        other => panic!("expected Show, got {other:?}"),
    }
    assert_roundtrip("SHOW CREATE USER 'u'@'h'");

    let t = parse_ok("SHOW CREATE PROCEDURE p");
    match only_stmt(&t) {
        Statement::Show(s) => {
            assert_eq!(s.tp, ShowStmtType::ShowCreateProcedure);
            assert_eq!(s.procedure.as_ref().unwrap().name, "p");
        }
        other => panic!("expected Show, got {other:?}"),
    }
    assert_roundtrip("SHOW CREATE PROCEDURE p");

    let sql = "SHOW PROFILE CPU, BLOCK IO FOR QUERY 3 LIMIT 4";
    let t = parse_ok(sql);
    match only_stmt(&t) {
        Statement::Show(s) => {
            assert_eq!(s.tp, ShowStmtType::ShowProfile);
            assert_eq!(
                s.show_profile_types,
                vec![
                    dendro_parse::dialect::my::ast::ProfileType::Cpu,
                    dendro_parse::dialect::my::ast::ProfileType::BlockIo
                ]
            );
            assert_eq!(s.show_profile_args, Some(3));
            let lim = s.show_profile_limit.as_ref().expect("limit");
            assert_eq!(lim.pos, sql.find("LIMIT").unwrap());
            match lim.count.as_deref() {
                Some(Expr::ValueExpr(v)) => {
                    assert_eq!(v.value, Value::Int(4));
                    assert_eq!(v.offset, sql.find('4').unwrap());
                }
                other => panic!("expected LIMIT 4, got {other:?}"),
            }
        }
        other => panic!("expected Show, got {other:?}"),
    }
    assert_roundtrip(sql);
}

#[test]
fn show_synonyms_and_noncanonical_normalization() {
    for (sql, canonical) in [
        ("SHOW FIELDS FROM t", "SHOW COLUMNS FROM t"),
        ("SHOW FULL FIELDS FROM t FROM db", "SHOW FULL COLUMNS FROM t FROM db"),
        ("SHOW INDEXES FROM db.t", "SHOW INDEX FROM db.t"),
        ("SHOW KEYS FROM db.t", "SHOW INDEX FROM db.t"),
        ("SHOW INDEX IN t FROM db", "SHOW INDEX FROM db.t"),
        ("SHOW SCHEMAS", "SHOW DATABASES"),
        ("SHOW CREATE SCHEMA db", "SHOW CREATE DATABASE db"),
        ("SHOW CHARACTER SET", "SHOW CHARSET"),
        ("SHOW SESSION VARIABLES", "SHOW VARIABLES"),
        ("SHOW SESSION STATUS", "SHOW STATUS"),
        ("SHOW FULL TABLES IN db LIKE 'a%'", "SHOW FULL TABLES FROM db LIKE 'a%'"),
        (
            "SHOW COLUMNS FROM t IN db LIKE 'a%'",
            "SHOW COLUMNS FROM t FROM db LIKE 'a%'",
        ),
        ("SHOW GRANTS FOR CURRENT_USER()", "SHOW GRANTS FOR CURRENT_USER"),
        ("SHOW GRANTS FOR u@h", "SHOW GRANTS FOR 'u'@'h'"),
    ] {
        assert_eq!(assert_reparse_stable(sql), canonical, "normalization for {sql:?}");
        assert_roundtrip(canonical);
    }
}

// ---------------------------------------------------------------------------
// 仍拒绝面：MySQL 26.10 语法拒绝 + 本仓 TiDB 专有边界（精确 span）
// ---------------------------------------------------------------------------

#[test]
fn mysql_rejection_surface_with_spans() {
    // 不完整 / 非法 EXPLAIN。
    syntax_error("EXPLAIN", 0, 7);
    syntax_error("EXPLAIN FORMAT=TREE", 15, 19);
    syntax_error("DESCRIBE", 0, 8);
    syntax_error("DESC", 0, 4);
    syntax_error("DESCRIBE tbl col extra", 17, 22);
    syntax_error("EXPLAIN t c extra", 12, 17);

    // MySQL 26.10：FORMAT=ROW（ROW 为保留字）是 1064。
    let e = syntax_error("EXPLAIN FORMAT=ROW SELECT 1", 15, 18);
    match e {
        ParseError::Syntax { message, .. } => assert!(
            message.contains("You have an error in your SQL syntax"),
            "unexpected message: {message}"
        ),
        _ => unreachable!(),
    }

    // TiDB 语法可达但 MySQL 26.10 拒绝的可解释语句（ALTER TABLE）。
    let e = syntax_error("EXPLAIN ALTER TABLE t ADD a INT", 8, 31);
    match e {
        ParseError::Syntax { message, .. } => assert!(
            message.contains("EXPLAIN of this statement form is not allowed by MySQL syntax"),
            "unexpected message: {message}"
        ),
        _ => unreachable!(),
    }
    syntax_error("EXPLAIN ANALYZE ALTER TABLE t ADD a INT", 16, 39);
    syntax_error("EXPLAIN ANALYZE TRANSACTION", 16, 27);

    // 不完整 / 非法 SHOW。
    syntax_error("SHOW", 0, 4);
    syntax_error("SHOW TABLES foo", 12, 15);
    syntax_error("SHOW TABLES LIKE", 12, 16);
    syntax_error("SHOW CREATE TABLE", 12, 17);
    syntax_error("SHOW CREATE TABLE IF NOT EXISTS t", 18, 20);
    syntax_error("SHOW COLUMNS FROM", 13, 17);
    syntax_error("SHOW FIELDS", 5, 11);
    syntax_error("SHOW FULL", 5, 9);
    syntax_error("SHOW GLOBAL", 5, 11);
    syntax_error("SHOW INDEX FROM", 11, 15);
    syntax_error("SHOW GRANTS FOR", 12, 15);
    syntax_error("SHOW GRANTS FOR u USING", 18, 23);
    syntax_error("SHOW PROFILE CPU, FOR QUERY 1", 18, 21);

    // 过滤面按目标收窄（MySQL 26.10 探针）：ENGINES/PLUGINS/WARNINGS/ERRORS
    // 不接受 LIKE/WHERE；INDEX 只接受 WHERE（LIKE 为 1064）。
    syntax_error("SHOW ENGINES LIKE 'InnoDB'", 13, 26);
    syntax_error("SHOW ENGINES WHERE Engine = 'InnoDB'", 13, 36);
    syntax_error("SHOW PLUGINS LIKE 'x'", 13, 21);
    syntax_error("SHOW INDEX FROM t LIKE 'x'", 18, 26);
    syntax_error("SHOW WARNINGS WHERE x = 1", 14, 25);
    syntax_error("SHOW ERRORS LIKE 'x'", 12, 20);

    // MySQL 26.10 已移除/不支持的形态：MASTER/SLAVE STATUS、PLUGIN 单数、
    // TiDB 专有 CONFIG/SESSION_STATES/BUILTINS/RESTORES/BACKUPS/PLACEMENT/
    // ANALYZE STATUS/SEQUENCE。
    syntax_error("SHOW MASTER STATUS", 5, 11);
    syntax_error("SHOW SLAVE STATUS", 5, 10);
    syntax_error("SHOW PLUGIN", 5, 11);
    syntax_error("SHOW CONFIG", 5, 11);
    syntax_error("SHOW SESSION_STATES", 5, 19);
    syntax_error("SHOW BUILTINS", 5, 13);
    syntax_error("SHOW RESTORES", 5, 13);
    syntax_error("SHOW BACKUPS", 5, 12);
    syntax_error("SHOW ANALYZE STATUS", 5, 12);
    syntax_error("SHOW CREATE SEQUENCE s", 12, 20);
    syntax_error("SHOW CREATE PLACEMENT POLICY p", 12, 21);

    // TiDB 专有双词前缀：词法器显式 Unsupported（既有边界）。
    unsupported("SHOW PLACEMENT", "TiDB-specific statement SHOW PLACEMENT", 5, 14);
}

// ---------------------------------------------------------------------------
// 同族小项（直接来自 EXPLAIN regress 行：SELECT STRAIGHT_JOIN / MATCH AGAINST）
// ---------------------------------------------------------------------------

#[test]
fn adjacent_select_items_from_explain_gaps() {
    // `SELECT STRAIGHT_JOIN` 选项（非连接算子）。
    let t = parse_ok("SELECT STRAIGHT_JOIN a FROM t");
    match only_stmt(&t) {
        Statement::Select(s) => {
            assert!(s.select_stmt_opts.straight_join);
            assert!(!s.distinct);
        }
        other => panic!("expected Select, got {other:?}"),
    }
    assert_roundtrip("SELECT STRAIGHT_JOIN a FROM t");
    assert_roundtrip("SELECT STRAIGHT_JOIN DISTINCT a FROM t");
    assert_eq!(
        assert_reparse_stable("SELECT DISTINCT STRAIGHT_JOIN a FROM t"),
        "SELECT STRAIGHT_JOIN DISTINCT a FROM t"
    );
    // 连接位置的 STRAIGHT_JOIN 仍落 Join.straight_join（不误入 SELECT 选项）。
    let t = parse_ok("SELECT * FROM t1 STRAIGHT_JOIN t2");
    match only_stmt(&t) {
        Statement::Select(s) => {
            assert!(!s.select_stmt_opts.straight_join);
            let tr = &s.from.as_ref().unwrap().table_refs;
            assert!(tr.straight_join);
        }
        other => panic!("expected Select, got {other:?}"),
    }

    // `MATCH (cols) AGAINST (expr [modifier])`（MySQL 26.10 全文谓词）。
    let t = parse_ok("SELECT MATCH(a) AGAINST ('x') FROM t");
    let m = match only_stmt(&t) {
        Statement::Select(s) => match s.fields.fields[0].expr.as_ref() {
            Some(Expr::MatchAgainst(m)) => m.clone(),
            other => panic!("expected MatchAgainst, got {other:?}"),
        },
        other => panic!("expected Select, got {other:?}"),
    };
    assert_eq!(m.offset, 7);
    assert_eq!(m.column_names.len(), 1);
    assert_eq!(m.column_names[0].name, "a");
    assert!(matches!(
        m.against.as_ref(),
        Expr::ValueExpr(v) if v.value == Value::Str("x".to_string())
    ));
    assert_eq!(m.modifier, FulltextSearchModifier::NaturalLanguageMode);
    assert_eq!(
        assert_reparse_stable("SELECT MATCH(a) AGAINST ('x') FROM t"),
        "SELECT MATCH (a) AGAINST ('x') FROM t"
    );
    assert_roundtrip("SELECT MATCH (a) AGAINST ('x') FROM t");

    for (sql, modifier, canonical) in [
        (
            "SELECT MATCH (a, b) AGAINST ('x' IN BOOLEAN MODE) FROM t",
            FulltextSearchModifier::BooleanMode,
            "SELECT MATCH (a, b) AGAINST ('x' IN BOOLEAN MODE) FROM t",
        ),
        (
            "SELECT MATCH (a) AGAINST ('x' WITH QUERY EXPANSION) FROM t",
            FulltextSearchModifier::WithQueryExpansion,
            "SELECT MATCH (a) AGAINST ('x' WITH QUERY EXPANSION) FROM t",
        ),
    ] {
        let t = parse_ok(sql);
        match only_stmt(&t) {
            Statement::Select(s) => match s.fields.fields[0].expr.as_ref() {
                Some(Expr::MatchAgainst(m)) => {
                    assert_eq!(m.modifier, modifier, "{sql}");
                    assert_eq!(m.column_names.len(), if sql.contains("a, b") { 2 } else { 1 });
                }
                other => panic!("expected MatchAgainst, got {other:?}"),
            },
            other => panic!("expected Select, got {other:?}"),
        }
        assert_roundtrip(canonical);
    }
    // `IN NATURAL LANGUAGE MODE WITH QUERY EXPANSION` 与 `WITH QUERY EXPANSION`
    // 同 AST（上游位标志语义）。
    assert_eq!(
        assert_reparse_stable(
            "SELECT MATCH (a) AGAINST ('x' IN NATURAL LANGUAGE MODE WITH QUERY EXPANSION)"
        ),
        "SELECT MATCH (a) AGAINST ('x' WITH QUERY EXPANSION)"
    );
    // EXPLAIN regress 原句（UNION 尾 ORDER BY 的全文谓词）。
    assert_roundtrip("EXPLAIN SELECT * FROM t1 UNION SELECT * FROM t1 ORDER BY MATCH (a) AGAINST ('+abc' IN BOOLEAN MODE)");
}

// ---------------------------------------------------------------------------
// 词法化副作用回归：关键字函数名仍按函数调用接受
// ---------------------------------------------------------------------------

#[test]
fn keyword_function_names_remain_accepted_after_lexing() {
    // 这些名字因 SHOW/EXPLAIN 元语句被词法化为关键字 token，不能再落普通
    // 标识符函数路径；FunctionCallKeyword 白名单 + OptionalBraces 保持
    // MySQL 26.10 的函数调用接受面。
    for (sql, canonical) in [
        ("SELECT CURRENT_USER", "SELECT CURRENT_USER()"),
        ("SELECT CURRENT_USER()", "SELECT CURRENT_USER()"),
        ("SELECT DATABASE()", "SELECT DATABASE()"),
        ("SELECT FORMAT(1, 2)", "SELECT FORMAT(1, 2)"),
        ("SELECT LOG(1)", "SELECT LOG(1)"),
        ("SELECT COLLATION('a')", "SELECT COLLATION('a')"),
        ("SELECT USER()", "SELECT USER()"),
    ] {
        assert_eq!(assert_reparse_stable(sql), canonical, "{sql}");
        assert_roundtrip(canonical);
    }
    // `database`/`schema`/`databases` 在 MySQL 26.10 是保留字（探针 1064），
    // 裸作列名继续拒绝；非保留字列名经反引号可往返。
    syntax_error("SELECT database FROM t", 16, 20);
    assert_eq!(assert_reparse_stable("SELECT user FROM t"), "SELECT `user` FROM t");
    assert_roundtrip("SELECT `user` FROM t");
}

// ---------------------------------------------------------------------------
// regress 全部 419 条诊断行：解析 + canonical 往返稳定
// ---------------------------------------------------------------------------

#[test]
fn all_419_regress_diag_rows_parse_and_roundtrip_stably() {
    use serde_json::Value;
    let v: Value =
        serde_json::from_str(include_str!("corpus/my_regress_sample.json")).expect("sample json");
    let mut checked = 0usize;
    let mut bad: Vec<String> = Vec::new();
    for r in v["statements"].as_array().expect("statements") {
        let sql = r["sql"].as_str().unwrap_or("");
        let verdict = r["verdict"].as_str().unwrap_or("");
        if !matches!(verdict, "ok" | "exec-error") {
            continue;
        }
        let first = sql
            .trim_start()
            .split_whitespace()
            .next()
            .unwrap_or("")
            .to_ascii_uppercase();
        if !matches!(first.as_str(), "EXPLAIN" | "DESCRIBE" | "DESC" | "SHOW") {
            continue;
        }
        checked += 1;
        let a = match parse(sql) {
            Ok(t) => t,
            Err(e) => {
                bad.push(format!("parse {:?}: {e}", sql));
                continue;
            }
        };
        let text = unparse(&a);
        if text.contains("/* unsupported") {
            bad.push(format!("marker {:?} => {text:?}", sql));
            continue;
        }
        let b = match parse(&text) {
            Ok(t) => t,
            Err(e) => {
                bad.push(format!("reparse {:?} => {text:?}: {e}", sql));
                continue;
            }
        };
        let text2 = unparse(&b);
        if text2 != text {
            bad.push(format!("not idempotent {:?} => {text:?} => {text2:?}", sql));
            continue;
        }
        if b != parse(&text2).unwrap() {
            bad.push(format!("canonical AST unstable {:?} => {text:?}", sql));
        }
    }
    assert_eq!(checked, 419, "regress diagnostic row count changed");
    assert!(bad.is_empty(), "{} regress diagnostic rows failed:\n{}", bad.len(), bad.join("\n"));
}
