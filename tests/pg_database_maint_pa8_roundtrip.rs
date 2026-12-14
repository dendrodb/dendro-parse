//! PP10b 第二十八片 golden：数据库 / 表空间 / 统计 / 维护族（PA8）。
//!
//! 断言口径（与上游 PG 16 `gram.y` / `parsenodes.h` 对齐）：
//! - `CREATE DATABASE name [WITH] createdb_opt_list`（`CreatedbStmt{dbname,
//!   options}`，options = `createdb_opt_items` 的 `DefElem` 列表：
//!   `makeDefElem(createdb_opt_name, …, @1)` 键名照录——`owner`/`template`/
//!   `encoding`/`location`/`tablespace`/`connection_limit`（关键字臂）与
//!   `IDENT` 裸名；`opt_boolean_or_string` 值 = 裸 `Node::String`（上游
//!   `makeString`）、`NumericOnly` 值 = `Node::AConst`、`DEFAULT` 值 =
//!   `Node::Empty`（上游 NULL））；
//! - `ALTER DATABASE name [WITH] createdb_opt_list` /
//!   `ALTER DATABASE name SET TABLESPACE name`（同 `AlterDatabaseStmt`，
//!   后者 options = `[DefElem("tablespace", String)]`——canonical 取
//!   `SET TABLESPACE` 形态）；`ALTER DATABASE name REFRESH COLLATION
//!   VERSION`（独立节点 `AlterDatabaseRefreshCollStmt`，上游同）；
//! - `ALTER DATABASE name SET|RESET …`（`AlterDatabaseSetStmt{dbname,
//!   setstmt}`，复用第二十片 `SetResetClause` 的 `VariableSetStmt` 面）；
//! - `DROP DATABASE [IF EXISTS] name [(options)]`（`DropdbStmt{dbname,
//!   missing_ok, options}`，无选项形态 options = NIL；`FORCE` =
//!   `DefElem("force", NULL)`）；
//! - `CREATE TABLESPACE name [OWNER RoleSpec] LOCATION 'path'`
//!   （`CreateTableSpaceStmt`；LOCATION 服务端路径 AST 镜像原样——PA8
//!   讨论项；`WITH (reloptions)` 维持 `opt_reloptions` 门既有拒绝）；
//! - `ALTER TABLESPACE name SET|RESET reloptions`
//!   （`AlterTableSpaceOptionsStmt{tablespacename, options, isReset}`）；
//! - `DROP TABLESPACE [IF EXISTS] name`（`DropTableSpaceStmt`）；
//! - `CREATE STATISTICS [IF NOT EXISTS] name [(types)] ON params FROM rels`
//!   （`CreateStatsStmt{defnames, stat_types, exprs, relations,
//!   stxcomment = NULL, if_not_exists}`；`stats_param` → `StatsElem{name,
//!   expr}`——列名臂 name 有值、表达式臂 expr 有值）；
//! - `ALTER STATISTICS [IF EXISTS] name SET STATISTICS <n>`
//!   （`AlterStatsStmt{defnames, missing_ok, stxstattarget}`）；
//! - `DROP [IF EXISTS] STATISTICS name[, …]`（`DropStmt
//!   {OBJECT_STATISTIC_EXT}`，objects = any_name 列表）；
//! - `CLUSTER [(opts)] [table [USING index]]`（`ClusterStmt{relation,
//!   indexname, params}`；`opt_verbose` 短形与 `'(' VERBOSE ')'` 括号形同
//!   AST（arg = NULL 的 `verbose` `DefElem`）；pre-8.3 `CLUSTER index ON
//!   table` 与 `USING` 形态同节点——canonical 取 `table USING index`）；
//! - `REINDEX [(opts)] {INDEX|TABLE} name [CONCURRENTLY] |
//!   SCHEMA name | {DATABASE|SYSTEM} [name]`（`ReindexStmt{kind, relation,
//!   name, params}`；`CONCURRENTLY` = params 尾部 `DefElem
//!   ("concurrently", NULL)`；`REINDEX SYSTEM` 的 name = NULL）；
//! - `CHECKPOINT`（`CheckPointStmt` 叶节点）；
//! - `LOAD 'file'`（`LoadStmt{filename}`）；
//! - `ALTER SYSTEM SET|RESET …`（`AlterSystemStmt{setstmt}`，setstmt 复用
//!   `generic_set`/`generic_reset` 的 `VariableSetStmt` 产物）。
//!
//! canonical 化要点：`WITH`（opt_with）/`opt_equal`（`=`）无 AST 痕迹 →
//! 省略；createdb 字符串值渲染单引号字面量（裸词/双引号形态经词法器
//! downcase 丢大小写）；`CLUSTER VERBOSE` 短形 → `'("verbose")'` 括号形
//! （与 VACUUM/EXPLAIN 渲染一致）；pre-8.3 `ON` 形态 → `USING` 形态；
//! `REINDEX` 的 CONCURRENTLY 按语法位置（目标关键字后、对象名前）还原。
//!
//! 保留拒绝（本仓口径）：`CREATE TABLESPACE … WITH (reloptions)`（沿用
//! `opt_reloptions` 门——与 `CREATE TABLE` 共享规则）；`DROP DATABASE …
//! WITH (options)` 与 `(options)` 同 AST → canonical 省略 WITH。

use dendro_parse::pg::ast::{
    AlterDatabaseRefreshCollStmt, AlterDatabaseSetStmt, AlterDatabaseStmt, AlterStatsStmt,
    AlterSystemStmt, ClusterStmt, CreateStatsStmt, CreateTableSpaceStmt, CreatedbStmt, DefElem,
    DropdbStmt, DropStmt, DropTableSpaceStmt, LoadStmt, Node, ObjectType, ParseTree,
    ReindexObjectType, ReindexStmt, StatsElem, VariableSetKind,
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

fn syntax_error(src: &str) -> (String, usize, usize) {
    let err = parse(src).expect_err(&format!("expected parse error for {src:?}"));
    match err {
        ParseError::Syntax { message, span } => (message, span.start.offset, span.end.offset),
        other => panic!("expected Syntax for {src:?}, got {other:?}"),
    }
}

/// canonical 输入的完整口径：`parse -> unparse` 逐字节一致，且
/// `parse -> unparse -> parse` 的 AST（含字节位置）同构、二次 unparse 不动点。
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

/// 非 canonical 输入：断言 canonical 化输出文本，并验证输出文本是稳定不动点。
fn assert_canonical(src: &str, want: &str) -> ParseTree {
    let first = parse(src).unwrap_or_else(|e| panic!("parse failed for {src:?}: {e}"));
    let rendered = unparse(&first);
    assert_eq!(rendered, want, "canonical form for {src:?}");
    let second = parse(&rendered).unwrap_or_else(|e| panic!("reparse failed for {rendered:?}: {e}"));
    assert_eq!(unparse(&second), rendered, "canonical not idempotent");
    first
}

fn def_elem<'a>(options: &'a [Node], defname: &str) -> &'a DefElem {
    options
        .iter()
        .find_map(|o| match o {
            Node::DefElem(d) if d.defname == defname => Some(d.as_ref()),
            _ => None,
        })
        .unwrap_or_else(|| panic!("option {defname} missing in {options:?}"))
}

fn option_string(d: &DefElem) -> &str {
    let Node::String(s) = d.arg.as_ref() else {
        panic!("expected string arg for {}", d.defname);
    };
    s
}

fn option_int(d: &DefElem) -> i64 {
    let Node::AConst(c) = d.arg.as_ref() else {
        panic!("expected numeric arg for {}", d.defname);
    };
    c.ival
}

// ------------------------------------------------------------ CREATE DATABASE

#[test]
fn create_database_forms() {
    // 最小形态：无选项（opt_with / createdb_opt_list 双空）。
    let t = roundtrip_canonical("CREATE DATABASE db1");
    let Node::CreatedbStmt(c) = stmt(&t) else {
        panic!("expected CreatedbStmt");
    };
    assert_eq!(c.dbname, "db1");
    assert!(c.options.is_empty());

    // WITH 关键字无 AST 痕迹 → canonical 省略；选项按书写顺序保留。
    let t = assert_canonical(
        "CREATE DATABASE db1 WITH OWNER u1 ENCODING 'UTF8'",
        "CREATE DATABASE db1 OWNER 'u1' ENCODING 'UTF8'",
    );
    let Node::CreatedbStmt(c) = stmt(&t) else {
        panic!("expected CreatedbStmt");
    };
    assert_eq!(c.dbname, "db1");
    assert_eq!(c.options.len(), 2);
    assert_eq!(option_string(def_elem(&c.options, "owner")), "u1");
    assert_eq!(option_string(def_elem(&c.options, "encoding")), "UTF8");

    // 关键字臂选项名照录：CONNECTION LIMIT → "connection_limit"（两词
    // 关键字），数值实参走 NumericOnly（AConst.ival）；`=`（opt_equal）
    // 无 AST 痕迹 → canonical 省略。
    let t = assert_canonical(
        "CREATE DATABASE db1 CONNECTION LIMIT = 10 LOCATION = '/data/db1'",
        "CREATE DATABASE db1 CONNECTION LIMIT 10 LOCATION '/data/db1'",
    );
    let Node::CreatedbStmt(c) = stmt(&t) else {
        panic!("expected CreatedbStmt");
    };
    assert_eq!(option_int(def_elem(&c.options, "connection_limit")), 10);
    assert_eq!(option_string(def_elem(&c.options, "location")), "/data/db1");

    // 全选项族（IDENT 裸名选项 + DEFAULT 形态——arg = Node::Empty = 上游 NULL）。
    let t = roundtrip_canonical(
        "CREATE DATABASE db1 OWNER 'u1' ENCODING 'UTF8' TEMPLATE 'template0' TABLESPACE 'ts1' \
         CONNECTION LIMIT 10 LOCATION '/data/db1' lc_collate 'C' lc_ctype 'C' \
         allow_connections 'true' istrue 'true' isfalse 'false' allow_connections DEFAULT",
    );
    let Node::CreatedbStmt(c) = stmt(&t) else {
        panic!("expected CreatedbStmt");
    };
    assert_eq!(c.options.len(), 12);
    assert_eq!(option_string(def_elem(&c.options, "template")), "template0");
    assert_eq!(option_string(def_elem(&c.options, "tablespace")), "ts1");
    assert_eq!(option_string(def_elem(&c.options, "lc_collate")), "C");
    assert_eq!(option_string(def_elem(&c.options, "istrue")), "true");
    // DEFAULT → arg = NULL（Node::Empty）；同名选项取书写序后者。
    let d = c
        .options
        .iter()
        .rev()
        .find_map(|o| match o {
            Node::DefElem(d) if d.defname == "allow_connections" => Some(d.as_ref()),
            _ => None,
        })
        .expect("second allow_connections");
    assert!(d.arg.is_empty(), "DEFAULT arg must be NULL");
}

// ------------------------------------------------------------ ALTER DATABASE

#[test]
fn alter_database_forms() {
    // [WITH] createdb_opt_list 与 CREATE 同构。
    let t = assert_canonical(
        "ALTER DATABASE db1 WITH is_template 'true'",
        "ALTER DATABASE db1 is_template 'true'",
    );
    let Node::AlterDatabaseStmt(c) = stmt(&t) else {
        panic!("expected AlterDatabaseStmt");
    };
    assert_eq!(c.dbname, "db1");
    assert_eq!(option_string(def_elem(&c.options, "is_template")), "true");

    // SET TABLESPACE 专用形态：options = [DefElem("tablespace", String)]；
    // 与 createdb_opt_list 形态同 AST → canonical 取 SET TABLESPACE。
    let t = assert_canonical(
        "ALTER DATABASE db1 tablespace ts2",
        "ALTER DATABASE db1 SET TABLESPACE ts2",
    );
    let Node::AlterDatabaseStmt(c) = stmt(&t) else {
        panic!("expected AlterDatabaseStmt");
    };
    assert_eq!(option_string(def_elem(&c.options, "tablespace")), "ts2");

    // SET|RESET 复用第二十片 VariableSetStmt 面。
    let t = roundtrip_canonical("ALTER DATABASE db1 SET search_path TO 'public'");
    let Node::AlterDatabaseSetStmt(c) = stmt(&t) else {
        panic!("expected AlterDatabaseSetStmt");
    };
    assert_eq!(c.dbname, "db1");
    let Node::VariableSetStmt(v) = c.setstmt.as_ref() else {
        panic!("expected VariableSetStmt");
    };
    assert_eq!(v.name.as_deref(), Some("search_path"));

    let t = roundtrip_canonical("ALTER DATABASE db1 RESET ALL");
    let Node::AlterDatabaseSetStmt(c) = stmt(&t) else {
        panic!("expected AlterDatabaseSetStmt");
    };
    let Node::VariableSetStmt(v) = c.setstmt.as_ref() else {
        panic!("expected VariableSetStmt");
    };
    assert_eq!(v.kind, VariableSetKind::ResetAll);

    // REFRESH COLLATION VERSION 产出独立节点（上游同）。
    let t = roundtrip_canonical("ALTER DATABASE db1 REFRESH COLLATION VERSION");
    let Node::AlterDatabaseRefreshCollStmt(c) = stmt(&t) else {
        panic!("expected AlterDatabaseRefreshCollStmt");
    };
    assert_eq!(c.dbname, "db1");
}

// ------------------------------------------------------------ DROP DATABASE

#[test]
fn drop_database_forms() {
    let t = roundtrip_canonical("DROP DATABASE db1");
    let Node::DropdbStmt(c) = stmt(&t) else {
        panic!("expected DropdbStmt");
    };
    assert_eq!(c.dbname, "db1");
    assert!(!c.missing_ok);
    assert!(c.options.is_empty(), "no-option form = upstream NULL");

    let t = roundtrip_canonical("DROP DATABASE IF EXISTS db1");
    let Node::DropdbStmt(c) = stmt(&t) else {
        panic!("expected DropdbStmt");
    };
    assert!(c.missing_ok);

    // (FORCE)：options = [DefElem("force", NULL)]；WITH 无 AST 痕迹 → 省略。
    let t = assert_canonical(
        "DROP DATABASE IF EXISTS db1 WITH (FORCE)",
        "DROP DATABASE IF EXISTS db1 (FORCE)",
    );
    let Node::DropdbStmt(c) = stmt(&t) else {
        panic!("expected DropdbStmt");
    };
    assert!(c.missing_ok);
    assert_eq!(c.options.len(), 1);
    assert!(def_elem(&c.options, "force").arg.is_empty());
}

// ------------------------------------------------------------ TABLESPACE

#[test]
fn tablespace_forms() {
    // 最小形态（OptTableSpaceOwner NULL / opt_reloptions NIL）。
    let t = roundtrip_canonical("CREATE TABLESPACE ts1 LOCATION '/data/ts1'");
    let Node::CreateTableSpaceStmt(c) = stmt(&t) else {
        panic!("expected CreateTableSpaceStmt");
    };
    assert_eq!(c.tablespacename, "ts1");
    assert!(c.owner.is_none());
    assert_eq!(c.location, "/data/ts1");
    assert!(c.options.is_empty());

    let t = roundtrip_canonical("CREATE TABLESPACE ts1 OWNER r1 LOCATION '/data/ts1'");
    let Node::CreateTableSpaceStmt(c) = stmt(&t) else {
        panic!("expected CreateTableSpaceStmt");
    };
    let owner = c.owner.as_ref().expect("owner RoleSpec");
    assert_eq!(owner.rolename.as_deref(), Some("r1"));

    // DROP 两形态。
    let t = roundtrip_canonical("DROP TABLESPACE IF EXISTS ts1");
    let Node::DropTableSpaceStmt(c) = stmt(&t) else {
        panic!("expected DropTableSpaceStmt");
    };
    assert_eq!(c.tablespacename, "ts1");
    assert!(c.missing_ok);

    // ALTER SET|RESET reloptions。
    let t = roundtrip_canonical("ALTER TABLESPACE ts1 SET (fillfactor = 70)");
    let Node::AlterTableSpaceOptionsStmt(c) = stmt(&t) else {
        panic!("expected AlterTableSpaceOptionsStmt");
    };
    assert_eq!(c.tablespacename, "ts1");
    assert!(!c.is_reset);
    assert_eq!(c.options.len(), 1);

    let t = roundtrip_canonical("ALTER TABLESPACE ts1 RESET (fillfactor, a.b = 'x')");
    let Node::AlterTableSpaceOptionsStmt(c) = stmt(&t) else {
        panic!("expected AlterTableSpaceOptionsStmt");
    };
    assert!(c.is_reset);
    assert_eq!(c.options.len(), 2);
}

// ------------------------------------------------------------ STATISTICS

#[test]
fn statistics_forms() {
    let t = roundtrip_canonical("CREATE STATISTICS s1 ON a, b FROM t1");
    let Node::CreateStatsStmt(c) = stmt(&t) else {
        panic!("expected CreateStatsStmt");
    };
    assert_eq!(c.defnames, vec![Node::String("s1".into())]);
    assert!(c.stat_types.is_empty());
    assert_eq!(c.exprs.len(), 2);
    assert_eq!(c.relations.len(), 1);
    assert_eq!(c.stxcomment, None);
    assert!(!c.if_not_exists);
    let Node::StatsElem(se) = &c.exprs[0] else {
        panic!("expected StatsElem");
    };
    assert_eq!(se.name.as_deref(), Some("a"));
    assert!(se.expr.is_empty());

    // IF NOT EXISTS + 限定名 + 类型名单 + 表达式参数（括号表达式与纯函数
    // 应用两臂）+ 多关系。
    let t = roundtrip_canonical(
        "CREATE STATISTICS IF NOT EXISTS s.t1 (dependencies, ndistinct) ON a, (a + b), f(x) FROM t1, t2",
    );
    let Node::CreateStatsStmt(c) = stmt(&t) else {
        panic!("expected CreateStatsStmt");
    };
    assert!(c.if_not_exists);
    assert_eq!(
        c.defnames,
        vec![Node::String("s".into()), Node::String("t1".into())]
    );
    assert_eq!(
        c.stat_types,
        vec![Node::String("dependencies".into()), Node::String("ndistinct".into())]
    );
    assert_eq!(c.exprs.len(), 3);
    let Node::StatsElem(se) = &c.exprs[1] else {
        panic!("expected StatsElem");
    };
    assert!(se.name.is_none());
    assert!(!se.expr.is_empty());

    // ALTER 两形态。
    let t = roundtrip_canonical("ALTER STATISTICS s.t1 SET STATISTICS -1");
    let Node::AlterStatsStmt(c) = stmt(&t) else {
        panic!("expected AlterStatsStmt");
    };
    assert!(!c.missing_ok);
    assert_eq!(c.stxstattarget, -1);

    let t = roundtrip_canonical("ALTER STATISTICS IF EXISTS s1 SET STATISTICS 42");
    let Node::AlterStatsStmt(c) = stmt(&t) else {
        panic!("expected AlterStatsStmt");
    };
    assert!(c.missing_ok);
    assert_eq!(c.stxstattarget, 42);

    // DROP STATISTICS（DropStmt{OBJECT_STATISTIC_EXT}）。
    let t = roundtrip_canonical("DROP STATISTICS IF EXISTS s.t1");
    let Node::DropStmt(c) = stmt(&t) else {
        panic!("expected DropStmt");
    };
    assert_eq!(c.remove_type, ObjectType::StatisticExt);
    assert!(c.missing_ok);
    assert_eq!(c.objects.len(), 1);
}

// ------------------------------------------------------------ MAINTENANCE

#[test]
fn cluster_forms() {
    let t = roundtrip_canonical("CLUSTER");
    let Node::ClusterStmt(c) = stmt(&t) else {
        panic!("expected ClusterStmt");
    };
    assert!(c.relation.is_none());
    assert!(c.indexname.is_none());
    assert!(c.params.is_empty());

    // 全库形态：opt_verbose 短形（arm 3 无括号选项形态——arm 2 要求
    // qualified_name），canonical 保留 `VERBOSE` 关键字短形。
    let t = roundtrip_canonical("CLUSTER VERBOSE");
    let Node::ClusterStmt(c) = stmt(&t) else {
        panic!("expected ClusterStmt");
    };
    assert_eq!(c.params.len(), 1);

    // 有关系时 opt_verbose 短形与 '(' VERBOSE ')' 括号形同 AST →
    // canonical 括号形。
    let t = assert_canonical("CLUSTER VERBOSE t1", "CLUSTER (\"verbose\") t1");
    let Node::ClusterStmt(c) = stmt(&t) else {
        panic!("expected ClusterStmt");
    };
    assert_eq!(c.params.len(), 1);

    // table [USING index]。
    let t = roundtrip_canonical("CLUSTER (\"verbose\") t1 USING i1");
    let Node::ClusterStmt(c) = stmt(&t) else {
        panic!("expected ClusterStmt");
    };
    let rel = c.relation.as_ref().expect("relation");
    assert_eq!(rel.relname, "t1");
    assert_eq!(c.indexname.as_deref(), Some("i1"));

    // pre-8.3 兼容形态与 USING 形态同节点 → canonical 取 USING 形。
    assert_canonical("CLUSTER i1 ON t1", "CLUSTER t1 USING i1");
}

#[test]
fn reindex_forms() {
    let t = roundtrip_canonical("REINDEX TABLE CONCURRENTLY t1");
    let Node::ReindexStmt(c) = stmt(&t) else {
        panic!("expected ReindexStmt");
    };
    assert_eq!(c.kind, ReindexObjectType::Table);
    assert_eq!(c.relation.as_ref().expect("relation").relname, "t1");
    assert!(c.name.is_none());
    assert_eq!(c.params.len(), 1);

    let t = roundtrip_canonical("REINDEX SCHEMA CONCURRENTLY s1");
    let Node::ReindexStmt(c) = stmt(&t) else {
        panic!("expected ReindexStmt");
    };
    assert_eq!(c.kind, ReindexObjectType::Schema);
    assert!(c.relation.is_none());
    assert_eq!(c.name.as_deref(), Some("s1"));

    // DATABASE/SYSTEM（reindex_target_all + opt_single_name）。
    let t = roundtrip_canonical("REINDEX DATABASE db1");
    let Node::ReindexStmt(c) = stmt(&t) else {
        panic!("expected ReindexStmt");
    };
    assert_eq!(c.kind, ReindexObjectType::Database);
    assert_eq!(c.name.as_deref(), Some("db1"));

    // REINDEX SYSTEM：opt_single_name 缺省 → name = NULL。
    let t = roundtrip_canonical("REINDEX SYSTEM CONCURRENTLY");
    let Node::ReindexStmt(c) = stmt(&t) else {
        panic!("expected ReindexStmt");
    };
    assert_eq!(c.kind, ReindexObjectType::System);
    assert!(c.name.is_none());
    assert_eq!(c.params.len(), 1);

    // '(' utility_option_list ')' 形态。
    let t = roundtrip_canonical("REINDEX (\"verbose\") TABLE t1");
    let Node::ReindexStmt(c) = stmt(&t) else {
        panic!("expected ReindexStmt");
    };
    assert_eq!(c.kind, ReindexObjectType::Table);
    assert_eq!(c.params.len(), 1);
}

#[test]
fn checkpoint_load_alter_system() {
    let t = roundtrip_canonical("CHECKPOINT");
    assert!(matches!(stmt(&t), Node::CheckPointStmt));

    let t = roundtrip_canonical("LOAD '/usr/lib/demo.so'");
    let Node::LoadStmt(c) = stmt(&t) else {
        panic!("expected LoadStmt");
    };
    assert_eq!(c.filename, "/usr/lib/demo.so");

    // generic_set TO / '=' 两形态同 AST → canonical 取 TO。
    let t = assert_canonical(
        "ALTER SYSTEM SET work_mem = '64MB'",
        "ALTER SYSTEM SET work_mem TO '64MB'",
    );
    let Node::AlterSystemStmt(c) = stmt(&t) else {
        panic!("expected AlterSystemStmt");
    };
    let Node::VariableSetStmt(v) = c.setstmt.as_ref() else {
        panic!("expected VariableSetStmt");
    };
    assert_eq!(v.name.as_deref(), Some("work_mem"));

    let t = roundtrip_canonical("ALTER SYSTEM SET work_mem TO DEFAULT");
    let Node::AlterSystemStmt(c) = stmt(&t) else {
        panic!("expected AlterSystemStmt");
    };
    let Node::VariableSetStmt(v) = c.setstmt.as_ref() else {
        panic!("expected VariableSetStmt");
    };
    assert_eq!(v.kind, VariableSetKind::SetDefault);

    let t = roundtrip_canonical("ALTER SYSTEM RESET ALL");
    let Node::AlterSystemStmt(c) = stmt(&t) else {
        panic!("expected AlterSystemStmt");
    };
    let Node::VariableSetStmt(v) = c.setstmt.as_ref() else {
        panic!("expected VariableSetStmt");
    };
    assert_eq!(v.kind, VariableSetKind::ResetAll);
}

// ------------------------------------------------------------ 保留拒绝 / 负例

#[test]
fn kept_rejects_and_syntax_errors() {
    // 上游同文案：WITH storage parameters（opt_reloptions 门，与
    // CREATE TABLE 共享规则——PA8 讨论项口径）。
    let (msg, start, end) = syntax_error("CREATE TABLESPACE ts1 LOCATION '/data/ts1' WITH (fillfactor = 70)");
    assert_eq!(msg, "WITH storage parameters are not supported");
    assert_eq!((start, end), (43, 47));

    // createdb_opt_name 关键字臂缺口：CONNECTION 是两词关键字（CONNECTION
    // LIMIT），单写 CONNECTION 不成项。
    let (msg, start, end) = syntax_error("CREATE DATABASE db1 CONNECTION 10");
    assert_eq!(msg, "syntax error");
    assert_eq!((start, end), (31, 33));

    // IDENT 裸名选项后必须有值。
    let (msg, start, end) = syntax_error("CREATE DATABASE db1 WHATEVER");
    assert_eq!(msg, "syntax error");
    assert_eq!((start, end), (20, 28));

    // 保留拒绝门文案（stmt: 节点门）。
    let (msg, start, end) = syntax_error("CLUSTER t1 CASCADE");
    assert_eq!(msg, "syntax error");
    assert_eq!((start, end), (11, 18));
    let (msg, start, end) = syntax_error("CLUSTER (\"verbose\")");
    assert_eq!(msg, "syntax error");
    assert_eq!((start, end), (18, 19));
    let (msg, start, end) = syntax_error("REINDEX t1");
    assert_eq!(msg, "syntax error");
    assert_eq!((start, end), (8, 10));
    let (msg, start, end) = syntax_error("ALTER SYSTEM SET");
    assert_eq!(msg, "syntax error");
    assert_eq!((start, end), (13, 16));
    let (msg, start, end) = syntax_error("LOAD no_string_file");
    assert_eq!(msg, "syntax error");
    assert_eq!((start, end), (5, 19));
    let (msg, start, end) = syntax_error("ALTER DATABASE db1 REFRESH COLLATION");
    assert_eq!(msg, "syntax error");
    assert_eq!((start, end), (27, 36));
    let (msg, start, end) = syntax_error("ALTER STATISTICS s1 SET STATISTICS");
    assert_eq!(msg, "syntax error");
    assert_eq!((start, end), (24, 34));
}

// ------------------------------------------------------------ 混合多语句 / 体积

#[test]
fn multi_statement_mix() {
    let sql = "CREATE DATABASE db1 OWNER 'u1'; ALTER DATABASE db1 SET TABLESPACE ts2; ALTER DATABASE db1 RESET ALL; ALTER DATABASE db1 REFRESH COLLATION VERSION; DROP DATABASE IF EXISTS db1 (FORCE); CREATE TABLESPACE ts1 OWNER r1 LOCATION '/data/ts1'; ALTER TABLESPACE ts1 SET (fillfactor = 70); DROP TABLESPACE IF EXISTS ts1; CREATE STATISTICS s1 ON a, b FROM t1; ALTER STATISTICS s1 SET STATISTICS 42; DROP STATISTICS IF EXISTS s1; CLUSTER (\"verbose\") t1 USING i1; REINDEX SYSTEM CONCURRENTLY; CHECKPOINT; LOAD '/usr/lib/demo.so'; ALTER SYSTEM RESET ALL";
    let tree = roundtrip_canonical(sql);
    assert_eq!(tree.stmts.len(), 16);
}

#[test]
fn node_sizes_stable() {
    // 新增节点全部 Box 承载，`Node` 体积不变（D-42/D-41 口径）。
    assert_eq!(
        std::mem::size_of::<dendro_parse::pg::ast::CoreYySType>(),
        1352,
        "CoreYySType must stay at 1,352 bytes (D-42: no new union members)"
    );
    assert_eq!(
        std::mem::size_of::<Node>(),
        216,
        "Node must stay at 216 bytes (all new AST variants boxed)"
    );
}

#[test]
#[ignore = "stack probe: run with PROBE_CASE=select|createdb|stats PROBE_KB=<n> -- --ignored"]
fn stack_frame_probe() {
    let kb: usize = std::env::var("PROBE_KB")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(2048);
    let case = std::env::var("PROBE_CASE").unwrap_or_else(|_| "select".into());
    let sql = match case.as_str() {
        "select" => "SELECT a + b * c FROM t1 JOIN t2 ON t1.id = t2.id WHERE t1.x IN (1, 2, 3) GROUP BY a, b ORDER BY a DESC LIMIT 10".to_string(),
        "createdb" => {
            // 12 个 IDENT 裸名选项 + 6 个关键字臂选项 + 数值/DEFAULT 实参
            // 全展开的 CREATE DATABASE。
            let mut opts = Vec::new();
            for i in 0..12 {
                opts.push(format!("opt_{i} 'v{i}'"));
            }
            opts.push("OWNER u1".into());
            opts.push("ENCODING 'UTF8'".into());
            opts.push("TEMPLATE t0".into());
            opts.push("TABLESPACE ts1".into());
            opts.push("LOCATION '/data/db1'".into());
            opts.push("CONNECTION LIMIT 10".into());
            format!("CREATE DATABASE big {}", opts.join(" "))
        }
        "stats" => {
            // 20 列参数 + 10 关系 + 类型名单全展开的 CREATE STATISTICS。
            let mut params = Vec::new();
            for i in 0..20 {
                params.push(format!("c{i}"));
            }
            let mut rels = Vec::new();
            for i in 0..10 {
                rels.push(format!("t{i}"));
            }
            format!(
                "CREATE STATISTICS big (dependencies, ndistinct, mcv) ON {} FROM {}",
                params.join(", "),
                rels.join(", ")
            )
        }
        other => panic!("unknown PROBE_CASE={other}"),
    };
    let handle = std::thread::Builder::new()
        .stack_size(kb * 1024)
        .spawn(move || {
            let tree = parse(&sql).expect("probe SQL should parse");
            assert_eq!(tree.stmts.len(), 1);
        })
        .expect("spawn");
    handle.join().expect("probe thread panicked");
}
