//! PP10b 第二十一片 golden：剩余 DDL（分区族 / INHERITS / 临时表 / ON COMMIT /
//! TABLESPACE+USING / 约束属性（DEFERRABLE/NOT VALID/NO INHERIT）/ EXCLUDE /
//! UNIQUE|PRIMARY KEY USING INDEX / opclass 参数 / 其余 ALTER TABLE 子命令 /
//! ALTER INDEX|SEQUENCE|MATERIALIZED VIEW RENAME）。
//!
//! 断言口径（与上游 PG 16 `gram.y` / `parsenodes.h` 对齐）：
//! - 分区：`PartitionSpec{strategy('h'/'l'/'r'), partParams, location}` /
//!   `PartitionElem{name|expr, collation, opclass}` / `PartitionBoundSpec`
//!   （LIST `listdatums`、RANGE `lowerdatums`+`upperdatums`、HASH
//!   `modulus`+`remainder`（grammar 折叠 DefElem）、`DEFAULT`）/
//!   `PartitionCmd{name, bound, concurrent}`（`AlterTableCmd.def`）；
//! - INHERITS：`CreateStmt.inhRelations`（`Node::RangeVar` 列表）；
//! - 临时/UNLOGGED：`relpersistence 't'/'u'`（GLOBAL 弃用 WARNING 丢弃，
//!   D-36/D-40/D-42 同口径）；`ON COMMIT …` → `CreateStmt.oncommit`；
//! - TABLESPACE / USING am：`CreateStmt.tablespacename` /
//!   `CreateStmt.accessMethod`（`CREATE INDEX` 的 `tableSpace` 既有字段）；
//! - 约束属性：上游 `processCASbits` 逐形态镜像——CHECK/FK 的 `NOT VALID`
//!   （`skip_validation`，`initially_valid = !skip_validation`）、CHECK 的
//!   `NO INHERIT`（`is_no_inherit`）、UNIQUE/PRIMARY KEY/EXCLUDE 的
//!   DEFERRABLE 族；其余组合上游同文案拒绝；
//! - EXCLUDE：`Constraint{access_method, exclusions, where_clause,
//!   indexspace, deferrable…}`（`exclusions` 元素是二元素 List
//!   `[IndexElem, List(opnames)]`，`OPERATOR()` 装饰 canonical 化掉）；
//! - USING INDEX：`Constraint.indexname`（UNIQUE/PRIMARY KEY）；
//! - opclass 参数：`IndexElem.opclassopts`（`reloptions` → `DefElem` 列表）；
//! - ALTER TABLE 子命令：`AlterTableCmd` 新 subtype（VALIDATE/DROP
//!   CONSTRAINT、SET STORAGE、DROP EXPRESSION、ATTACH/DETACH PARTITION、
//!   REPLICA IDENTITY（`ReplicaIdentityStmt`）、ENABLE/DISABLE
//!   TRIGGER|RULE|RLS）+ `ALTER INDEX` 的 `AlterTableStmt`（objtype
//!   OBJECT_INDEX）；
//! - RENAME：`ALTER {INDEX|SEQUENCE|MATERIALIZED VIEW} [IF EXISTS] … RENAME TO`
//!   （`RenameStmt.renameType`/`relationType`）。
//!
//! 拒绝面：表级 `WITH (reloptions)`（`CREATE TABLE … OF type` 已由第二十三片转正）
//! （`OptWith`）、`UNIQUE/PRIMARY KEY/EXCLUDE NOT VALID`、
//! `CHECK DEFERRABLE`、`NO INHERIT` 非 CHECK、HASH bound 缺
//! modulus/remainder / 重复 / 未知键、非法分区策略、
//! `ALTER SEQUENCE/VIEW/MATERIALIZED VIEW/FOREIGN TABLE` 的
//! alter_table_cmds 形态与 `ALL IN TABLESPACE`（stmt 门）。
//! `CREATE TEMP/UNLOGGED VIEW` 自第三十三片转正（OptTemp 落 relpersistence）。

use dendro_parse::pg::ast::{
    Node, ObjectType, ParseTree, PartitionBoundSpec, PartitionCmd, PartitionElem, PartitionSpec,
    AlterTableCmd, AlterTableStmt, AlterTableType, Constraint, CreateStmt, IndexElem,
    ReplicaIdentityStmt, RenameStmt, PARTITION_STRATEGY_HASH, PARTITION_STRATEGY_LIST,
    PARTITION_STRATEGY_RANGE, REPLICA_IDENTITY_FULL, REPLICA_IDENTITY_NOTHING,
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

fn as_create(node: &Node) -> &CreateStmt {
    let Node::CreateStmt(n) = node else {
        panic!("expected CreateStmt, got {node:?}");
    };
    n
}

fn as_alter(node: &Node) -> &AlterTableStmt {
    let Node::AlterTableStmt(n) = node else {
        panic!("expected AlterTableStmt, got {node:?}");
    };
    n
}

fn as_constraint(node: &Node) -> &Constraint {
    let Node::Constraint(n) = node else {
        panic!("expected Constraint, got {node:?}");
    };
    n
}

fn reparse_ok(src: &str) -> ParseTree {
    parse(src).unwrap_or_else(|e| panic!("{src:?} should parse: {e}"))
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

fn syntax_error(src: &str) -> (String, usize, usize) {
    let err = parse(src).expect_err("expected parse error");
    match err {
        ParseError::Syntax { message, span } => (message, span.start.offset, span.end.offset),
        other => panic!("expected Syntax, got {other:?}"),
    }
}

// ---------------------------------------------------------------- 分区键

#[test]
fn partition_by_range_roundtrip() {
    let tree = assert_canonical_roundtrip("CREATE TABLE t (a INTEGER) PARTITION BY RANGE (a)");
    let c = as_create(stmt(&tree));
    let Node::PartitionSpec(spec) = c.part_spec.as_ref() else {
        panic!("expected PartitionSpec, got {:?}", c.part_spec);
    };
    assert_eq!(spec.strategy, PARTITION_STRATEGY_RANGE);
    assert_eq!(spec.location, 27);
    assert_eq!(spec.part_params.len(), 1);
    let Node::PartitionElem(e) = &spec.part_params[0] else {
        panic!("expected PartitionElem");
    };
    assert_eq!(e.name.as_deref(), Some("a"));
    assert!(e.expr.is_empty());
}

#[test]
fn partition_by_list_and_hash_roundtrip() {
    assert_canonical_roundtrip("CREATE TABLE t (a INTEGER) PARTITION BY LIST (a)");
    assert_canonical_roundtrip("CREATE TABLE t (a INTEGER) PARTITION BY HASH (a)");
    let tree = reparse_ok("CREATE TABLE t (a INTEGER) PARTITION BY HASH (a, b)");
    let Node::PartitionSpec(spec) = as_create(stmt(&tree)).part_spec.as_ref() else {
        panic!("expected PartitionSpec");
    };
    assert_eq!(spec.strategy, PARTITION_STRATEGY_HASH);
    assert_eq!(spec.part_params.len(), 2);
}

#[test]
fn partition_by_expr_and_opclass() {
    // 表达式形态 + COLLATE + opclass。
    assert_canonical_roundtrip("CREATE TABLE t (a INTEGER) PARTITION BY RANGE ((a + 1))");
    assert_canonical_roundtrip("CREATE TABLE t (a INTEGER) PARTITION BY RANGE (a myops)");
    // func_expr_windowless 形态 canonical 化为带括号 a_expr 形态（同一
    // PartitionElem{name: NULL, expr}，位置字节不变）。
    assert_canonicalizes(
        "CREATE TABLE t (a INTEGER) PARTITION BY RANGE (upper(a))",
        "CREATE TABLE t (a INTEGER) PARTITION BY RANGE ((upper(a)))",
    );
    let tree = reparse_ok("CREATE TABLE t (a INTEGER) PARTITION BY LIST (a COLLATE \"C\", (b + 1) myops)");
    let Node::PartitionSpec(spec) = as_create(stmt(&tree)).part_spec.as_ref() else {
        panic!("expected PartitionSpec");
    };
    assert_eq!(spec.part_params.len(), 2);
    let Node::PartitionElem(e0) = &spec.part_params[0] else {
        panic!("expected PartitionElem");
    };
    assert!(!e0.collation.is_empty());
    let Node::PartitionElem(e1) = &spec.part_params[1] else {
        panic!("expected PartitionElem");
    };
    assert!(e1.name.is_none());
    assert!(!e1.expr.is_empty());
    assert_eq!(e1.opclass, [Node::String("myops".to_string())]);
    // 引号标识符经 lexer downcase（既有 corpus `SELECT a COLLATE "C"` 同口径）。
    assert_canonicalizes(
        "CREATE TABLE t (a INTEGER) PARTITION BY LIST (a COLLATE \"C\", (b + 1) myops)",
        "CREATE TABLE t (a INTEGER) PARTITION BY LIST (a COLLATE c, (b + 1) myops)",
    );
}

#[test]
fn partition_of_forms() {
    let tree = assert_canonical_roundtrip(
        "CREATE TABLE t2 PARTITION OF t FOR VALUES FROM (1) TO (10)",
    );
    let c = as_create(stmt(&tree));
    assert_eq!(c.inh_relations.len(), 1);
    assert!(matches!(&c.inh_relations[0], Node::RangeVar(_)));
    let Node::PartitionBoundSpec(b) = c.partbound.as_ref() else {
        panic!("expected PartitionBoundSpec");
    };
    assert_eq!(b.strategy, PARTITION_STRATEGY_RANGE);
    assert_eq!(b.lowerdatums.len(), 1);
    assert_eq!(b.upperdatums.len(), 1);
    assert_eq!(b.modulus, -1);
    assert!(!b.is_default);

    let tree = assert_canonical_roundtrip("CREATE TABLE t3 PARTITION OF t FOR VALUES IN (1, 2, 3)");
    let Node::PartitionBoundSpec(b) = as_create(stmt(&tree)).partbound.as_ref() else {
        panic!("expected PartitionBoundSpec");
    };
    assert_eq!(b.strategy, PARTITION_STRATEGY_LIST);
    assert_eq!(b.listdatums.len(), 3);

    let tree = assert_canonical_roundtrip(
        "CREATE TABLE t4 PARTITION OF t FOR VALUES WITH (modulus 4, remainder 1)",
    );
    let Node::PartitionBoundSpec(b) = as_create(stmt(&tree)).partbound.as_ref() else {
        panic!("expected PartitionBoundSpec");
    };
    assert_eq!(b.strategy, PARTITION_STRATEGY_HASH);
    assert_eq!(b.modulus, 4);
    assert_eq!(b.remainder, 1);

    let tree = assert_canonical_roundtrip("CREATE TABLE t5 PARTITION OF t DEFAULT");
    let Node::PartitionBoundSpec(b) = as_create(stmt(&tree)).partbound.as_ref() else {
        panic!("expected PartitionBoundSpec");
    };
    assert!(b.is_default);

    // 带列定义（columnOptions：列名 + 约束，无类型——上游同）+ UNLOGGED 持久化。
    assert_canonical_roundtrip(
        "CREATE UNLOGGED TABLE t6 PARTITION OF t (b UNIQUE) FOR VALUES IN (7)",
    );
    assert_canonical_roundtrip(
        "CREATE TABLE t7 PARTITION OF t (a NOT NULL, PRIMARY KEY (a)) FOR VALUES IN (7)",
    );
    // IF NOT EXISTS 形态。
    assert_canonical_roundtrip(
        "CREATE TABLE IF NOT EXISTS t6 PARTITION OF t FOR VALUES IN (7)",
    );
}

// ---------------------------------------------------------------- INHERITS

#[test]
fn inherits_roundtrip() {
    let tree = assert_canonical_roundtrip("CREATE TABLE t (a INTEGER) INHERITS (p1, p2)");
    let c = as_create(stmt(&tree));
    assert_eq!(c.inh_relations.len(), 2);
    assert!(matches!(&c.inh_relations[0], Node::RangeVar(_)));
    assert!(c.partbound.is_empty() && c.part_spec.is_empty());

    assert_canonical_roundtrip("CREATE TABLE IF NOT EXISTS t (a INTEGER) INHERITS (s.p1)");
}

// ------------------------------------------------- 临时 / UNLOGGED / ON COMMIT

#[test]
fn temp_and_unlogged_tables() {
    let tree = assert_canonical_roundtrip("CREATE TEMP TABLE t (a INTEGER)");
    assert_eq!(as_create(stmt(&tree)).relation.relpersistence, 't');
    let tree = assert_canonical_roundtrip("CREATE UNLOGGED TABLE t (a INTEGER)");
    assert_eq!(as_create(stmt(&tree)).relation.relpersistence, 'u');

    // GLOBAL/LOCAL/TEMPORARY 拼写 canonical 化（GLOBAL 弃用告警丢弃，D-36 口径）。
    assert_canonicalizes("CREATE LOCAL TEMPORARY TABLE t (a INTEGER)", "CREATE TEMP TABLE t (a INTEGER)");
    assert_canonicalizes("CREATE GLOBAL TEMPORARY TABLE t (a INTEGER)", "CREATE TEMP TABLE t (a INTEGER)");
    assert_canonicalizes("CREATE GLOBAL TEMP TABLE t (a INTEGER)", "CREATE TEMP TABLE t (a INTEGER)");
    // TEMP/UNLOGGED VIEW 自第三十三片转正（view.relpersistence）。
    let tree = assert_canonical_roundtrip("CREATE TEMP VIEW v AS SELECT 1");
    let Node::ViewStmt(v) = stmt(&tree) else {
        panic!("expected ViewStmt");
    };
    assert_eq!(v.view.relpersistence, 't');
    let tree = assert_canonical_roundtrip("CREATE UNLOGGED VIEW v AS SELECT 1");
    let Node::ViewStmt(v) = stmt(&tree) else {
        panic!("expected ViewStmt");
    };
    assert_eq!(v.view.relpersistence, 'u');
}

#[test]
fn on_commit_forms() {
    assert_canonical_roundtrip("CREATE TEMP TABLE t (a INTEGER) ON COMMIT DROP");
    assert_canonical_roundtrip("CREATE TEMP TABLE t (a INTEGER) ON COMMIT DELETE ROWS");
    assert_canonical_roundtrip("CREATE TEMP TABLE t (a INTEGER) ON COMMIT PRESERVE ROWS");
    let tree = reparse_ok("CREATE TEMP TABLE t (a INTEGER) ON COMMIT DROP");
    let c = as_create(stmt(&tree));
    assert_eq!(
        c.oncommit,
        dendro_parse::pg::ast::OnCommitAction::Drop
    );
}

// ------------------------------------------------- TABLESPACE / USING am

#[test]
fn tablespace_and_access_method() {
    let tree = assert_canonical_roundtrip("CREATE TABLE t (a INTEGER) TABLESPACE ts");
    assert_eq!(as_create(stmt(&tree)).tablespacename.as_deref(), Some("ts"));

    let tree = assert_canonical_roundtrip("CREATE TABLE t (a INTEGER) USING heap");
    assert_eq!(as_create(stmt(&tree)).access_method.as_deref(), Some("heap"));

    assert_canonical_roundtrip("CREATE TABLE t (a INTEGER) USING heap TABLESPACE ts");
    // CREATE INDEX 的 TABLESPACE（IndexStmt.tableSpace 既有字段放行）。
    assert_canonical_roundtrip("CREATE INDEX i ON t (a) TABLESPACE ts");
}

// ------------------------------------------------- 约束属性

#[test]
fn table_constraint_deferrable() {
    let tree = assert_canonical_roundtrip(
        "CREATE TABLE t (a INTEGER, CONSTRAINT u UNIQUE (a) DEFERRABLE INITIALLY DEFERRED)",
    );
    let Node::Constraint(c) = &as_create(stmt(&tree)).table_elts[1] else {
        panic!("expected Constraint");
    };
    assert!(c.deferrable && c.initdeferred);

    assert_canonical_roundtrip("CREATE TABLE t (a INTEGER, PRIMARY KEY (a) DEFERRABLE)");
    assert_canonical_roundtrip(
        "CREATE TABLE t (a INTEGER, CONSTRAINT f FOREIGN KEY (a) REFERENCES u (b) DEFERRABLE)",
    );
}

#[test]
fn constraint_not_valid() {
    let tree = assert_canonical_roundtrip(
        "CREATE TABLE t (a INTEGER, CONSTRAINT c CHECK (a > 0) NOT VALID)",
    );
    let Node::Constraint(c) = &as_create(stmt(&tree)).table_elts[1] else {
        panic!("expected Constraint");
    };
    assert!(c.skip_validation);
    assert!(!c.initially_valid);

    // FK NOT VALID（表级）。
    assert_canonical_roundtrip(
        "CREATE TABLE t (a INTEGER, CONSTRAINT f FOREIGN KEY (a) REFERENCES u (b) NOT VALID)",
    );
    assert_canonical_roundtrip(
        "ALTER TABLE t ADD CONSTRAINT f FOREIGN KEY (a) REFERENCES u (b) NOT VALID",
    );
    // 列级 REFERENCES 不能携带 ConstraintAttributeSpec（上游同：语法错误）。
    let (msg, _, _) = syntax_error("CREATE TABLE t (a INTEGER REFERENCES u NOT VALID)");
    assert!(msg.starts_with("syntax error"));
}

#[test]
fn check_no_inherit() {
    let tree = assert_canonical_roundtrip("CREATE TABLE t (a INTEGER CHECK (a > 0) NO INHERIT)");
    let Node::ColumnDef(col) = &as_create(stmt(&tree)).table_elts[0] else {
        panic!("expected ColumnDef");
    };
    let Node::Constraint(chk) = &col.constraints[0] else {
        panic!("expected column constraint");
    };
    assert!(chk.is_no_inherit);
    // 表级 CHECK NO INHERIT 上游 parse 亦接受（bit 落 is_no_inherit）。
    let tree = reparse_ok("CREATE TABLE t (a INTEGER, CHECK (a > 0) NO INHERIT)");
    let Node::Constraint(chk) = &as_create(stmt(&tree)).table_elts[1] else {
        panic!("expected Constraint");
    };
    assert!(chk.is_no_inherit);
    assert_canonical_roundtrip("CREATE TABLE t (a INTEGER, CHECK (a > 0) NO INHERIT)");
}

// ---------------------------------------------------------------- EXCLUDE

#[test]
fn exclude_constraint() {
    let tree = assert_canonical_roundtrip(
        "CREATE TABLE t (a INTEGER, CONSTRAINT x EXCLUDE USING gist (a WITH =))",
    );
    let Node::Constraint(c) = &as_create(stmt(&tree)).table_elts[1] else {
        panic!("expected Constraint");
    };
    assert_eq!(c.contype, dendro_parse::pg::ast::ConstrType::Exclusion);
    assert_eq!(c.access_method.as_deref(), Some("gist"));
    assert_eq!(c.exclusions.len(), 1);
    // exclusions 元素 = [IndexElem, List(opnames)]（上游 list_make2 形态）。
    let Node::List(parts) = &c.exclusions[0] else {
        panic!("expected exclusion element List");
    };
    assert_eq!(parts.len(), 2);
    assert!(matches!(&parts[0], Node::IndexElem(_)));
    assert_eq!(&parts[1], &Node::List(vec![Node::String("=".to_string())]));

    // 缺省 access method = btree；多元素 + WHERE + OPERATOR() 装饰 canonical 化。
    assert_canonical_roundtrip("CREATE TABLE t (a INTEGER, EXCLUDE (a WITH =))");
    assert_canonical_roundtrip(
        "CREATE TABLE t (a INTEGER, EXCLUDE (a WITH =, b WITH <>) WHERE (c > 0))",
    );
    assert_canonicalizes(
        "CREATE TABLE t (a INTEGER, EXCLUDE (a WITH OPERATOR (pg.=)))",
        "CREATE TABLE t (a INTEGER, EXCLUDE (a WITH pg.=))",
    );
    // deferrable + WHERE。
    assert_canonical_roundtrip(
        "CREATE TABLE t (a INTEGER, EXCLUDE (a WITH =) WHERE (a > 0) DEFERRABLE)",
    );
}

// ---------------------------------------------------------------- USING INDEX

#[test]
fn unique_and_pk_using_index() {
    let tree = assert_canonical_roundtrip("CREATE TABLE t (a INTEGER, UNIQUE USING INDEX i)");
    let Node::Constraint(c) = &as_create(stmt(&tree)).table_elts[1] else {
        panic!("expected Constraint");
    };
    assert_eq!(c.contype, dendro_parse::pg::ast::ConstrType::Unique);
    assert_eq!(c.indexname.as_deref(), Some("i"));
    assert!(c.keys.is_empty());

    assert_canonical_roundtrip(
        "CREATE TABLE t (a INTEGER, CONSTRAINT pk PRIMARY KEY USING INDEX ipi)",
    );
    assert_canonical_roundtrip("CREATE TABLE t (a INTEGER, UNIQUE USING INDEX i DEFERRABLE)");
    // ADD CONSTRAINT 形态（同一 ConstraintElem 路径）。
    assert_canonical_roundtrip("ALTER TABLE t ADD UNIQUE USING INDEX i");
    // USING INDEX TABLESPACE。
    assert_canonical_roundtrip(
        "CREATE TABLE t (a INTEGER, UNIQUE (a) USING INDEX TABLESPACE ts)",
    );
}

// ---------------------------------------------------------------- opclass 参数

#[test]
fn index_opclass_options() {
    let tree = assert_canonical_roundtrip("CREATE INDEX i ON t USING gist (a myops(siglen = 4))");
    let Node::IndexStmt(idx) = stmt(&tree) else {
        panic!("expected IndexStmt");
    };
    let e: &IndexElem = &idx.index_params[0];
    assert_eq!(e.opclassopts.len(), 1);
    assert!(matches!(&e.opclassopts[0], Node::DefElem(_)));

    // 字符串实参（def_arg reserved_keyword 与 Sconst 同为 Node::String）
    // canonical 化为字符串字面量（再解析经 def_arg Sconst 臂同形）。
    assert_canonicalizes(
        "CREATE INDEX i ON t (a myops(siglen = 4, fast = on))",
        "CREATE INDEX i ON t (a myops(siglen = 4, fast = 'on'))",
    );
    assert_canonical_roundtrip("CREATE INDEX i ON t (a myops(m.n = 1))");
    assert_canonical_roundtrip("CREATE INDEX i ON t ((a + b) myops(siglen = 2))");
    // UNIQUE INDEX 与 INCLUDE/ASC 组合仍同形。
    assert_canonical_roundtrip("CREATE UNIQUE INDEX i ON t (a myops(siglen = 4) ASC)");
}

// ------------------------------------------------- ALTER TABLE 新子命令

#[test]
fn alter_attach_detach_partition() {
    let tree = assert_canonical_roundtrip(
        "ALTER TABLE t ATTACH PARTITION t2 FOR VALUES FROM (1) TO (10)",
    );
    let a = as_alter(stmt(&tree));
    let Node::AlterTableCmd(cmd) = &a.cmds[0] else {
        panic!("expected AlterTableCmd");
    };
    assert_eq!(cmd.subtype, AlterTableType::AttachPartition);
    let Node::PartitionCmd(pc) = cmd.def.as_ref() else {
        panic!("expected PartitionCmd");
    };
    let PartitionCmd { name, bound, concurrent } = pc.as_ref();
    assert_eq!(name.relname, "t2");
    assert!(!bound.is_empty());
    assert!(!concurrent);

    assert_canonical_roundtrip("ALTER TABLE t ATTACH PARTITION t2 FOR VALUES IN (1)");
    assert_canonical_roundtrip("ALTER TABLE t ATTACH PARTITION t2 DEFAULT");
    assert_canonical_roundtrip("ALTER TABLE t DETACH PARTITION t2");
    assert_canonical_roundtrip("ALTER TABLE t DETACH PARTITION t2 CONCURRENTLY");
    assert_canonical_roundtrip("ALTER TABLE t DETACH PARTITION t2 FINALIZE");
    assert_canonical_roundtrip("ALTER TABLE IF EXISTS t DETACH PARTITION t2");
    // ALTER INDEX ATTACH PARTITION（index_partition_cmd）。
    let tree = assert_canonical_roundtrip("ALTER INDEX i ATTACH PARTITION ip");
    let a = as_alter(stmt(&tree));
    assert_eq!(a.objtype, ObjectType::Index);
    let Node::AlterTableCmd(cmd) = &a.cmds[0] else {
        panic!("expected AlterTableCmd");
    };
    assert_eq!(cmd.subtype, AlterTableType::AttachPartition);
}

#[test]
fn alter_validate_drop_constraint() {
    assert_canonical_roundtrip("ALTER TABLE t VALIDATE CONSTRAINT c");
    assert_canonical_roundtrip("ALTER TABLE t DROP CONSTRAINT c");
    assert_canonical_roundtrip("ALTER TABLE t DROP CONSTRAINT c CASCADE");
    // RESTRICT 缺省省略。
    assert_canonicalizes(
        "ALTER TABLE t DROP CONSTRAINT c RESTRICT",
        "ALTER TABLE t DROP CONSTRAINT c",
    );
    assert_canonicalizes(
        "ALTER TABLE t DROP CONSTRAINT IF EXISTS c RESTRICT",
        "ALTER TABLE t DROP CONSTRAINT IF EXISTS c",
    );
    // 多命令组合。
    assert_canonical_roundtrip("ALTER TABLE t VALIDATE CONSTRAINT c, DROP CONSTRAINT IF EXISTS d");
}

#[test]
fn alter_storage_and_expression() {
    assert_canonical_roundtrip("ALTER TABLE t ALTER COLUMN a SET STORAGE external");
    assert_canonical_roundtrip("ALTER TABLE t ALTER COLUMN a SET STORAGE main");
    // 大写拼写 canonical 化（lexer 对未加引号标识符同上游 downcase）。
    assert_canonicalizes(
        "ALTER TABLE t ALTER COLUMN a SET STORAGE EXTERNAL",
        "ALTER TABLE t ALTER COLUMN a SET STORAGE external",
    );
    assert_canonical_roundtrip("ALTER TABLE t ALTER COLUMN a DROP EXPRESSION");
    assert_canonical_roundtrip("ALTER TABLE t ALTER COLUMN a DROP EXPRESSION IF EXISTS");
    // SET DEFAULT / SET|DROP NOT NULL 复核（既有能力与新 subtype 并存）。
    assert_canonical_roundtrip(
        "ALTER TABLE t ALTER COLUMN a SET STORAGE plain, ALTER COLUMN a SET NOT NULL",
    );
}

#[test]
fn alter_replica_identity() {
    let tree = assert_canonical_roundtrip("ALTER TABLE t REPLICA IDENTITY FULL");
    let Node::AlterTableCmd(cmd) = &as_alter(stmt(&tree)).cmds[0] else {
        panic!("expected AlterTableCmd");
    };
    assert_eq!(cmd.subtype, AlterTableType::ReplicaIdentity);
    let Node::ReplicaIdentityStmt(ri) = cmd.def.as_ref() else {
        panic!("expected ReplicaIdentityStmt");
    };
    let ReplicaIdentityStmt { identity_type, name } = ri.as_ref();
    assert_eq!(*identity_type, REPLICA_IDENTITY_FULL);
    assert!(name.is_none());

    assert_canonical_roundtrip("ALTER TABLE t REPLICA IDENTITY NOTHING");
    let tree = reparse_ok("ALTER TABLE t REPLICA IDENTITY DEFAULT");
    let Node::AlterTableCmd(cmd) = &as_alter(stmt(&tree)).cmds[0] else {
        panic!("expected AlterTableCmd");
    };
    let Node::ReplicaIdentityStmt(ri) = cmd.def.as_ref() else {
        panic!("expected ReplicaIdentityStmt");
    };
    assert_eq!(ri.identity_type, dendro_parse::pg::ast::REPLICA_IDENTITY_DEFAULT);
    assert_canonical_roundtrip("ALTER TABLE t REPLICA IDENTITY USING INDEX i");
}

#[test]
fn alter_trigger_rule_rls() {
    assert_canonical_roundtrip("ALTER TABLE t ENABLE TRIGGER trg");
    assert_canonical_roundtrip("ALTER TABLE t ENABLE ALWAYS TRIGGER trg");
    assert_canonical_roundtrip("ALTER TABLE t ENABLE REPLICA TRIGGER trg");
    assert_canonical_roundtrip("ALTER TABLE t ENABLE TRIGGER ALL");
    assert_canonical_roundtrip("ALTER TABLE t ENABLE TRIGGER USER");
    assert_canonical_roundtrip("ALTER TABLE t DISABLE TRIGGER trg");
    assert_canonical_roundtrip("ALTER TABLE t DISABLE TRIGGER ALL");
    assert_canonical_roundtrip("ALTER TABLE t DISABLE TRIGGER USER");
    assert_canonical_roundtrip("ALTER TABLE t ENABLE RULE r");
    assert_canonical_roundtrip("ALTER TABLE t ENABLE ALWAYS RULE r");
    assert_canonical_roundtrip("ALTER TABLE t ENABLE REPLICA RULE r");
    assert_canonical_roundtrip("ALTER TABLE t DISABLE RULE r");
    assert_canonical_roundtrip("ALTER TABLE t ENABLE ROW LEVEL SECURITY");
    assert_canonical_roundtrip("ALTER TABLE t DISABLE ROW LEVEL SECURITY");
    assert_canonical_roundtrip("ALTER TABLE t FORCE ROW LEVEL SECURITY");
    assert_canonical_roundtrip("ALTER TABLE t NO FORCE ROW LEVEL SECURITY");
    // 逗号组合（ENABLE TRIGGER + VALIDATE CONSTRAINT）。
    assert_canonical_roundtrip("ALTER TABLE t ENABLE TRIGGER trg, VALIDATE CONSTRAINT c");
}

// ------------------------------------------------- RENAME 新对象类型

#[test]
fn rename_index_sequence_matview() {
    let tree = assert_canonical_roundtrip("ALTER INDEX i RENAME TO j");
    let Node::RenameStmt(r) = stmt(&tree) else {
        panic!("expected RenameStmt");
    };
    let RenameStmt { rename_type, relation_type, subname, .. } = r.as_ref();
    assert_eq!(*rename_type, ObjectType::Index);
    assert_eq!(*relation_type, ObjectType::Index);
    assert!(subname.is_none());

    assert_canonical_roundtrip("ALTER INDEX IF EXISTS i RENAME TO j");
    assert_canonical_roundtrip("ALTER SEQUENCE s RENAME TO s2");
    assert_canonical_roundtrip("ALTER SEQUENCE IF EXISTS s RENAME TO s2");
    assert_canonical_roundtrip("ALTER MATERIALIZED VIEW mv RENAME TO mv2");
    assert_canonical_roundtrip("ALTER MATERIALIZED VIEW IF EXISTS mv RENAME TO mv2");
    // 既有路径复核。
    assert_canonical_roundtrip("ALTER TABLE t RENAME TO t2");
}

// ------------------------------------------------- 列级 STORAGE（次要放行）

#[test]
fn column_storage_in_table_def() {
    let tree = assert_canonical_roundtrip("CREATE TABLE t (a INTEGER STORAGE external)");
    let Node::ColumnDef(col) = &as_create(stmt(&tree)).table_elts[0] else {
        panic!("expected ColumnDef");
    };
    assert_eq!(col.storage_name.as_deref(), Some("external"));
    // STORAGE DEFAULT 归一为 pstrdup("default")（default 是保留字，渲染加引号；
    // 再解析经 quoted IDENT 回到同一字符串）。
    assert_canonicalizes(
        "CREATE TABLE t (a INTEGER STORAGE DEFAULT)",
        "CREATE TABLE t (a INTEGER STORAGE \"default\")",
    );
}

// ---------------------------------------------------------------- 拒绝面

#[test]
fn rejects_with_spans() {
    // CREATE TABLE … OF type 已由第二十三片转正
    // （tests/pg_dml_utility_pa8_roundtrip.rs）；`(cols)` 前置列清单形态
    // 仍是上游语法错误。
    let (msg, _, _) = syntax_error("CREATE TABLE t (a INTEGER) OF mytype");
    assert!(msg.starts_with("syntax error"));

    // 表级 WITH (reloptions) 保持拒绝（OptWith）。
    let (msg, s, e) = syntax_error("CREATE TABLE t (a INTEGER) WITH (fillfactor = 70)");
    assert_eq!(msg, "WITH storage parameters are not supported");
    assert_eq!((s, e), (27, 31));

    // INDEX 的 WITH (storage parameters) 同口径（opt_reloptions）。
    let (msg, _, _) = syntax_error("CREATE INDEX i ON t (a) WITH (fillfactor = 70)");
    assert_eq!(msg, "WITH storage parameters are not supported");

    // UNIQUE/PRIMARY KEY NOT VALID / NO INHERIT（processCASbits 镜像）。
    let (msg, s, e) = syntax_error("CREATE TABLE t (a INTEGER, UNIQUE (a) NOT VALID)");
    assert_eq!(msg, "UNIQUE constraints cannot be marked NOT VALID");
    assert_eq!((s, e), (38, 47));
    let (msg, s, e) = syntax_error("CREATE TABLE t (a INTEGER, PRIMARY KEY (a) NO INHERIT)");
    assert_eq!(msg, "PRIMARY KEY constraints cannot be marked NO INHERIT");
    assert_eq!((s, e), (43, 53));

    // CHECK DEFERRABLE / FK NO INHERIT。
    let (msg, s, e) = syntax_error("CREATE TABLE t (a INTEGER, CHECK (a > 0) DEFERRABLE)");
    assert_eq!(msg, "CHECK constraints cannot be marked DEFERRABLE");
    assert_eq!((s, e), (39, 51));
    let (msg, _, _) = syntax_error(
        "CREATE TABLE t (a INTEGER, FOREIGN KEY (a) REFERENCES u (b) NO INHERIT)",
    );
    assert_eq!(msg, "FOREIGN KEY constraints cannot be marked NO INHERIT");

    // EXCLUDE NOT VALID / NO INHERIT。
    let (msg, _, _) = syntax_error("CREATE TABLE t (a INTEGER, EXCLUDE (a WITH =) NOT VALID)");
    assert_eq!(msg, "EXCLUDE constraints cannot be marked NOT VALID");
    let (msg, _, _) = syntax_error("CREATE TABLE t (a INTEGER, EXCLUDE (a WITH =) NO INHERIT)");
    assert_eq!(msg, "EXCLUDE constraints cannot be marked NO INHERIT");

    // 非法分区策略。
    let (msg, s, e) = syntax_error("CREATE TABLE t (a INTEGER) PARTITION BY XMLQUERY (a)");
    assert_eq!(msg, "unrecognized partitioning strategy \"xmlquery\"");
    assert_eq!((s, e), (27, 36));

    // HASH bound 校验（重复 / 缺失 / 未知键，位置为 WITH token——D-42 受控偏差）。
    // "must be specified" 上游无 parser_errposition——本镜像落在 @3
    // （"FOR VALUES WITH" span）。
    let (msg, s, e) = syntax_error("CREATE TABLE t2 PARTITION OF t FOR VALUES WITH (modulus 4)");
    assert_eq!(msg, "remainder for hash partition must be specified");
    assert_eq!((s, e), (42, 46));
    let (msg, s, e) = syntax_error(
        "CREATE TABLE t2 PARTITION OF t FOR VALUES WITH (modulus 4, modulus 2, remainder 1)",
    );
    assert_eq!(msg, "modulus for hash partition provided more than once");
    assert_eq!((s, e), (42, 46));
    let (msg, _, _) = syntax_error(
        "CREATE TABLE t2 PARTITION OF t FOR VALUES WITH (bogus 1, modulus 2, remainder 1)",
    );
    assert_eq!(msg, "unrecognized hash partition bound specification \"bogus\"");

    // 第三十二片起 ALTER TABLE 剩余子命令 / ALL IN TABLESPACE / 宿主形态
    // 全部转正（正例见 tests/pg_final32_pa8_roundtrip.rs）；保留定义域与
    // 属性校验负例。
    assert_canonical_roundtrip("ALTER TABLE ALL IN TABLESPACE ts SET TABLESPACE ts2");
    assert_canonical_roundtrip("ALTER SEQUENCE s VALIDATE CONSTRAINT c");
    assert_canonical_roundtrip("ALTER SEQUENCE s SET LOGGED");
    assert_canonical_roundtrip("ALTER TABLE t SET (fillfactor = 40)");
    assert_canonical_roundtrip("ALTER TABLE t OWNER TO role1");
    let (msg, s, e) = syntax_error("ALTER TABLE t ALTER COLUMN 0 SET STATISTICS 10");
    assert_eq!(msg, "column number must be in range from 1 to 32767");
    let idx = "ALTER TABLE t ALTER COLUMN 0 SET STATISTICS 10".find('0').unwrap();
    assert_eq!((s, e), (idx, idx + 1));
    // CHECK 约束不带 WHERE（语法错误；EXCLUDE 才有 OptWhereClause）。
    let (msg, _, _) = syntax_error("ALTER TABLE t ADD CONSTRAINT c CHECK (a > 0) WHERE (b > 0)");
    assert_eq!(msg, "syntax error");
}

#[test]
fn multi_statement_mix() {
    // 多语句混合（DDL 新面 + 既有面）在同一 parse 树里逐句成立。
    let src = "CREATE TABLE p (a INTEGER) PARTITION BY RANGE (a); \
                CREATE TABLE p1 PARTITION OF p FOR VALUES FROM (0) TO (10); \
                ALTER TABLE p ATTACH PARTITION p2 FOR VALUES FROM (10) TO (20); \
                CREATE TEMP TABLE tmp1 (x INTEGER) ON COMMIT DROP; \
                ALTER INDEX p_a_idx ATTACH PARTITION p1_a_idx";
    let tree = reparse_ok(src);
    assert_eq!(tree.stmts.len(), 5);
    let sql1 = unparse(&tree);
    let tree2 = reparse_ok(&sql1);
    assert_eq!(tree2, tree);
    assert_eq!(unparse(&tree2), sql1);
}
