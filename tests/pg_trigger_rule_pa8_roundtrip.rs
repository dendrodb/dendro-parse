//! PP10b 第二十六片 golden：触发器 / 规则 / 事件触发器族（PA8）。
//!
//! 断言口径（与上游 PG 16 `gram.y` / `parsenodes.h` 对齐）：
//! - `CREATE [OR REPLACE] [CONSTRAINT] TRIGGER`：`TriggerActionTime` ×3、
//!   `TriggerEvents`/`TriggerOneEvent`（INSERT / DELETE / UPDATE [OF cols] /
//!   TRUNCATE，OR 位或合并 + 重复事件上游同文案拒绝）、`TriggerWhen`、
//!   `TriggerReferencing`（`NEW|OLD TABLE|ROW [AS] name`）、
//!   `TriggerForSpec`（`FOR [EACH] ROW|STATEMENT`）、`TriggerFuncArgs`、
//!   约束触发器的 `FROM opposite_rel` + `ConstraintAttributeSpec`
//!   （`processCASbits` 镜像）；
//! - `ALTER TRIGGER … RENAME TO`（`RenameStmt { OBJECT_TRIGGER }`）、
//!   `ALTER TRIGGER … [NO] DEPENDS ON EXTENSION`（`AlterObjectDependsStmt`）；
//! - `DROP [IF EXISTS] TRIGGER … ON …`（`DropStmt`，objects = 表名段 + 触发器名）；
//! - `CREATE [OR REPLACE] RULE`（`RuleStmt` + `RuleActionList`/`Multi`/`Stmt
//!   [OrEmpty]`/`opt_instead`/`event` ×4，动作复用既有 stmt 面）；
//! - `CREATE EVENT TRIGGER`（含 `WHEN tag IN (…) [AND …]`）、
//!   `ALTER EVENT TRIGGER ENABLE|DISABLE|ENABLE [ALWAYS|REPLICA]`、
//!   `DROP [IF EXISTS] EVENT TRIGGER`。
//!
//! canonical 化要点：多事件顺序上游 AST 即不保留（位或）→ 按固定顺序
//! INSERT/DELETE/UPDATE/TRUNCATE 还原；`FOR [EACH] STATEMENT`、`ALSO`、
//! `NOT DEFERRABLE`、`INITIALLY IMMEDIATE` 与缺省同 AST → canonical 取短形；
//! `TriggerFuncArg` 的 Iconst/FCONST/Sconst/ColLabel 同为 `Node::String` →
//! 数字串取裸数字、其余按标识符/引号形态还原。
//!
//! 注意：上游 REL_16_16 没有 `ALTER TRIGGER … ENABLE|DISABLE` 独立语句
//! （`enable_trigger` 产生式仅被 `AlterEventTrigStmt` 使用；表级
//! ENABLE/DISABLE TRIGGER 走 `ALTER TABLE …`，第二十一片已译）——该形态
//! 是上游语法错误，本镜像同面拒绝。

use dendro_parse::pg::ast::{
    CmdType, CreateTrigStmt, Node, ObjectType, ParseTree, TRIGGER_DISABLED, TRIGGER_FIRES_ALWAYS,
    TRIGGER_FIRES_ON_ORIGIN, TRIGGER_FIRES_ON_REPLICA,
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

// ------------------------------------------------------------ CREATE TRIGGER

#[test]
fn create_trigger_forms() {
    // 最小形态：无 FOR（= STATEMENT 缺省）、无 WHEN、无参数。
    let t = roundtrip_canonical("CREATE TRIGGER t1 BEFORE INSERT ON my_table EXECUTE FUNCTION fn()");
    let Node::CreateTrigStmt(c) = stmt(&t) else {
        panic!("expected CreateTrigStmt");
    };
    assert!(!c.replace);
    assert!(!c.isconstraint);
    assert_eq!(c.trigname, "t1");
    assert_eq!(c.relation.relname, "my_table");
    assert!(!c.row, "FOR 省略 = STATEMENT（row=false）");
    assert_eq!(c.timing, dendro_parse::pg::ast::TRIGGER_TYPE_BEFORE);
    assert_eq!(c.events, dendro_parse::pg::ast::TRIGGER_TYPE_INSERT);
    assert!(c.columns.is_empty());
    assert!(c.when_clause.is_empty());
    assert!(c.funcname == vec![Node::String("fn".into())]);
    assert!(c.args.is_empty());

    // 全形态：schema 限定表、UPDATE OF 列、REFERENCING、FOR EACH ROW、WHEN、
    // 函数实参（标识符 / 整数；串形态与标识符同 AST，单独断言 canonical）。
    let t = roundtrip_canonical(
        "CREATE TRIGGER t2 AFTER UPDATE OF a, b ON s.tbl REFERENCING NEW TABLE AS nt OLD ROW AS orow FOR EACH ROW WHEN (a > 1) EXECUTE FUNCTION fn(x, 3)",
    );
    let Node::CreateTrigStmt(c2) = stmt(&t) else {
        panic!("expected CreateTrigStmt");
    };
    assert_eq!(c2.relation.schemaname.as_deref(), Some("s"));
    assert_eq!(c2.events, dendro_parse::pg::ast::TRIGGER_TYPE_UPDATE);
    assert_eq!(
        c2.columns,
        vec![Node::String("a".into()), Node::String("b".into())]
    );
    assert!(c2.row);
    assert!(!c2.when_clause.is_empty());
    assert_eq!(c2.transition_rels.len(), 2);
    assert!(matches!(&c2.transition_rels[0], Node::TriggerTransition(tt) if tt.is_new && tt.is_table && tt.name == "nt"));
    assert!(matches!(&c2.transition_rels[1], Node::TriggerTransition(tt) if !tt.is_new && !tt.is_table && tt.name == "orow"));
    assert_eq!(
        c2.args,
        vec![Node::String("x".into()), Node::String("3".into())]
    );

    // INSTEAD OF（视图触发器）。
    roundtrip_canonical(
        "CREATE TRIGGER t3 INSTEAD OF DELETE ON v FOR EACH ROW EXECUTE FUNCTION f2()",
    );

    // 多事件（TRUNCATE 加入）。
    roundtrip_canonical(
        "CREATE TRIGGER t4 AFTER INSERT OR DELETE OR TRUNCATE ON t EXECUTE FUNCTION f3()",
    );

    // OR REPLACE + 裸 `AS` 省略形态的 REFERENCING（opt_as 可省）。
    assert_canonical(
        "CREATE OR REPLACE TRIGGER t5 AFTER UPDATE ON t REFERENCING OLD TABLE old_t EXECUTE FUNCTION f4()",
        "CREATE OR REPLACE TRIGGER t5 AFTER UPDATE ON t REFERENCING OLD TABLE AS old_t EXECUTE FUNCTION f4()",
    );

    // 多事件顺序上游不进 AST（位或）→ canonical 按固定顺序还原；
    // STATEMENT 与缺省同 AST → canonical 省略。
    assert_canonical(
        "CREATE TRIGGER t6 AFTER UPDATE OR INSERT ON t EXECUTE FUNCTION f5()",
        "CREATE TRIGGER t6 AFTER INSERT OR UPDATE ON t EXECUTE FUNCTION f5()",
    );
    assert_canonical(
        "CREATE TRIGGER t7 AFTER DELETE ON t FOR EACH STATEMENT EXECUTE FUNCTION f6()",
        "CREATE TRIGGER t7 AFTER DELETE ON t EXECUTE FUNCTION f6()",
    );
    // 串实参与 ColLabel 同 AST（makeString）→ canonical 统一裸标识符。
    assert_canonical(
        "CREATE TRIGGER t8 AFTER INSERT ON t EXECUTE FUNCTION f7('helper')",
        "CREATE TRIGGER t8 AFTER INSERT ON t EXECUTE FUNCTION f7(helper)",
    );
}

#[test]
fn create_constraint_trigger_forms() {
    let t = roundtrip_canonical(
        "CREATE CONSTRAINT TRIGGER ct1 AFTER INSERT ON my_table FROM other_table DEFERRABLE INITIALLY DEFERRED FOR EACH ROW WHEN (a > 1) EXECUTE FUNCTION fn(1)",
    );
    let Node::CreateTrigStmt(c) = stmt(&t) else {
        panic!("expected CreateTrigStmt");
    };
    assert!(c.isconstraint);
    assert!(c.row, "约束触发器恒 FOR EACH ROW");
    assert_eq!(c.timing, dendro_parse::pg::ast::TRIGGER_TYPE_AFTER);
    assert!(c.transition_rels.is_empty(), "约束触发器 transitionRels = NIL");
    assert!(c.deferrable);
    assert!(c.initdeferred);
    let Node::RangeVar(constrrel) = c.constrrel.as_ref() else {
        panic!("expected constrrel RangeVar");
    };
    assert_eq!(constrrel.relname, "other_table");

    // 无 FROM / 无属性 / 无 WHEN 形态。
    roundtrip_canonical(
        "CREATE CONSTRAINT TRIGGER ct2 AFTER UPDATE OF a ON t FOR EACH ROW EXECUTE FUNCTION f()",
    );

    // NOT DEFERRABLE / INITIALLY IMMEDIATE 与缺省同 AST（processCASbits 只落
    // true 位）→ canonical 省略。
    assert_canonical(
        "CREATE CONSTRAINT TRIGGER ct3 AFTER INSERT ON t NOT DEFERRABLE FOR EACH ROW EXECUTE FUNCTION f()",
        "CREATE CONSTRAINT TRIGGER ct3 AFTER INSERT ON t FOR EACH ROW EXECUTE FUNCTION f()",
    );
    assert_canonical(
        "CREATE CONSTRAINT TRIGGER ct4 AFTER INSERT ON t DEFERRABLE INITIALLY IMMEDIATE FOR EACH ROW EXECUTE FUNCTION f()",
        "CREATE CONSTRAINT TRIGGER ct4 AFTER INSERT ON t DEFERRABLE FOR EACH ROW EXECUTE FUNCTION f()",
    );

    // 约束触发器必须是 AFTER + FOR EACH ROW。
    let (msg, _, _) = syntax_error("CREATE CONSTRAINT TRIGGER ct5 BEFORE INSERT ON t FOR EACH ROW EXECUTE FUNCTION f()");
    assert!(msg.starts_with("syntax error"), "{msg}");
    let (msg, _, _) = syntax_error("CREATE CONSTRAINT TRIGGER ct6 AFTER INSERT ON t EXECUTE FUNCTION f()");
    assert!(msg.starts_with("syntax error"), "{msg}");

    // NOT VALID / NO INHERIT：上游 processCASbits 传 NULL 静默忽略，本镜像
    // 沿用 process_cas_bits 显式拒绝口径（DEVIATIONS D-42 占位符同形）。
    let (msg, s, e) = syntax_error("CREATE CONSTRAINT TRIGGER ct7 AFTER INSERT ON t NOT VALID FOR EACH ROW EXECUTE FUNCTION f()");
    assert_eq!(msg, "TRIGGER constraints cannot be marked NOT VALID");
    assert_eq!((s, e), (48, 57));
    let (msg, _, _) = syntax_error("CREATE CONSTRAINT TRIGGER ct8 AFTER INSERT ON t NO INHERIT FOR EACH ROW EXECUTE FUNCTION f()");
    assert_eq!(msg, "TRIGGER constraints cannot be marked NO INHERIT");
}

#[test]
fn create_trigger_rejects_duplicate_events() {
    // 上游同文案（parser_yyerror 无位置前缀），span 锚在首个事件组。
    let (msg, s, e) =
        syntax_error("CREATE TRIGGER dup AFTER INSERT OR INSERT ON t EXECUTE FUNCTION f()");
    assert_eq!(msg, "duplicate trigger events specified");
    assert_eq!((s, e), (25, 31));

    // UPDATE 重复同理。
    let (msg, _, _) = syntax_error("CREATE TRIGGER dup2 AFTER UPDATE OF a OR UPDATE OF b ON t EXECUTE FUNCTION f()");
    assert_eq!(msg, "duplicate trigger events specified");

    // 残缺语法错误带 span。
    let (msg, s, e) = syntax_error("CREATE TRIGGER t BEFORE ON t EXECUTE FUNCTION f()");
    assert!(msg.starts_with("syntax error"), "{msg}");
    assert_eq!((s, e), (24, 26));

    let (msg, _, _) = syntax_error("CREATE TRIGGER t EXECUTE FUNCTION f()");
    assert!(msg.starts_with("syntax error"), "{msg}");
}

// ------------------------------------------------------------ ALTER / DROP TRIGGER

#[test]
fn alter_and_drop_trigger() {
    let t = roundtrip_canonical("ALTER TRIGGER t1 ON my_table RENAME TO t1b");
    let Node::RenameStmt(r) = stmt(&t) else {
        panic!("expected RenameStmt");
    };
    assert_eq!(r.rename_type, ObjectType::Trigger);
    assert_eq!(r.subname.as_deref(), Some("t1"));
    assert_eq!(r.relation.relname, "my_table");
    assert_eq!(r.newname, "t1b");
    assert!(!r.missing_ok);

    roundtrip_canonical("ALTER TRIGGER t2 ON s.tbl RENAME TO t2b");

    // DEPENDS ON EXTENSION 两形态。
    let t = roundtrip_canonical("ALTER TRIGGER t1 ON my_table DEPENDS ON EXTENSION ext1");
    let Node::AlterObjectDependsStmt(d) = stmt(&t) else {
        panic!("expected AlterObjectDependsStmt");
    };
    assert_eq!(d.object_type, ObjectType::Trigger);
    assert!(!d.remove);
    assert_eq!(d.extname, "ext1");
    assert!(matches!(d.object.as_ref(), Node::List(v) if v == &vec![Node::String("t1".into())]));

    roundtrip_canonical("ALTER TRIGGER t1 ON my_table NO DEPENDS ON EXTENSION ext1");

    // DROP TRIGGER … ON …（objects = [表名段 + 触发器名]）。
    let t = roundtrip_canonical("DROP TRIGGER t1 ON my_table");
    let Node::DropStmt(d) = stmt(&t) else {
        panic!("expected DropStmt");
    };
    assert_eq!(d.remove_type, ObjectType::Trigger);
    assert!(!d.missing_ok);
    assert_eq!(
        d.objects,
        vec![Node::List(vec![
            Node::String("my_table".into()),
            Node::String("t1".into())
        ])]
    );

    roundtrip_canonical("DROP TRIGGER IF EXISTS t2 ON s.tbl CASCADE");
}

// ---------------------------------------------------------------- CREATE RULE

#[test]
fn create_rule_forms() {
    let t = roundtrip_canonical("CREATE RULE r1 AS ON SELECT TO my_table DO INSTEAD NOTHING");
    let Node::RuleStmt(r) = stmt(&t) else {
        panic!("expected RuleStmt");
    };
    assert_eq!(r.rulename, "r1");
    assert_eq!(r.event, CmdType::Select);
    assert_eq!(r.relation.relname, "my_table");
    assert!(r.instead);
    assert!(r.actions.is_empty(), "DO NOTHING = actions NIL");
    assert!(r.where_clause.is_empty());

    // 单语句动作（无 INSTEAD = ALSO/缺省，canonical 取短形 DO）。
    let t = roundtrip_canonical("CREATE RULE r2 AS ON INSERT TO my_table DO SELECT 1");
    let Node::RuleStmt(r2) = stmt(&t) else {
        panic!("expected RuleStmt");
    };
    assert!(!r2.instead);
    assert_eq!(r2.actions.len(), 1);
    assert!(matches!(r2.actions[0], Node::SelectStmt(_)));

    // WHERE 条件 + 括号多语句动作。
    let t = roundtrip_canonical(
        "CREATE OR REPLACE RULE r3 AS ON UPDATE TO my_table WHERE x > 0 DO (UPDATE my_table SET a = 1; NOTIFY chan)",
    );
    let Node::RuleStmt(r3) = stmt(&t) else {
        panic!("expected RuleStmt");
    };
    assert!(r3.replace);
    assert_eq!(r3.event, CmdType::Update);
    assert!(!r3.where_clause.is_empty());
    assert_eq!(r3.actions.len(), 2);
    assert!(matches!(r3.actions[0], Node::UpdateStmt(_)));
    assert!(matches!(r3.actions[1], Node::NotifyStmt(_)));

    // DELETE / INSERT 事件 + DO ALSO 显式形态与缺省同 AST → canonical DO。
    assert_canonical(
        "CREATE RULE r4 AS ON DELETE TO my_table DO ALSO DELETE FROM my_table",
        "CREATE RULE r4 AS ON DELETE TO my_table DO DELETE FROM my_table",
    );
    // 单语句的括号形态与裸形态同 AST → canonical 取裸形态。
    assert_canonical(
        "CREATE RULE r5 AS ON INSERT TO my_table DO (SELECT 1)",
        "CREATE RULE r5 AS ON INSERT TO my_table DO SELECT 1",
    );
    // 空语句按上游丢弃：(SELECT 1; ;) 与 (SELECT 1) 同 AST。
    assert_canonical(
        "CREATE RULE r6 AS ON INSERT TO my_table DO (SELECT 1; )",
        "CREATE RULE r6 AS ON INSERT TO my_table DO SELECT 1",
    );

    // event ×4 之外的 ON 事件（MERGE 等）上游即语法错误。
    let (msg, _, _) = syntax_error("CREATE RULE r7 AS ON MERGE TO my_table DO NOTHING");
    assert!(msg.starts_with("syntax error"), "{msg}");
    // WHERE 缺 expr / DO 缺动作同理。
    let (msg, _, _) = syntax_error("CREATE RULE r8 AS ON INSERT TO my_table WHERE DO NOTHING");
    assert!(msg.starts_with("syntax error"), "{msg}");
}

// -------------------------------------------------------------- EVENT TRIGGER

#[test]
fn event_trigger_forms() {
    let t = roundtrip_canonical(
        "CREATE EVENT TRIGGER et1 ON ddl_command_start EXECUTE FUNCTION f()",
    );
    let Node::CreateEventTrigStmt(e) = stmt(&t) else {
        panic!("expected CreateEventTrigStmt");
    };
    assert_eq!(e.trigname, "et1");
    assert_eq!(e.eventname, "ddl_command_start");
    assert!(e.whenclause.is_empty());
    assert_eq!(e.funcname, vec![Node::String("f".into())]);

    // WHEN … IN (…) AND …（values 恒字符串字面量）。
    let t = roundtrip_canonical(
        "CREATE EVENT TRIGGER et2 ON ddl_command_start WHEN tag IN ('CREATE TABLE', 'ALTER TABLE') AND object_type IN ('table') EXECUTE FUNCTION s.f()",
    );
    let Node::CreateEventTrigStmt(e2) = stmt(&t) else {
        panic!("expected CreateEventTrigStmt");
    };
    assert_eq!(e2.whenclause.len(), 2);
    assert!(matches!(&e2.whenclause[0], Node::DefElem(d) if d.defname == "tag"));
    assert!(matches!(&e2.whenclause[1], Node::DefElem(d) if d.defname == "object_type"));
    assert_eq!(e2.funcname, vec![Node::String("s".into()), Node::String("f".into())]);

    // EXECUTE FUNCTION 与 EXECUTE PROCEDURE 同 AST → canonical 统一 FUNCTION。
    assert_canonical(
        "CREATE EVENT TRIGGER et3 ON sql_drop EXECUTE PROCEDURE f()",
        "CREATE EVENT TRIGGER et3 ON sql_drop EXECUTE FUNCTION f()",
    );
    assert_canonical(
        "CREATE EVENT TRIGGER et5 ON table_rewrite WHEN tag IN ('DROP TABLE') EXECUTE PROCEDURE f2()",
        "CREATE EVENT TRIGGER et5 ON table_rewrite WHEN tag IN ('DROP TABLE') EXECUTE FUNCTION f2()",
    );

    // ALTER EVENT TRIGGER enable_trigger ×4。
    let t = roundtrip_canonical("ALTER EVENT TRIGGER et1 ENABLE");
    let Node::AlterEventTrigStmt(a) = stmt(&t) else {
        panic!("expected AlterEventTrigStmt");
    };
    assert_eq!(a.tgenabled, TRIGGER_FIRES_ON_ORIGIN);

    let t = roundtrip_canonical("ALTER EVENT TRIGGER et1 ENABLE ALWAYS");
    let Node::AlterEventTrigStmt(a2) = stmt(&t) else {
        panic!("expected AlterEventTrigStmt");
    };
    assert_eq!(a2.tgenabled, TRIGGER_FIRES_ALWAYS);

    let t = roundtrip_canonical("ALTER EVENT TRIGGER et1 ENABLE REPLICA");
    let Node::AlterEventTrigStmt(a3) = stmt(&t) else {
        panic!("expected AlterEventTrigStmt");
    };
    assert_eq!(a3.tgenabled, TRIGGER_FIRES_ON_REPLICA);

    let t = roundtrip_canonical("ALTER EVENT TRIGGER et1 DISABLE");
    let Node::AlterEventTrigStmt(a4) = stmt(&t) else {
        panic!("expected AlterEventTrigStmt");
    };
    assert_eq!(a4.tgenabled, TRIGGER_DISABLED);

    // DROP EVENT TRIGGER（drop_type_name → name_list 形态，objects 裸 String）。
    let t = roundtrip_canonical("DROP EVENT TRIGGER et1");
    let Node::DropStmt(d) = stmt(&t) else {
        panic!("expected DropStmt");
    };
    assert_eq!(d.remove_type, ObjectType::EventTrigger);
    assert_eq!(d.objects, vec![Node::String("et1".into())]);

    roundtrip_canonical("DROP EVENT TRIGGER IF EXISTS et1 CASCADE");
}

// ------------------------------------------------- 负例与保留拒绝面（带 span）

#[test]
fn negatives_and_kept_rejects_with_spans() {
    // 1. 上游无 ALTER TRIGGER ENABLE|DISABLE 独立语句（enable_trigger 只归
    //    AlterEventTrigStmt）→ 语法错误；表级走 ALTER TABLE …（片 21 已译）。
    let (msg, s, e) = syntax_error("ALTER TRIGGER t1 ON my_table ENABLE");
    assert!(msg.starts_with("syntax error"), "{msg}");
    assert_eq!((s, e), (29, 35));

    // 2. ALTER EVENT TRIGGER RENAME（原 RenameStmt 门拒绝面）已随第三十片
    //    全对象族转直译——本片改为：触发器无 OWNER（上游无该语法面），
    //    `ALTER TRIGGER … OWNER TO` 仍为语法错误；EVENT TRIGGER RENAME
    //    转为已支持面（golden 见 pg_alter_all_pa8_roundtrip）。
    let (msg, _, _) = syntax_error("ALTER TRIGGER t1 ON my_table OWNER TO r1");
    assert!(msg.starts_with("syntax error"), "{msg}");

    // 3. 表挂对象的 DROP 放行 TRIGGER（第二十六片）、POLICY（第二十七片）
    //    与 RULE（第三十六片）。
    let t = roundtrip_canonical("DROP RULE r1 ON my_table");
    let Node::DropStmt(d) = stmt(&t) else {
        panic!("expected DropStmt");
    };
    assert_eq!(d.remove_type, ObjectType::Rule);
    assert_eq!(
        d.objects,
        vec![Node::List(vec![
            Node::String("my_table".into()),
            Node::String("r1".into())
        ])]
    );

    // 4. FUNCTION/MATERIALIZED VIEW 的 DEPENDS ON EXTENSION 自第三十一片
    //    转正（tests/pg_objects_final_pa8_roundtrip.rs）；仍拒绝的 ALTER
    //    TABLE DEPENDS 走语法错误。
    parse("ALTER FUNCTION f(INTEGER) DEPENDS ON EXTENSION ext1")
        .expect("ALTER FUNCTION DEPENDS should parse");
    parse("ALTER MATERIALIZED VIEW mv1 DEPENDS ON EXTENSION ext1")
        .expect("ALTER MATERIALIZED VIEW DEPENDS should parse");

    // 5. name_list 对象只放行 SCHEMA/ACCESS METHOD/EVENT TRIGGER（第二十九
    // 片起再放行 SERVER/FOREIGN DATA WRAPPER/PUBLICATION）。
    let (msg, s, e) = syntax_error("DROP EXTENSION ext1");
    assert_eq!(
        msg,
        "only DROP SCHEMA/ACCESS METHOD/EVENT TRIGGER/SERVER/FOREIGN DATA WRAPPER/PUBLICATION is supported for name-list object types"
    );
    assert_eq!((s, e), (5, 14));

    // 6. EVENT TRIGGER 的 WHEN 值只接受字符串字面量。
    let (msg, _, _) =
        syntax_error("CREATE EVENT TRIGGER et4 ON ddl_command_start WHEN tag IN (1) EXECUTE FUNCTION f()");
    assert!(msg.starts_with("syntax error"), "{msg}");

    // 7. 事件触发器的事件名是 ColLabel（必填），缺 ON 即语法错误。
    let (msg, _, _) = syntax_error("CREATE EVENT TRIGGER et5 EXECUTE FUNCTION f()");
    assert!(msg.starts_with("syntax error"), "{msg}");

    // 8. RULE 动作只接受 SELECT/INSERT/UPDATE/DELETE/NOTIFY。
    let (msg, _, _) = syntax_error("CREATE RULE r9 AS ON SELECT TO my_table DO SET work_mem = '1GB'");
    assert!(msg.starts_with("syntax error"), "{msg}");
}

#[test]
fn multi_statement_mix() {
    let sql = "CREATE TRIGGER t1 BEFORE INSERT ON my_table FOR EACH ROW EXECUTE FUNCTION fn(); CREATE CONSTRAINT TRIGGER ct1 AFTER INSERT ON my_table DEFERRABLE FOR EACH ROW EXECUTE FUNCTION f(); ALTER TRIGGER t1 ON my_table RENAME TO t1b; ALTER TRIGGER t1b ON my_table DEPENDS ON EXTENSION ext1; CREATE RULE r1 AS ON INSERT TO my_table DO INSTEAD NOTHING; CREATE EVENT TRIGGER et1 ON ddl_command_start EXECUTE FUNCTION f(); ALTER EVENT TRIGGER et1 ENABLE ALWAYS; DROP EVENT TRIGGER et1; DROP TRIGGER t1b ON my_table; DROP TRIGGER IF EXISTS ct1 ON my_table CASCADE";
    let tree = roundtrip_canonical(sql);
    assert_eq!(tree.stmts.len(), 10);
}

#[test]
fn union_and_node_sizes_29_5() {
    assert_eq!(
        std::mem::size_of::<dendro_parse::pg::ast::CoreYySType>(),
        496,
        "CoreYySType must stay at 496 bytes (29.5: large fields heap-boxed)"
    );
    assert_eq!(
        std::mem::size_of::<Node>(),
        216,
        "Node must stay at 216 bytes (all new AST variants boxed)"
    );
}

#[test]
#[ignore = "stack probe: run with PROBE_CASE=select|trigger|rule PROBE_KB=<n> -- --ignored"]
fn stack_frame_probe() {
    let kb: usize = std::env::var("PROBE_KB")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(2048);
    let case = std::env::var("PROBE_CASE").unwrap_or_else(|_| "select".into());
    let sql = match case.as_str() {
        "select" => "SELECT a + b * c FROM t1 JOIN t2 ON t1.id = t2.id WHERE t1.x IN (1, 2, 3) GROUP BY a, b ORDER BY a DESC LIMIT 10".to_string(),
        "trigger" => {
            let mut s = String::from(
                "CREATE TRIGGER big_trg AFTER INSERT OR UPDATE OF a, b, c ON my_table REFERENCING NEW TABLE AS nt OLD TABLE AS ot FOR EACH ROW WHEN (a > 1 AND b < 2) EXECUTE FUNCTION fn(",
            );
            for i in 0..20 {
                if i > 0 {
                    s.push_str(", ");
                }
                s.push_str(&format!("arg{i}"));
            }
            s.push_str(")");
            s
        }
        "rule" => {
            let mut s = String::from("CREATE RULE big_rule AS ON INSERT TO my_table DO (");
            for i in 0..12 {
                if i > 0 {
                    s.push_str("; ");
                }
                s.push_str(&format!("UPDATE my_table SET a = {i} WHERE x > {i}"));
            }
            s.push_str(")");
            s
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
