//! PP10b 第二十片 golden：utility/事务族（transaction + utility 子集）。
//!
//! 断言口径（与上游 PG 16 `gram.y` / `parsenodes.h` 对齐）：
//! - 事务语句：`BEGIN [WORK|TRANSACTION] [modes]`、`START TRANSACTION [modes]`、
//!   `COMMIT/ROLLBACK/ABORT/END [AND [NO] CHAIN]`、`SAVEPOINT`、
//!   `RELEASE [SAVEPOINT]`、`ROLLBACK [WORK] TO [SAVEPOINT]`、
//!   `PREPARE TRANSACTION`、`COMMIT/ROLLBACK PREPARED` →
//!   `TransactionStmt{kind, options: List<TransactionCmd>, savepoint_name, gid, chain}`
//!   （`TRANS_STMT_BEGIN/START/COMMIT/ROLLBACK/SAVEPOINT/RELEASE/
//!   ROLLBACK_TO/PREPARE/COMMIT_PREPARED/ROLLBACK_PREPARED`；ABORT 上游即
//!   TRANS_STMT_ROLLBACK、END 上游即 TRANS_STMT_COMMIT）；transaction modes →
//!   `TransactionCmd`（上游 `makeDefElem` 镜像，DEVIATIONS D-41）；
//! - SET/RESET/SHOW：`VariableSetStmt`（VAR_SET_VALUE/DEFAULT/CURRENT/MULTI/
//!   RESET/RESET_ALL；上游 `VariableResetStmt` 产出同一节点）/
//!   `VariableShowStmt`；特殊参数 AST 内是普通参数名（timezone 等）；
//! - PREPARE/EXECUTE/DEALLOCATE、VACUUM/ANALYZE（`DefElem` 选项 +
//!   `VacuumRelation`）、LISTEN/NOTIFY/UNLISTEN、DISCARD、CLOSE、FETCH/MOVE
//!   （`FetchStmt{direction, howMany, portalname, ismove}`）、DECLARE
//!   （`DeclareCursorStmt`，上游恒附加 `CURSOR_OPT_FAST_PLAN`）、EXPLAIN
//!   （`DefElem` 选项）、LOCK（`lockdefs.h` 的 LOCKMODE 1..=8）；
//! - 序列：`CREATE [TEMP|UNLOGGED] SEQUENCE [IF NOT EXISTS]`/
//!   `ALTER SEQUENCE [IF EXISTS]`（`CreateSeqStmt`/`AlterSeqStmt` + `DefElem`
//!   选项族）/`DROP SEQUENCE`（`DropStmt`+OBJECT_SEQUENCE）；
//! - `CREATE/DROP SCHEMA`（`CreateSchemaStmt`/OBJECT_SCHEMA；内嵌子语句形态
//!   显式拒绝，IF NOT EXISTS 形态沿用上游文案）；
//! - 拒绝面：`SET CATALOG`（上游同文案）、`SET TIME ZONE INTERVAL` 秒精度、
//!   本片未译的 utility（TRUNCATE/MERGE/COPY/COMMENT ON/GRANT/REVOKE/
//!   SECURITY LABEL/SET CONSTRAINTS/CHECKPOINT/CREATE EXTENSION/DATABASE/
//!   ROLE/TABLESPACE/FUNCTION/TRIGGER/TYPE 等）在 `stmt:` 层显式拒绝；
//!   CREATE SCHEMA 内嵌子语句拒绝。
//!
//! `parse -> unparse -> parse` 的 AST（含字节位置）同构只对 canonical 输入
//! 断言；非 canonical 输入（`BEGIN WORK`、`RELEASE SAVEPOINT` 等）单独断言
//! canonical 化文本。

use dendro_parse::pg::ast::{
    DiscardMode, FetchDirection, Node, ParseTree, TransactionStmt, TransactionStmtKind,
    VariableSetKind, CURSOR_OPT_FAST_PLAN, CURSOR_OPT_HOLD, CURSOR_OPT_SCROLL,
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

fn as_transaction(node: &Node) -> &TransactionStmt {
    let Node::TransactionStmt(t) = node else {
        panic!("expected TransactionStmt, got {node:?}");
    };
    t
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

fn reparse_ok(src: &str) -> ParseTree {
    parse(src).unwrap_or_else(|e| panic!("{src:?} should parse: {e}"))
}

/// 非 canonical 输入：断言 canonical 化文本，且 canonical 文本本身不动点
/// （canonical 化去掉的噪音词会移动字节位置，AST 只做同构的手工抽查，
/// 不在此处做整树断言）。
fn assert_canonicalizes(sql: &str, canonical: &str) {
    let tree = reparse_ok(sql);
    assert_eq!(unparse(&tree), canonical, "canonical form of {sql:?}");
    let tree2 = reparse_ok(canonical);
    assert_eq!(unparse(&tree2), canonical, "canonical not a fixed point");
}

// ---------------------------------------------------------------- 事务语句

#[test]
fn begin_and_modes_roundtrip() {
    let tree = assert_canonical_roundtrip("BEGIN ISOLATION LEVEL serializable READ ONLY");
    let t = as_transaction(stmt(&tree));
    assert_eq!(t.kind, TransactionStmtKind::Begin);
    assert_eq!(t.options.len(), 2);
    assert_eq!(t.chain, false);
    assert!(t.savepoint_name.is_none() && t.gid.is_none());

    assert_canonical_roundtrip("START TRANSACTION ISOLATION LEVEL read committed READ ONLY DEFERRABLE");
    assert_canonical_roundtrip("BEGIN");
    assert_canonical_roundtrip("START TRANSACTION NOT DEFERRABLE");
}

#[test]
fn transaction_mode_cmd_mirror() {
    let tree = reparse_ok("BEGIN ISOLATION LEVEL repeatable read, READ WRITE, NOT DEFERRABLE");
    let t = as_transaction(stmt(&tree));
    let names: Vec<&str> = t
        .options
        .iter()
        .map(|o| match o {
            Node::TransactionCmd(c) => c.defname.as_str(),
            other => panic!("expected TransactionCmd, got {other:?}"),
        })
        .collect();
    assert_eq!(
        names,
        ["transaction_isolation", "transaction_read_only", "transaction_deferrable"]
    );
    // 镜像字段与上游 makeDefElem 一一对应：arg 是 A_Const（isolation 为字符串，
    // 另两个为整数 true/false=1/0），location = @1。
    match &t.options[0] {
        Node::TransactionCmd(c) => match c.arg.as_ref() {
            Node::AConst(a) => assert_eq!(a.sval.as_deref(), Some("repeatable read")),
            other => panic!("expected A_Const, got {other:?}"),
        },
        _ => unreachable!(),
    }
    match &t.options[1] {
        Node::TransactionCmd(c) => match c.arg.as_ref() {
            Node::AConst(a) => assert_eq!(a.ival, 0),
            other => panic!("expected A_Const, got {other:?}"),
        },
        _ => unreachable!(),
    }
}

#[test]
fn begin_noise_words_canonicalize() {
    // WORK/TRANSACTION 噪音词 AST 无痕迹 → canonical 省略。
    assert_canonicalizes("BEGIN WORK", "BEGIN");
    assert_canonicalizes("BEGIN TRANSACTION", "BEGIN");
    // 模式列表逗号分隔是 SQL spec 形态、空格分隔是 PG 历史，AST 同序同形。
    assert_canonicalizes(
        "START TRANSACTION READ ONLY, DEFERRABLE",
        "START TRANSACTION READ ONLY DEFERRABLE",
    );
}

#[test]
fn commit_rollback_abort_end_chain() {
    let tree = assert_canonical_roundtrip("COMMIT AND CHAIN");
    assert_eq!(as_transaction(stmt(&tree)).kind, TransactionStmtKind::Commit);
    assert!(as_transaction(stmt(&tree)).chain);

    assert_canonical_roundtrip("ROLLBACK");
    // ABORT 上游即 TRANS_STMT_ROLLBACK；AND NO CHAIN 与缺省同形（chain=false）。
    assert_canonicalizes("ABORT", "ROLLBACK");
    assert_canonicalizes("ABORT AND CHAIN", "ROLLBACK AND CHAIN");
    assert_canonicalizes("ABORT AND NO CHAIN", "ROLLBACK");
    // END 上游即 TRANS_STMT_COMMIT。
    assert_canonicalizes("END", "COMMIT");
    assert_canonicalizes("COMMIT WORK", "COMMIT");
    assert_canonicalizes("ROLLBACK WORK AND CHAIN", "ROLLBACK AND CHAIN");
}

#[test]
fn savepoint_family_roundtrip() {
    let tree = assert_canonical_roundtrip("SAVEPOINT sp1");
    let t = as_transaction(stmt(&tree));
    assert_eq!(t.kind, TransactionStmtKind::Savepoint);
    assert_eq!(t.savepoint_name.as_deref(), Some("sp1"));

    // RELEASE SAVEPOINT 与 RELEASE、ROLLBACK TO SAVEPOINT 与 ROLLBACK TO、
    // ROLLBACK WORK TO 均为 AST 同形 → canonical 取短形。
    assert_canonical_roundtrip("RELEASE sp1");
    assert_canonicalizes("RELEASE SAVEPOINT sp1", "RELEASE sp1");
    let tree = assert_canonical_roundtrip("ROLLBACK TO sp1");
    assert_eq!(as_transaction(stmt(&tree)).kind, TransactionStmtKind::RollbackTo);
    assert_canonicalizes("ROLLBACK TO SAVEPOINT sp1", "ROLLBACK TO sp1");
    assert_canonicalizes("ROLLBACK WORK TO SAVEPOINT sp1", "ROLLBACK TO sp1");
}

#[test]
fn two_phase_roundtrip() {
    let tree = assert_canonical_roundtrip("PREPARE TRANSACTION 'gid-1'");
    let t = as_transaction(stmt(&tree));
    assert_eq!(t.kind, TransactionStmtKind::Prepare);
    assert_eq!(t.gid.as_deref(), Some("gid-1"));

    let tree = assert_canonical_roundtrip("COMMIT PREPARED 'gid-1'");
    assert_eq!(as_transaction(stmt(&tree)).kind, TransactionStmtKind::CommitPrepared);
    assert_canonical_roundtrip("ROLLBACK PREPARED 'gid-1'");
    assert_canonicalizes("ROLLBACK PREPARED 'x'", "ROLLBACK PREPARED 'x'");
}

// ---------------------------------------------------------------- SET/RESET/SHOW

fn as_vset(node: &Node) -> &dendro_parse::pg::ast::VariableSetStmt {
    let Node::VariableSetStmt(v) = node else {
        panic!("expected VariableSetStmt, got {node:?}");
    };
    v
}

#[test]
fn set_value_roundtrip() {
    let tree = assert_canonical_roundtrip("SET a TO 1");
    let v = as_vset(stmt(&tree));
    assert_eq!(v.kind, VariableSetKind::SetValue);
    assert_eq!(v.name.as_deref(), Some("a"));
    assert!(!v.is_local);
    assert_eq!(v.args.len(), 1);

    assert_canonical_roundtrip("SET a TO 1, 2");
    assert_canonical_roundtrip("SET a.b TO 'x'");
    // `=` 与 TO AST 同形；SESSION 与裸 SET 同形。
    assert_canonicalizes("SET a = 1", "SET a TO 1");
    assert_canonicalizes("SET SESSION a TO 1", "SET a TO 1");
    assert_canonical_roundtrip("SET LOCAL a TO 1");
}

#[test]
fn set_default_and_current() {
    let tree = assert_canonical_roundtrip("SET a TO DEFAULT");
    assert_eq!(as_vset(stmt(&tree)).kind, VariableSetKind::SetDefault);
    let tree = assert_canonical_roundtrip("SET a FROM CURRENT");
    assert_eq!(as_vset(stmt(&tree)).kind, VariableSetKind::SetCurrent);
    assert_canonicalizes("SET a = DEFAULT", "SET a TO DEFAULT");
}

#[test]
fn set_special_parameters() {
    // TIME ZONE 特形：`SET TIME ZONE 'UTC'` 与 `SET timezone TO 'UTC'` AST 同形，
    // canonical 取 TIME ZONE 形态；DEFAULT/LOCAL → VAR_SET_DEFAULT。
    assert_canonicalizes("SET timezone TO 'UTC'", "SET TIME ZONE 'UTC'");
    assert_canonicalizes("SET TIME ZONE DEFAULT", "SET TIME ZONE DEFAULT");
    assert_canonicalizes("SET TIME ZONE LOCAL", "SET TIME ZONE DEFAULT");
    assert_canonicalizes("SET TIME ZONE UTC", "SET TIME ZONE 'utc'");

    // 其余特殊参数 AST 内是普通参数名（与上游一致）：
    assert_canonicalizes("SET NAMES 'UTF8'", "SET client_encoding TO 'UTF8'");
    assert_canonicalizes("SET NAMES", "SET client_encoding TO DEFAULT");
    assert_canonicalizes("SET ROLE admin", "SET role TO 'admin'");
    assert_canonicalizes(
        "SET SESSION AUTHORIZATION admin",
        "SET session_authorization TO 'admin'",
    );
    assert_canonicalizes(
        "SET SESSION AUTHORIZATION DEFAULT",
        "SET session_authorization TO DEFAULT",
    );
    assert_canonicalizes("SET SCHEMA 's1'", "SET search_path TO 's1'");
    assert_canonicalizes("SET XML OPTION DOCUMENT", "SET xmloption TO 'DOCUMENT'");
    assert_canonicalizes("SET XML OPTION CONTENT", "SET xmloption TO 'CONTENT'");
    assert_canonical_roundtrip("SET search_path TO DEFAULT");
}

#[test]
fn set_transaction_multi() {
    let tree = assert_canonical_roundtrip("SET TRANSACTION ISOLATION LEVEL serializable");
    let v = as_vset(stmt(&tree));
    assert_eq!(v.kind, VariableSetKind::SetMulti);
    assert_eq!(v.name.as_deref(), Some("TRANSACTION"));
    assert_eq!(v.args.len(), 1);

    let tree = assert_canonical_roundtrip(
        "SET SESSION CHARACTERISTICS AS TRANSACTION ISOLATION LEVEL read committed READ ONLY",
    );
    let v = as_vset(stmt(&tree));
    assert_eq!(v.name.as_deref(), Some("SESSION CHARACTERISTICS"));
    assert_eq!(v.args.len(), 2);

    assert_canonical_roundtrip("SET TRANSACTION SNAPSHOT 'snap-1'");
    // 模式表逗号/空格 AST 同形（列表顺序保留）。
    assert_canonicalizes(
        "SET TRANSACTION READ ONLY, DEFERRABLE",
        "SET TRANSACTION READ ONLY DEFERRABLE",
    );
}

#[test]
fn reset_and_show() {
    let tree = assert_canonical_roundtrip("RESET a");
    assert_eq!(as_vset(stmt(&tree)).kind, VariableSetKind::Reset);
    let tree = assert_canonical_roundtrip("RESET ALL");
    assert_eq!(as_vset(stmt(&tree)).kind, VariableSetKind::ResetAll);
    // RESET TIME ZONE 等 AST 内是普通参数名。
    assert_canonicalizes("RESET TIME ZONE", "RESET timezone");
    assert_canonicalizes(
        "RESET TRANSACTION ISOLATION LEVEL",
        "RESET transaction_isolation",
    );
    assert_canonicalizes("RESET SESSION AUTHORIZATION", "RESET session_authorization");

    let tree = assert_canonical_roundtrip("SHOW a");
    let Node::VariableShowStmt(s) = stmt(&tree) else {
        panic!("expected VariableShowStmt");
    };
    assert_eq!(s.name, "a");
    assert_canonical_roundtrip("SHOW ALL");
    assert_canonicalizes("SHOW TIME ZONE", "SHOW timezone");
    assert_canonicalizes(
        "SHOW TRANSACTION ISOLATION LEVEL",
        "SHOW transaction_isolation",
    );
    assert_canonicalizes("SHOW SESSION AUTHORIZATION", "SHOW session_authorization");
}

// ---------------------------------------------------------------- PREPARE/EXECUTE/DEALLOCATE

#[test]
fn prepare_execute_deallocate_roundtrip() {
    let tree = assert_canonical_roundtrip("PREPARE p1 AS SELECT 1");
    let Node::PrepareStmt(p) = stmt(&tree) else {
        panic!("expected PrepareStmt");
    };
    assert_eq!(p.name, "p1");
    assert!(p.argtypes.is_empty());

    let tree = assert_canonical_roundtrip("PREPARE p1 (INTEGER, TEXT) AS SELECT 1");
    let Node::PrepareStmt(p) = stmt(&tree) else {
        panic!("expected PrepareStmt");
    };
    assert_eq!(p.argtypes.len(), 2);

    assert_canonical_roundtrip("EXECUTE p1");
    let tree = assert_canonical_roundtrip("EXECUTE p1 (1, 'x')");
    let Node::ExecuteStmt(x) = stmt(&tree) else {
        panic!("expected ExecuteStmt");
    };
    assert_eq!(x.params.len(), 2);

    assert_canonical_roundtrip("DEALLOCATE p1");
    assert_canonical_roundtrip("DEALLOCATE ALL");
    // PREPARE 噪音词 AST 无痕迹 → canonical 省略。
    assert_canonicalizes("DEALLOCATE PREPARE p1", "DEALLOCATE p1");
    assert_canonicalizes("DEALLOCATE PREPARE ALL", "DEALLOCATE ALL");

    // CREATE TABLE AS EXECUTE（上游 cram 进 CreateTableAsStmt）。
    assert_canonical_roundtrip("CREATE TABLE t AS EXECUTE p1");
    assert_canonical_roundtrip("CREATE TABLE t AS EXECUTE p1 (1)");
    assert_canonicalizes("CREATE TABLE t AS EXECUTE p1 WITH DATA", "CREATE TABLE t AS EXECUTE p1");
}

// ---------------------------------------------------------------- VACUUM/ANALYZE/EXPLAIN

#[test]
fn vacuum_analyze_roundtrip() {
    let tree = assert_canonical_roundtrip("VACUUM");
    let Node::VacuumStmt(v) = stmt(&tree) else {
        panic!("expected VacuumStmt");
    };
    assert!(v.is_vacuumcmd && v.options.is_empty() && v.rels.is_empty());

    // legacy 旗标与括号选项 AST 同形（DefElem 列表）→ canonical 取括号形态。
    assert_canonicalizes("VACUUM FULL", "VACUUM (\"full\")");
    let tree = assert_canonical_roundtrip("VACUUM (\"full\", \"analyze\")");
    let Node::VacuumStmt(v) = stmt(&tree) else {
        panic!("expected VacuumStmt");
    };
    assert_eq!(v.options.len(), 2);

    let tree = assert_canonical_roundtrip("VACUUM (\"verbose\") t, u (a, b)");
    let Node::VacuumStmt(v) = stmt(&tree) else {
        panic!("expected VacuumStmt");
    };
    assert_eq!(v.rels.len(), 2);

    let tree = assert_canonical_roundtrip("ANALYZE (\"verbose\") t");
    let Node::VacuumStmt(v) = stmt(&tree) else {
        panic!("expected VacuumStmt");
    };
    assert!(!v.is_vacuumcmd);
    assert_canonicalizes("ANALYZE VERBOSE t", "ANALYZE (\"verbose\") t");
}

#[test]
fn explain_roundtrip() {
    let tree = assert_canonical_roundtrip("EXPLAIN SELECT 1");
    let Node::ExplainStmt(e) = stmt(&tree) else {
        panic!("expected ExplainStmt");
    };
    assert!(e.options.is_empty());

    let tree = assert_canonical_roundtrip("EXPLAIN (\"analyze\") SELECT 1");
    let Node::ExplainStmt(e) = stmt(&tree) else {
        panic!("expected ExplainStmt");
    };
    assert_eq!(e.options.len(), 1);

    assert_canonical_roundtrip("EXPLAIN (\"analyze\", \"verbose\") SELECT 1");
    assert_canonicalizes("EXPLAIN ANALYZE SELECT 1", "EXPLAIN (\"analyze\") SELECT 1");
    // 语法顺序是 `EXPLAIN ANALYZE [VERBOSE]`（analyze_keyword opt_verbose）。
    assert_canonicalizes(
        "EXPLAIN ANALYZE VERBOSE SELECT 1",
        "EXPLAIN (\"analyze\", \"verbose\") SELECT 1",
    );
    // EXPLAIN 可解释面：DML 与 DECLARE/EXECUTE 同样可达。
    assert_canonical_roundtrip("EXPLAIN INSERT INTO t (a) VALUES (1)");
    assert_canonical_roundtrip("EXPLAIN DECLARE c1 CURSOR FOR SELECT 1");
    assert_canonical_roundtrip("EXPLAIN EXECUTE p1");
}

// ---------------------------------------------------------------- LISTEN/DISCARD/CURSORS

#[test]
fn listen_notify_unlisten_roundtrip() {
    let tree = assert_canonical_roundtrip("LISTEN ch");
    let Node::ListenStmt(l) = stmt(&tree) else {
        panic!("expected ListenStmt");
    };
    assert_eq!(l.conditionname, "ch");

    let tree = assert_canonical_roundtrip("NOTIFY ch, 'payload'");
    let Node::NotifyStmt(n) = stmt(&tree) else {
        panic!("expected NotifyStmt");
    };
    assert_eq!(n.payload.as_deref(), Some("payload"));
    assert_canonical_roundtrip("NOTIFY ch");

    assert_canonical_roundtrip("UNLISTEN ch");
    // `UNLISTEN '*'` 的 AST 是 conditionname = NULL（上游同）。
    assert_canonical_roundtrip("UNLISTEN *");
}

#[test]
fn discard_close_roundtrip() {
    for (sql, target) in [
        ("DISCARD ALL", DiscardMode::All),
        ("DISCARD PLANS", DiscardMode::Plans),
        ("DISCARD SEQUENCES", DiscardMode::Sequences),
        ("DISCARD TEMP", DiscardMode::Temp),
    ] {
        let tree = assert_canonical_roundtrip(sql);
        let Node::DiscardStmt(d) = stmt(&tree) else {
            panic!("expected DiscardStmt");
        };
        assert_eq!(d.target, target);
    }
    // TEMPORARY 与 TEMP AST 同形。
    assert_canonicalizes("DISCARD TEMPORARY", "DISCARD TEMP");

    assert_canonical_roundtrip("CLOSE c1");
    assert_canonical_roundtrip("CLOSE ALL");
}

#[test]
fn fetch_move_roundtrip() {
    let tree = assert_canonical_roundtrip("FETCH c1");
    let Node::FetchStmt(f) = stmt(&tree) else {
        panic!("expected FetchStmt");
    };
    assert_eq!(f.direction, FetchDirection::Forward);
    assert_eq!(f.how_many, 1);
    assert!(!f.ismove);

    assert_canonical_roundtrip("FETCH ALL c1");
    assert_canonical_roundtrip("FETCH 5 c1");
    assert_canonical_roundtrip("FETCH FIRST c1");
    assert_canonical_roundtrip("FETCH LAST c1");
    assert_canonical_roundtrip("FETCH ABSOLUTE 3 c1");
    assert_canonical_roundtrip("FETCH RELATIVE -2 c1");
    assert_canonical_roundtrip("FETCH BACKWARD 3 c1");
    assert_canonical_roundtrip("FETCH BACKWARD ALL c1");

    // FROM/IN 噪音词 AST 无痕迹；FORWARD 与缺省方向同形；LAST 与 ABSOLUTE -1
    // AST 同形（canonical 取关键字形态）。
    assert_canonicalizes("FETCH FROM c1", "FETCH c1");
    assert_canonicalizes("FETCH IN c1", "FETCH c1");
    assert_canonicalizes("FETCH NEXT c1", "FETCH c1");
    assert_canonicalizes("FETCH PRIOR FROM c1", "FETCH BACKWARD c1");
    assert_canonicalizes("FETCH LAST IN c1", "FETCH LAST c1");
    assert_canonicalizes("FETCH FORWARD 3 c1", "FETCH 3 c1");
    assert_canonicalizes("FETCH FORWARD ALL c1", "FETCH ALL c1");
    assert_canonicalizes("FETCH FIRST c1", "FETCH FIRST c1");

    let tree = assert_canonical_roundtrip("MOVE BACKWARD 3 c1");
    let Node::FetchStmt(f) = stmt(&tree) else {
        panic!("expected FetchStmt");
    };
    assert!(f.ismove);
}

#[test]
fn declare_cursor_roundtrip() {
    let tree = assert_canonical_roundtrip("DECLARE c1 CURSOR FOR SELECT 1");
    let Node::DeclareCursorStmt(d) = stmt(&tree) else {
        panic!("expected DeclareCursorStmt");
    };
    // 上游恒附加 CURSOR_OPT_FAST_PLAN（规划器提示）。
    assert_eq!(d.options, CURSOR_OPT_FAST_PLAN as i32);

    let tree = assert_canonical_roundtrip("DECLARE c1 SCROLL CURSOR WITH HOLD FOR SELECT 1");
    let Node::DeclareCursorStmt(d) = stmt(&tree) else {
        panic!("expected DeclareCursorStmt");
    };
    assert_eq!(
        d.options,
        (CURSOR_OPT_SCROLL | CURSOR_OPT_HOLD | CURSOR_OPT_FAST_PLAN) as i32
    );

    assert_canonical_roundtrip("DECLARE c1 BINARY NO SCROLL INSENSITIVE CURSOR FOR SELECT 1");
    // WITHOUT HOLD 与缺省同形。
    assert_canonicalizes(
        "DECLARE c1 CURSOR WITHOUT HOLD FOR SELECT 1",
        "DECLARE c1 CURSOR FOR SELECT 1",
    );
}

// ---------------------------------------------------------------- LOCK / SEQUENCE / SCHEMA

#[test]
fn lock_roundtrip() {
    let tree = assert_canonical_roundtrip("LOCK t");
    let Node::LockStmt(l) = stmt(&tree) else {
        panic!("expected LockStmt");
    };
    // 缺省模式 = AccessExclusiveLock（8，lockdefs.h）。
    assert_eq!(l.mode, 8);
    assert_eq!(l.relations.len(), 1);
    assert!(!l.nowait);

    assert_canonical_roundtrip("LOCK t, u IN SHARE MODE");
    assert_canonical_roundtrip("LOCK t IN ROW EXCLUSIVE MODE NOWAIT");
    // `IN ACCESS EXCLUSIVE MODE` 与缺省 AST 同形；TABLE 噪音词无痕迹。
    assert_canonicalizes("LOCK TABLE t", "LOCK t");
    assert_canonicalizes("LOCK t IN ACCESS EXCLUSIVE MODE", "LOCK t");
}

#[test]
fn sequence_roundtrip() {
    let tree = assert_canonical_roundtrip("CREATE SEQUENCE s1");
    let Node::CreateSeqStmt(c) = stmt(&tree) else {
        panic!("expected CreateSeqStmt");
    };
    assert_eq!(c.sequence.relpersistence, 'p');
    assert!(!c.if_not_exists);

    assert_canonical_roundtrip("CREATE TEMP SEQUENCE s1");
    assert_canonicalizes("CREATE TEMPORARY SEQUENCE s1", "CREATE TEMP SEQUENCE s1");
    assert_canonical_roundtrip("CREATE SEQUENCE IF NOT EXISTS s1");

    let tree = assert_canonical_roundtrip(
        "CREATE SEQUENCE s1 AS BIGINT START 1 INCREMENT 2 CACHE 5 MINVALUE 1 MAXVALUE 99 CYCLE",
    );
    let Node::CreateSeqStmt(c) = stmt(&tree) else {
        panic!("expected CreateSeqStmt");
    };
    assert_eq!(c.options.len(), 7);

    assert_canonical_roundtrip("CREATE SEQUENCE s1 OWNED BY t.a");
    assert_canonical_roundtrip("CREATE SEQUENCE s1 NO CYCLE NO MAXVALUE NO MINVALUE");
    assert_canonical_roundtrip("CREATE SEQUENCE s1 RESTART");
    assert_canonical_roundtrip("ALTER SEQUENCE s1 RESTART 5 NO CYCLE");
    assert_canonical_roundtrip("ALTER SEQUENCE IF EXISTS s1 START 10");
    assert_canonicalizes("ALTER SEQUENCE s1 RESTART WITH 5", "ALTER SEQUENCE s1 RESTART 5");
    assert_canonicalizes(
        "ALTER SEQUENCE s1 INCREMENT BY 2",
        "ALTER SEQUENCE s1 INCREMENT 2",
    );

    assert_canonical_roundtrip("DROP SEQUENCE s1");
    assert_canonical_roundtrip("DROP SEQUENCE IF EXISTS s1, s2 CASCADE");
    assert_canonicalizes("DROP SEQUENCE a.b.s1 RESTRICT", "DROP SEQUENCE a.b.s1");
}

#[test]
fn schema_roundtrip() {
    let tree = assert_canonical_roundtrip("CREATE SCHEMA sch1");
    let Node::CreateSchemaStmt(c) = stmt(&tree) else {
        panic!("expected CreateSchemaStmt");
    };
    assert_eq!(c.schemaname.as_deref(), Some("sch1"));
    assert!(c.authrole.is_empty() && !c.if_not_exists);

    assert_canonical_roundtrip("CREATE SCHEMA IF NOT EXISTS sch1");
    assert_canonical_roundtrip("CREATE SCHEMA sch1 AUTHORIZATION admin");
    // 名字与 AUTHORIZATION 二者可缺其一（上游注释：不能同缺）。
    assert_canonical_roundtrip("CREATE SCHEMA AUTHORIZATION admin");
    assert_canonicalizes(
        "CREATE SCHEMA IF NOT EXISTS sch1 AUTHORIZATION CURRENT_ROLE",
        "CREATE SCHEMA IF NOT EXISTS sch1 AUTHORIZATION current_role",
    );
    assert_canonicalizes(
        "CREATE SCHEMA sch1 AUTHORIZATION public",
        "CREATE SCHEMA sch1 AUTHORIZATION public",
    );

    assert_canonical_roundtrip("DROP SCHEMA sch1");
    assert_canonical_roundtrip("DROP SCHEMA IF EXISTS s1, s2 CASCADE");
}

// ---------------------------------------------------------------- 拒绝面（含 span）

#[test]
fn kept_rejects_with_spans() {
    // 上游同文案：
    let (msg, s, e) = syntax_error("SET CATALOG 'x'");
    assert_eq!(msg, "current database cannot be changed");
    assert_eq!((s, e), (12, 15));

    let (msg, s, e) = syntax_error("CREATE SCHEMA IF NOT EXISTS sch1 CREATE TABLE t (a int)");
    assert_eq!(msg, "CREATE SCHEMA IF NOT EXISTS cannot include schema elements");
    assert_eq!((s, e), (33, 55));

    let (msg, s, e) = syntax_error("CREATE SCHEMA sch1 CREATE TABLE t (a int)");
    assert_eq!(msg, "CREATE SCHEMA schema elements are not supported");
    assert_eq!((s, e), (19, 41));

    // 本片未译的 utility/DDL 族在 stmt: 层显式拒绝（不再静默空语句）。
    for (sql, msg) in [
        ("TRUNCATE t", "TRUNCATE is not supported"),
        ("MERGE INTO t USING u ON true WHEN MATCHED THEN DELETE", "MERGE is not supported"),
        ("COPY t TO STDOUT", "COPY is not supported"),
        ("COMMENT ON TABLE t IS 'x'", "COMMENT ON is not supported"),
        ("GRANT SELECT ON t TO PUBLIC", "GRANT is not supported"),
        ("REVOKE SELECT ON t FROM PUBLIC", "REVOKE is not supported"),
        ("SECURITY LABEL ON TABLE t IS 'x'", "SECURITY LABEL is not supported"),
        ("SET CONSTRAINTS ALL DEFERRED", "SET CONSTRAINTS is not supported"),
        ("CHECKPOINT", "CHECKPOINT is not supported"),
        ("CREATE EXTENSION pgcrypto", "CREATE EXTENSION is not supported"),
        ("CREATE DATABASE d1", "CREATE DATABASE is not supported"),
        ("DROP DATABASE d1", "DROP DATABASE is not supported"),
        ("CREATE ROLE r1", "CREATE ROLE is not supported"),
        ("CREATE TABLESPACE ts LOCATION '/x'", "CREATE TABLESPACE is not supported"),
        ("CREATE FUNCTION f() RETURNS int LANGUAGE sql", "CREATE FUNCTION is not supported"),
        ("DROP FUNCTION f", "DROP FUNCTION/PROCEDURE is not supported"),
        ("CREATE TRIGGER tr AFTER INSERT ON t EXECUTE FUNCTION f()", "CREATE TRIGGER is not supported"),
        ("CREATE TYPE t1 AS (a int)", "CREATE TYPE/OPERATOR/AGGREGATE/COLLATION is not supported"),
        ("REFRESH MATERIALIZED VIEW mv", "REFRESH MATERIALIZED VIEW is not supported"),
        ("DO $$ BEGIN END $$", "DO is not supported"),
        ("REINDEX TABLE t", "REINDEX is not supported"),
        ("CLUSTER t", "CLUSTER is not supported"),
        ("LOAD 'lib'", "LOAD is not supported"),
    ] {
        let (m, s, e) = syntax_error(sql);
        assert_eq!(m, msg, "reject message for {sql:?}");
        assert_eq!(s, 0, "reject span starts at statement start for {sql:?}");
        assert_eq!(e, sql.len(), "reject span ends at statement end for {sql:?}");
    }

    // EXPLAIN/PREPARE 的不可解释/不可预备形态（内嵌桩为 Empty）。
    let (msg, _, _) = syntax_error("EXPLAIN MERGE INTO t USING u ON true WHEN MATCHED THEN DELETE");
    assert_eq!(msg, "EXPLAIN of this statement form is not supported");
    let (msg, _, _) = syntax_error("PREPARE p1 AS MERGE INTO t USING u ON true WHEN MATCHED THEN DELETE");
    assert_eq!(msg, "PREPARE of this statement form is not supported");

    // CTAS-EXECUTE 的 TEMP/UNLOGGED 形态（与 CTAS 同口径）。
    let (msg, _, _) = syntax_error("CREATE TEMP TABLE t AS EXECUTE p1");
    assert_eq!(msg, "CREATE TEMP/UNLOGGED TABLE AS EXECUTE is not supported");
}

#[test]
fn multi_statement_mix() {
    let tree = reparse_ok("BEGIN; SET a TO 1; SELECT 1; COMMIT");
    assert_eq!(tree.stmts.len(), 4);
    assert!(matches!(stmt_of(&tree, 0), Node::TransactionStmt(_)));
    assert!(matches!(stmt_of(&tree, 1), Node::VariableSetStmt(_)));
    assert!(matches!(stmt_of(&tree, 2), Node::SelectStmt(_)));
    assert!(matches!(stmt_of(&tree, 3), Node::TransactionStmt(_)));
    assert_eq!(unparse(&tree), "BEGIN; SET a TO 1; SELECT 1; COMMIT");
}

fn stmt_of(tree: &ParseTree, i: usize) -> &Node {
    let Node::RawStmt(raw) = &tree.stmts[i] else {
        panic!("expected RawStmt");
    };
    &raw.stmt
}
