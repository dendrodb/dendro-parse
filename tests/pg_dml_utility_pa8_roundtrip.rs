//! PP10b 第二十三片 golden：DML/utility 补充（PA8）。
//!
//! 断言口径（与上游 PG 16 `gram.y` / `parsenodes.h` 对齐）：
//! - MERGE（PG15+ DML）：`MERGE INTO target [alias] USING source [alias]
//!   ON cond <when…>` → `MergeStmt{relation, source, join_condition,
//!   merge_when_list, with_clause}`；`merge_when_clause` ×5 →
//!   `MergeWhenClause{matched, command_type(CMD_UPDATE/INSERT/DELETE/NOTHING),
//!   override, condition, target_list, values}`——`WHEN [NOT] MATCHED [AND
//!   cond] THEN …`、`DELETE` 无 SET、`DO NOTHING`、INSERT 的
//!   `[OVERRIDING] [(cols)] VALUES|DEFAULT VALUES`（`merge_insert` ×5）；
//!   when 顺序按语法顺序（`merge_when_list` append）；
//! - TRUNCATE：`TRUNCATE [TABLE] rel[, …] [RESTART|CONTINUE IDENTITY]
//!   [CASCADE|RESTRICT]` → `TruncateStmt{relations: List<RangeVar>,
//!   restart_seqs, behavior}`（`truncate_restart_seqs` ×3、
//!   `truncate_drop_behavior`）；
//! - COPY AST 镜像（**PA8 讨论项 1**：文件 IO/STDIN/PROGRAM 只在 AST 层
//!   无条件镜像，wire 执行语义未支持；unparse 忠实还原 file/PROGRAM
//!   字符串）：`CopyStmt{relation, query, attlist, is_from, is_program,
//!   filename, options, whereClause}`——表形态/子查询形态两臂 +
//!   `copy_*` 选项族 ×30（新旧两种书写语法统一为 `DefElem` 列表；canonical
//!   unparse 按旧式语法还原：`BINARY` 前缀、`CSV`、`DELIMITERS`、
//!   `NULL AS`、`HEADER`/`FREEZE`、`QUOTE AS`、`ESCAPE AS`、`FORCE QUOTE |
//!   NOT NULL | NULL`、`ENCODING`）；
//! - CALL/DO：`CALL proc(args)` → `CallStmt{func_call}`；
//!   `DO [LANGUAGE x] $$body$$` → `DoStmt{args: List<DefElem>}`（
//!   **PA8 讨论项 2**：体不解析，`DefElem("as", …)` 的 arg 为原文字符串；
//!   上游无 LANGUAGE 时 body 为 Sconst DefElem）；
//! - 物化视图：`CREATE [UNLOGGED] MATERIALIZED VIEW [IF NOT EXISTS]
//!   target AS query [WITH NO DATA]` → 上游 `CreateTableAsStmt`
//!   （`objtype = OBJECT_MATVIEW`，`relpersistence`/`skipData` cram 进
//!   `IntoClause`，`create_mv_target` 全字段）；
//!   `REFRESH MATERIALIZED VIEW [CONCURRENTLY] name [WITH [NO] DATA]` →
//!   `RefreshMatViewStmt{concurrent, relation, skipData}`；
//! - `CREATE RECURSIVE VIEW name(cols) AS select`：上游
//!   `makeRecursiveViewSelect` 改写（`WITH RECURSIVE v (cols) AS query
//!   SELECT cols FROM v`）塞进 `ViewStmt.query`；本镜像照抄改写并保留
//!   `ViewStmt.recursive` 标记（受控偏差 D-43——canonical unparse 从合成
//!   CTE 抽回原查询还原 `CREATE RECURSIVE VIEW` 书写形态）；
//! - `CREATE TABLE … OF type [(typed elements)] …` → `CreateStmt
//!   {ofTypename}`（`makeTypeNameFromNameList`——单个点分字符串，
//!   `OptTypedTableElementList` 复用第二十一片 `TypedTableElement`）；
//! - `CREATE TABLE … (LIKE tbl [INCLUDING|EXCLUDING opt]…)` →
//!   `TableLikeClause{relation, options 位掩码}`（`TableLikeOption` ×10，
//!   `INCLUDING ALL` = 上游 `PG_INT32_MAX` 哨兵；canonical 全列出有效位）；
//! - `SET CONSTRAINTS {ALL | name, …} {DEFERRED|IMMEDIATE}` →
//!   `ConstraintsSetStmt{constraints, deferred}`（`constraints_set_list`
//!   ×2 + `constraints_set_mode` ×2；`ALL` = 空列表 = 上游 NIL）。
//!
//! `parse -> unparse -> parse` 的 AST（含字节位置）同构只对 canonical 输入
//! 断言；非 canonical 输入（`t t1` 别名、`TRUNCATE TABLE` 噪音词、COPY 新式
//! `(FORMAT CSV, HEADER)` 语法、`WITH OPTIONS` 等 canonical 化会移动字节
//! 位置）单独断言 canonical 化文本。

use dendro_parse::pg::ast::{
    CmdType, CopyStmt, CreateStmt, CreateTableAsStmt, DefElem, DoStmt, DropBehavior,
    MergeStmt, MergeWhenClause, Node, ObjectType, OverridingKind, ParseTree, RefreshMatViewStmt,
    TruncateStmt, ViewStmt, CREATE_TABLE_LIKE_ALL, CREATE_TABLE_LIKE_COMMENTS,
    CREATE_TABLE_LIKE_DEFAULTS,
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
    let err = parse(src).expect_err("expected parse error");
    match err {
        ParseError::Syntax { message, span } => (message, span.start.offset, span.end.offset),
        other => panic!("expected Syntax, got {other:?}"),
    }
}

/// canonical 输入的完整口径：`parse -> unparse` 与输入逐字节一致，且
/// `parse -> unparse -> parse` 的 AST（含字节位置）同构、第二次 unparse
/// 不动点。
fn assert_canonical_roundtrip(sql: &str) -> ParseTree {
    let tree = reparse_ok(sql);
    let sql1 = unparse(&tree);
    assert_eq!(sql1, sql, "unparse should be canonical for {sql:?}");
    let tree2 = reparse_ok(&sql1);
    assert_eq!(tree2, tree, "parse->unparse->parse AST drift for {sql:?}");
    assert_eq!(unparse(&tree2), sql1, "unparse not idempotent for {sql:?}");
    tree
}

/// 非 canonical 输入：断言 canonical 化文本，且 canonical 文本本身不动点。
fn assert_canonicalizes(sql: &str, canonical: &str) {
    let tree = reparse_ok(sql);
    assert_eq!(unparse(&tree), canonical, "canonical form of {sql:?}");
    let tree2 = reparse_ok(canonical);
    assert_eq!(unparse(&tree2), canonical, "canonical not a fixed point");
}

fn reparse_ok(src: &str) -> ParseTree {
    parse(src).unwrap_or_else(|e| panic!("{src:?} should parse: {e}"))
}

// ---------------------------------------------------------------- MERGE

#[test]
fn merge_forms() {
    // 基本 UPDATE 分支。
    let tree = assert_canonical_roundtrip(
        "MERGE INTO t USING u ON t.a = u.a WHEN MATCHED THEN UPDATE SET b = u.b",
    );
    let Node::MergeStmt(m) = stmt(&tree) else {
        panic!("expected MergeStmt");
    };
    assert_eq!(m.relation.relname, "t");
    assert!(m.relation.alias.is_none());
    let Node::RangeVar(src) = m.source.as_ref() else {
        panic!("expected RangeVar source");
    };
    assert_eq!(src.relname, "u");
    assert!(!m.join_condition.is_empty());
    assert_eq!(m.merge_when_list.len(), 1);
    let Node::MergeWhenClause(c) = &m.merge_when_list[0] else {
        panic!("expected MergeWhenClause");
    };
    assert!(c.matched);
    assert_eq!(c.command_type, CmdType::Update);
    assert!(c.condition.is_empty());
    assert_eq!(c.target_list.len(), 1);
    assert!(c.values.is_empty());
    assert!(m.with_clause.is_empty());

    // DELETE 分支（无 SET）+ AND 条件 + 目标别名。
    let tree = assert_canonical_roundtrip(
        "MERGE INTO t AS t1 USING u AS s ON t1.a = s.a WHEN MATCHED AND t1.c > 0 THEN DELETE",
    );
    let Node::MergeStmt(m) = stmt(&tree) else {
        panic!("expected MergeStmt");
    };
    assert_eq!(m.relation.alias.as_ref().unwrap().aliasname, "t1");
    let Node::MergeWhenClause(c) = &m.merge_when_list[0] else {
        panic!("expected MergeWhenClause");
    };
    assert_eq!(c.command_type, CmdType::Delete);
    assert!(c.target_list.is_empty() && c.values.is_empty());
    assert!(!c.condition.is_empty());

    // WHEN 顺序（多分支按语法顺序）+ DO NOTHING + INSERT DEFAULT VALUES。
    let tree = assert_canonical_roundtrip(
        "MERGE INTO t USING u ON TRUE WHEN MATCHED THEN DO NOTHING WHEN NOT MATCHED THEN INSERT DEFAULT VALUES",
    );
    let Node::MergeStmt(m) = stmt(&tree) else {
        panic!("expected MergeStmt");
    };
    assert_eq!(m.merge_when_list.len(), 2);
    let Node::MergeWhenClause(c0) = &m.merge_when_list[0] else {
        panic!("expected MergeWhenClause");
    };
    assert!(c0.matched && c0.command_type == CmdType::Nothing);
    let Node::MergeWhenClause(c1) = &m.merge_when_list[1] else {
        panic!("expected MergeWhenClause");
    };
    assert!(!c1.matched && c1.command_type == CmdType::Insert);
    assert!(c1.target_list.is_empty() && c1.values.is_empty());

    // INSERT [cols] VALUES + OVERRIDING + WITH 前缀 + 子查询源（canonical：
    // 别名 `AS s`、列别名 `AS a`、INSERT 列清单在 OVERRIDING 之前）。
    let tree = assert_canonical_roundtrip(
        "WITH x AS (SELECT 1 AS a) MERGE INTO t USING (SELECT * FROM x) AS s ON t.a = s.a WHEN NOT MATCHED THEN INSERT (a, b) OVERRIDING SYSTEM VALUE VALUES (s.a, 1)",
    );
    let Node::MergeStmt(m) = stmt(&tree) else {
        panic!("expected MergeStmt");
    };
    assert!(!m.with_clause.is_empty());
    assert!(matches!(m.source.as_ref(), Node::RangeSubselect(_)));
    let Node::MergeWhenClause(c) = &m.merge_when_list[0] else {
        panic!("expected MergeWhenClause");
    };
    assert_eq!(c.r#override, OverridingKind::System);
    assert_eq!(c.target_list.len(), 2);
    assert_eq!(c.values.len(), 2);

    // 非 canonical：目标别名裸写（canonical 化为 `AS t1`，位置移动）。
    assert_canonicalizes(
        "MERGE INTO t t1 USING u ON t.a = u.a WHEN MATCHED THEN DO NOTHING",
        "MERGE INTO t AS t1 USING u ON t.a = u.a WHEN MATCHED THEN DO NOTHING",
    );
}

// ---------------------------------------------------------------- TRUNCATE

#[test]
fn truncate_forms() {
    let tree = assert_canonical_roundtrip("TRUNCATE t");
    let Node::TruncateStmt(n) = stmt(&tree) else {
        panic!("expected TruncateStmt");
    };
    assert_eq!(n.relations.len(), 1);
    assert!(!n.restart_seqs);
    assert_eq!(n.behavior, DropBehavior::Restrict);

    let tree = assert_canonical_roundtrip("TRUNCATE t1, s.t2 RESTART IDENTITY CASCADE");
    let Node::TruncateStmt(n) = stmt(&tree) else {
        panic!("expected TruncateStmt");
    };
    assert_eq!(n.relations.len(), 2);
    assert!(n.restart_seqs);
    assert_eq!(n.behavior, DropBehavior::Cascade);

    // `TABLE` 噪音词与显式 `CONTINUE IDENTITY`/`RESTRICT` 与缺省同形
    // （AST 无痕迹），canonical 省略。
    assert_canonicalizes("TRUNCATE TABLE t", "TRUNCATE t");
    assert_canonicalizes("TRUNCATE t CONTINUE IDENTITY", "TRUNCATE t");
    assert_canonicalizes("TRUNCATE t RESTRICT", "TRUNCATE t");
}

// ---------------------------------------------------------------- COPY

#[test]
fn copy_forms() {
    // STDOUT/STDIN（filename = None）。
    let tree = assert_canonical_roundtrip("COPY t TO STDOUT");
    let Node::CopyStmt(n) = stmt(&tree) else {
        panic!("expected CopyStmt");
    };
    assert_eq!(n.relation.as_ref().unwrap().relname, "t");
    assert!(n.query.is_empty());
    assert!(!n.is_from && !n.is_program);
    assert!(n.filename.is_none());
    assert!(n.options.is_empty());

    // 列清单 + 文件名 + WHERE（FROM 方向）。
    let tree = assert_canonical_roundtrip("COPY s.t (a, b) FROM '/data/x.csv' WHERE a > 1");
    let Node::CopyStmt(n) = stmt(&tree) else {
        panic!("expected CopyStmt");
    };
    assert!(n.is_from);
    assert_eq!(n.filename.as_deref(), Some("/data/x.csv"));
    assert_eq!(n.attlist.len(), 2);
    assert!(!n.where_clause.is_empty());

    // 子查询形态。
    let tree = assert_canonical_roundtrip("COPY (SELECT 1) TO PROGRAM 'gzip > /tmp/x.gz'");
    let Node::CopyStmt(n) = stmt(&tree) else {
        panic!("expected CopyStmt");
    };
    assert!(n.relation.is_none());
    assert!(n.is_program);
    assert_eq!(n.filename.as_deref(), Some("gzip > /tmp/x.gz"));

    // BINARY 前缀（opt_binary 的 DefElem 在 options 首位）。
    let tree = assert_canonical_roundtrip("COPY BINARY t FROM STDIN");
    let Node::CopyStmt(n) = stmt(&tree) else {
        panic!("expected CopyStmt");
    };
    assert_eq!(n.options.len(), 1);
    let Node::DefElem(d) = &n.options[0] else {
        panic!("expected DefElem");
    };
    assert_eq!(d.defname, "format");

    // 旧式选项全形（canonical：DELIMITERS/NULL AS/QUOTE AS/ESCAPE AS/
    // FORCE QUOTE/ENCODING 按列表顺序）。
    assert_canonical_roundtrip(
        "COPY t FROM '/x' DELIMITERS ',' CSV HEADER FREEZE NULL AS 'n' QUOTE AS '\"' ESCAPE AS '!' FORCE QUOTE a, b FORCE NOT NULL c FORCE NULL d ENCODING 'utf8'",
    );
    // FORCE QUOTE *。
    assert_canonical_roundtrip("COPY t TO '/x' FORCE QUOTE *");

    // 新式语法与旧式在 AST 层统一为 DefElem 列表（无法区分书写形态）：
    // canonical 化为旧式（字节位置移动，单独断言文本）。
    assert_canonicalizes(
        "COPY t FROM '/x' WITH (FORMAT CSV, HEADER)",
        "COPY t FROM '/x' CSV HEADER",
    );
    assert_canonicalizes(
        "COPY t FROM '/x' WITH (DELIMITER ';')",
        "COPY t FROM '/x' DELIMITERS ';'",
    );

    // 上游同文案错误：PROGRAM 与 STDIN/STDOUT 互斥（位置 = 文件名槽）。
    let (msg, s, e) = syntax_error("COPY t FROM PROGRAM STDOUT");
    assert_eq!(msg, "STDIN/STDOUT not allowed with PROGRAM");
    assert_eq!((s, e), (20, 26));
    // WHERE 与 COPY TO 互斥。
    let (msg, s, e) = syntax_error("COPY t TO '/x' WHERE a > 1");
    assert_eq!(msg, "WHERE clause not allowed with COPY TO");
    assert_eq!((s, e), (15, 26));
}

// ---------------------------------------------------------------- CALL / DO

#[test]
fn call_and_do_forms() {
    let tree = assert_canonical_roundtrip("CALL p(1, 2)");
    let Node::CallStmt(c) = stmt(&tree) else {
        panic!("expected CallStmt");
    };
    let Node::FuncCall(f) = c.func_call.as_ref() else {
        panic!("expected FuncCall");
    };
    assert_eq!(f.funcname.len(), 1);
    assert_eq!(f.args.len(), 2);

    assert_canonical_roundtrip("CALL schema.proc(a, b, 3)");

    // DO：无 LANGUAGE 时 args 恰为 body 一个 DefElem（Sconst →
    // makeString("as")）——PA8 讨论项 2 的镜像形态。
    let tree = assert_canonical_roundtrip("DO 'body'");
    let Node::DoStmt(d) = stmt(&tree) else {
        panic!("expected DoStmt");
    };
    assert_eq!(d.args.len(), 1);
    let Node::DefElem(e) = &d.args[0] else {
        panic!("expected DefElem");
    };
    assert_eq!(e.defname, "as");
    let Node::String(body) = e.arg.as_ref() else {
        panic!("expected String body");
    };
    assert_eq!(body, "body");

    // $$ 体同样归一为字符串字面量（AST 同形）。
    assert_canonicalizes("DO $$body$$", "DO 'body'");

    // LANGUAGE 前置（canonical 习惯：language 在体之前）。
    let tree = assert_canonical_roundtrip("DO LANGUAGE plpgsql 'select 1'");
    let Node::DoStmt(d) = stmt(&tree) else {
        panic!("expected DoStmt");
    };
    assert_eq!(d.args.len(), 2);
    let Node::DefElem(lang) = &d.args[0] else {
        panic!("expected DefElem");
    };
    assert_eq!(lang.defname, "language");

    assert_canonicalizes("DO 'x' LANGUAGE sql", "DO LANGUAGE sql 'x'");
}

// ---------------------------------------------------------------- 物化视图

#[test]
fn matview_forms() {
    let tree = assert_canonical_roundtrip("CREATE MATERIALIZED VIEW mv AS SELECT 1");
    let Node::CreateTableAsStmt(ctas) = stmt(&tree) else {
        panic!("expected CreateTableAsStmt");
    };
    assert_eq!(ctas.objtype, ObjectType::MatView);
    assert!(!ctas.if_not_exists);
    assert!(!ctas.is_select_into);

    // IF NOT EXISTS + 列别名 + USING/TABLESPACE + WITH NO DATA（全字段
    // create_mv_target 镜像）。
    let tree = assert_canonical_roundtrip(
        "CREATE MATERIALIZED VIEW IF NOT EXISTS mv (a) USING heap TABLESPACE ts AS SELECT 1 WITH NO DATA",
    );
    let Node::CreateTableAsStmt(ctas) = stmt(&tree) else {
        panic!("expected CreateTableAsStmt");
    };
    assert!(ctas.if_not_exists);

    // UNLOGGED（OptNoLog → relpersistence 'u'）。
    let tree = assert_canonical_roundtrip("CREATE UNLOGGED MATERIALIZED VIEW mv AS SELECT 1");
    let Node::CreateTableAsStmt(ctas) = stmt(&tree) else {
        panic!("expected CreateTableAsStmt");
    };
    let Node::IntoClause(into) = ctas.into.as_ref() else {
        panic!("expected IntoClause");
    };
    assert_eq!(into.rel.relpersistence, 'u');
    assert!(!into.skip_data);

    // WITH NO DATA（skipData = true）。
    let tree = assert_canonical_roundtrip("REFRESH MATERIALIZED VIEW CONCURRENTLY mv WITH NO DATA");
    let Node::RefreshMatViewStmt(n) = stmt(&tree) else {
        panic!("expected RefreshMatViewStmt");
    };
    assert!(n.concurrent);
    assert!(n.skip_data);

    let tree = assert_canonical_roundtrip("REFRESH MATERIALIZED VIEW s.mv");
    let Node::RefreshMatViewStmt(n) = stmt(&tree) else {
        panic!("expected RefreshMatViewStmt");
    };
    assert!(!n.concurrent && !n.skip_data);

    // WITH DATA 与缺省同形（skipData = false）。
    assert_canonicalizes("REFRESH MATERIALIZED VIEW mv WITH DATA", "REFRESH MATERIALIZED VIEW mv");
}

// ---------------------------------------------------------------- RECURSIVE VIEW

#[test]
fn recursive_view_forms() {
    let tree = assert_canonical_roundtrip("CREATE RECURSIVE VIEW v (a, b) AS SELECT a, b FROM base");
    let Node::ViewStmt(v) = stmt(&tree) else {
        panic!("expected ViewStmt");
    };
    assert!(v.recursive);
    assert!(!v.replace);
    assert_eq!(v.aliases.len(), 2);
    // query 是 makeRecursiveViewSelect 的合成 SELECT：
    // WITH RECURSIVE v (a, b) AS <body> SELECT a, b FROM v。
    let Node::SelectStmt(s) = v.query.as_ref() else {
        panic!("expected synthesized SelectStmt");
    };
    let Node::WithClause(w) = s.with_clause.as_ref() else {
        panic!("expected WithClause");
    };
    assert!(w.recursive);
    assert_eq!(w.ctes.len(), 1);
    let Node::CommonTableExpr(cte) = &w.ctes[0] else {
        panic!("expected CTE");
    };
    assert_eq!(cte.ctename, "v");
    assert_eq!(cte.aliascolnames.len(), 2);
    assert!(!cte.ctequery.is_empty());
    assert_eq!(s.target_list.len(), 2);
    assert_eq!(s.from_clause.len(), 1);

    // OR REPLACE + 无列名清单。
    // 上游 RECURSIVE 臂的 `(columnList)` 为必选（无列名清单是语法错误）。
    assert_canonical_roundtrip("CREATE OR REPLACE RECURSIVE VIEW v (a) AS SELECT 1");

    // WITH CHECK OPTION 自第三十四片在 opt_check_option 直译；recursive
    // 视图仍按上游语义层专属文案拒绝（位置 @opt_check_option）。
    let (msg, _, _) = syntax_error("CREATE RECURSIVE VIEW v (a) AS SELECT 1 WITH CHECK OPTION");
    assert_eq!(msg, "WITH CHECK OPTION not supported on recursive views");
    // TEMP RECURSIVE VIEW 自第三十三片转正（OptTemp 落 view.relpersistence）。
    let tree = assert_canonical_roundtrip("CREATE TEMP RECURSIVE VIEW v (a) AS SELECT 1");
    let Node::ViewStmt(v) = stmt(&tree) else {
        panic!("expected ViewStmt");
    };
    assert!(v.recursive);
    assert_eq!(v.view.relpersistence, 't');
}

// ---------------------------------------------------------------- OF type

#[test]
fn create_table_of_type_forms() {
    let tree = assert_canonical_roundtrip("CREATE TABLE t OF s.typ");
    let Node::CreateStmt(n) = stmt(&tree) else {
        panic!("expected CreateStmt");
    };
    let Some(of_type) = &n.of_typename else {
        panic!("expected ofTypename");
    };
    // makeTypeNameFromNameList：单个点分字符串（NameListToString）。
    assert_eq!(of_type.name_parts().as_deref(), Some(["s.typ"].as_slice()));

    // TypedTableElement（复用第二十一片）：列（无类型）+ 表级约束。
    let tree = assert_canonical_roundtrip(
        "CREATE TABLE t OF s.typ (a DEFAULT 1, UNIQUE (a)) USING heap",
    );
    let Node::CreateStmt(n) = stmt(&tree) else {
        panic!("expected CreateStmt");
    };
    assert_eq!(n.table_elts.len(), 2);
    assert_eq!(n.access_method.as_deref(), Some("heap"));

    // IF NOT EXISTS + PARTITION BY。
    assert_canonical_roundtrip("CREATE TABLE IF NOT EXISTS t OF s.typ PARTITION BY LIST (a)");

    // WITH OPTIONS 与裸写同 AST（上游同样丢弃标记）。
    assert_canonicalizes(
        "CREATE TABLE t OF s.typ (a WITH OPTIONS DEFAULT 1)",
        "CREATE TABLE t OF s.typ (a DEFAULT 1)",
    );
}

// ---------------------------------------------------------------- LIKE

#[test]
fn table_like_forms() {
    let tree = assert_canonical_roundtrip("CREATE TABLE t2 (LIKE t1)");
    let Node::CreateStmt(n) = stmt(&tree) else {
        panic!("expected CreateStmt");
    };
    assert_eq!(n.table_elts.len(), 1);
    let Node::TableLikeClause(c) = &n.table_elts[0] else {
        panic!("expected TableLikeClause");
    };
    assert_eq!(c.relation.relname, "t1");
    assert_eq!(c.options, 0);

    // 位掩码按置位（INCLUDING）与清位（EXCLUDING）；canonical 按
    // CREATE_TABLE_LIKE_* 位序（ascending）全列出——非位序书写输入单独
    // 断言 canonical 化文本。
    let tree = assert_canonical_roundtrip(
        "CREATE TABLE t3 (LIKE t1 INCLUDING CONSTRAINTS INCLUDING DEFAULTS)",
    );
    let Node::CreateStmt(n) = stmt(&tree) else {
        panic!("expected CreateStmt");
    };
    let Node::TableLikeClause(c) = &n.table_elts[0] else {
        panic!("expected TableLikeClause");
    };
    assert!(c.options & CREATE_TABLE_LIKE_DEFAULTS != 0);
    assert!(c.options & CREATE_TABLE_LIKE_COMMENTS == 0);
    assert_canonicalizes(
        "CREATE TABLE t3 (LIKE t1 INCLUDING DEFAULTS INCLUDING CONSTRAINTS EXCLUDING COMMENTS)",
        "CREATE TABLE t3 (LIKE t1 INCLUDING CONSTRAINTS INCLUDING DEFAULTS)",
    );

    // INCLUDING ALL（PG_INT32_MAX 哨兵）canonical 全列出。
    let tree = assert_canonical_roundtrip("CREATE TABLE t4 (LIKE t1 INCLUDING ALL)");
    let Node::CreateStmt(n) = stmt(&tree) else {
        panic!("expected CreateStmt");
    };
    let Node::TableLikeClause(c) = &n.table_elts[0] else {
        panic!("expected TableLikeClause");
    };
    assert_eq!(c.options, CREATE_TABLE_LIKE_ALL);

    // ALL 与具名位组合按 ALL+EXCLUDING 还原。
    assert_canonicalizes(
        "CREATE TABLE t5 (LIKE t1 INCLUDING ALL EXCLUDING DEFAULTS)",
        "CREATE TABLE t5 (LIKE t1 INCLUDING ALL EXCLUDING DEFAULTS)",
    );

    // 与普通列混合。
    assert_canonical_roundtrip("CREATE TABLE t6 (a INTEGER, LIKE t1 INCLUDING ALL, UNIQUE (a))");
}

// ---------------------------------------------------------------- SET CONSTRAINTS

#[test]
fn constraints_set_forms() {
    let tree = assert_canonical_roundtrip("SET CONSTRAINTS ALL DEFERRED");
    let Node::ConstraintsSetStmt(n) = stmt(&tree) else {
        panic!("expected ConstraintsSetStmt");
    };
    assert!(n.constraints.is_empty());
    assert!(n.deferred);

    let tree = assert_canonical_roundtrip("SET CONSTRAINTS sch.c1, c2 IMMEDIATE");
    let Node::ConstraintsSetStmt(n) = stmt(&tree) else {
        panic!("expected ConstraintsSetStmt");
    };
    assert_eq!(n.constraints.len(), 2);
    assert!(!n.deferred);
}

// ---------------------------------------------------------------- 拒绝面

#[test]
fn kept_rejects_with_spans() {
    // MERGE 无 WHEN 分支（上游语法要求至少一个 WHEN）。
    let (msg, s, e) = syntax_error("MERGE INTO t USING u ON true");
    assert!(msg.starts_with("syntax error"), "{msg}");
    // 缺 WHEN 分支的报错位置 = 前瞻 token（true，@24）。
    assert_eq!((s, e), (24, 28));

    // MERGE INTO 的目标带表级别名以外的形态（AS 别名列清单是语法错误）。
    let (msg, _, _) = syntax_error("MERGE INTO t (a) USING u ON true WHEN MATCHED THEN DO NOTHING");
    assert!(msg.starts_with("syntax error"), "{msg}");

    // COPY：泛型选项的字符串参数无法用旧式语法忠实还原（canonical 渲染
    // 不支持 → 仍是可解析语句，unparse 标记 unsupported，不在 corpus 内）。
    let tree = reparse_ok("COPY t FROM '/x' WITH (freeze on)");
    assert!(unparse(&tree).contains("unsupported"), "{}", unparse(&tree));

    // DO 的未知选项名（语法只允许 as/language，其余是语法错误）。
    let (msg, _, _) = syntax_error("DO VERBOSE 'x'");
    assert!(msg.starts_with("syntax error"), "{msg}");

    // EXPLAIN/PREPARE 不接受 MERGE（ExplainableStmt/PreparableStmt 白名单
    // 未含 MergeStmt——见 ACTION-TRANSLATION §4.22）。
    let (msg, _, _) =
        syntax_error("EXPLAIN MERGE INTO t USING u ON true WHEN MATCHED THEN DO NOTHING");
    assert_eq!(msg, "EXPLAIN of this statement form is not supported");
    let (msg, _, _) =
        syntax_error("PREPARE p1 AS MERGE INTO t USING u ON true WHEN MATCHED THEN DO NOTHING");
    assert_eq!(msg, "PREPARE of this statement form is not supported");

    // CREATE TABLE … OF type 的列带类型（typed table 元素不允许 Typename，
    // 上游同语法错误）。
    let (msg, _, _) = syntax_error("CREATE TABLE t OF mytype (a INTEGER)");
    assert!(msg.starts_with("syntax error"), "{msg}");

    // REFRESH 只接受物化视图名（无列清单）。
    let (msg, _, _) = syntax_error("REFRESH MATERIALIZED VIEW mv (a)");
    assert!(msg.starts_with("syntax error"), "{msg}");
}

#[test]
fn multi_statement_mix() {
    let tree = reparse_ok(
        "TRUNCATE t; COPY t TO STDOUT; CALL p(); DO 'x'; SET CONSTRAINTS ALL DEFERRED",
    );
    assert_eq!(tree.stmts.len(), 5);
    assert!(matches!(tree.stmts[0], Node::RawStmt(ref r) if matches!(r.stmt.as_ref(), Node::TruncateStmt(_))));
    assert_eq!(
        unparse(&tree),
        "TRUNCATE t; COPY t TO STDOUT; CALL p(); DO 'x'; SET CONSTRAINTS ALL DEFERRED"
    );
}
