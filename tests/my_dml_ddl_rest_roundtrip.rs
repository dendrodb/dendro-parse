//! MySQL DDL 剩余 + 变量/参数片 golden（2026-12-13 第十八片）：
//! DML 剩余转正（`LOW_PRIORITY`/`HIGH_PRIORITY`/`DELAYED` 修饰 INSERT/
//! UPDATE/REPLACE、`PARTITION (…)` 目标分区与 SELECT 源、`VALUES (DEFAULT)`/
//! `SET col = DEFAULT`）、DDL 剩余（ALTER TABLE 的 MODIFY/CHANGE/DROP
//! 全族/RENAME/ALTER COLUMN、`CREATE TABLE … LIKE`、`CREATE INDEX … USING
//! BTREE|HASH`、`DROP INDEX … ON`、视图修饰 `ALGORITHM`/`SQL SECURITY`）、
//! 变量/参数（`@var`、`@@[global.|session.]var`、`?` 占位符、`SET @a = 1`/
//! `SET @@x = 1` 语句）。
//!
//! 每个正例都断言 canonical unparse 与 `parse -> unparse -> parse` 的 AST
//! （含字节 offset）同构；负例断言仍不支持的形态保持显式 Unsupported /
//! Syntax（不静默丢语义）。
//!
//! 账本：`docs/ACTION-TRANSLATION-MYSQL.md` §3.17。

use dendro_parse::dialect::my::ast::{
    AlterTableSpec, AlterTableStmt, AlterTableType, ColumnPositionType, CreateTableStmt,
    CreateViewStmt, DefaultExpr, DropIndexStmt, Expr, InsertStmt, ParamMarkerExpr, ParseTree,
    Priority, SelectStmt, SetStmt, Statement, TableName, UpdateStmt, VariableExpr, ViewAlgorithm,
    ViewSecurity,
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

fn only_insert(tree: &ParseTree) -> &InsertStmt {
    match only_stmt(tree) {
        Statement::Insert(i) => i,
        other => panic!("expected Insert, got {other:?}"),
    }
}

fn only_update(tree: &ParseTree) -> &UpdateStmt {
    match only_stmt(tree) {
        Statement::Update(u) => u,
        other => panic!("expected Update, got {other:?}"),
    }
}

fn only_alter(tree: &ParseTree) -> &AlterTableStmt {
    match only_stmt(tree) {
        Statement::AlterTable(a) => a,
        other => panic!("expected AlterTable, got {other:?}"),
    }
}

fn only_create_table(tree: &ParseTree) -> &CreateTableStmt {
    match only_stmt(tree) {
        Statement::CreateTable(c) => c,
        other => panic!("expected CreateTable, got {other:?}"),
    }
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

fn syntax_error(sql: &str, start: usize, end: usize) {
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

// ---------------------------------------------------------------------------
// DML 剩余：priority
// ---------------------------------------------------------------------------

#[test]
fn insert_replace_priority() {
    let sql = "INSERT LOW_PRIORITY INTO t VALUES (1)";
    let t = parse_ok(sql);
    let ins = only_insert(&t);
    assert_eq!(ins.priority, Priority::LowPriority);
    assert_eq!(ins.offset, 0);
    assert_roundtrip(sql);

    let sql = "INSERT HIGH_PRIORITY INTO t (a) VALUES (1)";
    assert_eq!(only_insert(&parse_ok(sql)).priority, Priority::HighPriority);
    assert_roundtrip(sql);

    // REPLACE 同节点（InsertStmt.IsReplace + priority）。
    let sql = "REPLACE DELAYED INTO t VALUES (1)";
    let parsed = parse_ok(sql);
    let ins = only_insert(&parsed);
    assert!(ins.is_replace);
    assert_eq!(ins.priority, Priority::DelayedPriority);
    assert_roundtrip(sql);

    let sql = "REPLACE LOW_PRIORITY INTO t (a) SELECT 1";
    let parsed = parse_ok(sql);
    let ins = only_insert(&parsed);
    assert_eq!(ins.priority, Priority::LowPriority);
    assert!(ins.select.is_some());
    assert_roundtrip(sql);

    // 片 37 MySQL 对齐：REPLACE 不接受 HIGH_PRIORITY（1064；span = 优先级
    // token）；DELAYED/LOW_PRIORITY 仍接受（见上）。
    syntax_error("REPLACE HIGH_PRIORITY INTO t VALUES (1)", 8, 21);
}

#[test]
fn update_priority_with_ignore_and_limit() {
    // canonical 顺序：UPDATE <priority> <IGNORE> tbl（MySQL 26.10 UPDATE 只
    // 接受 LOW_PRIORITY）。
    let sql = "UPDATE LOW_PRIORITY IGNORE t SET a = 1";
    let parsed = parse_ok(sql);
    let u = only_update(&parsed);
    assert_eq!(u.priority, Priority::LowPriority);
    assert!(u.ignore_err);
    assert_roundtrip(sql);

    let sql = "UPDATE LOW_PRIORITY t SET a = 1 LIMIT 1";
    let parsed = parse_ok(sql);
    let u = only_update(&parsed);
    assert_eq!(u.priority, Priority::LowPriority);
    assert!(u.limit.is_some());
    assert_roundtrip(sql);

    // 片 37 MySQL 对齐：HIGH_PRIORITY/DELAYED 不是 MySQL 26.10 UPDATE
    // 修饰词（1064；span = 优先级 token）。
    syntax_error("UPDATE HIGH_PRIORITY t SET a = 1 WHERE b = 2", 7, 20);
    syntax_error("UPDATE DELAYED t SET a = 1 LIMIT 1", 7, 14);
}

// ---------------------------------------------------------------------------
// DML 剩余：PARTITION 选择
// ---------------------------------------------------------------------------

#[test]
fn insert_partition_clause() {
    let sql = "INSERT INTO t PARTITION (p0, p1) VALUES (1)";
    let parsed = parse_ok(sql);
    let ins = only_insert(&parsed);
    assert_eq!(ins.partition_names, vec!["p0", "p1"]);
    // 分区清单在 InsertStmt 上（上游动作同位），内层 TableName 为空。
    let tn = ins.table.table_refs.left.as_ref().unwrap();
    match tn.as_ref() {
        dendro_parse::dialect::my::ast::ResultSetNode::TableSource(ts) => match ts.source.as_ref() {
            dendro_parse::dialect::my::ast::ResultSetNode::TableName(t) => {
                assert!(t.partition_names.is_empty(), "INSERT partition lives on InsertStmt");
            }
            other => panic!("expected TableName, got {other:?}"),
        },
        other => panic!("expected TableSource, got {other:?}"),
    }
    assert_roundtrip(sql);

    let sql = "INSERT INTO t PARTITION (p0) SELECT 1";
    let parsed = parse_ok(sql);
    let ins = only_insert(&parsed);
    assert_eq!(ins.partition_names, vec!["p0"]);
    assert!(ins.select.is_some());
    assert_roundtrip(sql);
}

#[test]
fn select_delete_update_partition_on_table_name() {
    // SELECT/DELETE/UPDATE 路径：分区选择写进 TableName.PartitionNames。
    let sql = "SELECT * FROM t PARTITION (p0, p1) WHERE a = 1";
    let t = parse_ok(sql);
    let sel = match only_stmt(&t) {
        Statement::Select(s) => s,
        other => panic!("expected Select, got {other:?}"),
    };
    let from = sel.from.as_ref().expect("FROM");
    let ts = match from.table_refs.left.as_deref().expect("left") {
        dendro_parse::dialect::my::ast::ResultSetNode::TableSource(ts) => ts,
        other => panic!("expected TableSource, got {other:?}"),
    };
    let tn = match ts.source.as_ref() {
        dendro_parse::dialect::my::ast::ResultSetNode::TableName(t) => t,
        other => panic!("expected TableName, got {other:?}"),
    };
    assert_eq!(tn.partition_names, vec!["p0", "p1"]);
    // 偏移仍取表名起点。
    assert_eq!(tn.name, "t");
    assert_eq!(ts.offset, 14);
    assert_roundtrip(sql);

    let sql = "DELETE FROM t PARTITION (p0) WHERE a = 1";
    assert_roundtrip(sql);

    let sql = "UPDATE t PARTITION (p0) SET a = 1 WHERE b = 2";
    assert_roundtrip(sql);

    let sql = "SELECT * FROM t PARTITION (p0)";
    assert_roundtrip(sql);
}

// ---------------------------------------------------------------------------
// DML 剩余：VALUES (DEFAULT) / SET col = DEFAULT
// ---------------------------------------------------------------------------

#[test]
fn default_value_marker() {
    let sql = "INSERT INTO t (a, b) VALUES (1, DEFAULT)";
    let parsed = parse_ok(sql);
    let ins = only_insert(&parsed);
    let row = &ins.lists[0];
    assert!(matches!(row[0], Expr::ValueExpr(_)));
    match &row[1] {
        Expr::DefaultExpr(DefaultExpr { name: None, offset }) => {
            assert_eq!(*offset, 32);
        }
        other => panic!("expected DefaultExpr, got {other:?}"),
    }
    assert_roundtrip(sql);

    let sql = "INSERT INTO t SET a = DEFAULT";
    let parsed = parse_ok(sql);
    let ins = only_insert(&parsed);
    assert!(ins.setlist);
    assert!(matches!(ins.lists[0][0], Expr::DefaultExpr(_)));
    assert_roundtrip(sql);

    let sql = "INSERT INTO t VALUES (DEFAULT)";
    assert_roundtrip(sql);
}

// ---------------------------------------------------------------------------
// DDL 剩余：ALTER TABLE 全族
// ---------------------------------------------------------------------------

#[test]
fn alter_modify_change_with_position() {
    let sql = "ALTER TABLE t MODIFY COLUMN a INT";
    let parsed = parse_ok(sql);
    let a = only_alter(&parsed);
    assert_eq!(a.specs.len(), 1);
    assert_eq!(a.specs[0].tp, AlterTableType::ModifyColumn);
    assert_eq!(a.specs[0].offset, 14);
    assert!(a.specs[0].position.is_none());
    assert_roundtrip(sql);

    let sql = "ALTER TABLE t MODIFY a BIGINT AFTER b";
    let parsed = parse_ok(sql);
    let a = only_alter(&parsed);
    let pos = a.specs[0].position.as_ref().expect("AFTER");
    assert_eq!(pos.tp, ColumnPositionType::After);
    assert_eq!(pos.relative_column, "b");
    // `MODIFY` 无 COLUMN 归一为 `MODIFY COLUMN`。
    assert_reparse_stable(sql);

    // 片 37 MySQL 对齐：MySQL 26.10 MODIFY/CHANGE COLUMN 不支持 IF EXISTS
    // （1064；span = IF EXISTS）。
    syntax_error("ALTER TABLE t MODIFY COLUMN IF EXISTS a INT NOT NULL", 28, 37);

    let sql = "ALTER TABLE t CHANGE COLUMN a b INT FIRST";
    let parsed = parse_ok(sql);
    let a = only_alter(&parsed);
    assert_eq!(a.specs[0].tp, AlterTableType::ChangeColumn);
    let old = a.specs[0].old_column_name.as_ref().expect("old col");
    assert_eq!(old.name, "a");
    assert_eq!(a.specs[0].new_columns[0].name.name, "b");
    let pos = a.specs[0].position.as_ref().expect("FIRST");
    assert_eq!(pos.tp, ColumnPositionType::First);
    assert_roundtrip(sql);

    let sql = "ALTER TABLE t CHANGE a b INT AFTER c";
    assert_reparse_stable(sql);
}

#[test]
fn alter_add_position_now_supported() {
    // DDL 片遗留的 ADD 列位置拒绝一并转正（同一 ColumnPosition 规则）。
    let sql = "ALTER TABLE t ADD COLUMN a INT FIRST";
    let parsed = parse_ok(sql);
    let a = only_alter(&parsed);
    assert_eq!(a.specs[0].tp, AlterTableType::AddColumns);
    assert_eq!(
        a.specs[0].position.as_ref().expect("FIRST").tp,
        ColumnPositionType::First
    );
    assert_roundtrip(sql);

    let sql = "ALTER TABLE t ADD COLUMN b INT AFTER a";
    assert_roundtrip(sql);
    assert_reparse_stable("ALTER TABLE t ADD b INT AFTER a");

}

#[test]
fn alter_drop_family() {
    for (sql, tp, name) in [
        ("ALTER TABLE t DROP PRIMARY KEY", AlterTableType::DropPrimaryKey, ""),
        ("ALTER TABLE t DROP INDEX i", AlterTableType::DropIndex, "i"),
        ("ALTER TABLE t DROP FOREIGN KEY fk", AlterTableType::DropForeignKey, "fk"),
        ("ALTER TABLE t DROP CHECK c", AlterTableType::DropCheck, "c"),
        ("ALTER TABLE t DROP CHECK c", AlterTableType::DropCheck, "c"),
    ] {
        let parsed = parse_ok(sql);
    let a = only_alter(&parsed);
        assert_eq!(a.specs[0].tp, tp, "{sql:?}");
        assert_eq!(a.specs[0].name, name, "{sql:?}");
        assert_roundtrip(sql);
    }

    // KEY 拼写同一节点（canonical 归一 DROP INDEX）；片 37：MySQL 26.10
    // DROP INDEX/KEY 不支持 IF EXISTS（1064；span = IF EXISTS）。
    let sql = "ALTER TABLE t DROP KEY i";
    let parsed = parse_ok(sql);
    let a = only_alter(&parsed);
    assert_eq!(a.specs[0].tp, AlterTableType::DropIndex);
    assert!(!a.specs[0].if_exists);
    assert_reparse_stable(sql);
    assert_eq!(unparse(&parsed), "ALTER TABLE t DROP INDEX i");
    syntax_error("ALTER TABLE t DROP KEY IF EXISTS i", 23, 32);
}

#[test]
fn alter_rename_family() {
    let sql = "ALTER TABLE t RENAME TO t2";
    let parsed = parse_ok(sql);
    let a = only_alter(&parsed);
    assert_eq!(a.specs[0].tp, AlterTableType::RenameTable);
    let new_table = a.specs[0].new_table.as_ref().expect("new table");
    assert_eq!(new_table.name, "t2");
    assert_roundtrip(sql);

    // `RENAME = t2` / `RENAME AS t2` 归一为 `RENAME TO`。
    assert_reparse_stable("ALTER TABLE t RENAME = t2");
    assert_reparse_stable("ALTER TABLE t RENAME AS s.t2");
    assert_eq!(unparse(&parse_ok("ALTER TABLE t RENAME AS s.t2")), "ALTER TABLE t RENAME TO s.t2");

    let sql = "ALTER TABLE t RENAME COLUMN a TO b";
    let parsed = parse_ok(sql);
    let a = only_alter(&parsed);
    assert_eq!(a.specs[0].tp, AlterTableType::RenameColumn);
    assert_eq!(a.specs[0].old_column_name.as_ref().unwrap().name, "a");
    assert_eq!(a.specs[0].new_column_name.as_ref().unwrap().name, "b");
    assert_roundtrip(sql);

    // RENAME INDEX/KEY 同节点（canonical 输出 INDEX）。
    let sql = "ALTER TABLE t RENAME INDEX i TO i2";
    assert_roundtrip(sql);
    let sql = "ALTER TABLE t RENAME KEY i TO i2";
    assert_reparse_stable(sql);
    assert_eq!(unparse(&parse_ok(sql)), "ALTER TABLE t RENAME INDEX i TO i2");
}

#[test]
fn alter_column_set_drop_default() {
    let sql = "ALTER TABLE t ALTER COLUMN a SET DEFAULT 5";
    let parsed = parse_ok(sql);
    let a = only_alter(&parsed);
    assert_eq!(a.specs[0].tp, AlterTableType::AlterColumn);
    let col = &a.specs[0].new_columns[0];
    assert_eq!(col.name.name, "a");
    assert!(col.tp.tp == dendro_parse::dialect::my::ast::FieldTypeTp::Tiny, "无类型形态 tp 为零值 Tiny");
    assert_eq!(col.options.len(), 1);
    assert!(matches!(col.options[0].expr, Some(Expr::ValueExpr(_))));
    assert_roundtrip(sql);

    let sql = "ALTER TABLE t ALTER COLUMN a SET DEFAULT (1 + 2)";
    let parsed = parse_ok(sql);
    let a = only_alter(&parsed);
    // 显式括号承载为 ParenthesesExpr（canonical 重建 `SET DEFAULT (…)`）。
    assert!(matches!(
        a.specs[0].new_columns[0].options[0].expr,
        Some(Expr::ParenthesesExpr(_))
    ));
    assert_roundtrip(sql);

    let sql = "ALTER TABLE t ALTER COLUMN a DROP DEFAULT";
    let parsed = parse_ok(sql);
    let a = only_alter(&parsed);
    assert!(a.specs[0].new_columns[0].options.is_empty());
    assert_roundtrip(sql);
}

// ---------------------------------------------------------------------------
// DDL 剩余：CREATE TABLE … LIKE / CREATE INDEX USING / DROP INDEX
// ---------------------------------------------------------------------------

#[test]
fn create_table_like() {
    let sql = "CREATE TABLE t2 LIKE t1";
    let parsed = parse_ok(sql);
    let c = only_create_table(&parsed);
    assert_eq!(c.table.name, "t2");
    let refer = c.refer_table.as_ref().expect("LIKE source");
    assert_eq!(refer.name, "t1");
    assert!(c.cols.is_empty() && c.constraints.is_empty());
    assert!(c.select.is_none());
    assert_roundtrip(sql);

    // `LIKE (t1)` 括号不进 AST（canonical 去括号）。
    let sql = "CREATE TABLE IF NOT EXISTS s.t2 (LIKE s.t1)";
    let parsed = parse_ok(sql);
    let c = only_create_table(&parsed);
    assert!(c.if_not_exists);
    assert_eq!(c.refer_table.as_ref().unwrap().schema, "s");
    assert_reparse_stable(sql);
}

#[test]
fn create_index_using_btree_hash() {
    let sql = "CREATE INDEX i USING BTREE ON t (a)";
    let parsed = parse_ok(sql);
    match only_stmt(&parsed) {
        Statement::CreateIndex(c) => {
            assert_eq!(c.index_type, dendro_parse::dialect::my::ast::IndexType::Btree);
        }
        other => panic!("expected CreateIndex, got {other:?}"),
    }
    assert_roundtrip(sql);

    assert_eq!(
        only_create_table(&parse_ok("CREATE TABLE t (a INT)")).table.name,
        "t"
    );

    // IndexOption 位置的 USING 归一到 ON 之前的 IndexTypeOpt 位置。
    let sql = "CREATE UNIQUE INDEX i USING HASH ON t (a)";
    assert_roundtrip(sql);
}

#[test]
fn drop_index_on_table() {
    let sql = "DROP INDEX i ON t";
    let parsed = parse_ok(sql);
    match only_stmt(&parsed) {
        Statement::DropIndex(d) => {
            assert_eq!(d.index_name, "i");
            assert_eq!(d.table.name, "t");
            assert!(!d.if_exists);
            assert_eq!(d.offset, 0);
        }
        other => panic!("expected DropIndex, got {other:?}"),
    }
    assert_roundtrip(sql);

    // 片 37 MySQL 对齐：MySQL 26.10 DROP INDEX 不支持 IF EXISTS（1064；
    // span = IF EXISTS）。
    syntax_error("DROP INDEX IF EXISTS i ON t", 11, 20);
}

// ---------------------------------------------------------------------------
// DDL 剩余：视图修饰 ALGORITHM / SQL SECURITY
// ---------------------------------------------------------------------------

#[test]
fn view_modifiers() {
    let sql = "CREATE ALGORITHM = MERGE VIEW v AS SELECT 1";
    let parsed = parse_ok(sql);
    match only_stmt(&parsed) {
        Statement::CreateView(v) => assert_eq!(v.algorithm, ViewAlgorithm::Merge),
        other => panic!("expected CreateView, got {other:?}"),
    }
    assert_roundtrip(sql);

    let sql = "CREATE ALGORITHM = TEMPTABLE VIEW v (a) AS SELECT 1";
    let parsed = parse_ok(sql);
    let v = match only_stmt(&parsed) {
        Statement::CreateView(v) => v,
        other => panic!("expected CreateView, got {other:?}"),
    };
    assert_eq!(v.algorithm, ViewAlgorithm::Temptable);
    assert_eq!(v.cols, vec!["a"]);
    assert_roundtrip(sql);

    let sql = "CREATE OR REPLACE SQL SECURITY INVOKER VIEW v AS SELECT a FROM t";
    let parsed = parse_ok(sql);
    let v = match only_stmt(&parsed) {
        Statement::CreateView(v) => v,
        other => panic!("expected CreateView, got {other:?}"),
    };
    assert_eq!(v.security, ViewSecurity::Invoker);
    assert_eq!(v.algorithm, ViewAlgorithm::Undefined);
    assert!(v.or_replace);
    assert_roundtrip(sql);

    // `ALGORITHM = UNDEFINED` / `SQL SECURITY DEFINER` 与缺省同值（canonical
    // 不输出）。
    assert_reparse_stable("CREATE ALGORITHM = UNDEFINED VIEW v AS SELECT 1");
    assert_reparse_stable("CREATE SQL SECURITY DEFINER VIEW v AS SELECT 1");

    // 集合运算查询体。
    let sql = "CREATE ALGORITHM = MERGE VIEW v AS SELECT 1 UNION SELECT 2";
    assert_roundtrip(sql);
}

// ---------------------------------------------------------------------------
// 变量/参数：@var / @@var / ?
// ---------------------------------------------------------------------------

#[test]
fn user_variable_expr() {
    let sql = "SELECT @a";
    let t = parse_ok(sql);
    let sel = match only_stmt(&t) {
        Statement::Select(s) => s,
        other => panic!("expected Select, got {other:?}"),
    };
    match sel.fields.fields[0].expr.as_ref().expect("expr") {
        Expr::VariableExpr(VariableExpr { name, is_system, offset, .. }) => {
            assert_eq!(name, "a");
            assert!(!*is_system);
            assert_eq!(*offset, 7);
        }
        other => panic!("expected VariableExpr, got {other:?}"),
    }
    assert_roundtrip(sql);

    // 大小写保留（上游 UserVariable 不做 Lower）。
    let sql = "SELECT @Foo FROM t WHERE b = @x";
    assert_roundtrip(sql);
}

#[test]
fn system_variable_expr() {
    // @@global. / @@session. / @@local. / 裸 @@ 四形态（local 归一 session，
    // 名字按上游 Lower）。
    let sql = "SELECT @@global.sql_mode";
    assert_roundtrip(sql);

    let sql = "SELECT @@session.autocommit";
    let t = parse_ok(sql);
    let sel = match only_stmt(&t) {
        Statement::Select(s) => s,
        other => panic!("expected Select, got {other:?}"),
    };
    match sel.fields.fields[0].expr.as_ref().expect("expr") {
        Expr::VariableExpr(v) => {
            assert_eq!(v.name, "autocommit");
            assert!(v.is_system);
            assert!(!v.is_global);
            assert!(v.explicit_scope);
        }
        other => panic!("expected VariableExpr, got {other:?}"),
    }
    assert_roundtrip(sql);

    // `@@LOCAL.x` 归一为 `@@session.x`（上游同一节点）。
    let text = assert_reparse_stable("SELECT @@LOCAL.x");
    assert_eq!(text, "SELECT @@session.x");

    let sql = "SELECT @@x";
    let t = parse_ok(sql);
    let sel = match only_stmt(&t) {
        Statement::Select(s) => s,
        other => panic!("expected Select, got {other:?}"),
    };
    match sel.fields.fields[0].expr.as_ref().expect("expr") {
        Expr::VariableExpr(v) => {
            assert_eq!(v.name, "x");
            assert!(!v.explicit_scope);
        }
        other => panic!("expected VariableExpr, got {other:?}"),
    }
    assert_roundtrip(sql);
}

#[test]
fn param_marker_expr() {
    let sql = "SELECT ?";
    let t = parse_ok(sql);
    let sel = match only_stmt(&t) {
        Statement::Select(s) => s,
        other => panic!("expected Select, got {other:?}"),
    };
    match sel.fields.fields[0].expr.as_ref().expect("expr") {
        Expr::ParamMarkerExpr(ParamMarkerExpr { offset }) => assert_eq!(*offset, 7),
        other => panic!("expected ParamMarkerExpr, got {other:?}"),
    }
    assert_roundtrip(sql);

    let sql = "SELECT ?, 'x'";
    assert_roundtrip(sql);

    let sql = "SELECT * FROM t WHERE a = ? AND b = ?";
    assert_roundtrip(sql);

    // LIMIT ? / LIMIT ?, ?（Limit.Count/Offset 装 ParamMarkerExpr）。
    let sql = "SELECT * FROM t LIMIT ?";
    assert_roundtrip(sql);
    let sql = "SELECT * FROM t LIMIT ?, ?";
    assert_roundtrip(sql);

    // 帧边界 `?`（第十七片仍拒绝，本片转正：FrameBound.Expr = `?`）。
    let sql = "SELECT SUM(a) OVER (ROWS ? PRECEDING) FROM t";
    assert_roundtrip(sql);
}

// ---------------------------------------------------------------------------
// 变量/参数：SET 语句（TiDB ast.SetStmt 子集）
// ---------------------------------------------------------------------------

#[test]
fn set_user_variable_statement() {
    let sql = "SET @a = 1";
    let parsed = parse_ok(sql);
    match only_stmt(&parsed) {
        Statement::Set(s) => {
            assert_eq!(s.offset, 0);
            assert_eq!(s.variables.len(), 1);
            let v = &s.variables[0];
            assert_eq!(v.name, "a");
            assert!(!v.is_system);
            assert!(matches!(v.value, Expr::ValueExpr(_)));
        }
        other => panic!("expected Set, got {other:?}"),
    }
    assert_roundtrip(sql);

    let sql = "SET @a = 1, @b = 'x'";
    let parsed = parse_ok(sql);
    match only_stmt(&parsed) {
        Statement::Set(s) => assert_eq!(s.variables.len(), 2),
        other => panic!("expected Set, got {other:?}"),
    }
    assert_roundtrip(sql);

    // `:=` 同为赋值号（EqOrAssignmentEq；canonical 归一 `=`）。
    let sql = "SET @a := 2";
    assert_reparse_stable(sql);
    assert_eq!(unparse(&parse_ok(sql)), "SET @a = 2");
}

#[test]
fn set_system_variable_statement() {
    // `SET GLOBAL x = 1`（canonical 保留 GLOBAL 拼写）。
    let sql = "SET GLOBAL x = 1";
    let parsed = parse_ok(sql);
    match only_stmt(&parsed) {
        Statement::Set(s) => {
            let v = &s.variables[0];
            assert_eq!(v.name, "x");
            assert!(v.is_system);
            assert!(v.is_global);
        }
        other => panic!("expected Set, got {other:?}"),
    }
    assert_roundtrip(sql);

    // SESSION/LOCAL/@@global./@@session./@@ 全部归一到同一节点：
    // {is_system: true, is_global: false} → canonical 裸 `x = …`。
    assert_reparse_stable("SET SESSION x = 1");
    assert_reparse_stable("SET LOCAL x = 1");
    assert_reparse_stable("SET @@global.x = 1");
    assert_reparse_stable("SET @@session.x = 1");
    assert_reparse_stable("SET @@local.x = 1");
    assert_reparse_stable("SET @@x = 1");

    // `@@global.` 前缀 canonical 归一为 `GLOBAL` 前缀（同一节点）。
    let text = assert_reparse_stable("SET @@global.sql_mode = 'STRICT'");
    assert_eq!(text, "SET GLOBAL sql_mode = 'STRICT'");

    // SetExpr 的 ON/BINARY 字面值（canonical 字符串拼写）。
    assert_reparse_stable("SET autocommit = 'ON'");

    // 值可以是 DEFAULT（ExprOrDefault）。
    assert_reparse_stable("SET @@x = DEFAULT");
}

// ---------------------------------------------------------------------------
// 负例：仍显式拒绝 / 语法错误（带 span）
// ---------------------------------------------------------------------------

#[test]
fn kept_rejections_with_spans() {
    // optimizer hint：无词法通道，词法层显式 Unsupported（span = 整个注释）。
    unsupported("SELECT /*+ USE_INDEX(t) */ 1", "table optimizer hint (/*+ ... */)", 7, 26);
    unsupported(
        "INSERT INTO t VALUES (1) /*+ hint */",
        "table optimizer hint (/*+ ... */)",
        25,
        36,
    );

    // 引号包裹的变量名：上游词法支持（DEFINER user@host 场景），本片不镜像。
    match parse("SELECT @'a b'") {
        Err(ParseError::Unsupported { production, span }) => {
            assert_eq!(production, "quoted variable name (@\"...\" / @`...`)");
            assert_eq!((span.start.offset, span.end.offset), (7, 13));
        }
        other => panic!("expected Unsupported, got {other:?}"),
    }

    // DEFINER（auth.UserIdentity）不可表达——保持精确拒绝。
    unsupported("CREATE DEFINER = CURRENT_USER VIEW v AS SELECT 1", "VIEW DEFINER", 7, 14);

    // 第十九片：`SET NAMES …` / `SET CHARACTER SET …` 转直译（特殊名
    // "SetNAMES"/"SetCharset" 进 AST，正例见 `my_ddl_rest_roundtrip.rs`）；
    // `SET PASSWORD` / `SET TRANSACTION` 等其余 SET 族仍拒绝（见上）。

    // DROP HYPO INDEX（TiDB 假想索引）：HYPO 未词法化 → 语法错误（span
    // = HYPO；`DropIndexStmt` 的 HYPO 拒绝臂为防线）。
    syntax_error("DROP HYPO INDEX i ON t", 5, 9);
}

#[test]
fn syntax_boundaries_with_spans() {
    // RTREE 未入 IndexType 子集且未词法化 → 语法错误（span = RTREE）。
    syntax_error("CREATE INDEX i USING RTREE ON t (a)", 21, 26);
    // DROP INDEX 必须 ON tbl。
    syntax_error("DROP INDEX i", 11, 12);
    // ALTER DROP INDEX 必须带索引名。
    syntax_error("ALTER TABLE t DROP INDEX", 19, 24);
    // ALTER COLUMN SET DEFAULT 必须带值。
    syntax_error("ALTER TABLE t ALTER COLUMN a SET DEFAULT", 33, 40);
    // CREATE TABLE LIKE 必须带源表。
    syntax_error("CREATE TABLE t LIKE", 15, 19);
    // PARTITION 清单非空。
    syntax_error("SELECT * FROM t PARTITION ()", 27, 28);
    // 裸 `@` / `@@`（无名字）是语法错误。
    syntax_error("SELECT 1 @", 9, 10);
    // `@a` 不能出现在 UPDATE 左值（Assignment 左值是 ColumnName）。
    syntax_error("UPDATE t SET @a := 1 WHERE b = 2", 13, 15);
    // `?` 不能作为列定义。
    syntax_error("CREATE TABLE t (? INT)", 16, 17);
}

#[test]
fn roundtrip_mixed_statements() {
    // 多语句混合（新形态 + 既有形态）。
    let sql = "SET @a = 1; INSERT LOW_PRIORITY INTO t PARTITION (p0) VALUES (DEFAULT); \
               SELECT * FROM t LIMIT ?";
    let tree = parse_ok(sql);
    assert_eq!(tree.stmts.len(), 3);
    let text = unparse(&tree);
    let re = parse_ok(&text);
    assert_eq!(unparse(&re), text, "unparse is not a fixed point");
    assert_eq!(re, parse_ok(&text));
}
