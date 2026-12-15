//! PP10b 第三十二片 golden：最终收尾（PA8——`TODO(adapt)` 清零）。
//!
//! 覆盖：
//! - `XMLTABLE` 全族（`RangeTableFunc` + `RangeTableFuncCol` + `ResTarget`
//!   namespaces）：基础形态 / `XMLNAMESPACES` / `COLUMNS` 列选项
//!   （`PATH`/`DEFAULT`/`NOT NULL`/`FOR ORDINALITY`）/ `LATERAL` / FROM 别名
//!   / JOIN 内嵌；列选项校验（重复 DEFAULT/PATH、NULL/NOT NULL 冲突、未知
//!   选项、保留名 `__pg__is_not_null`）与精确 span；
//! - `ALTER TABLE` 剩余 25 个 `alter_table_cmd` 子命令（SET STATISTICS 名称
//!   与列号形态 / SET|RESET reloptions / SET COMPRESSION / ADD|DROP IDENTITY
//!   / ALTER COLUMN OPTIONS / ALTER CONSTRAINT / SET WITHOUT OIDS / CLUSTER ON
//!   / SET WITHOUT CLUSTER / SET LOGGED|UNLOGGED / INHERIT|NO INHERIT / OF|
//!   NOT OF / OWNER TO / SET ACCESS METHOD / SET TABLESPACE / SET|RESET
//!   reloptions / OPTIONS）；
//! - `ALTER {TABLE|INDEX|MATERIALIZED VIEW} ALL IN TABLESPACE`（
//!   `AlterTableMoveAllStmt` 全字段，含 OWNED BY / NOWAIT）与
//!   `ALTER {SEQUENCE|VIEW|MATERIALIZED VIEW|FOREIGN TABLE}` 宿主形态；
//! - `CREATE [DEFAULT] CONVERSION`（`CreateConversionStmt`）；
//! - 内部 parser mode（`MODE_TYPE_NAME` / `MODE_PLPGSQL_EXPR` /
//!   `MODE_PLPGSQL_ASSIGN1..3`）经自定义 lexer 断言精确拒绝消息与 span；
//! - PA9 帧恒定 64 KiB 栈探针（select / xmltable / alter_table / alter_all /
//!   conversion）。
//!
//! canonical 化要点：XMLTABLE 列选项固定顺序 `PATH [DEFAULT] [NOT NULL]`
//! （显式 `NULL` 与缺省同为 `is_not_null=false`，canonical 省略）；
//! `SET COMPRESSION DEFAULT` / `STORAGE DEFAULT` 归一 `"default"`；
//! OWNER 特殊角色 canonical 小写；`CREATE CONVERSION` 单引号字面量。

use dendro_parse::pg::ast::{
    AlterTableCmd, AlterTableStmt, AlterTableType, Node, ParseTree, RangeTableFunc,
    RangeTableFuncCol, RoleSpecType,
};
use dendro_parse::pg::parser_gen::{
    self, core_YYSType, yyparse, YyLexer, YyLoc, ICONST_, IDENT_, MODE_PLPGSQL_ASSIGN1_,
    MODE_PLPGSQL_ASSIGN2_, MODE_PLPGSQL_ASSIGN3_, MODE_PLPGSQL_EXPR_, MODE_TYPE_NAME_, PARAM_,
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

fn assert_canonicalizes(src: &str, canonical: &str) {
    let first = parse(src).unwrap_or_else(|e| panic!("parse failed for {src:?}: {e}"));
    let rendered = unparse(&first);
    assert_eq!(rendered, canonical, "canonical form of {src:?}");
    let second = parse(canonical).unwrap_or_else(|e| panic!("reparse failed for {canonical:?}: {e}"));
    assert_eq!(unparse(&second), canonical, "canonical not a fixed point");
}

fn select_from_item(tree: &ParseTree) -> &Node {
    let Node::SelectStmt(sel) = stmt(tree) else {
        panic!("expected SelectStmt, got {:?}", stmt(tree));
    };
    assert!(!sel.from_clause.is_empty(), "expected FROM item");
    &sel.from_clause[0]
}

fn xmltable_of(tree: &ParseTree) -> &RangeTableFunc {
    let Node::RangeTableFunc(rt) = select_from_item(tree) else {
        panic!("expected RangeTableFunc, got {:?}", select_from_item(tree));
    };
    rt
}

fn alter_of(tree: &ParseTree) -> &AlterTableStmt {
    let Node::AlterTableStmt(n) = stmt(tree) else {
        panic!("expected AlterTableStmt, got {:?}", stmt(tree));
    };
    n
}

fn cmd_of(tree: &ParseTree) -> &AlterTableCmd {
    let n = alter_of(tree);
    assert_eq!(n.cmds.len(), 1, "expected one command");
    let Node::AlterTableCmd(cmd) = &n.cmds[0] else {
        panic!("expected AlterTableCmd, got {:?}", n.cmds[0]);
    };
    cmd
}

// ------------------------------------------------------------ XMLTABLE（正例）

#[test]
fn xmltable_basic_and_columns_roundtrip() {
    let t = roundtrip_canonical("SELECT * FROM XMLTABLE('/r' PASSING doc COLUMNS a TEXT)");
    let rt = xmltable_of(&t);
    assert!(!rt.lateral);
    assert!(rt.alias.is_none());
    assert!(rt.namespaces.is_empty());
    assert_eq!(rt.location, 14);
    assert!(matches!(rt.rowexpr.as_ref(), Node::AConst(_)));
    assert!(matches!(rt.docexpr.as_ref(), Node::ColumnRef(_)));
    assert_eq!(rt.columns.len(), 1);
    let Node::RangeTableFuncCol(c) = &rt.columns[0] else {
        panic!("expected RangeTableFuncCol");
    };
    assert_eq!(c.colname, "a");
    assert!(!c.is_for_ordinality);
    assert!(!c.is_not_null);
    assert!(c.type_name.is_some());
    assert!(c.colexpr.is_empty());
    assert!(c.coldefexpr.is_empty());
    assert_eq!(c.location, 48);

    let t = roundtrip_canonical(
        "SELECT * FROM XMLTABLE('/r' PASSING doc COLUMNS \
         a TEXT PATH 'x', b INTEGER DEFAULT 0, c TEXT NOT NULL, d FOR ORDINALITY)",
    );
    let rt = xmltable_of(&t);
    assert_eq!(rt.columns.len(), 4);
    let cols: Vec<&RangeTableFuncCol> = rt
        .columns
        .iter()
        .map(|n| match n {
            Node::RangeTableFuncCol(c) => c.as_ref(),
            _ => panic!("expected RangeTableFuncCol"),
        })
        .collect();
    assert_eq!(cols[0].colname, "a");
    assert!(!cols[0].colexpr.is_empty());
    assert!(cols[0].coldefexpr.is_empty());
    assert_eq!(cols[1].colname, "b");
    assert!(cols[1].colexpr.is_empty());
    assert!(!cols[1].coldefexpr.is_empty());
    assert!(cols[2].is_not_null);
    assert_eq!(cols[3].colname, "d");
    assert!(cols[3].is_for_ordinality);
    assert!(cols[3].type_name.is_none());

    // 列选项 canonical 顺序：PATH → DEFAULT → NOT NULL；显式 NULL 省略。
    assert_canonicalizes(
        "SELECT * FROM XMLTABLE('/r' PASSING doc COLUMNS a TEXT NULL, b TEXT DEFAULT 0 PATH 'p' NOT NULL)",
        "SELECT * FROM XMLTABLE('/r' PASSING doc COLUMNS a TEXT, b TEXT PATH 'p' DEFAULT 0 NOT NULL)",
    );
}

#[test]
fn xmltable_namespaces_lateral_alias_and_join_roundtrip() {
    let t = roundtrip_canonical(
        "SELECT * FROM XMLTABLE(XMLNAMESPACES('http://x' AS ns, DEFAULT 'http://d'), '/r' PASSING doc COLUMNS a TEXT)",
    );
    let rt = xmltable_of(&t);
    assert_eq!(rt.namespaces.len(), 2);
    let Node::ResTarget(ns0) = &rt.namespaces[0] else {
        panic!("expected namespace ResTarget");
    };
    assert_eq!(ns0.name.as_deref(), Some("ns"));
    assert!(ns0.indirection.is_empty());
    let Node::ResTarget(ns1) = &rt.namespaces[1] else {
        panic!("expected default namespace ResTarget");
    };
    assert!(ns1.name.is_none());

    let t = roundtrip_canonical(
        "SELECT * FROM LATERAL XMLTABLE('/r' PASSING doc COLUMNS a TEXT) AS x",
    );
    let rt = xmltable_of(&t);
    assert!(rt.lateral);
    assert_eq!(rt.alias.as_ref().map(|a| a.aliasname.as_str()), Some("x"));

    let t = roundtrip_canonical(
        "SELECT * FROM XMLTABLE('/r' PASSING doc COLUMNS a TEXT) AS x (c1, c2)",
    );
    let rt = xmltable_of(&t);
    let alias = rt.alias.as_ref().expect("alias");
    assert_eq!(alias.aliasname, "x");
    assert_eq!(alias.colnames.len(), 2);

    let t = roundtrip_canonical(
        "SELECT * FROM t JOIN XMLTABLE('/r' PASSING doc COLUMNS a TEXT) AS x ON TRUE",
    );
    let Node::SelectStmt(sel) = stmt(&t) else {
        panic!("expected SelectStmt");
    };
    assert!(matches!(&sel.from_clause[0], Node::JoinExpr(_)));
    // 子查询/表达式位置也可出现 XMLTABLE 的 PASSING 表达式。
    roundtrip_canonical(
        "SELECT * FROM XMLTABLE('//row' PASSING x.y COLUMNS id INTEGER PATH '@id', val TEXT PATH 'val') AS q",
    );
}

#[test]
fn xmltable_negative_validation_spans() {
    // 重复 DEFAULT（span 为零宽，锚在第二个 DEFAULT 的 DefElem.location）。
    let src = "SELECT * FROM XMLTABLE('/r' PASSING 1 COLUMNS a TEXT DEFAULT 0 DEFAULT 1)";
    let (msg, s, e) = syntax_error(src);
    assert_eq!(msg, "only one DEFAULT value is allowed");
    let idx = src.rfind("DEFAULT").unwrap();
    assert_eq!((s, e), (idx, idx));

    // 重复 PATH。
    let src = "SELECT * FROM XMLTABLE('/r' PASSING 1 COLUMNS a TEXT PATH 'x' PATH 'y')";
    let (msg, s, e) = syntax_error(src);
    assert_eq!(msg, "only one PATH value per column is allowed");
    let idx = src.rfind("PATH").unwrap();
    assert_eq!((s, e), (idx, idx));

    // NULL / NOT NULL 冲突。
    let src = "SELECT * FROM XMLTABLE('/r' PASSING 1 COLUMNS a TEXT NOT NULL NULL)";
    let (msg, s, e) = syntax_error(src);
    assert_eq!(
        msg,
        "conflicting or redundant NULL / NOT NULL declarations for column \"a\""
    );
    let idx = src.rfind("NULL").unwrap();
    assert_eq!((s, e), (idx, idx));

    // 未识别列选项。
    let src = "SELECT * FROM XMLTABLE('/r' PASSING 1 COLUMNS a TEXT bogus 1)";
    let (msg, s, e) = syntax_error(src);
    assert_eq!(msg, "unrecognized column option \"bogus\"");
    let idx = src.find("bogus").unwrap();
    assert_eq!((s, e), (idx, idx));

    // 保留选项名（规则 xmtable_column_option_el 精确拒绝，span 为标识符全串）。
    let src = "SELECT * FROM XMLTABLE('/r' PASSING 1 COLUMNS a TEXT __pg__is_not_null 1)";
    let (msg, s, e) = syntax_error(src);
    assert_eq!(msg, "option name \"__pg__is_not_null\" cannot be used in XMLTABLE");
    let idx = src.find("__pg__is_not_null").unwrap();
    assert_eq!((s, e), (idx, idx + "__pg__is_not_null".len()));

    // LATERAL XMLTABLE 缺列清单 / 语法残缺。
    let (msg, _, _) = syntax_error("SELECT * FROM XMLTABLE('/r' PASSING 1 COLUMNS)");
    assert!(msg.starts_with("syntax error"), "{msg}");
}

// ------------------------------------------------------------ ALTER TABLE 子命令（正例）

#[test]
fn alter_table_new_subcommands_roundtrip() {
    // SET STATISTICS（名称 / 列号）。
    let t = roundtrip_canonical("ALTER TABLE t ALTER COLUMN a SET STATISTICS 100");
    let c = cmd_of(&t);
    assert_eq!(c.subtype, AlterTableType::SetStatistics);
    assert_eq!(c.name.as_deref(), Some("a"));
    let t = roundtrip_canonical("ALTER TABLE t ALTER COLUMN 1 SET STATISTICS 10");
    let c = cmd_of(&t);
    assert_eq!(c.subtype, AlterTableType::SetStatistics);
    assert_eq!(c.num, 1);
    assert!(c.name.is_none());

    // SET / RESET reloptions & 列 OPTIONS。
    for (sql, subtype) in [
        ("ALTER TABLE t ALTER COLUMN a SET (n_distinct = 1, fillfactor = 70)", AlterTableType::SetOptions),
        ("ALTER TABLE t ALTER COLUMN a RESET (n_distinct, fillfactor)", AlterTableType::ResetOptions),
        ("ALTER TABLE t ALTER COLUMN a SET COMPRESSION lz4", AlterTableType::SetCompression),
        ("ALTER TABLE t ALTER COLUMN a ADD GENERATED ALWAYS AS IDENTITY", AlterTableType::AddIdentity),
        ("ALTER TABLE t ALTER COLUMN a ADD GENERATED BY DEFAULT AS IDENTITY", AlterTableType::AddIdentity),
        ("ALTER TABLE t ALTER COLUMN a DROP IDENTITY", AlterTableType::DropIdentity),
        ("ALTER TABLE t ALTER COLUMN a DROP IDENTITY IF EXISTS", AlterTableType::DropIdentity),
        ("ALTER TABLE t ALTER COLUMN a OPTIONS (SET x '1', ADD y '2', DROP z)", AlterTableType::AlterColumnGenericOptions),
        ("ALTER TABLE t ALTER CONSTRAINT fk1 DEFERRABLE INITIALLY DEFERRED", AlterTableType::AlterConstraint),
        ("ALTER TABLE t SET WITHOUT OIDS", AlterTableType::DropOids),
        ("ALTER TABLE t CLUSTER ON idx1", AlterTableType::ClusterOn),
        ("ALTER TABLE t SET WITHOUT CLUSTER", AlterTableType::DropCluster),
        ("ALTER TABLE t SET LOGGED", AlterTableType::SetLogged),
        ("ALTER TABLE t SET UNLOGGED", AlterTableType::SetUnLogged),
        ("ALTER TABLE t INHERIT parent1", AlterTableType::AddInherit),
        ("ALTER TABLE t NO INHERIT parent1", AlterTableType::DropInherit),
        ("ALTER TABLE t OF s.ty1", AlterTableType::AddOf),
        ("ALTER TABLE t NOT OF", AlterTableType::DropOf),
        ("ALTER TABLE t OWNER TO role1", AlterTableType::ChangeOwner),
        ("ALTER TABLE t SET ACCESS METHOD heap", AlterTableType::SetAccessMethod),
        ("ALTER TABLE t SET TABLESPACE ts1", AlterTableType::SetTableSpace),
        ("ALTER TABLE t SET (fillfactor = 40)", AlterTableType::SetRelOptions),
        ("ALTER TABLE t RESET (fillfactor, toast.autovacuum_enabled)", AlterTableType::ResetRelOptions),
        ("ALTER TABLE t OPTIONS (SET x '1', DROP y)", AlterTableType::GenericOptions),
    ] {
        let t = roundtrip_canonical(sql);
        let c = cmd_of(&t);
        assert_eq!(c.subtype, subtype, "{sql}");
    }

    // 组合多条子命令。
    let t = roundtrip_canonical(
        "ALTER TABLE t ALTER COLUMN a SET STATISTICS 10, ALTER COLUMN b SET STATISTICS 20, SET LOGGED",
    );
    assert_eq!(alter_of(&t).cmds.len(), 3);

    // canonical 化：COMPRESSION DEFAULT、CURRENT_USER、CREATE TABLE 列 COMPRESSION。
    assert_canonicalizes(
        "ALTER TABLE t ALTER COLUMN a SET COMPRESSION DEFAULT",
        "ALTER TABLE t ALTER COLUMN a SET COMPRESSION \"default\"",
    );
    assert_canonicalizes(
        "ALTER TABLE t OWNER TO CURRENT_USER",
        "ALTER TABLE t OWNER TO current_user",
    );
    assert_canonicalizes(
        "CREATE TABLE t (a TEXT COMPRESSION lz4)",
        "CREATE TABLE t (a TEXT COMPRESSION lz4)",
    );
    assert_canonicalizes(
        "CREATE TABLE t (a TEXT COMPRESSION DEFAULT)",
        "CREATE TABLE t (a TEXT COMPRESSION \"default\")",
    );

    // AST 字段断言。
    let t = roundtrip_canonical("ALTER TABLE t ALTER COLUMN a ADD GENERATED BY DEFAULT AS IDENTITY");
    let c = cmd_of(&t);
    let Node::Constraint(con) = c.def.as_ref() else {
        panic!("expected Constraint identity payload");
    };
    assert_eq!(con.contype, dendro_parse::pg::ast::ConstrType::Identity);
    assert_eq!(con.generated_when, dendro_parse::pg::ast::ATTRIBUTE_IDENTITY_BY_DEFAULT);

    let t = roundtrip_canonical("ALTER TABLE t OWNER TO role1");
    let c = cmd_of(&t);
    let Node::RoleSpec(role) = c.newowner.as_ref() else {
        panic!("expected RoleSpec newowner");
    };
    assert_eq!(role.roletype, RoleSpecType::Cstring);
    assert_eq!(role.rolename.as_deref(), Some("role1"));

    let t = roundtrip_canonical("ALTER TABLE t OF s.ty1");
    let c = cmd_of(&t);
    let Node::TypeName(tn) = c.def.as_ref() else {
        panic!("expected TypeName for OF");
    };
    assert_eq!(tn.name_parts(), Some(vec!["s", "ty1"]));
}

#[test]
fn alter_table_hosts_and_move_all_roundtrip() {
    // ALTER SEQUENCE / VIEW / MATERIALIZED VIEW / FOREIGN TABLE 宿主形态。
    for (sql, ty) in [
        ("ALTER SEQUENCE s SET LOGGED", dendro_parse::pg::ast::ObjectType::Sequence),
        ("ALTER SEQUENCE IF EXISTS s OWNER TO r1", dendro_parse::pg::ast::ObjectType::Sequence),
        ("ALTER VIEW v SET (check_option = 'local')", dendro_parse::pg::ast::ObjectType::View),
        ("ALTER VIEW IF EXISTS v OWNER TO r1", dendro_parse::pg::ast::ObjectType::View),
        ("ALTER MATERIALIZED VIEW mv SET TABLESPACE ts1", dendro_parse::pg::ast::ObjectType::MatView),
        ("ALTER MATERIALIZED VIEW IF EXISTS mv OWNER TO r1", dendro_parse::pg::ast::ObjectType::MatView),
        ("ALTER FOREIGN TABLE ft ALTER COLUMN a OPTIONS (SET x '1')", dendro_parse::pg::ast::ObjectType::ForeignTable),
        ("ALTER FOREIGN TABLE IF EXISTS ft OWNER TO r1", dendro_parse::pg::ast::ObjectType::ForeignTable),
    ] {
        let t = roundtrip_canonical(sql);
        let n = alter_of(&t);
        assert_eq!(n.objtype, ty, "{sql}");
    }

    // ALL IN TABLESPACE：TABLE / INDEX / MATERIALIZED VIEW × (无角色 / OWNED BY)。
    for (sql, ty, roles, nowait) in [
        (
            "ALTER TABLE ALL IN TABLESPACE ts1 SET TABLESPACE ts2",
            dendro_parse::pg::ast::ObjectType::Table,
            0,
            false,
        ),
        (
            "ALTER TABLE ALL IN TABLESPACE ts1 OWNED BY r1, r2 SET TABLESPACE ts2 NOWAIT",
            dendro_parse::pg::ast::ObjectType::Table,
            2,
            true,
        ),
        (
            "ALTER INDEX ALL IN TABLESPACE ts1 SET TABLESPACE ts2",
            dendro_parse::pg::ast::ObjectType::Index,
            0,
            false,
        ),
        (
            "ALTER INDEX ALL IN TABLESPACE ts1 OWNED BY r1 SET TABLESPACE ts2 NOWAIT",
            dendro_parse::pg::ast::ObjectType::Index,
            1,
            true,
        ),
        (
            "ALTER MATERIALIZED VIEW ALL IN TABLESPACE ts1 SET TABLESPACE ts2",
            dendro_parse::pg::ast::ObjectType::MatView,
            0,
            false,
        ),
        (
            "ALTER MATERIALIZED VIEW ALL IN TABLESPACE ts1 OWNED BY r1, r2 SET TABLESPACE ts2",
            dendro_parse::pg::ast::ObjectType::MatView,
            2,
            false,
        ),
    ] {
        let t = roundtrip_canonical(sql);
        let Node::AlterTableMoveAllStmt(n) = stmt(&t) else {
            panic!("expected AlterTableMoveAllStmt for {sql}, got {:?}", stmt(&t));
        };
        assert_eq!(n.objtype, ty, "{sql}");
        assert_eq!(n.orig_tablespacename, "ts1");
        assert_eq!(n.new_tablespacename, "ts2");
        assert_eq!(n.roles.len(), roles, "{sql}");
        assert_eq!(n.nowait, nowait, "{sql}");
    }
}

// ------------------------------------------------------------ CREATE CONVERSION

#[test]
fn create_conversion_roundtrip() {
    let t = roundtrip_canonical("CREATE CONVERSION c1 FOR 'UTF8' TO 'LATIN1' FROM f1");
    let Node::CreateConversionStmt(n) = stmt(&t) else {
        panic!("expected CreateConversionStmt, got {:?}", stmt(&t));
    };
    assert_eq!(n.conversion_name.len(), 1);
    assert_eq!(n.for_encoding_name, "UTF8");
    assert_eq!(n.to_encoding_name, "LATIN1");
    assert_eq!(n.func_name.len(), 1);
    assert!(!n.def);

    let t = roundtrip_canonical(
        "CREATE DEFAULT CONVERSION s.c1 FOR 'UTF-8' TO 'LATIN1' FROM s.f1",
    );
    let Node::CreateConversionStmt(n) = stmt(&t) else {
        panic!("expected CreateConversionStmt");
    };
    assert!(n.def);
    assert_eq!(n.conversion_name.len(), 2);
    assert_eq!(n.func_name.len(), 2);
    assert_eq!(n.for_encoding_name, "UTF-8");

    // 非 canonical：关键字小写/额外空格 canonical 化为大写 + 单空格。
    assert_canonicalizes(
        "create   conversion   c1   for   'UTF8'   to   'LATIN1'   from   f1",
        "CREATE CONVERSION c1 FOR 'UTF8' TO 'LATIN1' FROM f1",
    );
}

// ------------------------------------------------------------ 负例 / 保留拒绝 / 内部 mode

#[test]
fn new_family_negative_spans() {
    // 列号范围（1..=32767）。
    let src = "ALTER TABLE t ALTER COLUMN 0 SET STATISTICS 10";
    let (msg, s, e) = syntax_error(src);
    assert_eq!(msg, "column number must be in range from 1 to 32767");
    let idx = src.find("0").unwrap();
    assert_eq!((s, e), (idx, idx + 1));
    let src = "ALTER TABLE t ALTER COLUMN 32768 SET STATISTICS 10";
    let (msg, s, e) = syntax_error(src);
    assert_eq!(msg, "column number must be in range from 1 to 32767");
    let idx = src.find("32768").unwrap();
    assert_eq!((s, e), (idx, idx + 5));

    // ALTER CONSTRAINT NOT VALID / NO INHERIT（FOREIGN KEY processCASbits）。
    let src = "ALTER TABLE t ALTER CONSTRAINT fk1 NOT VALID";
    let (msg, s, e) = syntax_error(src);
    assert_eq!(msg, "FOREIGN KEY constraints cannot be marked NOT VALID");
    let idx = src.find("fk1").unwrap();
    assert_eq!((s, e), (idx, src.len()));
    let src = "ALTER TABLE t ALTER CONSTRAINT fk1 NO INHERIT";
    let (msg, s, e) = syntax_error(src);
    assert_eq!(msg, "FOREIGN KEY constraints cannot be marked NO INHERIT");
    let idx = src.find("fk1").unwrap();
    assert_eq!((s, e), (idx, src.len()));

    // 语法残缺。
    let (msg, _, _) = syntax_error("CREATE CONVERSION c1 FOR 'UTF8' TO 'LATIN1'");
    assert!(msg.starts_with("syntax error"), "{msg}");
    let (msg, _, _) = syntax_error("ALTER TABLE t SET WITHOUT");
    assert!(msg.starts_with("syntax error"), "{msg}");
    let (msg, _, _) = syntax_error("ALTER TABLE t OF");
    assert!(msg.starts_with("syntax error"), "{msg}");

    // 保留拒绝面仍在：DROP CONVERSION / DROP TYPE / DROP DOMAIN / 表级 WITH。
    let (msg, _, _) = syntax_error("DROP CONVERSION conv1");
    assert_eq!(
        msg,
        "only DROP TABLE/VIEW/INDEX/SEQUENCE/STATISTICS is supported"
    );
    let (msg, _, _) = syntax_error("DROP TYPE ty1");
    assert_eq!(msg, "only DROP TABLE is supported");
    let (msg, _, _) = syntax_error("CREATE TABLE t (a INTEGER) WITH (fillfactor = 70)");
    assert_eq!(msg, "WITH storage parameters are not supported");
}

// 内部 parser mode（MODE_* 不由 SQL 词法产生）：直接用自定义 lexer 进入
// parser_gen，断言精确消息 + token span。
struct ModeLexer {
    toks: Vec<(i32, usize, usize, Option<String>, i64)>,
    idx: usize,
}

impl ModeLexer {
    fn new(toks: Vec<(i32, usize, usize, Option<&str>, i64)>) -> Self {
        Self {
            toks: toks
                .into_iter()
                .map(|(sym, s, e, st, iv)| (sym, s, e, st.map(|x| x.to_string()), iv))
                .collect(),
            idx: 0,
        }
    }
}

impl YyLexer for ModeLexer {
    fn lex(&mut self, lval: &mut core_YYSType, lloc: &mut YyLoc) -> i32 {
        if self.idx >= self.toks.len() {
            return parser_gen::YYEOF_;
        }
        let (sym, s, e, st, iv) = self.toks[self.idx].clone();
        self.idx += 1;
        if let Some(st) = st {
            lval.str = st;
        }
        lval.ival = iv;
        lloc.first = s;
        lloc.last = e;
        sym
    }
}

fn run_mode_tokens(toks: Vec<(i32, usize, usize, Option<&str>, i64)>) -> (i32, Vec<(usize, usize, String)>) {
    let mut lexer = ModeLexer::new(toks);
    let mut diags: Vec<(usize, usize, String)> = Vec::new();
    let mut tree = ParseTree::default();
    let mut sink = |loc: &YyLoc, msg: &str| {
        diags.push((loc.first, loc.last, msg.to_string()));
    };
    let rc = yyparse(&mut lexer, &mut sink, &mut tree);
    (rc, diags)
}

#[test]
fn internal_parser_modes_are_rejected_precisely() {
    // MODE_TYPE_NAME Typename：词法给出 MODE token + IDENT("int4")。
    let toks = vec![
        (MODE_TYPE_NAME_, 0, 14, None, 0),
        (IDENT_, 15, 19, Some("int4"), 0),
    ];
    let (rc, diags) = run_mode_tokens(toks);
    assert_eq!(rc, 1);
    assert_eq!(
        diags,
        vec![(0, 14, "type name parser mode is not supported".to_string())]
    );

    // MODE_PLPGSQL_EXPR + ALL + ICONST(1)：PLpgSQL_Expr 动作在 @1 拒绝。
    let toks = vec![
        (MODE_PLPGSQL_EXPR_, 0, 18, None, 0),
        (parser_gen::ALL_, 19, 22, None, 0),
        (ICONST_, 23, 24, None, 1),
    ];
    let (rc, diags) = run_mode_tokens(toks);
    assert_eq!(rc, 1);
    assert_eq!(
        diags,
        vec![(19, 22, "PL/pgSQL expression parser mode is not supported".to_string())]
    );

    // MODE_PLPGSQL_ASSIGN1 + ColId：plassign_target 动作在 @1 拒绝。
    let toks = vec![
        (MODE_PLPGSQL_ASSIGN1_, 0, 21, None, 0),
        (IDENT_, 22, 23, Some("x"), 0),
        ('=' as i32, 24, 25, None, 0),
    ];
    let (rc, diags) = run_mode_tokens(toks);
    assert_eq!(rc, 1);
    assert_eq!(
        diags,
        vec![(22, 23, "PL/pgSQL assignment parser mode is not supported".to_string())]
    );

    // MODE_PLPGSQL_ASSIGN2 + PARAM：plassign_target PARAM 臂同样精确拒绝。
    let toks = vec![
        (MODE_PLPGSQL_ASSIGN2_, 0, 21, None, 0),
        (PARAM_, 22, 24, None, 42),
        ('=' as i32, 25, 26, None, 0),
    ];
    let (rc, diags) = run_mode_tokens(toks);
    assert_eq!(rc, 1);
    assert_eq!(
        diags,
        vec![(22, 24, "PL/pgSQL assignment parser mode is not supported".to_string())]
    );

    // MODE_PLPGSQL_ASSIGN3 + ColId。
    let toks = vec![
        (MODE_PLPGSQL_ASSIGN3_, 0, 21, None, 0),
        (IDENT_, 22, 23, Some("x"), 0),
        ('=' as i32, 24, 25, None, 0),
    ];
    let (rc, diags) = run_mode_tokens(toks);
    assert_eq!(rc, 1);
    assert_eq!(
        diags,
        vec![(22, 23, "PL/pgSQL assignment parser mode is not supported".to_string())]
    );

    // 文本层不存在 MODE_* 字面量：正常 SQL 词法无法触发（确认 SELECT 仍正常）。
    let t = parse("SELECT 1").expect("SELECT 1");
    assert!(matches!(stmt(&t), Node::SelectStmt(_)));
}

// ------------------------------------------------------------ 栈探针（PA9 帧恒定 64 KiB）

#[test]
#[ignore = "stack probe: run with PROBE_CASE=select|xmltable|alter_table|alter_all|conversion PROBE_KB=<n> -- --ignored"]
fn stack_frame_probe() {
    let kb: usize = std::env::var("PROBE_KB")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(64);
    let case = std::env::var("PROBE_CASE").unwrap_or_else(|_| "select".into());
    let sql = match case.as_str() {
        "select" => "SELECT a + b * c FROM t1 JOIN t2 ON t1.id = t2.id WHERE t1.x IN (1, 2, 3) GROUP BY a, b ORDER BY a DESC LIMIT 10".to_string(),
        "xmltable" => {
            let mut cols = Vec::new();
            cols.push("o FOR ORDINALITY".to_string());
            for i in 0..20 {
                cols.push(format!(
                    "c{i} TEXT PATH '@c{i}' DEFAULT 'v{i}' NOT NULL"
                ));
            }
            format!(
                "SELECT * FROM LATERAL XMLTABLE(XMLNAMESPACES('http://x' AS ns, DEFAULT 'http://d'), '//row' PASSING doc COLUMNS {}) AS q",
                cols.join(", ")
            )
        }
        "alter_table" => {
            let mut cmds = Vec::new();
            for i in 0..20 {
                cmds.push(format!("ALTER COLUMN c{i} SET STATISTICS {}", i + 1));
            }
            cmds.push("SET LOGGED".to_string());
            format!("ALTER TABLE t {}", cmds.join(", "))
        }
        "alter_all" => {
            let mut roles = Vec::new();
            for i in 0..20 {
                roles.push(format!("r{i}"));
            }
            format!(
                "ALTER TABLE ALL IN TABLESPACE ts1 OWNED BY {} SET TABLESPACE ts2 NOWAIT",
                roles.join(", ")
            )
        }
        "conversion" => {
            "CREATE DEFAULT CONVERSION s.c1 FOR 'UTF8' TO 'LATIN1' FROM s.f1".to_string()
        }
        other => panic!("unknown PROBE_CASE={other}"),
    };
    let handle = std::thread::Builder::new()
        .stack_size(kb * 1024)
        .spawn(move || {
            let tree = parse(&sql).expect("probe SQL should parse");
            assert!(!tree.stmts.is_empty());
        })
        .expect("spawn");
    handle.join().expect("probe thread panicked");
}
