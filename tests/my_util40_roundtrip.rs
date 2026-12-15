//! MySQL 片 40 golden：regress 缺口中的 utility / 管理 / 事务语句族转正。
//!
//! 覆盖：prepared statements（`PREPARE`/`EXECUTE`/`DEALLOCATE`）、`ANALYZE TABLE`
//! （含 histogram 选项与 TiDB 规则族边界）、`FLUSH`（含 `FOR EXPORT` /
//! `FOR CHANNEL` / MySQL 26.10 移除面）、`USE`/`CALL`/`DO`、`TRUNCATE`、
//! `LOAD DATA`、`GRANT`（权限/角色/代理/动态权限与 26.10 拒绝面）、
//! `CHECK TABLES`、`LOCK TABLES`/`UNLOCK TABLES`、事务族
//! （`BEGIN`/`START TRANSACTION`/`COMMIT`/`ROLLBACK`/`SAVEPOINT`/
//! `RELEASE SAVEPOINT`），以及 `DO convert(@a using latin1)` 依赖的
//! `CONVERT(expr USING charset)` 表达式小项。
//!
//! 另含 regress 样本全部 223 条 utility 行的解析 + canonical 往返稳定检查、
//! MySQL 26.10 拒绝面的 Syntax span、关键字词法化冲突回归（非保留字仍可裸写
//! 为标识符；保留字裸写仍拒绝）。
//!
//! 账本：`docs/ACTION-TRANSLATION-MYSQL.md` §3.22。

use dendro_parse::dialect::my::ast::{
    BeginMode, CheckTableOption, ColumnChoice, CompletionType, Expr, FileLocRef, FlushStmtType,
    HistogramOperation, LogType, ObjectTypeType, OnDuplicateKeyHandlingType, ParseTree,
    PrivilegeType, Statement, TableLockType, Value,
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

fn assert_roundtrip(canonical: &str) {
    let a = parse_ok(canonical);
    let text = unparse(&a);
    assert_eq!(text, canonical, "canonical unparse mismatch");
    assert!(!text.contains("/* unsupported"), "unexpected marker: {text}");
    let b = parse_ok(&text);
    assert_eq!(a, b, "AST changed across parse->unparse->parse for {canonical:?}");
    assert_eq!(unparse(&b), text, "unparse is not idempotent for {canonical:?}");
}

fn assert_reparse_stable(sql: &str) -> String {
    let a = parse_ok(sql);
    let text = unparse(&a);
    assert!(!text.contains("/* unsupported"), "unexpected marker: {text}");
    let b = parse_ok(&text);
    assert_eq!(unparse(&b), text, "unparse is not a fixed point for {sql:?}");
    assert_eq!(b, parse_ok(&text), "canonical AST unstable for {sql:?}");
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
// 1. Prepared statements
// ---------------------------------------------------------------------------

#[test]
fn prepared_statement_shapes_and_roundtrip() {
    let t = parse_ok("PREPARE s FROM 'SELECT 1'");
    match only_stmt(&t) {
        Statement::Prepare(p) => {
            assert_eq!(p.name, "s");
            assert_eq!(p.sql_text, "SELECT 1");
            assert!(p.sql_var.is_none());
            assert_eq!(p.offset, 0);
        }
        other => panic!("expected Prepare, got {other:?}"),
    }
    assert_roundtrip("PREPARE s FROM 'SELECT 1'");
    assert_eq!(assert_reparse_stable("prepare stmt from \"SELECT 1\""), "PREPARE stmt FROM 'SELECT 1'");
    assert_roundtrip("PREPARE stmt FROM 'SELECT 1'");

    // `FROM @var`：SQLVar 载荷；offset 在 @v 起点。
    let t = parse_ok("PREPARE s FROM @v");
    match only_stmt(&t) {
        Statement::Prepare(p) => {
            assert_eq!(p.name, "s");
            assert!(p.sql_text.is_empty());
            let v = p.sql_var.as_ref().expect("sql_var");
            assert_eq!(v.name, "v");
            assert!(!v.is_global && !v.is_system);
            assert_eq!(v.offset, 15);
            assert_eq!(p.offset, 0);
        }
        other => panic!("expected Prepare, got {other:?}"),
    }
    assert_roundtrip("PREPARE s FROM @v");

    // 反引号语句名。
    let t = parse_ok("PREPARE `select` FROM 'SELECT 1'");
    match only_stmt(&t) {
        Statement::Prepare(p) => assert_eq!(p.name, "select"),
        other => panic!("expected Prepare, got {other:?}"),
    }
    assert_roundtrip("PREPARE `select` FROM 'SELECT 1'");

    let t = parse_ok("EXECUTE s");
    match only_stmt(&t) {
        Statement::Execute(e) => {
            assert_eq!(e.name, "s");
            assert!(e.using_vars.is_empty());
            assert_eq!(e.offset, 0);
        }
        other => panic!("expected Execute, got {other:?}"),
    }
    assert_roundtrip("EXECUTE s");

    let t = parse_ok("EXECUTE s USING @a, @b");
    match only_stmt(&t) {
        Statement::Execute(e) => {
            assert_eq!(e.name, "s");
            assert_eq!(e.using_vars.len(), 2);
            assert!(matches!(
                &e.using_vars[0],
                Expr::VariableExpr(v) if v.name == "a" && v.offset == 16
            ));
            assert!(matches!(
                &e.using_vars[1],
                Expr::VariableExpr(v) if v.name == "b" && v.offset == 20
            ));
        }
        other => panic!("expected Execute, got {other:?}"),
    }
    assert_roundtrip("EXECUTE s USING @a, @b");

    let t = parse_ok("DEALLOCATE PREPARE s");
    match only_stmt(&t) {
        Statement::Deallocate(d) => {
            assert_eq!(d.name, "s");
            assert_eq!(d.offset, 0);
        }
        other => panic!("expected Deallocate, got {other:?}"),
    }
    assert_roundtrip("DEALLOCATE PREPARE s");
    assert_eq!(assert_reparse_stable("DROP PREPARE s"), "DEALLOCATE PREPARE s");

    // MySQL 26.10 拒绝面。
    syntax_error_span("PREPARE s FROM (SELECT 1)", 15, 16);
    syntax_error_any("PREPARE s FROM CONCAT('SELECT', ' 1')");
    syntax_error_any("DEALLOCATE s");
    syntax_error_any("EXECUTE IMMEDIATE 'SELECT 1'");
}

// ---------------------------------------------------------------------------
// 2. ANALYZE TABLE
// ---------------------------------------------------------------------------

#[test]
fn analyze_shapes_and_roundtrip() {
    let t = parse_ok("ANALYZE TABLE t1, t2");
    match only_stmt(&t) {
        Statement::AnalyzeTable(a) => {
            assert_eq!(
                a.table_names.iter().map(|x| x.name.as_str()).collect::<Vec<_>>(),
                vec!["t1", "t2"]
            );
            assert!(!a.no_write_to_binlog);
            assert_eq!(a.column_choice, ColumnChoice::DefaultChoice);
            assert_eq!(a.histogram_operation, HistogramOperation::None);
            assert!(a.analyze_opts.is_empty());
            assert_eq!(a.offset, 0);
        }
        other => panic!("expected AnalyzeTable, got {other:?}"),
    }
    assert_roundtrip("ANALYZE TABLE t1, t2");
    assert_eq!(
        assert_reparse_stable("analyze local table t"),
        "ANALYZE NO_WRITE_TO_BINLOG TABLE t"
    );
    assert_roundtrip("ANALYZE NO_WRITE_TO_BINLOG TABLE t");

    let t = parse_ok("ANALYZE TABLE t UPDATE HISTOGRAM ON c, d WITH 10 BUCKETS");
    match only_stmt(&t) {
        Statement::AnalyzeTable(a) => {
            assert_eq!(a.histogram_operation, HistogramOperation::Update);
            assert_eq!(a.column_names, vec!["c", "d"]);
            assert_eq!(a.analyze_opts.len(), 1);
            assert_eq!(a.analyze_opts[0].tp, dendro_parse::dialect::my::ast::AnalyzeOptType::NumBuckets);
            assert!(matches!(
                &a.analyze_opts[0].value,
                Expr::ValueExpr(v) if v.value == Value::Int(10) && v.offset == 46
            ));
        }
        other => panic!("expected AnalyzeTable, got {other:?}"),
    }
    assert_roundtrip("ANALYZE TABLE t UPDATE HISTOGRAM ON c, d WITH 10 BUCKETS");
    assert_roundtrip("ANALYZE TABLE t UPDATE HISTOGRAM ON c");
    assert_roundtrip("ANALYZE TABLE t, t2 UPDATE HISTOGRAM ON c");
    assert_roundtrip("ANALYZE TABLE t DROP HISTOGRAM ON c");
    assert_roundtrip("ANALYZE TABLE t, t2 DROP HISTOGRAM ON c");

    let t = parse_ok("ANALYZE TABLE t UPDATE HISTOGRAM ON c WITH 0 BUCKETS");
    match only_stmt(&t) {
        Statement::AnalyzeTable(a) => assert_eq!(a.analyze_opts.len(), 1),
        other => panic!("expected AnalyzeTable, got {other:?}"),
    }
    assert_roundtrip("ANALYZE TABLE t UPDATE HISTOGRAM ON c WITH 0 BUCKETS");

    // MySQL 26.10 拒绝面（TiDB 专有列选择/索引/分区/INCREMENTAL/选项族）。
    syntax_error_span("ANALYZE TABLE t COLUMNS c", 16, 23);
    syntax_error_span("ANALYZE TABLE t ALL COLUMNS", 16, 27);
    syntax_error_span("ANALYZE TABLE t PREDICATE COLUMNS", 16, 33);
    syntax_error_span("ANALYZE TABLE t INDEX idx", 16, 21);
    syntax_error_any("ANALYZE TABLE t PARTITION (p0)");
    syntax_error_any("ANALYZE INCREMENTAL TABLE t INDEX idx");
    syntax_error_any("ANALYZE TABLE t WITH 10 BUCKETS");
    syntax_error_any("ANALYZE TABLE t UPDATE HISTOGRAM ON c WITH 10 TOPN");
    syntax_error_any("ANALYZE TABLE t UPDATE HISTOGRAM ON c WITH 10 SAMPLES");
    syntax_error_any("ANALYZE TABLE t UPDATE HISTOGRAM ON c WITH 0.5 SAMPLERATE");
    syntax_error_any("ANALYZE TABLE t UPDATE HISTOGRAM ON c WITH 10 CMSKETCH DEPTH");
    syntax_error_any("ANALYZE TABLE t UPDATE HISTOGRAM ON c WITH 10 BUCKETS, 20 BUCKETS");
    syntax_error_any("ANALYZE TABLE t UPDATE HISTOGRAM ON c WITH 5 BUCKETS, 10 SAMPLES");
    syntax_error_any("ANALYZE TABLE t DROP HISTOGRAM ON c WITH 5 BUCKETS");
}

// ---------------------------------------------------------------------------
// 3. FLUSH
// ---------------------------------------------------------------------------

#[test]
fn flush_shapes_and_roundtrip() {
    let t = parse_ok("FLUSH PRIVILEGES");
    match only_stmt(&t) {
        Statement::Flush(f) => {
            assert_eq!(f.tp, FlushStmtType::FlushPrivileges);
            assert!(!f.no_write_to_binlog);
            assert_eq!(f.offset, 0);
        }
        other => panic!("expected Flush, got {other:?}"),
    }
    assert_roundtrip("FLUSH PRIVILEGES");
    assert_roundtrip("FLUSH STATUS");

    assert_eq!(
        assert_reparse_stable("flush local tables"),
        "FLUSH NO_WRITE_TO_BINLOG TABLES"
    );
    assert_roundtrip("FLUSH NO_WRITE_TO_BINLOG TABLES");

    let t = parse_ok("FLUSH TABLES t1, t2 FOR EXPORT");
    match only_stmt(&t) {
        Statement::Flush(f) => {
            assert_eq!(f.tp, FlushStmtType::FlushTables);
            assert_eq!(f.tables.len(), 2);
            assert!(f.for_export && !f.read_lock);
        }
        other => panic!("expected Flush, got {other:?}"),
    }
    assert_roundtrip("FLUSH TABLES t1, t2 FOR EXPORT");
    assert_roundtrip("FLUSH TABLES WITH READ LOCK");
    assert_roundtrip("FLUSH TABLES t WITH READ LOCK");

    let t = parse_ok("FLUSH RELAY LOGS FOR CHANNEL 'ch'");
    match only_stmt(&t) {
        Statement::Flush(f) => {
            assert_eq!(f.tp, FlushStmtType::FlushLogs);
            assert_eq!(f.log_type, LogType::Relay);
            assert_eq!(f.channel.as_deref(), Some("ch"));
        }
        other => panic!("expected Flush, got {other:?}"),
    }
    assert_roundtrip("FLUSH RELAY LOGS FOR CHANNEL 'ch'");
    assert_roundtrip("FLUSH BINARY LOGS");
    assert_roundtrip("FLUSH ENGINE LOGS");
    assert_roundtrip("FLUSH ERROR LOGS");
    assert_roundtrip("FLUSH GENERAL LOGS");
    assert_roundtrip("FLUSH SLOW LOGS");
    assert_roundtrip("FLUSH LOGS");
    assert_roundtrip("FLUSH OPTIMIZER_COSTS");
    assert_roundtrip("FLUSH USER_RESOURCES");

    syntax_error_span("FLUSH HOSTS", 6, 11);
    syntax_error_span("FLUSH TIDB PLUGINS p", 6, 10);
    syntax_error_span("FLUSH CLIENT_ERRORS_SUMMARY", 6, 27);
    syntax_error_span("FLUSH TABLES FOR EXPORT", 13, 23);
    syntax_error_any("FLUSH TABLES t WITH READ LOCK FOR EXPORT");
    syntax_error_any("FLUSH RELAY LOGS FOR CHANNEL ch");
    syntax_error_any("FLUSH TABLES t READ LOCK");
}

// ---------------------------------------------------------------------------
// 4. USE / CALL / DO / TRUNCATE
// ---------------------------------------------------------------------------

#[test]
fn use_call_do_truncate_shapes_and_roundtrip() {
    let t = parse_ok("USE test");
    match only_stmt(&t) {
        Statement::Use(u) => {
            assert_eq!(u.db_name, "test");
            assert_eq!(u.offset, 0);
        }
        other => panic!("expected Use, got {other:?}"),
    }
    assert_roundtrip("USE test");
    assert_roundtrip("USE `select`");
    syntax_error_any("USE test.abc");

    let t = parse_ok("CALL p1()");
    match only_stmt(&t) {
        Statement::Call(c) => {
            assert_eq!(c.procedure.schema, "");
            assert_eq!(c.procedure.fn_name, "p1");
            assert!(c.procedure.args.is_empty());
            assert_eq!(c.offset, 0);
        }
        other => panic!("expected Call, got {other:?}"),
    }
    assert_roundtrip("CALL p1()");
    assert_eq!(assert_reparse_stable("CALL p1"), "CALL p1()");
    assert_roundtrip("CALL db.p(1, 'a')");
    assert_roundtrip("CALL p(1, 2)");

    let t = parse_ok("DO 1, 2");
    match only_stmt(&t) {
        Statement::Do(d) => {
            assert_eq!(d.exprs.len(), 2);
            assert_eq!(d.offset, 0);
        }
        other => panic!("expected Do, got {other:?}"),
    }
    assert_roundtrip("DO 1, 2");
    assert_roundtrip("DO CONVERT(@a USING latin1)");
    assert_eq!(
        assert_reparse_stable("do convert(@a using latin1)"),
        "DO CONVERT(@a USING latin1)"
    );
    let t = parse_ok("DO CONVERT(@a USING latin1)");
    match only_stmt(&t) {
        Statement::Do(d) => match &d.exprs[0] {
            Expr::FuncCallExpr(f) => {
                assert_eq!(f.fn_name.to_ascii_uppercase(), "CONVERT");
                assert_eq!(f.args.len(), 2);
                assert!(matches!(
                    &f.args[1],
                    Expr::ValueExpr(v) if v.value == Value::Str("latin1".into())
                ));
            }
            other => panic!("expected FuncCallExpr, got {other:?}"),
        },
        other => panic!("expected Do, got {other:?}"),
    }

    let t = parse_ok("truncate t1");
    match only_stmt(&t) {
        Statement::TruncateTable(tr) => {
            assert_eq!(tr.table.name, "t1");
            assert_eq!(tr.offset, 0);
        }
        other => panic!("expected TruncateTable, got {other:?}"),
    }
    assert_eq!(assert_reparse_stable("truncate t1"), "TRUNCATE TABLE t1");
    assert_roundtrip("TRUNCATE TABLE t1");
    assert_roundtrip("TRUNCATE TABLE db.t");
}

// ---------------------------------------------------------------------------
// 5. LOAD DATA
// ---------------------------------------------------------------------------

#[test]
fn load_data_shapes_and_roundtrip() {
    let t = parse_ok("LOAD DATA INFILE '../../tmp/data1.tmp' INTO TABLE t2");
    match only_stmt(&t) {
        Statement::LoadData(l) => {
            assert_eq!(l.path, "../../tmp/data1.tmp");
            assert_eq!(l.table.name, "t2");
            assert_eq!(l.file_loc_ref, FileLocRef::ServerOrRemote);
            assert_eq!(l.on_duplicate, OnDuplicateKeyHandlingType::Error);
            assert_eq!(l.offset, 0);
        }
        other => panic!("expected LoadData, got {other:?}"),
    }
    assert_roundtrip("LOAD DATA INFILE '../../tmp/data1.tmp' INTO TABLE t2");

    // LOCAL 缺省 ON DUPLICATE 规范化为 IGNORE（上游动作）。
    let t = parse_ok("LOAD DATA LOCAL INFILE 'f' INTO TABLE t");
    match only_stmt(&t) {
        Statement::LoadData(l) => {
            assert_eq!(l.file_loc_ref, FileLocRef::Client);
            assert_eq!(l.on_duplicate, OnDuplicateKeyHandlingType::Ignore);
        }
        other => panic!("expected LoadData, got {other:?}"),
    }
    assert_eq!(
        assert_reparse_stable("LOAD DATA LOCAL INFILE 'f' INTO TABLE t"),
        "LOAD DATA LOCAL INFILE 'f' IGNORE INTO TABLE t"
    );
    assert_roundtrip("LOAD DATA LOCAL INFILE 'f' IGNORE INTO TABLE t");

    let sql = "LOAD DATA LOW_PRIORITY INFILE 'f' REPLACE INTO TABLE t CHARACTER SET utf8mb4 FIELDS TERMINATED BY ',' OPTIONALLY ENCLOSED BY '\"' ESCAPED BY '\\\\' LINES STARTING BY 'x' TERMINATED BY 'y' IGNORE 2 LINES (a, @b) SET c = @b, d = DEFAULT";
    let t = parse_ok(sql);
    match only_stmt(&t) {
        Statement::LoadData(l) => {
            assert!(l.low_priority);
            assert_eq!(l.on_duplicate, OnDuplicateKeyHandlingType::Replace);
            assert_eq!(l.charset.as_deref(), Some("utf8mb4"));
            let fields = l.fields_info.as_ref().expect("fields_info");
            assert_eq!(fields.terminated.as_deref(), Some(","));
            assert_eq!(fields.enclosed.as_deref(), Some("\""));
            assert!(fields.opt_enclosed);
            assert_eq!(fields.escaped.as_deref(), Some("\\"));
            let lines = l.lines_info.as_ref().expect("lines_info");
            assert_eq!(lines.starting.as_deref(), Some("x"));
            assert_eq!(lines.terminated.as_deref(), Some("y"));
            assert_eq!(l.ignore_lines, Some(2));
            assert_eq!(l.columns_and_user_vars.len(), 2);
            assert!(l.columns_and_user_vars[0].column_name.is_some());
            assert_eq!(
                l.columns_and_user_vars[1].user_var.as_ref().map(|v| v.name.as_str()),
                Some("b")
            );
            assert_eq!(l.columns.len(), 1);
            assert_eq!(l.column_assignments.len(), 2);
        }
        other => panic!("expected LoadData, got {other:?}"),
    }
    assert_roundtrip(sql);

    assert_roundtrip("LOAD DATA INFILE 'f' IGNORE INTO TABLE t");
    assert_roundtrip("LOAD DATA INFILE 'f' INTO TABLE t FIELDS DEFINED NULL BY 'NULL' OPTIONALLY ENCLOSED");
    assert_eq!(
        assert_reparse_stable("LOAD DATA INFILE 'f' INTO TABLE t ()"),
        "LOAD DATA INFILE 'f' INTO TABLE t"
    );

    // MySQL 26.10 拒绝面：TiDB 的 FORMAT 选项与尾部 WITH 选项。
    syntax_error_span("LOAD DATA INFILE 'f' INTO TABLE t FORMAT 'csv'", 34, 40);
    syntax_error_any("LOAD DATA INFILE 'f' INTO TABLE t WITH FORMAT='csv'");
    syntax_error_any("LOAD DATA INFILE 'f' INTO TABLE t REPLACE INTO TABLE t");
    syntax_error_any("LOAD DATA INFILE 'f' INTO TABLE t IGNORE");
}

// ---------------------------------------------------------------------------
// 6. GRANT / GRANT PROXY / GRANT ROLE
// ---------------------------------------------------------------------------

#[test]
fn grant_shapes_and_roundtrip() {
    let t = parse_ok("GRANT SELECT ON table_source TO user20989@localhost");
    match only_stmt(&t) {
        Statement::Grant(g) => {
            assert_eq!(g.privs.len(), 1);
            assert_eq!(g.privs[0].priv_, PrivilegeType::Select);
            assert_eq!(g.object_type, ObjectTypeType::None);
            assert_eq!(g.level.table_name, "table_source");
            assert_eq!(g.level.db_name, "");
            assert_eq!(g.users.len(), 1);
            assert_eq!(g.users[0].user.username, "user20989");
            assert_eq!(g.users[0].user.hostname, "localhost");
            assert!(!g.with_grant);
            assert_eq!(g.offset, 0);
        }
        other => panic!("expected Grant, got {other:?}"),
    }
    assert_eq!(
        assert_reparse_stable("GRANT SELECT ON table_source TO user20989@localhost"),
        "GRANT SELECT ON table_source TO 'user20989'@'localhost'"
    );
    assert_roundtrip("GRANT SELECT ON table_source TO 'user20989'@'localhost'");

    let t = parse_ok("GRANT INSERT, DELETE, SELECT ON view_target3 TO user20989@localhost");
    match only_stmt(&t) {
        Statement::Grant(g) => {
            assert_eq!(
                g.privs.iter().map(|p| p.priv_).collect::<Vec<_>>(),
                vec![PrivilegeType::Insert, PrivilegeType::Delete, PrivilegeType::Select]
            );
        }
        other => panic!("expected Grant, got {other:?}"),
    }
    assert_roundtrip("GRANT INSERT, DELETE, SELECT ON view_target3 TO 'user20989'@'localhost'");

    assert_roundtrip("GRANT ALL PRIVILEGES ON *.* TO 'u'@'h'");
    assert_roundtrip("GRANT SELECT ON * TO 'u'@'h'");
    assert_roundtrip("GRANT SELECT ON db.* TO 'u'@'h'");
    assert_roundtrip("GRANT SELECT (a, b) ON db.t TO CURRENT_USER WITH GRANT OPTION");
    assert_roundtrip("GRANT EXECUTE ON PROCEDURE p TO 'u'@'h'");
    assert_roundtrip("GRANT CREATE TEMPORARY TABLES ON *.* TO 'u'@'h'");
    assert_roundtrip("GRANT BACKUP_ADMIN, SYSTEM_VARIABLES_ADMIN ON *.* TO 'u'@'h'");

    let t = parse_ok("GRANT SELECT (a, b) ON db.t TO CURRENT_USER WITH GRANT OPTION");
    match only_stmt(&t) {
        Statement::Grant(g) => {
            assert_eq!(g.privs[0].cols.len(), 2);
            assert_eq!(g.level.db_name, "db");
            assert_eq!(g.level.table_name, "t");
            assert!(g.users[0].user.current_user);
            assert!(g.with_grant);
        }
        other => panic!("expected Grant, got {other:?}"),
    }

    let t = parse_ok("GRANT PROXY ON u@h TO v@h WITH GRANT OPTION");
    match only_stmt(&t) {
        Statement::GrantProxy(g) => {
            assert_eq!(g.local_user.username, "u");
            assert_eq!(g.local_user.hostname, "h");
            assert_eq!(g.external_users.len(), 1);
            assert!(g.with_grant);
        }
        other => panic!("expected GrantProxy, got {other:?}"),
    }
    assert_roundtrip("GRANT PROXY ON 'u'@'h' TO 'v'@'h' WITH GRANT OPTION");

    let t = parse_ok("GRANT r1, 'r2'@'%' TO u@h");
    match only_stmt(&t) {
        Statement::GrantRole(g) => {
            assert_eq!(g.roles.len(), 2);
            assert_eq!(g.roles[0].username, "r1");
            assert_eq!(g.roles[1].username, "r2");
            assert_eq!(g.users.len(), 1);
        }
        other => panic!("expected GrantRole, got {other:?}"),
    }
    assert_roundtrip("GRANT r1, r2 TO 'u'@'h'");

    // MySQL 26.10 拒绝面。
    syntax_error_span("GRANT CONFIG ON *.* TO u@h", 6, 12);
    syntax_error_any("GRANT FOOBAR ON *.* TO u@h");
    syntax_error_any("GRANT FOOBAR BAZ ON *.* TO u@h");
    syntax_error_any("GRANT SELECT, ALL ON *.* TO u@h");
    syntax_error_any("GRANT SELECT ON t TO u@h REQUIRE SSL");
    syntax_error_any("GRANT SELECT ON t TO u@h REQUIRE NONE");
    syntax_error_any("GRANT SELECT ON t TO u@h IDENTIFIED BY 'p'");
    syntax_error_any("GRANT SELECT ON t TO u@h IDENTIFIED WITH mysql_native_password BY 'p'");
    syntax_error_any("GRANT SELECT ON t TO u@h WITH MAX_QUERIES_PER_HOUR 10");
    syntax_error_any("GRANT SELECT ON t TO u@h WITH ADMIN OPTION");
    syntax_error_any("GRANT LOAD FROM S3 ON *.* TO u@h");
    syntax_error_any("GRANT SELECT INTO S3 ON *.* TO u@h");
    syntax_error_any("GRANT SELECT ON t TO u@h WITH GRANT OPTION, v@h");
    syntax_error_any("GRANT SELECT TO u@h");
}

// ---------------------------------------------------------------------------
// 7. CHECK TABLE / LOCK / UNLOCK / transaction family
// ---------------------------------------------------------------------------

#[test]
fn check_lock_unlock_shapes_and_roundtrip() {
    let t = parse_ok("CHECK TABLE t QUICK FAST");
    match only_stmt(&t) {
        Statement::CheckTable(c) => {
            assert_eq!(c.tables.len(), 1);
            assert_eq!(c.tables[0].name, "t");
            assert_eq!(c.options, vec![CheckTableOption::Quick, CheckTableOption::Fast]);
            assert_eq!(c.offset, 0);
        }
        other => panic!("expected CheckTable, got {other:?}"),
    }
    assert_roundtrip("CHECK TABLES t QUICK FAST");
    assert_roundtrip("CHECK TABLES t");
    assert_roundtrip("CHECK TABLES db.t, t2 FOR UPGRADE");
    assert_roundtrip("CHECK TABLES t CHANGED");
    assert_roundtrip("CHECK TABLES t MEDIUM EXTENDED");
    syntax_error_any("CHECK TABLE t QUICK, FAST");
    syntax_error_span("CHECK TABLE t UPGRADE", 14, 21);

    let t = parse_ok("LOCK TABLE t1 write");
    match only_stmt(&t) {
        Statement::LockTables(l) => {
            assert_eq!(l.table_locks.len(), 1);
            assert_eq!(l.table_locks[0].table.name, "t1");
            assert_eq!(l.table_locks[0].lock_type, TableLockType::Write);
            assert_eq!(l.table_locks[0].alias, "");
            assert_eq!(l.offset, 0);
        }
        other => panic!("expected LockTables, got {other:?}"),
    }
    assert_eq!(assert_reparse_stable("LOCK TABLE t1 write"), "LOCK TABLES t1 WRITE");
    assert_roundtrip("LOCK TABLES t1 READ, t2 WRITE");
    assert_roundtrip("LOCK TABLES t AS a READ LOCAL");

    let t = parse_ok("LOCK TABLES t a READ");
    match only_stmt(&t) {
        Statement::LockTables(l) => {
            assert_eq!(l.table_locks[0].alias, "a");
            assert_eq!(l.table_locks[0].lock_type, TableLockType::Read);
        }
        other => panic!("expected LockTables, got {other:?}"),
    }
    assert_eq!(assert_reparse_stable("LOCK TABLES t a READ"), "LOCK TABLES t AS a READ");

    let t = parse_ok("UNLOCK TABLES");
    assert!(matches!(only_stmt(&t), Statement::UnlockTables(_)));
    assert_roundtrip("UNLOCK TABLES");
    assert_eq!(assert_reparse_stable("UNLOCK TABLE"), "UNLOCK TABLES");
    syntax_error_span("LOCK TABLES t WRITE LOCAL", 20, 25);
    syntax_error_any("LOCK TABLES t LOW_PRIORITY WRITE");
    syntax_error_any("UNLOCK TABLES t");
    syntax_error_any("LOCK TABLE");
}

#[test]
fn transaction_shapes_and_roundtrip() {
    let t = parse_ok("START TRANSACTION");
    match only_stmt(&t) {
        Statement::Begin(b) => {
            assert!(!b.read_only);
            assert!(!b.with_consistent_snapshot);
            assert_eq!(b.mode, BeginMode::Default);
            assert_eq!(b.offset, 0);
        }
        other => panic!("expected Begin, got {other:?}"),
    }
    assert_eq!(assert_reparse_stable("START TRANSACTION"), "BEGIN");
    assert_roundtrip("BEGIN");
    assert_eq!(assert_reparse_stable("BEGIN WORK"), "BEGIN");
    assert_roundtrip("START TRANSACTION READ ONLY");
    assert_roundtrip("START TRANSACTION READ WRITE");
    assert_roundtrip("START TRANSACTION WITH CONSISTENT SNAPSHOT");
    assert_roundtrip("START TRANSACTION READ ONLY, WITH CONSISTENT SNAPSHOT");
    assert_eq!(
        assert_reparse_stable("START TRANSACTION WITH CONSISTENT SNAPSHOT, READ ONLY"),
        "START TRANSACTION READ ONLY, WITH CONSISTENT SNAPSHOT"
    );
    assert_eq!(
        assert_reparse_stable("START TRANSACTION READ ONLY, READ ONLY"),
        "START TRANSACTION READ ONLY"
    );

    let t = parse_ok("START TRANSACTION READ ONLY, WITH CONSISTENT SNAPSHOT");
    match only_stmt(&t) {
        Statement::Begin(b) => {
            assert!(b.read_only);
            assert!(b.with_consistent_snapshot);
        }
        other => panic!("expected Begin, got {other:?}"),
    }

    for sql in [
        "START TRANSACTION READ ONLY, READ WRITE",
        "START TRANSACTION READ WRITE, READ ONLY",
        "START TRANSACTION READ ONLY, WITH CONSISTENT SNAPSHOT, READ WRITE",
        "START TRANSACTION WITH CAUSAL CONSISTENCY ONLY",
        "START TRANSACTION ISOLATION LEVEL READ COMMITTED",
        "BEGIN PESSIMISTIC",
        "BEGIN OPTIMISTIC",
        "BEGIN TRANSACTION",
    ] {
        syntax_error_any(sql);
    }

    let t = parse_ok("ROLLBACK");
    match only_stmt(&t) {
        Statement::Rollback(r) => {
            assert_eq!(r.completion_type, CompletionType::Default);
            assert_eq!(r.savepoint_name, "");
            assert_eq!(r.offset, 0);
        }
        other => panic!("expected Rollback, got {other:?}"),
    }
    assert_roundtrip("ROLLBACK");
    assert_eq!(assert_reparse_stable("ROLLBACK WORK"), "ROLLBACK");
    assert_eq!(assert_reparse_stable("ROLLBACK WORK AND CHAIN"), "ROLLBACK AND CHAIN");
    assert_eq!(
        assert_reparse_stable("ROLLBACK WORK AND NO CHAIN RELEASE"),
        "ROLLBACK RELEASE"
    );
    assert_eq!(
        assert_reparse_stable("ROLLBACK AND NO CHAIN NO RELEASE"),
        "ROLLBACK"
    );
    assert_eq!(
        assert_reparse_stable("ROLLBACK WORK TO SAVEPOINT a"),
        "ROLLBACK TO SAVEPOINT a"
    );
    assert_eq!(assert_reparse_stable("ROLLBACK TO a"), "ROLLBACK TO SAVEPOINT a");
    assert_roundtrip("ROLLBACK TO SAVEPOINT a");
    syntax_error_any("ROLLBACK AND CHAIN RELEASE");
    syntax_error_any("ROLLBACK AND CHAIN TO SAVEPOINT a");

    let t = parse_ok("COMMIT");
    match only_stmt(&t) {
        Statement::Commit(c) => {
            assert_eq!(c.completion_type, CompletionType::Default);
            assert_eq!(c.offset, 0);
        }
        other => panic!("expected Commit, got {other:?}"),
    }
    assert_roundtrip("COMMIT");
    assert_eq!(assert_reparse_stable("COMMIT WORK"), "COMMIT");
    assert_eq!(assert_reparse_stable("COMMIT WORK AND CHAIN"), "COMMIT AND CHAIN");
    assert_roundtrip("COMMIT RELEASE");
    assert_eq!(
        assert_reparse_stable("COMMIT WORK AND NO CHAIN NO RELEASE"),
        "COMMIT"
    );
    syntax_error_any("COMMIT AND CHAIN RELEASE");
    syntax_error_any("COMMIT WORK AND CHAIN RELEASE");

    let t = parse_ok("SAVEPOINT a");
    match only_stmt(&t) {
        Statement::Savepoint(s) => {
            assert_eq!(s.name, "a");
            assert_eq!(s.offset, 0);
        }
        other => panic!("expected Savepoint, got {other:?}"),
    }
    assert_roundtrip("SAVEPOINT a");
    let t = parse_ok("RELEASE SAVEPOINT a");
    match only_stmt(&t) {
        Statement::ReleaseSavepoint(s) => {
            assert_eq!(s.name, "a");
            assert_eq!(s.offset, 0);
        }
        other => panic!("expected ReleaseSavepoint, got {other:?}"),
    }
    assert_roundtrip("RELEASE SAVEPOINT a");
    syntax_error_any("RELEASE a");
}

// ---------------------------------------------------------------------------
// 8. 关键字冲突回归：非保留字可裸写，保留字仍拒绝
// ---------------------------------------------------------------------------

#[test]
fn keyword_conflict_regressions() {
    // 非保留字 token 经 Identifier 仍可作列/表名；canonical 统一反引号化。
    let sql = "SELECT work, relay, channel, export, fast, changed, upgrade, user_resources, hosts, status, logs, privileges, flush, prepare, execute, deallocate, do, truncate, start, rollback, begin, commit, savepoint FROM t";
    let canonical = "SELECT `work`, `relay`, `channel`, `export`, `fast`, `changed`, `upgrade`, `user_resources`, `hosts`, `status`, `logs`, `privileges`, `flush`, `prepare`, `execute`, `deallocate`, `do`, `truncate`, `start`, `rollback`, `begin`, `commit`, `savepoint` FROM t";
    assert_eq!(assert_reparse_stable(sql), canonical);
    assert_roundtrip(canonical);

    let sql2 = "SELECT relay FROM channel";
    assert_eq!(assert_reparse_stable(sql2), "SELECT `relay` FROM `channel`");
    assert_roundtrip("SELECT `relay` FROM `channel`");

    // 保留字裸写列名仍为语法错误（与 MySQL 26.10 一致）。
    for sql in [
        "SELECT use FROM t",
        "SELECT grant FROM t",
        "SELECT lock FROM t",
        "SELECT unlock FROM t",
        "SELECT release FROM t",
        "SELECT load FROM t",
        "SELECT call FROM t",
        "SELECT analyze FROM t",
        "SELECT check FROM t",
        "SELECT infile FROM t",
        "SELECT lines FROM t",
        "SELECT read FROM t",
        "SELECT write FROM t",
        "SELECT optimizer_costs FROM t",
        "SELECT trigger FROM t",
        "SELECT usage FROM t",
    ] {
        syntax_error_any(sql);
    }

    // 既有 SHOW 诊断面不受 `SLAVE` 词法化影响。
    syntax_error_span("SHOW SLAVE STATUS", 5, 10);
}

// ---------------------------------------------------------------------------
// 9. regress 样本全部 utility 行（223 条，DELIMITER 客户端命令除外）往返稳定
// ---------------------------------------------------------------------------

#[test]
fn all_utility_regress_rows_parse_and_roundtrip_stably() {
    use serde_json::Value;
    let v: Value =
        serde_json::from_str(include_str!("corpus/my_regress_sample.json")).expect("sample json");
    let words = [
        "EXECUTE", "PREPARE", "DEALLOCATE", "ANALYZE", "FLUSH", "USE", "CALL", "DO", "LOAD",
        "TRUNCATE", "GRANT", "CHECK", "LOCK", "UNLOCK", "START", "ROLLBACK",
    ];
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
        if !words.contains(&first.as_str()) {
            continue;
        }
        checked += 1;
        let a = match parse(sql) {
            Ok(t) => t,
            Err(e) => {
                bad.push(format!("parse {sql:?}: {e}"));
                continue;
            }
        };
        let text = unparse(&a);
        if text.contains("/* unsupported") {
            bad.push(format!("marker {sql:?} => {text:?}"));
            continue;
        }
        let b = match parse(&text) {
            Ok(t) => t,
            Err(e) => {
                bad.push(format!("reparse {sql:?} => {text:?}: {e}"));
                continue;
            }
        };
        let text2 = unparse(&b);
        if text2 != text {
            bad.push(format!("not idempotent {sql:?} => {text:?} => {text2:?}"));
            continue;
        }
        if b != parse(&text2).unwrap() {
            bad.push(format!("canonical AST unstable {sql:?} => {text:?}"));
        }
    }
    assert_eq!(checked, 223, "regress utility row count changed");
    assert!(
        bad.is_empty(),
        "{} regress utility rows failed:\n{}",
        bad.len(),
        bad.join("\n")
    );
}

#[test]
fn utility_statements_lower_as_explicit_unsupported() {
    for sql in [
        "USE test",
        "PREPARE s FROM 'SELECT 1'",
        "ANALYZE TABLE t",
        "FLUSH STATUS",
        "GRANT SELECT ON t TO u@h",
        "START TRANSACTION",
        "CHECK TABLE t",
    ] {
        assert!(
            dendro_parse::lowering::my::parse_my_to_ssa(sql).is_err(),
            "new utility statement must be explicit unsupported in lowering: {sql}"
        );
    }
}
