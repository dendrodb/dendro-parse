//! PP10b 第二十五片 golden：类型 / 枚举 / 范围 / 壳类型 / COLLATION /
//! TEXT SEARCH / ACCESS METHOD / OpClass / OpFamily 族（PA8）。
//!
//! 断言口径（与上游 PG 16 `gram.y` / `parsenodes.h` 对齐）：
//! - `CREATE TYPE` ×5：`AS (attrs)`（`CompositeTypeStmt`）、`AS ENUM (…)`
//!   （`CreateEnumStmt`）、`AS RANGE (…)`（`CreateRangeStmt`）、壳类型与
//!   属性形态（两者都产出 `DefineStmt { kind = OBJECT_TYPE }`，壳类型
//!   definition = NIL）；
//! - `ALTER TYPE` 全族：`ADD VALUE [IF NOT EXISTS] [BEFORE|AFTER]` /
//!   `RENAME VALUE … TO …`（`AlterEnumStmt` ×4）与
//!   `ADD|DROP|ALTER ATTRIBUTE`（`AlterCompositeTypeStmt` → `AlterTableStmt
//!   { objtype = OBJECT_TYPE }` + `alter_type_cmd` ×4）；
//! - `CREATE COLLATION` ×4（`DefineStmt { kind = OBJECT_COLLATION }`，含
//!   `IF NOT EXISTS` 与 `FROM any_name` 两书写形态）+
//!   `ALTER COLLATION … REFRESH VERSION`（`AlterCollationStmt`）；
//! - TEXT SEARCH 全族：`CREATE TEXT SEARCH {PARSER|DICTIONARY|TEMPLATE|
//!   CONFIGURATION}`（`DefineStmt`）+ `ALTER TEXT SEARCH DICTIONARY` +
//!   `ALTER TEXT SEARCH CONFIGURATION` 六形态（ADD/ALTER/DROP MAPPING）；
//! - `CREATE ACCESS METHOD`（`CreateAmStmt` + `am_type` 字符码经 `<ival>`
//!   通道）+ `DROP ACCESS METHOD`（`drop_type_name` → `DropStmt`）；
//! - OpClass/OpFamily：`CREATE OPERATOR CLASS`（含 DEFAULT/FAMILY/
//!   opclass_item ×5 全形态）、`CREATE OPERATOR FAMILY`、
//!   `ALTER OPERATOR FAMILY ADD|DROP`、`DROP OPERATOR CLASS|FAMILY`；
//! - `ALTER TABLE … ALTER COLUMN` 身份列选项族（`alter_identity_column_option`
//!   ×4 + `AT_SetIdentity`）。
//!
//! canonical 化要点：`FOR SEARCH` 与缺省 purpose 同 AST（上游都置 NIL）→
//! 统一省略；`RECHECK` 上游 NOTICE 后接受、不进 AST → canonical 丢弃；
//! `def_arg` 的 reserved_keyword / `NONE` 与 Sconst 同为 `Node::String`
//! → canonical 统一字符串字面量（D-42）；`CREATE COLLATION … FROM …` 与
//! `(from = …)` 同 AST → canonical 取 FROM 书写形态；`SET DATA` 是噪音词
//! （AST 无该字段）→ canonical 丢弃。

use dendro_parse::pg::ast::{
    AmType, Node, ObjectType, ParseTree, AlterTsConfigKind, OpClassItemKind,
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

// ------------------------------------------------------------- CREATE TYPE

#[test]
fn create_type_composite_enum_range_shell() {
    // 复合类型：`AS (attrs)` → CompositeTypeStmt（TableFuncElement 形态列）。
    let t = roundtrip_canonical("CREATE TYPE s.mytype AS (a INTEGER, b TEXT)");
    let Node::CompositeTypeStmt(c) = stmt(&t) else {
        panic!("expected CompositeTypeStmt");
    };
    // makeRangeVarFromAnyName：inh 保持 false（makeNode 零初始化，上游同）。
    assert!(!c.typevar.inh);
    assert_eq!(c.typevar.schemaname.as_deref(), Some("s"));
    assert_eq!(c.typevar.relname, "mytype");
    assert_eq!(c.coldeflist.len(), 2);
    assert!(matches!(&c.coldeflist[0], Node::ColumnDef(col) if col.colname == "a"));

    // 枚举：`AS ENUM (labels)` → CreateEnumStmt（vals 为 String 列表）。
    let t = roundtrip_canonical("CREATE TYPE myenum AS ENUM ('a', 'b', 'c')");
    let Node::CreateEnumStmt(e) = stmt(&t) else {
        panic!("expected CreateEnumStmt");
    };
    assert_eq!(e.type_name, vec![Node::String("myenum".into())]);
    assert_eq!(
        e.vals,
        vec![
            Node::String("a".into()),
            Node::String("b".into()),
            Node::String("c".into())
        ]
    );

    // 空枚举（opt_enum_val_list EMPTY，上游允许）。
    roundtrip_canonical("CREATE TYPE empty_enum AS ENUM ()");

    // 范围：`AS RANGE (definition)` → CreateRangeStmt（DefElem 列表）。
    let t = roundtrip_canonical(
        "CREATE TYPE myrange AS RANGE (subtype = INTEGER, subtype_opclass = int4_ops, canonical = my_can)",
    );
    let Node::CreateRangeStmt(r) = stmt(&t) else {
        panic!("expected CreateRangeStmt");
    };
    assert_eq!(r.params.len(), 3);

    // 壳类型与属性形态都产出 DefineStmt { kind = OBJECT_TYPE }。
    let t = roundtrip_canonical("CREATE TYPE myshell");
    let Node::DefineStmt(d) = stmt(&t) else {
        panic!("expected DefineStmt (shell)");
    };
    assert_eq!(d.kind, ObjectType::Type);
    assert!(!d.oldstyle);
    assert_eq!(d.defnames, vec![Node::String("myshell".into())]);
    assert!(d.definition.is_empty());

    let t = roundtrip_canonical("CREATE TYPE s.typ (internallength = 4, input = my_in, output = my_out)");
    let Node::DefineStmt(d2) = stmt(&t) else {
        panic!("expected DefineStmt (attributes)");
    };
    assert_eq!(d2.kind, ObjectType::Type);
    assert_eq!(d2.defnames.len(), 2);
    assert_eq!(d2.definition.len(), 3);
}

// --------------------------------------------------------------- ALTER TYPE

#[test]
fn alter_type_enum_and_attributes() {
    let t = roundtrip_canonical("ALTER TYPE myenum ADD VALUE 'c'");
    let Node::AlterEnumStmt(a) = stmt(&t) else {
        panic!("expected AlterEnumStmt");
    };
    assert!(a.old_val.is_none());
    assert!(a.new_val_neighbor.is_none());
    assert!(a.new_val_is_after);
    assert!(!a.skip_if_new_val_exists);

    let t = roundtrip_canonical("ALTER TYPE s.myenum ADD VALUE IF NOT EXISTS 'c' BEFORE 'a'");
    let Node::AlterEnumStmt(a2) = stmt(&t) else {
        panic!("expected AlterEnumStmt");
    };
    assert!(a2.skip_if_new_val_exists);
    assert_eq!(a2.new_val_neighbor.as_deref(), Some("a"));
    assert!(!a2.new_val_is_after);

    roundtrip_canonical("ALTER TYPE myenum ADD VALUE 'c' AFTER 'b'");

    let t = roundtrip_canonical("ALTER TYPE myenum RENAME VALUE 'a' TO 'z'");
    let Node::AlterEnumStmt(a3) = stmt(&t) else {
        panic!("expected AlterEnumStmt");
    };
    assert_eq!(a3.old_val.as_deref(), Some("a"));
    assert_eq!(a3.new_val, "z");
    assert!(!a3.new_val_is_after);
    assert!(a3.new_val_neighbor.is_none());

    // ALTER TYPE … ADD|DROP|ALTER ATTRIBUTE（AlterCompositeTypeStmt →
    // AlterTableStmt { objtype = OBJECT_TYPE }）。
    let t = roundtrip_canonical(
        "ALTER TYPE s.mytype ADD ATTRIBUTE c INTEGER, DROP ATTRIBUTE b, ALTER ATTRIBUTE a TYPE BIGINT CASCADE",
    );
    let Node::AlterTableStmt(at) = stmt(&t) else {
        panic!("expected AlterTableStmt");
    };
    assert_eq!(at.objtype, ObjectType::Type);
    assert!(!at.relation.inh);
    assert_eq!(at.cmds.len(), 3);

    assert_canonical(
        "ALTER TYPE mytype ALTER ATTRIBUTE a SET DATA TYPE BIGINT",
        "ALTER TYPE mytype ALTER ATTRIBUTE a TYPE BIGINT",
    );
    assert_canonical(
        "ALTER TYPE mytype DROP ATTRIBUTE IF EXISTS b RESTRICT",
        "ALTER TYPE mytype DROP ATTRIBUTE IF EXISTS b",
    );
}

// ---------------------------------------------------------- CREATE COLLATION

#[test]
fn create_alter_collation() {
    let t = roundtrip_canonical("CREATE COLLATION c1 (locale = 'C')");
    let Node::DefineStmt(d) = stmt(&t) else {
        panic!("expected DefineStmt");
    };
    assert_eq!(d.kind, ObjectType::Collation);
    assert!(!d.if_not_exists);
    assert_eq!(d.definition.len(), 1);

    let t = roundtrip_canonical(
        "CREATE COLLATION IF NOT EXISTS c2 (provider = icu, locale = 'de-u-ks-level1', deterministic = 'false')",
    );
    let Node::DefineStmt(d2) = stmt(&t) else {
        panic!("expected DefineStmt");
    };
    assert!(d2.if_not_exists);
    assert_eq!(d2.definition.len(), 3);

    // FROM 书写形态：definition = [DefElem("from", any_name 列表)]（上游同构）。
    // 注意 `(from = …)` 括号形态的 def_arg 走 func_type（TypeName 载体），
    // 与 FROM 形态的 List 载体不同 AST——两者上游亦不可互换。
    let t = roundtrip_canonical("CREATE COLLATION c3 FROM s.existing");
    let Node::DefineStmt(d3) = stmt(&t) else {
        panic!("expected DefineStmt");
    };
    assert_eq!(
        d3.definition,
        vec![dendro_parse::pg::ast::make_def_elem(
            "from",
            Node::List(vec![
                Node::String("s".into()),
                Node::String("existing".into())
            ]),
            25
        )]
    );
    roundtrip_canonical("CREATE COLLATION IF NOT EXISTS c4 FROM existing");

    roundtrip_canonical("ALTER COLLATION c1 REFRESH VERSION");

    // def_arg 的 reserved_keyword 形态（deterministic = false）与 Sconst 同
    // AST，canonical 统一字符串字面量（D-42）。
    assert_canonical(
        "CREATE COLLATION c6 (deterministic = false)",
        "CREATE COLLATION c6 (deterministic = 'false')",
    );
}

// -------------------------------------------------------------- TEXT SEARCH

#[test]
fn text_search_family() {
    roundtrip_canonical(
        "CREATE TEXT SEARCH PARSER p1 (start = f1, gettoken = f2, end = f3, lextypes = t1, headword = 'hw')",
    );
    let t = roundtrip_canonical(
        "CREATE TEXT SEARCH DICTIONARY d1 (template = simple, stopwords = 'english')",
    );
    let Node::DefineStmt(d) = stmt(&t) else {
        panic!("expected DefineStmt");
    };
    assert_eq!(d.kind, ObjectType::TsDictionary);
    assert_eq!(d.definition.len(), 2);

    roundtrip_canonical("CREATE TEXT SEARCH TEMPLATE t1 (init = f1, lexize = f2)");
    let t = roundtrip_canonical("CREATE TEXT SEARCH CONFIGURATION s.conf1 (copy = s.other, parser = p1)");
    let Node::DefineStmt(dc) = stmt(&t) else {
        panic!("expected DefineStmt");
    };
    assert_eq!(dc.kind, ObjectType::TsConfiguration);

    roundtrip_canonical("ALTER TEXT SEARCH DICTIONARY d1 (definition = 'cat')");

    // 六形态。
    let t = roundtrip_canonical(
        "ALTER TEXT SEARCH CONFIGURATION conf1 ADD MAPPING FOR word, numword WITH simple, english",
    );
    let Node::AlterTSConfigurationStmt(a) = stmt(&t) else {
        panic!("expected AlterTSConfigurationStmt");
    };
    assert_eq!(a.kind, AlterTsConfigKind::AddMapping);
    assert_eq!(a.tokentype.len(), 2);
    assert_eq!(a.dicts.len(), 2);
    assert!(!a.override_);
    assert!(!a.replace);

    let t = roundtrip_canonical("ALTER TEXT SEARCH CONFIGURATION conf1 ALTER MAPPING FOR word WITH german");
    let Node::AlterTSConfigurationStmt(a2) = stmt(&t) else {
        panic!("expected AlterTSConfigurationStmt");
    };
    assert_eq!(a2.kind, AlterTsConfigKind::AlterMappingForToken);
    assert!(a2.override_);
    assert!(!a2.replace);

    let t = roundtrip_canonical("ALTER TEXT SEARCH CONFIGURATION conf1 ALTER MAPPING REPLACE simple WITH german");
    let Node::AlterTSConfigurationStmt(a3) = stmt(&t) else {
        panic!("expected AlterTSConfigurationStmt");
    };
    assert_eq!(a3.kind, AlterTsConfigKind::ReplaceDict);
    assert!(a3.tokentype.is_empty());
    // dicts = list_make2(old, new)：两个 any_name 列表。
    assert!(matches!(&a3.dicts[0], Node::List(v) if v.len() == 1));
    assert!(matches!(&a3.dicts[1], Node::List(v) if v.len() == 1));
    assert!(!a3.override_);
    assert!(a3.replace);

    roundtrip_canonical(
        "ALTER TEXT SEARCH CONFIGURATION conf1 ALTER MAPPING FOR word REPLACE simple WITH german",
    );
    roundtrip_canonical("ALTER TEXT SEARCH CONFIGURATION conf1 DROP MAPPING FOR word, numword");
    roundtrip_canonical("ALTER TEXT SEARCH CONFIGURATION conf1 DROP MAPPING IF EXISTS FOR word");
}

// ------------------------------------------------------------ ACCESS METHOD

#[test]
fn access_method() {
    let t = roundtrip_canonical("CREATE ACCESS METHOD am1 TYPE INDEX HANDLER amhandler");
    let Node::CreateAmStmt(a) = stmt(&t) else {
        panic!("expected CreateAmStmt");
    };
    assert_eq!(a.amname, "am1");
    assert_eq!(a.amtype, AmType::Index);
    assert_eq!(a.handler_name, vec![Node::String("amhandler".into())]);

    let t = roundtrip_canonical("CREATE ACCESS METHOD am2 TYPE TABLE HANDLER s.tbl_amhandler");
    let Node::CreateAmStmt(a2) = stmt(&t) else {
        panic!("expected CreateAmStmt");
    };
    assert_eq!(a2.amtype, AmType::Table);
    assert_eq!(a2.handler_name.len(), 2);

    // DROP ACCESS METHOD（drop_type_name → DropStmt，objects 为裸 String）。
    let t = roundtrip_canonical("DROP ACCESS METHOD am1");
    let Node::DropStmt(d) = stmt(&t) else {
        panic!("expected DropStmt");
    };
    assert_eq!(d.remove_type, ObjectType::AccessMethod);
    assert!(!d.missing_ok);
    assert_eq!(d.objects, vec![Node::String("am1".into())]);

    roundtrip_canonical("DROP ACCESS METHOD IF EXISTS am1 CASCADE");
}

// --------------------------------------------------------- OpClass / OpFamily

#[test]
fn opclass_opfamily_family() {
    // opclass_item 五形态 + DEFAULT + FAMILY。
    let t = roundtrip_canonical(
        "CREATE OPERATOR CLASS oc1 DEFAULT FOR TYPE INTEGER USING btree AS OPERATOR 1 <, OPERATOR 3 =, FUNCTION 1 f1(INTEGER), FUNCTION 2 (INTEGER, INTEGER) f2, STORAGE INTEGER",
    );
    let Node::CreateOpClassStmt(c) = stmt(&t) else {
        panic!("expected CreateOpClassStmt");
    };
    assert!(c.is_default);
    assert!(c.opfamily_name.is_empty());
    assert_eq!(c.items.len(), 5);
    let Node::CreateOpClassItem(it0) = &c.items[0] else {
        panic!("expected CreateOpClassItem");
    };
    assert_eq!(it0.itemtype, OpClassItemKind::Operator);
    assert_eq!(it0.number, 1);
    // 裸 OPERATOR 形态：owa.objargs = NIL。
    let owa0 = it0.name.as_ref().unwrap();
    assert!(owa0.objargs.is_empty());
    // STORAGE 项。
    let Node::CreateOpClassItem(it4) = &c.items[4] else {
        panic!("expected CreateOpClassItem");
    };
    assert_eq!(it4.itemtype, OpClassItemKind::StorageType);
    assert!(it4.storedtype.is_some());

    // 带 FAMILY 与带参 OPERATOR / FOR ORDER BY purpose。
    let t = roundtrip_canonical(
        "CREATE OPERATOR CLASS s.oc2 FOR TYPE INTEGER USING btree FAMILY s.of1 AS OPERATOR 1 <(INT4, INT4) FOR ORDER BY s.of1",
    );
    let Node::CreateOpClassStmt(c2) = stmt(&t) else {
        panic!("expected CreateOpClassStmt");
    };
    assert!(!c2.is_default);
    assert_eq!(c2.opfamily_name.len(), 2);
    let Node::CreateOpClassItem(it) = &c2.items[0] else {
        panic!("expected CreateOpClassItem");
    };
    assert_eq!(it.order_family, vec![
        Node::String("s".into()),
        Node::String("of1".into())
    ]);

    // `FOR SEARCH` 与缺省 purpose 同 AST（上游都置 NIL）→ canonical 省略。
    assert_canonical(
        "CREATE OPERATOR CLASS oc3 FOR TYPE INTEGER USING btree AS OPERATOR 1 < FOR SEARCH",
        "CREATE OPERATOR CLASS oc3 FOR TYPE INTEGER USING btree AS OPERATOR 1 <",
    );
    // RECHECK 上游 NOTICE 后接受、不进 AST → canonical 丢弃。
    assert_canonical(
        "CREATE OPERATOR CLASS oc4 FOR TYPE INTEGER USING btree AS OPERATOR 1 < RECHECK",
        "CREATE OPERATOR CLASS oc4 FOR TYPE INTEGER USING btree AS OPERATOR 1 <",
    );

    // CREATE OPERATOR FAMILY。
    let t = roundtrip_canonical("CREATE OPERATOR FAMILY of1 USING btree");
    let Node::CreateOpFamilyStmt(f) = stmt(&t) else {
        panic!("expected CreateOpFamilyStmt");
    };
    assert_eq!(f.amname, "btree");

    // ALTER OPERATOR FAMILY ADD / DROP。
    let t = roundtrip_canonical(
        "ALTER OPERATOR FAMILY of1 USING btree ADD OPERATOR 1 <, FUNCTION 1 f1(INTEGER)",
    );
    let Node::AlterOpFamilyStmt(af) = stmt(&t) else {
        panic!("expected AlterOpFamilyStmt");
    };
    assert!(!af.is_drop);
    assert_eq!(af.items.len(), 2);

    let t = roundtrip_canonical(
        "ALTER OPERATOR FAMILY s.of2 USING gist DROP OPERATOR 1 (INT4, INT4), FUNCTION 2 (INTEGER)",
    );
    let Node::AlterOpFamilyStmt(af2) = stmt(&t) else {
        panic!("expected AlterOpFamilyStmt");
    };
    assert!(af2.is_drop);
    assert_eq!(af2.items.len(), 2);
    let Node::CreateOpClassItem(drop0) = &af2.items[0] else {
        panic!("expected CreateOpClassItem");
    };
    assert!(drop0.name.is_none());
    assert_eq!(drop0.class_args.len(), 2);

    // DROP OPERATOR CLASS / FAMILY（objects = lcons(amname, name)）。
    let t = roundtrip_canonical("DROP OPERATOR CLASS oc1 USING btree");
    let Node::DropStmt(d) = stmt(&t) else {
        panic!("expected DropStmt");
    };
    assert_eq!(d.remove_type, ObjectType::OpClass);
    assert_eq!(
        d.objects,
        vec![Node::List(vec![
            Node::String("btree".into()),
            Node::String("oc1".into())
        ])]
    );

    roundtrip_canonical("DROP OPERATOR CLASS IF EXISTS s.oc2 USING gist CASCADE");
    roundtrip_canonical("DROP OPERATOR FAMILY of1 USING btree");
    roundtrip_canonical("DROP OPERATOR FAMILY IF EXISTS s.of2 USING gist CASCADE");
}

// ------------------------------------------------- ALTER TABLE 身份列选项族

#[test]
fn alter_table_identity_options() {
    let t = roundtrip_canonical("ALTER TABLE t ALTER COLUMN id RESTART WITH 10");
    let Node::AlterTableStmt(at) = stmt(&t) else {
        panic!("expected AlterTableStmt");
    };
    assert_eq!(at.objtype, ObjectType::Table);
    let Node::AlterTableCmd(cmd) = &at.cmds[0] else {
        panic!("expected AlterTableCmd");
    };
    assert_eq!(cmd.subtype, dendro_parse::pg::ast::AlterTableType::SetIdentity);
    let Node::List(opts) = cmd.def.as_ref() else {
        panic!("expected DefElem list");
    };
    assert_eq!(opts.len(), 1);

    roundtrip_canonical("ALTER TABLE t ALTER COLUMN id RESTART");
    roundtrip_canonical("ALTER TABLE t ALTER COLUMN id RESTART WITH 1 SET MINVALUE 1 SET MAXVALUE 100");
    roundtrip_canonical("ALTER TABLE t ALTER COLUMN id SET CYCLE SET CACHE 10");
    roundtrip_canonical("ALTER TABLE t ALTER COLUMN id SET GENERATED ALWAYS");
    roundtrip_canonical("ALTER TABLE t ALTER COLUMN id SET GENERATED BY DEFAULT");
    // 非 canonical：多个选项 + RESTART 无 WITH。
    assert_canonical(
        "ALTER TABLE t ALTER COLUMN id SET GENERATED ALWAYS RESTART 5",
        "ALTER TABLE t ALTER COLUMN id SET GENERATED ALWAYS RESTART WITH 5",
    );

    // 上游同文案：SET AS / SET RESTART / SET OWNED BY 在身份列上被拒绝。
    // span 锚在 SeqOptElem（上游 parser_errposition(@2)）。
    let (msg, s, e) = syntax_error("ALTER TABLE t ALTER COLUMN id SET AS INTEGER");
    assert_eq!(msg, "sequence option \"as\" not supported here");
    assert_eq!((s, e), (34, 44));
    let (msg, s, e) = syntax_error("ALTER TABLE t ALTER COLUMN id SET OWNED BY NONE");
    assert_eq!(msg, "sequence option \"owned_by\" not supported here");
    assert_eq!((s, e), (34, 47));
}

// -------------------------------------------------- 负例与保留拒绝面（带 span）

#[test]
fn negatives_and_kept_rejects_with_spans() {
    // 1. makeRangeVarFromAnyName 的 >3 段上游同文案错误。
    let (msg, s, e) = syntax_error("CREATE TYPE a.b.c.d AS (x INTEGER)");
    assert_eq!(
        msg,
        "improper qualified name (too many dotted names): a.b.c.d"
    );
    assert_eq!((s, e), (12, 19));

    // 2. 残缺语法错误带准确 span。
    let (msg, s, e) = syntax_error("CREATE TYPE myenum AS ENUM ('a'");
    assert!(msg.starts_with("syntax error"), "{msg}");
    assert_eq!((s, e), (28, 31));

    let (msg, _, _) = syntax_error("CREATE TYPE myrange AS RANGE");
    assert!(msg.starts_with("syntax error"), "{msg}");

    let (msg, _, _) = syntax_error("ALTER TYPE myenum ADD VALUE");
    assert!(msg.starts_with("syntax error"), "{msg}");

    // 3. DOMAIN/LANGUAGE 自第三十一片转正；CREATE CONVERSION 自第三十二片
    //    转正（正例见 tests/pg_final32_pa8_roundtrip.rs）；仍拒绝的 DROP
    //    CONVERSION 经 DropStmt 门精确拒绝。
    let sql = "CREATE CONVERSION c1 FOR 'UTF8' TO 'LATIN1' FROM f1";
    parse(sql).expect("CREATE CONVERSION should parse");
    let (msg, _, _) = syntax_error("DROP CONVERSION c2");
    assert_eq!(
        msg,
        "only DROP TABLE/VIEW/INDEX/SEQUENCE/STATISTICS is supported"
    );

    // 4. `CREATE ACCESS METHOD` 的 name 不接受限定名（上游 name = 裸标识符）。
    let (msg, _, _) = syntax_error("CREATE ACCESS METHOD s.am1 TYPE INDEX HANDLER h1");
    assert!(msg.starts_with("syntax error"), "{msg}");

    // 5. ALTER TYPE SET (…)（AlterTypeStmt）自第三十一片转正。
    parse("ALTER TYPE mytype SET (TYPMOD_IN = f)")
        .expect("ALTER TYPE SET should parse");

    // 6. opclass_drop 只接受带类型表的形态。
    let (msg, _, _) = syntax_error("ALTER OPERATOR FAMILY f1 USING btree DROP OPERATOR 1");
    assert!(msg.starts_with("syntax error"), "{msg}");

    // 7. CREATE OPERATOR CLASS 必须带 AS items。
    let (msg, _, _) = syntax_error("CREATE OPERATOR CLASS oc1 FOR TYPE INTEGER USING btree");
    assert!(msg.starts_with("syntax error"), "{msg}");
}

#[test]
fn multi_statement_mix() {
    let sql = "CREATE TYPE myenum AS ENUM ('a', 'b'); ALTER TYPE myenum ADD VALUE 'c'; CREATE COLLATION c1 (locale = 'C'); CREATE ACCESS METHOD am1 TYPE INDEX HANDLER h1; DROP ACCESS METHOD IF EXISTS am1; CREATE OPERATOR CLASS oc1 FOR TYPE INTEGER USING btree AS OPERATOR 1 <; DROP OPERATOR CLASS oc1 USING btree";
    let tree = roundtrip_canonical(sql);
    assert_eq!(tree.stmts.len(), 7);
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
#[ignore = "stack probe: run with PROBE_CASE=select|opclass PROBE_KB=<n> -- --ignored"]
fn stack_frame_probe() {
    let kb: usize = std::env::var("PROBE_KB")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(2048);
    let case = std::env::var("PROBE_CASE").unwrap_or_else(|_| "select".into());
    let sql = match case.as_str() {
        "select" => "SELECT a + b * c FROM t1 JOIN t2 ON t1.id = t2.id WHERE t1.x IN (1, 2, 3) GROUP BY a, b ORDER BY a DESC LIMIT 10".to_string(),
        "opclass" => {
            let mut s = String::from(
                "CREATE OPERATOR CLASS big_oc DEFAULT FOR TYPE INTEGER USING btree AS ",
            );
            for i in 1..=20 {
                if i > 1 {
                    s.push_str(", ");
                }
                s.push_str(&format!("OPERATOR {i} <, FUNCTION {i} f{i}(INTEGER)"));
            }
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
