//! PP13 第三十六片 golden：oracle 缺口 11 条逐族转正（PA8）。
//!
//! 覆盖（PG raw 语法接受 ⇒ 本仓接受，镜像 PG 16 `gram.y` / `parsenodes.h`）：
//! - 函数调用扩展：`f(VARIADIC x)`（`FuncCall.func_variadic`）、命名实参
//!   `a => 1` / `a := 1`（`NamedArgExpr{arg, name, argnumber=-1, location}`，
//!   canonical 统一 `=>`）、函数表列定义表 `COLLATE`（`TableFuncElement` →
//!   `ColumnDef.coll_clause`）与共享 `opt_collate_clause` 的
//!   `ALTER TABLE … ALTER COLUMN TYPE … COLLATE …` /
//!   `ALTER TYPE … ALTER ATTRIBUTE … TYPE … COLLATE …`；
//! - `GENERATED … AS IDENTITY (seq_opts)`：`OptParenthesizedSeqOptList`
//!   → `Constraint.options`（复用 `SeqOptElem` 的 `DefElem` 列表）；
//!   `ALTER TABLE … ADD GENERATED … AS IDENTITY (…)` 同面；
//! - `SECURITY LABEL` 冷对象补齐：`EXTENSION` / `FOREIGN TABLE` /
//!   `SUBSCRIPTION` 与同族可达的 `CONVERSION` / `STATISTICS` /
//!   `PUBLICATION`；
//! - `DROP RULE r ON tbl`（`DropStmt{OBJECT_RULE}`，objects = 表名段 + 规则名）；
//! - storage parameters：`CREATE TABLESPACE … WITH (…)` 与
//!   `CREATE INDEX … WITH (…)` / `CREATE VIEW` / MatView（共享
//!   `opt_reloptions` 直译），约束级 `WITH (…)`（UNIQUE / PRIMARY KEY /
//!   EXCLUDE 五臂 `opt_definition` 直译，`Constraint.options`）；
//! - `ALTER EXTENSION … ADD|DROP FOREIGN TABLE|CONVERSION`
//!   （`object_type_any_name` 对象族，`AlterExtensionContentsStmt`）。
//!
//! 负例覆盖各族的仍拒绝/语法错误 span；PA9 帧恒定 64 KiB 栈探针
//! （`PROBE_CASE=oracle_gaps`，`PROBE_KB` 缺省 64）。

use dendro_parse::pg::ast::{
    AlterExtensionAction, AlterExtensionContentsStmt, ColumnDef, ConstrType, Constraint,
    CreateTableSpaceStmt, DefElem, DropBehavior, DropStmt, FuncCall, IndexStmt, NamedArgExpr, Node,
    ObjectType, ParseTree, SecLabelStmt,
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

fn assert_canonical(src: &str, want: &str) -> ParseTree {
    let first = parse(src).unwrap_or_else(|e| panic!("parse failed for {src:?}: {e}"));
    let rendered = unparse(&first);
    assert_eq!(rendered, want, "canonical form for {src:?}");
    let second = parse(&rendered).unwrap_or_else(|e| panic!("reparse failed for {rendered:?}: {e}"));
    assert_eq!(unparse(&second), rendered, "canonical not idempotent");
    first
}

// ------------------------------------------------------------ 1. VARIADIC args

#[test]
fn variadic_function_arguments() {
    let t = roundtrip_canonical("SELECT f(VARIADIC x)");
    let Node::SelectStmt(sel) = stmt(&t) else { panic!("expected SelectStmt") };
    let Node::ResTarget(rt) = &sel.target_list[0] else { panic!("expected ResTarget") };
    let Node::FuncCall(FuncCall { func_variadic, args, .. }) = rt.val.as_ref() else {
        panic!("expected FuncCall");
    };
    assert!(func_variadic);
    assert_eq!(args.len(), 1);

    // 多实参形态：VARIADIC 在末位。
    let t = roundtrip_canonical("SELECT f(a, VARIADIC b)");
    let Node::SelectStmt(sel) = stmt(&t) else { panic!("expected SelectStmt") };
    let Node::ResTarget(rt) = &sel.target_list[0] else { panic!("expected ResTarget") };
    let Node::FuncCall(f) = rt.val.as_ref() else { panic!("expected FuncCall") };
    assert!(f.func_variadic);
    assert_eq!(f.args.len(), 2);

    roundtrip_canonical("SELECT f(a, VARIADIC b ORDER BY c)");
    roundtrip_canonical("CALL p(VARIADIC x)");

    // 上游 func_expr 冲突：WITHIN GROUP 与 VARIADIC 互斥。
    let (msg, s, e) =
        syntax_error("SELECT f(VARIADIC x) WITHIN GROUP (ORDER BY y)");
    assert_eq!(msg, "cannot use VARIADIC with WITHIN GROUP");
    let src = "SELECT f(VARIADIC x) WITHIN GROUP (ORDER BY y)";
    assert_eq!(s, src.find("WITHIN").unwrap());
    assert!(e > s);

    // VARIADIC 后缺实参。
    let (msg, s, e) = syntax_error("SELECT f(VARIADIC)");
    assert_eq!(msg, "syntax error");
    assert_eq!((s, e), (17, 18));
}

// ------------------------------------------------------------ 2. Named args

#[test]
fn named_function_arguments() {
    let t = roundtrip_canonical("SELECT f(a => 1)");
    let Node::SelectStmt(sel) = stmt(&t) else { panic!("expected SelectStmt") };
    let Node::ResTarget(rt) = &sel.target_list[0] else { panic!("expected ResTarget") };
    let Node::FuncCall(f) = rt.val.as_ref() else { panic!("expected FuncCall") };
    let Node::NamedArgExpr(na) = &f.args[0] else {
        panic!("expected NamedArgExpr, got {:?}", f.args[0]);
    };
    let NamedArgExpr {
        arg,
        name,
        argnumber,
        location,
    } = na.as_ref();
    assert_eq!(name, "a");
    assert_eq!(*argnumber, -1);
    assert_eq!(*location, 9);
    assert!(matches!(arg.as_ref(), Node::AConst(_)));

    // `:=` 与 `=>` 同 AST → canonical 统一 `=>`。
    assert_canonical("SELECT f(a := 1)", "SELECT f(a => 1)");
    assert_canonical("SELECT f(a := 1, b := 'x')", "SELECT f(a => 1, b => 'x')");
    roundtrip_canonical("SELECT f(a => 1, b => g(c => 2))");
    roundtrip_canonical("CALL p(a => 1)");

    // 通用类型修饰符上下文：上游拒绝 NamedArgExpr（位置 = arg->location）。
    let src = "SELECT text(a => 1) 'x'";
    let (msg, s, e) = syntax_error(src);
    assert_eq!(msg, "type modifier cannot have parameter name");
    assert_eq!((s, e), (12, 12));
    let (msg, s, e) = syntax_error("SELECT text(1 ORDER BY 2) 'x'");
    assert_eq!(msg, "type modifier cannot have ORDER BY");
    assert_eq!((s, e), (14, 25));

    // 命名实参缺表达式。
    let (msg, s, e) = syntax_error("SELECT f(a =>)");
    assert_eq!(msg, "syntax error");
    assert_eq!((s, e), (13, 14));
}

// ------------------------------------------------- 3. COLLATE (func table etc.)

#[test]
fn table_func_collate_and_shared_collate_clause() {
    assert_canonical(
        "SELECT * FROM f() AS (a INTEGER COLLATE \"C\")",
        "SELECT * FROM f() AS (a INTEGER COLLATE c)",
    );
    let t = roundtrip_canonical("SELECT * FROM f() AS (a INTEGER COLLATE c)");
    let Node::SelectStmt(sel) = stmt(&t) else { panic!("expected SelectStmt") };
    let Node::RangeFunction(rf) = &sel.from_clause[0] else {
        panic!("expected RangeFunction, got {:?}", sel.from_clause[0]);
    };
    let Node::ColumnDef(cd) = &rf.coldeflist[0] else {
        panic!("expected ColumnDef");
    };
    let ColumnDef { coll_clause, .. } = cd.as_ref();
    let Node::CollateClause(cc) = coll_clause.as_ref() else {
        panic!("expected CollateClause, got {coll_clause:?}");
    };
    assert!(cc.arg.is_empty());
    assert_eq!(cc.location, "SELECT * FROM f() AS (a INTEGER ".len() as i32);
    assert_eq!(cc.collname, vec![Node::String("c".into())]);

    roundtrip_canonical(
        "SELECT * FROM f() AS (a INTEGER COLLATE c, b TEXT COLLATE posix)",
    );
    roundtrip_canonical("SELECT * FROM ROWS FROM (f() AS (a INTEGER COLLATE c))");
    roundtrip_canonical("CREATE TYPE comp AS (a INTEGER COLLATE c)");
    roundtrip_canonical("ALTER TYPE comp ADD ATTRIBUTE a INTEGER COLLATE c");
    roundtrip_canonical("ALTER TYPE comp ALTER ATTRIBUTE a TYPE INTEGER COLLATE c");

    // 共享 opt_collate_clause 的 ALTER TABLE 形态（上游同位置：TYPE 后、USING 前）。
    let t = roundtrip_canonical("ALTER TABLE t ALTER COLUMN a TYPE INTEGER COLLATE c");
    let Node::AlterTableStmt(at) = stmt(&t) else { panic!("expected AlterTableStmt") };
    let Node::AlterTableCmd(cmd) = &at.cmds[0] else { panic!("expected AlterTableCmd") };
    let Node::ColumnDef(def) = cmd.def.as_ref() else { panic!("expected ColumnDef") };
    assert!(matches!(def.coll_clause.as_ref(), Node::CollateClause(_)));
    roundtrip_canonical(
        "ALTER TABLE t ALTER COLUMN a TYPE INTEGER COLLATE c USING a::INTEGER",
    );
    roundtrip_canonical("ALTER TABLE t ALTER COLUMN a TYPE VARCHAR(10) COLLATE c");

    // 负例：COLLATE 缺排序规则名 / 重复 COLLATE。
    let (msg, s, e) = syntax_error("SELECT * FROM f() AS (a INTEGER COLLATE)");
    assert_eq!(msg, "syntax error");
    assert_eq!((s, e), (39, 40));
    let (msg, s, e) = syntax_error("SELECT * FROM f() AS (a INTEGER COLLATE 1)");
    assert_eq!(msg, "syntax error");
    assert_eq!((s, e), (40, 41));
    let (msg, s, e) = syntax_error(
        "ALTER TABLE t ALTER COLUMN a TYPE INTEGER COLLATE \"C\" COLLATE \"D\"",
    );
    assert_eq!(msg, "syntax error");
    assert_eq!((s, e), (54, 61));
}

// ------------------------------------------------------------ 4. IDENTITY opts

#[test]
fn identity_sequence_options() {
    let t = roundtrip_canonical(
        "CREATE TABLE t3 (a INTEGER GENERATED ALWAYS AS IDENTITY (START 1))",
    );
    let Node::CreateStmt(cs) = stmt(&t) else { panic!("expected CreateStmt") };
    let Node::ColumnDef(cd) = &cs.table_elts[0] else { panic!("expected ColumnDef") };
    let Node::Constraint(c) = &cd.constraints[0] else { panic!("expected Constraint") };
    let Constraint {
        contype,
        generated_when,
        options,
        ..
    } = c.as_ref();
    assert_eq!(*contype, ConstrType::Identity);
    assert_eq!(*generated_when, 'a');
    let Node::DefElem(d) = &options[0] else {
        panic!("expected DefElem, got {:?}", options[0]);
    };
    let DefElem { defname, arg, .. } = d.as_ref();
    assert_eq!(defname, "start");
    assert!(matches!(arg.as_ref(), Node::AConst(_)));

    // 全序列选项形态（书写顺序保留；`START WITH`/`INCREMENT BY` 归一短形）。
    roundtrip_canonical(
        "CREATE TABLE t (a INTEGER GENERATED BY DEFAULT AS IDENTITY (START 1 INCREMENT 2 NO MINVALUE MAXVALUE 100 CACHE 5 CYCLE))",
    );
    assert_canonical(
        "CREATE TABLE t (a INTEGER GENERATED ALWAYS AS IDENTITY (START WITH 1 INCREMENT BY 2 NO CYCLE))",
        "CREATE TABLE t (a INTEGER GENERATED ALWAYS AS IDENTITY (START 1 INCREMENT 2 NO CYCLE))",
    );

    // ALTER TABLE ADD GENERATED … AS IDENTITY (…) 同面。
    roundtrip_canonical(
        "ALTER TABLE t ALTER COLUMN a ADD GENERATED ALWAYS AS IDENTITY (START 1)",
    );
    roundtrip_canonical(
        "ALTER TABLE t ALTER COLUMN a ADD GENERATED BY DEFAULT AS IDENTITY (INCREMENT 2 CACHE 5)",
    );

    // 负例：空序列选项 / 缺值 / 缺右括号。
    for (src, s, e) in [
        ("CREATE TABLE t (a INTEGER GENERATED ALWAYS AS IDENTITY ())", 56, 57),
        (
            "CREATE TABLE t (a INTEGER GENERATED ALWAYS AS IDENTITY (START))",
            61,
            62,
        ),
        (
            "ALTER TABLE t ALTER COLUMN a ADD GENERATED ALWAYS AS IDENTITY (START)",
            68,
            69,
        ),
    ] {
        let (msg, got_s, got_e) = syntax_error(src);
        assert_eq!(msg, "syntax error", "message for {src:?}");
        assert_eq!((got_s, got_e), (s, e), "span for {src:?}");
    }
}

// ------------------------------------------------------------ 5. SECURITY LABEL

#[test]
fn security_label_reachable_cold_objects() {
    for src in [
        "SECURITY LABEL ON EXTENSION ext1 IS 'x'",
        "SECURITY LABEL ON FOREIGN TABLE ft IS 'x'",
        "SECURITY LABEL ON SUBSCRIPTION sub IS 'x'",
        "SECURITY LABEL ON CONVERSION conv1 IS 'x'",
        "SECURITY LABEL ON STATISTICS stx1 IS 'x'",
        "SECURITY LABEL ON PUBLICATION pub1 IS 'x'",
    ] {
        let t = roundtrip_canonical(src);
        let Node::SecLabelStmt(sl) = stmt(&t) else {
            panic!("expected SecLabelStmt for {src:?}");
        };
        let SecLabelStmt {
            objtype,
            object,
            label,
            ..
        } = sl.as_ref();
        assert!(
            matches!(
                objtype,
                ObjectType::Extension
                    | ObjectType::ForeignTable
                    | ObjectType::Subscription
                    | ObjectType::Conversion
                    | ObjectType::StatisticExt
                    | ObjectType::Publication
            ),
            "unexpected objtype {objtype:?} for {src:?}"
        );
        assert!(label.is_some());
        assert!(!object.is_empty());
    }

    roundtrip_canonical("SECURITY LABEL FOR selinux ON EXTENSION ext1 IS 'x'");
    roundtrip_canonical("SECURITY LABEL ON FOREIGN TABLE s.ft IS 'x'");
    roundtrip_canonical("SECURITY LABEL ON SUBSCRIPTION sub IS NULL");

    // 负例：缺对象名 / 缺标签 / 未知对象类型。
    for (src, s, e) in [
        ("SECURITY LABEL ON EXTENSION", 18, 27),
        ("SECURITY LABEL ON FOREIGN TABLE ft IS", 35, 37),
        ("SECURITY LABEL ON SUBSCRIPTION sub IS 1", 38, 39),
        ("SECURITY LABEL ON WHATEVER x IS 'x'", 18, 26),
    ] {
        let (msg, got_s, got_e) = syntax_error(src);
        assert_eq!(msg, "syntax error", "message for {src:?}");
        assert_eq!((got_s, got_e), (s, e), "span for {src:?}");
    }
}

// ------------------------------------------------------------ 6. DROP RULE

#[test]
fn drop_rule_on_table() {
    let t = roundtrip_canonical("DROP RULE r1 ON my_table");
    let Node::DropStmt(d) = stmt(&t) else {
        panic!("expected DropStmt");
    };
    let DropStmt {
        remove_type,
        objects,
        behavior,
        missing_ok,
        concurrent,
    } = d.as_ref();
    assert_eq!(*remove_type, ObjectType::Rule);
    assert!(!*missing_ok);
    assert!(!*concurrent);
    assert_eq!(*behavior, DropBehavior::Restrict);
    assert_eq!(
        *objects,
        vec![Node::List(vec![
            Node::String("my_table".into()),
            Node::String("r1".into())
        ])]
    );

    roundtrip_canonical("DROP RULE IF EXISTS r1 ON my_table");
    roundtrip_canonical("DROP RULE r1 ON s.my_table CASCADE");
    assert_canonical(
        "DROP RULE r1 ON my_table RESTRICT",
        "DROP RULE r1 ON my_table",
    );

    // 负例：缺 ON / 缺表名 / 余项。
    for (src, s, e) in [
        ("DROP RULE r1", 10, 12),
        ("DROP RULE ON my_table", 10, 12),
        ("DROP RULE r1 ON", 13, 15),
        ("DROP RULE r1 ON my_table EXTRA", 25, 30),
    ] {
        let (msg, got_s, got_e) = syntax_error(src);
        assert_eq!(msg, "syntax error", "message for {src:?}");
        assert_eq!((got_s, got_e), (s, e), "span for {src:?}");
    }
}

// ------------------------------------------- 7. storage parameters (WITH)

#[test]
fn storage_parameters_tablespace_index_constraint() {
    // TABLESPACE（共享 opt_reloptions）。
    let t = roundtrip_canonical(
        "CREATE TABLESPACE ts1 LOCATION '/data/ts1' WITH (fillfactor = 70)",
    );
    let Node::CreateTableSpaceStmt(c) = stmt(&t) else {
        panic!("expected CreateTableSpaceStmt");
    };
    let CreateTableSpaceStmt { options, .. } = c.as_ref();
    let Node::DefElem(d) = &options[0] else {
        panic!("expected DefElem");
    };
    let DefElem { defname, arg, .. } = d.as_ref();
    assert_eq!(defname, "fillfactor");
    assert!(matches!(arg.as_ref(), Node::AConst(_)));
    roundtrip_canonical(
        "CREATE TABLESPACE ts1 OWNER r1 LOCATION '/data/ts1' WITH (fillfactor = 70, random_page_cost = 1.1)",
    );

    // INDEX / VIEW / MATVIEW（opt_reloptions 同门共用直译）。
    let t = roundtrip_canonical("CREATE INDEX i ON t (a) WITH (fillfactor = 70)");
    let Node::IndexStmt(idx) = stmt(&t) else {
        panic!("expected IndexStmt");
    };
    let IndexStmt { options, .. } = idx.as_ref();
    assert_eq!(options.len(), 1);
    roundtrip_canonical(
        "CREATE UNIQUE INDEX i ON t (a) INCLUDE (b) WITH (fillfactor = 70) TABLESPACE ts",
    );
    roundtrip_canonical("CREATE VIEW v WITH (fillfactor = 70) AS SELECT 1");
    roundtrip_canonical(
        "CREATE MATERIALIZED VIEW mv WITH (fillfactor = 70) AS SELECT 1",
    );

    // 约束级 WITH（列级 UNIQUE/PK + 表级 UNIQUE/PK/EXCLUDE 五臂）。
    let t = roundtrip_canonical("CREATE TABLE t (a INTEGER, UNIQUE (a) WITH (fillfactor = 80))");
    let Node::CreateStmt(cs) = stmt(&t) else { panic!("expected CreateStmt") };
    let Node::Constraint(c) = &cs.table_elts[1] else { panic!("expected Constraint") };
    assert_eq!(c.contype, ConstrType::Unique);
    assert_eq!(c.options.len(), 1);
    roundtrip_canonical(
        "CREATE TABLE t (a INTEGER, UNIQUE (a) WITH (fillfactor = 80) USING INDEX TABLESPACE ts)",
    );
    roundtrip_canonical(
        "CREATE TABLE t (a INTEGER, PRIMARY KEY (a) WITH (fillfactor = 80))",
    );
    roundtrip_canonical("CREATE TABLE t (a INTEGER UNIQUE WITH (fillfactor = 80))");
    roundtrip_canonical(
        "CREATE TABLE t (a INTEGER UNIQUE WITH (fillfactor = 80) USING INDEX TABLESPACE ts)",
    );
    roundtrip_canonical(
        "CREATE TABLE t (a INTEGER PRIMARY KEY WITH (fillfactor = 80))",
    );
    roundtrip_canonical(
        "CREATE TABLE t (a INTEGER, EXCLUDE USING gist (a WITH =) WITH (fillfactor = 80))",
    );
    roundtrip_canonical(
        "CREATE TABLE t (a INTEGER, EXCLUDE USING gist (a WITH =) WITH (fillfactor = 80) USING INDEX TABLESPACE ts WHERE (a > 0))",
    );

    // 负例：空 WITH / 缺值 / 余项。
    for (src, s, e) in [
        ("CREATE TABLESPACE ts1 LOCATION '/data/ts1' WITH ()", 49, 50),
        ("CREATE INDEX i ON t (a) WITH ()", 30, 31),
        ("CREATE TABLE t (a INTEGER, UNIQUE (a) WITH ())", 44, 45),
        ("CREATE TABLE t (a INTEGER UNIQUE WITH ())", 39, 40),
        ("CREATE TABLE t (a INTEGER, UNIQUE (a) WITH (fillfactor = ))", 57, 58),
    ] {
        let (msg, got_s, got_e) = syntax_error(src);
        assert_eq!(msg, "syntax error", "message for {src:?}");
        assert_eq!((got_s, got_e), (s, e), "span for {src:?}");
    }
}

// ------------------------------------------- 8. ALTER EXTENSION FT/CONVERSION

#[test]
fn alter_extension_foreign_table_and_conversion() {
    for (src, objtype, action, parts) in [
        (
            "ALTER EXTENSION ext1 ADD FOREIGN TABLE ft1",
            ObjectType::ForeignTable,
            AlterExtensionAction::Add,
            vec!["ft1"],
        ),
        (
            "ALTER EXTENSION ext1 DROP FOREIGN TABLE ft1",
            ObjectType::ForeignTable,
            AlterExtensionAction::Drop,
            vec!["ft1"],
        ),
        (
            "ALTER EXTENSION ext1 ADD FOREIGN TABLE s.ft1",
            ObjectType::ForeignTable,
            AlterExtensionAction::Add,
            vec!["s", "ft1"],
        ),
        (
            "ALTER EXTENSION ext1 ADD CONVERSION cv1",
            ObjectType::Conversion,
            AlterExtensionAction::Add,
            vec!["cv1"],
        ),
        (
            "ALTER EXTENSION ext1 DROP CONVERSION cv1",
            ObjectType::Conversion,
            AlterExtensionAction::Drop,
            vec!["cv1"],
        ),
        (
            "ALTER EXTENSION ext1 ADD CONVERSION s.cv1",
            ObjectType::Conversion,
            AlterExtensionAction::Add,
            vec!["s", "cv1"],
        ),
    ] {
        let t = roundtrip_canonical(src);
        let Node::AlterExtensionContentsStmt(ae) = stmt(&t) else {
            panic!("expected AlterExtensionContentsStmt for {src:?}");
        };
        let AlterExtensionContentsStmt {
            extname,
            action: got_action,
            objtype: got_type,
            object,
        } = ae.as_ref();
        assert_eq!(extname, "ext1");
        assert_eq!(*got_action, action);
        assert_eq!(*got_type, objtype);
        let Node::List(got_parts) = object.as_ref() else {
            panic!("expected any_name List");
        };
        assert_eq!(
            *got_parts,
            parts.iter().map(|p| Node::String((*p).into())).collect::<Vec<_>>()
        );
    }

    // 负例：缺对象名 / 余项。
    for (src, s, e) in [
        ("ALTER EXTENSION ext1 ADD FOREIGN TABLE", 33, 38),
        ("ALTER EXTENSION ext1 ADD CONVERSION", 25, 35),
        ("ALTER EXTENSION ext1 ADD FOREIGN TABLE ft1 EXTRA", 43, 48),
    ] {
        let (msg, got_s, got_e) = syntax_error(src);
        assert_eq!(msg, "syntax error", "message for {src:?}");
        assert_eq!((got_s, got_e), (s, e), "span for {src:?}");
    }
}

// ------------------------------------------------------------ 11 条原句

#[test]
fn all_eleven_oracle_gaps_roundtrip() {
    for (src, want) in [
        ("SELECT f(VARIADIC x)", "SELECT f(VARIADIC x)"),
        ("SELECT f(a => 1)", "SELECT f(a => 1)"),
        (
            "SELECT * FROM f() AS (a INTEGER COLLATE \"C\")",
            "SELECT * FROM f() AS (a INTEGER COLLATE c)",
        ),
        (
            "CREATE TABLE t3 (a INTEGER GENERATED ALWAYS AS IDENTITY (START 1))",
            "CREATE TABLE t3 (a INTEGER GENERATED ALWAYS AS IDENTITY (START 1))",
        ),
        (
            "SECURITY LABEL ON EXTENSION ext1 IS 'x'",
            "SECURITY LABEL ON EXTENSION ext1 IS 'x'",
        ),
        (
            "SECURITY LABEL ON FOREIGN TABLE ft IS 'x'",
            "SECURITY LABEL ON FOREIGN TABLE ft IS 'x'",
        ),
        (
            "SECURITY LABEL ON SUBSCRIPTION sub IS 'x'",
            "SECURITY LABEL ON SUBSCRIPTION sub IS 'x'",
        ),
        ("DROP RULE r1 ON my_table", "DROP RULE r1 ON my_table"),
        (
            "CREATE TABLESPACE ts1 LOCATION '/data/ts1' WITH (fillfactor = 70)",
            "CREATE TABLESPACE ts1 LOCATION '/data/ts1' WITH (fillfactor = 70)",
        ),
        (
            "CREATE TABLE t (a INTEGER, UNIQUE (a) WITH (fillfactor = 80))",
            "CREATE TABLE t (a INTEGER, UNIQUE (a) WITH (fillfactor = 80))",
        ),
        (
            "ALTER EXTENSION ext1 ADD FOREIGN TABLE ft1",
            "ALTER EXTENSION ext1 ADD FOREIGN TABLE ft1",
        ),
    ] {
        assert_canonical(src, want);
        roundtrip_canonical(want);
    }
}

// ------------------------------------------------------------ 栈探针（PA9）

#[test]
#[ignore = "stack probe: run with PROBE_CASE=oracle_gaps PROBE_KB=<n> -- --ignored"]
fn stack_frame_probe() {
    let kb: usize = std::env::var("PROBE_KB")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(64);
    let case = std::env::var("PROBE_CASE").unwrap_or_else(|_| "oracle_gaps".into());
    let sql = match case.as_str() {
        "oracle_gaps" => "SELECT f(VARIADIC x), g(a => 1); \
            SELECT * FROM f() AS (a INTEGER COLLATE \"C\"); \
            CREATE TABLE t3 (a INTEGER GENERATED ALWAYS AS IDENTITY (START 1 INCREMENT 2)); \
            SECURITY LABEL ON EXTENSION ext1 IS 'x'; \
            SECURITY LABEL ON FOREIGN TABLE ft IS 'x'; \
            SECURITY LABEL ON SUBSCRIPTION sub IS 'x'; \
            DROP RULE r1 ON my_table; \
            CREATE TABLESPACE ts1 LOCATION '/data/ts1' WITH (fillfactor = 70); \
            CREATE TABLE t (a INTEGER, UNIQUE (a) WITH (fillfactor = 80)); \
            ALTER EXTENSION ext1 ADD FOREIGN TABLE ft1",
        other => panic!("unknown PROBE_CASE={other}"),
    };
    let handle = std::thread::Builder::new()
        .stack_size(kb * 1024)
        .spawn(move || {
            let tree = parse(sql).expect("probe SQL should parse");
            assert_eq!(tree.stmts.len(), 10);
            let _ = unparse(&tree);
        })
        .expect("spawn");
    handle.join().expect("probe thread panicked");
}

