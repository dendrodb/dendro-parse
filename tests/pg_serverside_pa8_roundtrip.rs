//! PP10b 第二十九片 golden：服务端管理面（AST 镜像，PA8）。
//!
//! 断言口径（与上游 PG 16 `gram.y` / `parsenodes.h` 对齐）：
//! - `CREATE FOREIGN DATA WRAPPER name [HANDLER|VALIDATOR|NO …]
//!   [OPTIONS (k 'v', …)]`（`CreateFdwStmt{fdwname, func_options,
//!   options}`；`fdw_option` = `makeDefElem("handler"/"validator",
//!   handler_name|NULL, @1)`；`generic_option_arg` = 裸 `Node::String`）；
//! - `ALTER FOREIGN DATA WRAPPER name {fdw_options [OPTIONS (…)] |
//!   OPTIONS (…)} | fdw_options`（`AlterFdwStmt`；`alter_generic_option_elem`
//!   的 SET/ADD/DROP 前缀落 `DefElem.defaction`，`DROP k` =
//!   `makeDefElemExtended(NULL, k, NULL, DEFELEM_DROP, @2)`）；
//! - `CREATE SERVER [IF NOT EXISTS] name [TYPE 't'] [VERSION 'v'|VERSION
//!   NULL] FOREIGN DATA WRAPPER fdw [OPTIONS (…)]`（`CreateForeignServerStmt`；
//!   `VERSION NULL` 与缺省同 AST = None，canonical 省略）；
//! - `ALTER SERVER name [VERSION 'v'|VERSION NULL] [OPTIONS (…)]`
//!   （`AlterForeignServerStmt`；`has_version` 承载 VERSION 书写痕迹，
//!   `VERSION NULL` 渲染 NULL）；
//! - `DROP SERVER name[, …]` / `DROP FOREIGN DATA WRAPPER name[, …]` /
//!   `DROP PUBLICATION name[, …]`（`DropStmt`，drop_type_name 三门放行，
//!   objects = 裸 `Node::String` 列表——上游 name_list 同形）；
//! - `CREATE|ALTER|DROP USER MAPPING [IF [NOT] EXISTS] FOR auth_ident
//!   SERVER name [OPTIONS (…)]`（`auth_ident`：`RoleSpec` 直传 /
//!   `USER` → `makeRoleSpec(ROLESPEC_CURRENT_USER, @1)`——canonical 取
//!   `CURRENT_USER`，`FOR USER` 臂同 AST）；
//! - `IMPORT FOREIGN SCHEMA remote [{LIMIT TO|EXCEPT} (rels)] FROM SERVER
//!   server INTO local [OPTIONS (…)]`（`ImportForeignSchemaStmt` +
//!   `ImportQual` 容器镜像 + `ImportForeignSchemaType` 判别值经 `<ival>`
//!   通道）；
//! - `CREATE PUBLICATION name [FOR ALL TABLES | FOR pub_obj_list]
//!   [WITH (opts)]`（`PublicationObjSpec` ×7 + `preprocess_pubobj_list`
//!   镜像——续接对象按前驱类型改写、裸名转 `PublicationTable`
//!   （`makeRangeVar` inh = true）、schema 形态精化 + 上游同文案校验）；
//! - `ALTER PUBLICATION name {SET (opts) | ADD|SET|DROP pub_obj_list}`
//!   （`AlterPublicationStmt`，action = AP_* 三形态、SET definition
//!   形态 action = None）；
//! - `CREATE SUBSCRIPTION name CONNECTION 's' PUBLICATION pubs [WITH (opts)]`
//!   / `ALTER SUBSCRIPTION` 九形态 / `DROP SUBSCRIPTION [IF EXISTS] name
//!   [CASCADE]`（`opt_definition` 复用通道承载 WITH (opts)）；
//! - `ALTER EXTENSION name UPDATE [TO 'v']` + `ALTER EXTENSION name
//!   ADD|DROP <object>` 十三对象族（`AlterExtensionContentsStmt`；
//!   `add_drop` 的 char +1/-1 经 `<ival>` 通道；object 形状上游同形）；
//! - `DROP OWNED BY role_list [CASCADE|RESTRICT]`（`DropOwnedStmt`）/
//!   `REASSIGN OWNED BY role_list TO RoleSpec`（`ReassignOwnedStmt`）。
//!
//! canonical 化要点：generic option 值渲染单引号字面量（裸词经词法器
//! downcase 丢大小写）；`CREATE SERVER` 的 `VERSION NULL` 归一缺省省略、
//! `ALTER SERVER` 的 `VERSION NULL` 显式渲染（has_version 痕迹）；
//! `FOR USER` → `CURRENT_USER`；publication 对象的 `TABLE` 关键字前缀按
//! location 痕迹还原（关键字臂 location = 0、续接臂 = 名字位置）；`tbl *`
//! 显式继承与缺省同 AST → canonical 裸名、`ONLY` 前缀还原 inh = false；
//! `CURRENT_SCHEMA` 非首对象取裸形（关键字/续接两臂同 AST）。
//!
//! 保留拒绝（本仓口径）：约束侧 `WITH (storage parameters)`（UNIQUE/
//! PRIMARY KEY/EXCLUDE 五臂以上游同文案精确拒绝——`opt_definition` 本体
//! 转直译后由约束动作守门）；`ALTER EXTENSION ADD/DROP FOREIGN TABLE/
//! CONVERSION`（`object_type_any_name` 冷对象桩臂经 helper 精确拒绝）；
//! `CREATE EXTENSION`（本片不译，维持原门）。

use dendro_parse::pg::ast::{
    AlterExtensionAction, AlterExtensionStmt, AlterFdwStmt, AlterForeignServerStmt,
    AlterPublicationStmt, AlterSubscriptionStmt, AlterSubscriptionType, CreateFdwStmt,
    CreateForeignServerStmt, CreatePublicationStmt, CreateSubscriptionStmt, CreateUserMappingStmt,
    DefElem, DefElemAction, DropOwnedStmt, DropStmt, DropSubscriptionStmt, DropUserMappingStmt,
    ImportForeignSchemaStmt, ImportForeignSchemaType, Node, ObjectType, ParseTree,
    PublicationObjSpec, PublicationObjSpecType, PublicationTable, ReassignOwnedStmt, RoleSpecType,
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
        panic!("expected raw string arg for {}", d.defname);
    };
    s
}

// ------------------------------------------------------------ FDW 族

#[test]
fn create_foreign_data_wrapper_forms() {
    // 最小形态：无 func_options / OPTIONS。
    let t = roundtrip_canonical("CREATE FOREIGN DATA WRAPPER fdw1");
    let Node::CreateFdwStmt(n) = stmt(&t) else {
        panic!("expected CreateFdwStmt");
    };
    assert_eq!(n.fdwname, "fdw1");
    assert!(n.func_options.is_empty());
    assert!(n.options.is_empty());

    // HANDLER/VALIDATOR（handler_name 裸名 + attr 限定名）。
    let t = roundtrip_canonical("CREATE FOREIGN DATA WRAPPER fdw1 HANDLER h VALIDATOR v");
    let Node::CreateFdwStmt(n) = stmt(&t) else {
        panic!("expected CreateFdwStmt");
    };
    assert_eq!(n.func_options.len(), 2);
    let h = def_elem(&n.func_options, "handler");
    assert_eq!(h.location, 33);
    let Node::List(name) = h.arg.as_ref() else {
        panic!("expected handler_name list");
    };
    assert_eq!(name.len(), 1);
    let v = def_elem(&n.func_options, "validator");
    let Node::List(name) = v.arg.as_ref() else {
        panic!("expected validator handler_name list");
    };
    assert_eq!(name.len(), 1);

    // NO HANDLER / NO VALIDATOR（arg = NULL）。
    let t = roundtrip_canonical("CREATE FOREIGN DATA WRAPPER fdw1 NO HANDLER NO VALIDATOR");
    let Node::CreateFdwStmt(n) = stmt(&t) else {
        panic!("expected CreateFdwStmt");
    };
    assert!(def_elem(&n.func_options, "handler").arg.is_empty());
    assert!(def_elem(&n.func_options, "validator").arg.is_empty());

    // OPTIONS (generic_option_list)。
    let t = roundtrip_canonical("CREATE FOREIGN DATA WRAPPER fdw1 OPTIONS (opt1 'value', opt2 'v2')");
    let Node::CreateFdwStmt(n) = stmt(&t) else {
        panic!("expected CreateFdwStmt");
    };
    assert_eq!(n.options.len(), 2);
    assert_eq!(option_string(def_elem(&n.options, "opt1")), "value");
    assert_eq!(option_string(def_elem(&n.options, "opt2")), "v2");

    // 全族：HANDLER 限定名（h.a.b）+ OPTIONS。
    let t = roundtrip_canonical("CREATE FOREIGN DATA WRAPPER fdw1 HANDLER s.h.a OPTIONS (k 'v')");
    let Node::CreateFdwStmt(n) = stmt(&t) else {
        panic!("expected CreateFdwStmt");
    };
    let Node::List(name) = def_elem(&n.func_options, "handler").arg.as_ref() else {
        panic!("expected handler_name list");
    };
    assert_eq!(name.len(), 3);
}

#[test]
fn alter_foreign_data_wrapper_forms() {
    // OPTIONS-only（opt_fdw_options 空形态）。
    let t = roundtrip_canonical("ALTER FOREIGN DATA WRAPPER fdw1 OPTIONS (SET opt1 'v', ADD opt2 'v2', DROP opt3)");
    let Node::AlterFdwStmt(n) = stmt(&t) else {
        panic!("expected AlterFdwStmt");
    };
    assert_eq!(n.fdwname, "fdw1");
    assert!(n.func_options.is_empty());
    assert_eq!(def_elem(&n.options, "opt1").defaction, DefElemAction::Set);
    assert_eq!(def_elem(&n.options, "opt2").defaction, DefElemAction::Add);
    let dropped = def_elem(&n.options, "opt3");
    assert_eq!(dropped.defaction, DefElemAction::Drop);
    assert!(dropped.arg.is_empty());
    assert_eq!(dropped.location, 75);

    // fdw_options 独写形态（无 OPTIONS——options = NIL，上游同）。
    let t = roundtrip_canonical("ALTER FOREIGN DATA WRAPPER fdw1 HANDLER h");
    let Node::AlterFdwStmt(n) = stmt(&t) else {
        panic!("expected AlterFdwStmt");
    };
    assert!(n.options.is_empty());
    let h = def_elem(&n.func_options, "handler");
    let Node::List(name) = h.arg.as_ref() else {
        panic!("expected handler_name list");
    };
    assert_eq!(name.len(), 1);

    // fdw_options + OPTIONS 双形态。
    let t = roundtrip_canonical("ALTER FOREIGN DATA WRAPPER fdw1 NO VALIDATOR OPTIONS (DROP opt1)");
    let Node::AlterFdwStmt(n) = stmt(&t) else {
        panic!("expected AlterFdwStmt");
    };
    assert!(def_elem(&n.func_options, "validator").arg.is_empty());
    assert_eq!(n.options.len(), 1);
}

// ------------------------------------------------------------ SERVER 族

#[test]
fn create_server_forms() {
    let t = roundtrip_canonical("CREATE SERVER s1 FOREIGN DATA WRAPPER fdw1");
    let Node::CreateForeignServerStmt(n) = stmt(&t) else {
        panic!("expected CreateForeignServerStmt");
    };
    assert_eq!(n.servername, "s1");
    assert_eq!(n.servertype, None);
    assert_eq!(n.version, None);
    assert_eq!(n.fdwname, "fdw1");
    assert!(!n.if_not_exists);

    let t = roundtrip_canonical("CREATE SERVER IF NOT EXISTS s1 TYPE 'oracle' VERSION '2.0' FOREIGN DATA WRAPPER fdw1 OPTIONS (db 'main')");
    let Node::CreateForeignServerStmt(n) = stmt(&t) else {
        panic!("expected CreateForeignServerStmt");
    };
    assert!(n.if_not_exists);
    assert_eq!(n.servertype.as_deref(), Some("oracle"));
    assert_eq!(n.version.as_deref(), Some("2.0"));
    assert_eq!(option_string(def_elem(&n.options, "db")), "main");

    // VERSION NULL 与缺省同 AST（上游 NULL）→ canonical 省略。
    assert_canonical(
        "CREATE SERVER s1 VERSION NULL FOREIGN DATA WRAPPER fdw1",
        "CREATE SERVER s1 FOREIGN DATA WRAPPER fdw1",
    );
}

#[test]
fn alter_server_forms() {
    let t = roundtrip_canonical("ALTER SERVER s1 VERSION '2.0'");
    let Node::AlterForeignServerStmt(n) = stmt(&t) else {
        panic!("expected AlterForeignServerStmt");
    };
    assert!(n.has_version);
    assert_eq!(n.version.as_deref(), Some("2.0"));
    assert!(n.options.is_empty());

    let t = roundtrip_canonical("ALTER SERVER s1 OPTIONS (SET host 'h')");
    let Node::AlterForeignServerStmt(n) = stmt(&t) else {
        panic!("expected AlterForeignServerStmt");
    };
    assert!(!n.has_version);
    assert_eq!(n.options.len(), 1);

    // VERSION + OPTIONS 双子句；VERSION NULL 显式痕迹。
    let t = roundtrip_canonical("ALTER SERVER s1 VERSION '3' OPTIONS (DROP opt1)");
    let Node::AlterForeignServerStmt(n) = stmt(&t) else {
        panic!("expected AlterForeignServerStmt");
    };
    assert!(n.has_version);
    assert_eq!(n.options.len(), 1);
    let t = roundtrip_canonical("ALTER SERVER s1 VERSION NULL");
    let Node::AlterForeignServerStmt(n) = stmt(&t) else {
        panic!("expected AlterForeignServerStmt");
    };
    assert!(n.has_version);
    assert_eq!(n.version, None);
}

#[test]
fn drop_server_fdw_publication() {
    // drop_type_name 三门放行：SERVER / FOREIGN DATA WRAPPER / PUBLICATION
    // （name_list 形态，objects = 裸 String——上游同形）。
    let t = roundtrip_canonical("DROP SERVER s1, s2 CASCADE");
    let Node::DropStmt(n) = stmt(&t) else {
        panic!("expected DropStmt");
    };
    assert_eq!(n.remove_type, ObjectType::ForeignServer);
    assert!(!n.missing_ok);
    assert_eq!(n.behavior, dendro_parse::pg::ast::DropBehavior::Cascade);
    assert_eq!(n.objects.len(), 2);

    let t = roundtrip_canonical("DROP FOREIGN DATA WRAPPER IF EXISTS fdw1");
    let Node::DropStmt(n) = stmt(&t) else {
        panic!("expected DropStmt");
    };
    assert_eq!(n.remove_type, ObjectType::Fdw);
    assert!(n.missing_ok);

    let t = roundtrip_canonical("DROP PUBLICATION pub1");
    let Node::DropStmt(n) = stmt(&t) else {
        panic!("expected DropStmt");
    };
    assert_eq!(n.remove_type, ObjectType::Publication);
}

// ------------------------------------------------------------ USER MAPPING 族

#[test]
fn user_mapping_forms() {
    let t = roundtrip_canonical("CREATE USER MAPPING FOR u1 SERVER s1");
    let Node::CreateUserMappingStmt(n) = stmt(&t) else {
        panic!("expected CreateUserMappingStmt");
    };
    assert_eq!(n.user.roletype, RoleSpecType::Cstring);
    assert_eq!(n.user.rolename.as_deref(), Some("u1"));
    assert!(!n.if_not_exists);

    // auth_ident：USER → ROLESPEC_CURRENT_USER（canonical 取 CURRENT_USER；
    // FOR USER 臂同 AST）。IF NOT EXISTS + OPTIONS。
    let t = assert_canonical(
        "CREATE USER MAPPING IF NOT EXISTS FOR USER SERVER s1 OPTIONS (user 'alice')",
        "CREATE USER MAPPING IF NOT EXISTS FOR current_user SERVER s1 OPTIONS (\"user\" 'alice')",
    );
    let Node::CreateUserMappingStmt(n) = stmt(&t) else {
        panic!("expected CreateUserMappingStmt");
    };
    assert_eq!(n.user.roletype, RoleSpecType::CurrentUser);
    assert!(n.if_not_exists);

    let t = roundtrip_canonical("ALTER USER MAPPING FOR u1 SERVER s1 OPTIONS (SET \"user\" 'bob')");
    let Node::AlterUserMappingStmt(n) = stmt(&t) else {
        panic!("expected AlterUserMappingStmt");
    };
    assert_eq!(def_elem(&n.options, "user").defaction, DefElemAction::Set);

    let t = roundtrip_canonical("DROP USER MAPPING IF EXISTS FOR u1 SERVER s1");
    let Node::DropUserMappingStmt(n) = stmt(&t) else {
        panic!("expected DropUserMappingStmt");
    };
    assert!(n.missing_ok);
    let t = roundtrip_canonical("DROP USER MAPPING FOR u1 SERVER s1");
    let Node::DropUserMappingStmt(n) = stmt(&t) else {
        panic!("expected DropUserMappingStmt");
    };
    assert!(!n.missing_ok);
}

// ------------------------------------------------------------ IMPORT FOREIGN SCHEMA

#[test]
fn import_foreign_schema_forms() {
    let t = roundtrip_canonical("IMPORT FOREIGN SCHEMA remote1 FROM SERVER s1 INTO local1");
    let Node::ImportForeignSchemaStmt(n) = stmt(&t) else {
        panic!("expected ImportForeignSchemaStmt");
    };
    assert_eq!(n.list_type, ImportForeignSchemaType::All);
    assert!(n.table_list.is_empty());

    let t = roundtrip_canonical("IMPORT FOREIGN SCHEMA remote1 LIMIT TO (t1, ONLY t2) FROM SERVER s1 INTO local1");
    let Node::ImportForeignSchemaStmt(n) = stmt(&t) else {
        panic!("expected ImportForeignSchemaStmt");
    };
    assert_eq!(n.list_type, ImportForeignSchemaType::LimitTo);
    assert_eq!(n.table_list.len(), 2);

    let t = roundtrip_canonical("IMPORT FOREIGN SCHEMA remote1 EXCEPT (t1) FROM SERVER s1 INTO local1 OPTIONS (import_default 'false')");
    let Node::ImportForeignSchemaStmt(n) = stmt(&t) else {
        panic!("expected ImportForeignSchemaStmt");
    };
    assert_eq!(n.list_type, ImportForeignSchemaType::Except);
    assert_eq!(option_string(def_elem(&n.options, "import_default")), "false");
}

// ------------------------------------------------------------ PUBLICATION 族

#[test]
fn create_publication_forms() {
    let t = roundtrip_canonical("CREATE PUBLICATION pub1");
    let Node::CreatePublicationStmt(n) = stmt(&t) else {
        panic!("expected CreatePublicationStmt");
    };
    assert!(!n.for_all_tables);
    assert!(n.pubobjects.is_empty());

    let t = roundtrip_canonical("CREATE PUBLICATION pub1 FOR ALL TABLES");
    let Node::CreatePublicationStmt(n) = stmt(&t) else {
        panic!("expected CreatePublicationStmt");
    };
    assert!(n.for_all_tables);

    // TABLE 关键字臂 + 续接裸名（preprocess：Continuation → Table + 裸名转
    // PublicationTable）。
    let t = roundtrip_canonical("CREATE PUBLICATION pub1 FOR TABLE t1, t2");
    let Node::CreatePublicationStmt(n) = stmt(&t) else {
        panic!("expected CreatePublicationStmt");
    };
    assert_eq!(n.pubobjects.len(), 2);
    for (i, obj) in n.pubobjects.iter().enumerate() {
        let Node::PublicationObjSpec(p) = obj else {
            panic!("expected PublicationObjSpec");
        };
        assert_eq!(p.pubobjtype, PublicationObjSpecType::Table);
        let pt = p.pubtable.as_ref().unwrap();
        assert!(pt.relation.inh);
        assert_eq!(pt.relation.relname, format!("t{}", i + 1));
        if i == 0 {
            assert_eq!(p.location, 0);
        }
    }

    // 列清单 + WHERE（行过滤）。
    let t = roundtrip_canonical("CREATE PUBLICATION pub1 FOR TABLE t1 (a, b) WHERE (x > 0)");
    let Node::CreatePublicationStmt(n) = stmt(&t) else {
        panic!("expected CreatePublicationStmt");
    };
    let Node::PublicationObjSpec(p) = &n.pubobjects[0] else {
        panic!("expected PublicationObjSpec");
    };
    let pt: &PublicationTable = p.pubtable.as_ref().unwrap();
    assert_eq!(pt.columns.len(), 2);
    assert!(!pt.where_clause.is_empty());

    // ONLY 形态（inh = false——canonical 还原 ONLY 前缀）。
    let t = roundtrip_canonical("CREATE PUBLICATION pub1 FOR TABLE ONLY t1");
    let Node::CreatePublicationStmt(n) = stmt(&t) else {
        panic!("expected CreatePublicationStmt");
    };
    let Node::PublicationObjSpec(p) = &n.pubobjects[0] else {
        panic!("expected PublicationObjSpec");
    };
    assert!(!p.pubtable.as_ref().unwrap().relation.inh);

    // TABLES IN SCHEMA 关键字臂 + 续接裸 schema 名。
    let t = roundtrip_canonical("CREATE PUBLICATION pub1 FOR TABLES IN SCHEMA s1, s2");
    let Node::CreatePublicationStmt(n) = stmt(&t) else {
        panic!("expected CreatePublicationStmt");
    };
    assert_eq!(n.pubobjects.len(), 2);
    for obj in &n.pubobjects {
        let Node::PublicationObjSpec(p) = obj else {
            panic!("expected PublicationObjSpec");
        };
        assert_eq!(p.pubobjtype, PublicationObjSpecType::TablesInSchema);
        assert!(p.pubtable.is_none());
        assert!(p.name.is_some());
    }

    // 类型切换：TABLE → TABLES IN SCHEMA（关键字臂重渲染）。
    let t = roundtrip_canonical("CREATE PUBLICATION pub1 FOR TABLE t1, TABLES IN SCHEMA s1");
    let Node::CreatePublicationStmt(n) = stmt(&t) else {
        panic!("expected CreatePublicationStmt");
    };

    // WITH (opts)（opt_definition 复用通道）。
    let t = roundtrip_canonical("CREATE PUBLICATION pub1 FOR ALL TABLES WITH (publish = 'insert, update')");
    let Node::CreatePublicationStmt(n) = stmt(&t) else {
        panic!("expected CreatePublicationStmt");
    };
    assert_eq!(n.options.len(), 1);

    // CURRENT_SCHEMA 关键字臂（TABLES IN SCHEMA CURRENT_SCHEMA）。
    let t = roundtrip_canonical("CREATE PUBLICATION pub1 FOR TABLES IN SCHEMA CURRENT_SCHEMA");
    let Node::CreatePublicationStmt(n) = stmt(&t) else {
        panic!("expected CreatePublicationStmt");
    };
    let Node::PublicationObjSpec(p) = &n.pubobjects[0] else {
        panic!("expected PublicationObjSpec");
    };
    assert_eq!(p.pubobjtype, PublicationObjSpecType::TablesInCurSchema);

    // 续接 CURRENT_SCHEMA（非首对象裸形——关键字臂与续接臂同 AST）。
    let t = roundtrip_canonical("CREATE PUBLICATION pub1 FOR TABLES IN SCHEMA s1, CURRENT_SCHEMA");
    let Node::CreatePublicationStmt(n) = stmt(&t) else {
        panic!("expected CreatePublicationStmt");
    };
    assert_eq!(n.pubobjects.len(), 2);
    let Node::PublicationObjSpec(p) = &n.pubobjects[1] else {
        panic!("expected PublicationObjSpec");
    };
    assert_eq!(p.pubobjtype, PublicationObjSpecType::TablesInCurSchema);
}

#[test]
fn alter_publication_forms() {
    // SET (opts)（action = None——上游 0）。
    let t = roundtrip_canonical("ALTER PUBLICATION pub1 SET (publish = 'insert')");
    let Node::AlterPublicationStmt(n) = stmt(&t) else {
        panic!("expected AlterPublicationStmt");
    };
    assert_eq!(n.action, None);
    assert_eq!(n.options.len(), 1);

    // ADD/SET/DROP 对象族（AP_* 三形态）。
    for (kw, want) in [
        ("ADD", dendro_parse::pg::ast::AlterPublicationAction::AddObjects),
        ("SET", dendro_parse::pg::ast::AlterPublicationAction::SetObjects),
        ("DROP", dendro_parse::pg::ast::AlterPublicationAction::DropObjects),
    ] {
        let src = format!("ALTER PUBLICATION pub1 {kw} TABLE t1, t2");
        let t = roundtrip_canonical(&src);
        let Node::AlterPublicationStmt(n) = stmt(&t) else {
            panic!("expected AlterPublicationStmt");
        };
        assert_eq!(n.action, Some(want));
        assert!(n.options.is_empty());
        assert_eq!(n.pubobjects.len(), 2);
    }

    let t = roundtrip_canonical("ALTER PUBLICATION pub1 ADD TABLES IN SCHEMA s1");
    let Node::AlterPublicationStmt(n) = stmt(&t) else {
        panic!("expected AlterPublicationStmt");
    };
    let Node::PublicationObjSpec(p) = &n.pubobjects[0] else {
        panic!("expected PublicationObjSpec");
    };
    assert_eq!(p.pubobjtype, PublicationObjSpecType::TablesInSchema);
}

// ------------------------------------------------------------ SUBSCRIPTION 族

#[test]
fn create_subscription_forms() {
    let t = roundtrip_canonical("CREATE SUBSCRIPTION sub1 CONNECTION 'host=127.0.0.1 port=5432' PUBLICATION p1, p2");
    let Node::CreateSubscriptionStmt(n) = stmt(&t) else {
        panic!("expected CreateSubscriptionStmt");
    };
    assert_eq!(n.subname, "sub1");
    assert_eq!(n.conninfo, "host=127.0.0.1 port=5432");
    assert_eq!(n.publication.len(), 2);
    assert!(n.options.is_empty());

    let t = roundtrip_canonical("CREATE SUBSCRIPTION sub1 CONNECTION 'host=foo' PUBLICATION p1 WITH (enabled = 'false', create_slot = 'true')");
    let Node::CreateSubscriptionStmt(n) = stmt(&t) else {
        panic!("expected CreateSubscriptionStmt");
    };
    assert_eq!(n.options.len(), 2);
}

#[test]
fn alter_subscription_nine_forms() {
    // SET definition（ALTER_SUBSCRIPTION_OPTIONS）。
    let t = roundtrip_canonical("ALTER SUBSCRIPTION sub1 SET (slot_name = 'sub')");
    let Node::AlterSubscriptionStmt(n) = stmt(&t) else {
        panic!("expected AlterSubscriptionStmt");
    };
    assert_eq!(n.kind, AlterSubscriptionType::Options);
    assert_eq!(n.options.len(), 1);

    // CONNECTION。
    let t = roundtrip_canonical("ALTER SUBSCRIPTION sub1 CONNECTION 'host=bar'");
    let Node::AlterSubscriptionStmt(n) = stmt(&t) else {
        panic!("expected AlterSubscriptionStmt");
    };
    assert_eq!(n.kind, AlterSubscriptionType::Connection);
    assert_eq!(n.conninfo.as_deref(), Some("host=bar"));

    // REFRESH PUBLICATION（带/不带 WITH）。
    let t = roundtrip_canonical("ALTER SUBSCRIPTION sub1 REFRESH PUBLICATION");
    let Node::AlterSubscriptionStmt(n) = stmt(&t) else {
        panic!("expected AlterSubscriptionStmt");
    };
    assert_eq!(n.kind, AlterSubscriptionType::Refresh);
    let t = roundtrip_canonical("ALTER SUBSCRIPTION sub1 REFRESH PUBLICATION WITH (copy_data = 'false')");
    let Node::AlterSubscriptionStmt(n) = stmt(&t) else {
        panic!("expected AlterSubscriptionStmt");
    };
    assert_eq!(n.options.len(), 1);

    // ADD/DROP/SET PUBLICATION。
    for (kw, want) in [
        ("ADD", AlterSubscriptionType::AddPublication),
        ("DROP", AlterSubscriptionType::DropPublication),
        ("SET", AlterSubscriptionType::SetPublication),
    ] {
        let src = format!("ALTER SUBSCRIPTION sub1 {kw} PUBLICATION p2, p3");
        let t = roundtrip_canonical(&src);
        let Node::AlterSubscriptionStmt(n) = stmt(&t) else {
            panic!("expected AlterSubscriptionStmt");
        };
        assert_eq!(n.kind, want);
        assert_eq!(n.publication.len(), 2);
    }

    // ENABLE / DISABLE（同节点——options = [enabled 布尔项]，上游同）。
    let t = roundtrip_canonical("ALTER SUBSCRIPTION sub1 ENABLE");
    let Node::AlterSubscriptionStmt(n) = stmt(&t) else {
        panic!("expected AlterSubscriptionStmt");
    };
    assert_eq!(n.kind, AlterSubscriptionType::Enabled);
    assert!(matches!(
        def_elem(&n.options, "enabled").arg.as_ref(),
        Node::AConst(c) if c.bool == Some(true)
    ));
    let t = roundtrip_canonical("ALTER SUBSCRIPTION sub1 DISABLE");
    let Node::AlterSubscriptionStmt(n) = stmt(&t) else {
        panic!("expected AlterSubscriptionStmt");
    };
    assert!(matches!(
        def_elem(&n.options, "enabled").arg.as_ref(),
        Node::AConst(c) if c.bool == Some(false)
    ));

    // SKIP definition。
    let t = roundtrip_canonical("ALTER SUBSCRIPTION sub1 SKIP (lsn = '0/1')");
    let Node::AlterSubscriptionStmt(n) = stmt(&t) else {
        panic!("expected AlterSubscriptionStmt");
    };
    assert_eq!(n.kind, AlterSubscriptionType::Skip);

    // DROP SUBSCRIPTION（[IF EXISTS] + behavior）。
    let t = roundtrip_canonical("DROP SUBSCRIPTION sub1");
    let Node::DropSubscriptionStmt(n) = stmt(&t) else {
        panic!("expected DropSubscriptionStmt");
    };
    assert!(!n.missing_ok);
    let t = roundtrip_canonical("DROP SUBSCRIPTION IF EXISTS sub1 CASCADE");
    let Node::DropSubscriptionStmt(n) = stmt(&t) else {
        panic!("expected DropSubscriptionStmt");
    };
    assert!(n.missing_ok);
    assert_eq!(n.behavior, dendro_parse::pg::ast::DropBehavior::Cascade);
}

// ------------------------------------------------------------ ALTER EXTENSION 族

#[test]
fn alter_extension_update() {
    let t = roundtrip_canonical("ALTER EXTENSION ext1 UPDATE");
    let Node::AlterExtensionStmt(n) = stmt(&t) else {
        panic!("expected AlterExtensionStmt");
    };
    assert!(n.options.is_empty());

    // TO NonReservedWord_or_Sconst：canonical 单引号（裸词 downcase——
    // 重解析经 Sconst 保形）。
    // TO NonReservedWord_or_Sconst：canonical 单引号（裸词经词法器
    // downcase——重解析经 Sconst 保形）。
    let t = assert_canonical(
        "ALTER EXTENSION ext1 UPDATE TO latest",
        "ALTER EXTENSION ext1 UPDATE TO 'latest'",
    );
    let Node::AlterExtensionStmt(n) = stmt(&t) else {
        panic!("expected AlterExtensionStmt");
    };
    assert_eq!(n.options.len(), 1);
    assert_eq!(option_string(def_elem(&n.options, "new_version")), "latest");
}

#[test]
fn alter_extension_contents_thirteen_forms() {
    // object_type_name name（裸名对象；13 形态中逐关键字覆盖）。
    for (src, objtype, name, add) in [
        ("ALTER EXTENSION ext1 ADD SCHEMA s1", ObjectType::Schema, "s1", true),
        ("ALTER EXTENSION ext1 DROP SCHEMA s1", ObjectType::Schema, "s1", false),
        ("ALTER EXTENSION ext1 ADD SERVER s1", ObjectType::ForeignServer, "s1", true),
        ("ALTER EXTENSION ext1 ADD FOREIGN DATA WRAPPER fdw1", ObjectType::Fdw, "fdw1", true),
        ("ALTER EXTENSION ext1 ADD LANGUAGE lang1", ObjectType::Language, "lang1", true),
        ("ALTER EXTENSION ext1 ADD PUBLICATION pub1", ObjectType::Publication, "pub1", true),
        ("ALTER EXTENSION ext1 ADD EXTENSION ext2", ObjectType::Extension, "ext2", true),
        ("ALTER EXTENSION ext1 ADD ACCESS METHOD am1", ObjectType::AccessMethod, "am1", true),
        ("ALTER EXTENSION ext1 ADD EVENT TRIGGER et1", ObjectType::EventTrigger, "et1", true),
        ("ALTER EXTENSION ext1 ADD DATABASE db1", ObjectType::Database, "db1", true),
        ("ALTER EXTENSION ext1 ADD ROLE r1", ObjectType::Role, "r1", true),
        ("ALTER EXTENSION ext1 ADD SUBSCRIPTION sub1", ObjectType::Subscription, "sub1", true),
        ("ALTER EXTENSION ext1 ADD TABLESPACE ts1", ObjectType::Tablespace, "ts1", true),
        ("ALTER EXTENSION ext1 DROP SERVER s1", ObjectType::ForeignServer, "s1", false),
    ] {
        let t = roundtrip_canonical(src);
        let Node::AlterExtensionContentsStmt(n) = stmt(&t) else {
            panic!("expected AlterExtensionContentsStmt for {src}");
        };
        assert_eq!(
            n.action,
            if add { AlterExtensionAction::Add } else { AlterExtensionAction::Drop },
            "{src}"
        );
        assert_eq!(n.objtype, objtype, "{src}");
        let Node::String(obj) = n.object.as_ref() else {
            panic!("expected bare name for {src}");
        };
        assert_eq!(obj, name, "{src}");
    }

    // object_type_any_name any_name（any_name 限定名）。
    let t = roundtrip_canonical("ALTER EXTENSION ext1 ADD TABLE s.t1");
    let Node::AlterExtensionContentsStmt(n) = stmt(&t) else {
        panic!("expected AlterExtensionContentsStmt");
    };
    assert_eq!(n.objtype, ObjectType::Table);
    let Node::List(parts) = n.object.as_ref() else {
        panic!("expected any_name list");
    };
    assert_eq!(parts.len(), 2);

    let t = roundtrip_canonical("ALTER EXTENSION ext1 DROP VIEW v1");
    let Node::AlterExtensionContentsStmt(n) = stmt(&t) else {
        panic!("expected AlterExtensionContentsStmt");
    };
    assert_eq!(n.objtype, ObjectType::View);

    // 函数族（ObjectWithArgs）。
    let t = roundtrip_canonical("ALTER EXTENSION ext1 ADD FUNCTION f1(INTEGER, TEXT)");
    let Node::AlterExtensionContentsStmt(n) = stmt(&t) else {
        panic!("expected AlterExtensionContentsStmt");
    };
    assert!(matches!(n.object.as_ref(), Node::ObjectWithArgs(_)));

    let t = roundtrip_canonical("ALTER EXTENSION ext1 ADD AGGREGATE a1(INTEGER)");
    let Node::AlterExtensionContentsStmt(n) = stmt(&t) else {
        panic!("expected AlterExtensionContentsStmt");
    };
    assert_eq!(n.objtype, ObjectType::Aggregate);

    let t = roundtrip_canonical("ALTER EXTENSION ext1 ADD PROCEDURE p1()");
    let Node::AlterExtensionContentsStmt(n) = stmt(&t) else {
        panic!("expected AlterExtensionContentsStmt");
    };
    assert_eq!(n.objtype, ObjectType::Procedure);

    let t = roundtrip_canonical("ALTER EXTENSION ext1 ADD ROUTINE r1(INTEGER)");
    let Node::AlterExtensionContentsStmt(n) = stmt(&t) else {
        panic!("expected AlterExtensionContentsStmt");
    };
    assert_eq!(n.objtype, ObjectType::Routine);

    let t = roundtrip_canonical("ALTER EXTENSION ext1 ADD OPERATOR +(INTEGER, INTEGER)");
    let Node::AlterExtensionContentsStmt(n) = stmt(&t) else {
        panic!("expected AlterExtensionContentsStmt");
    };
    assert_eq!(n.objtype, ObjectType::Operator);

    // OPERATOR CLASS / FAMILY any_name USING am（lcons 形状）。
    let t = roundtrip_canonical("ALTER EXTENSION ext1 ADD OPERATOR CLASS oc1 USING btree");
    let Node::AlterExtensionContentsStmt(n) = stmt(&t) else {
        panic!("expected AlterExtensionContentsStmt");
    };
    assert_eq!(n.objtype, ObjectType::OpClass);
    let Node::List(parts) = n.object.as_ref() else {
        panic!("expected lcons list");
    };
    assert_eq!(parts.len(), 2); // [btree, oc1]

    let t = roundtrip_canonical("ALTER EXTENSION ext1 ADD OPERATOR FAMILY of1 USING gist");
    let Node::AlterExtensionContentsStmt(n) = stmt(&t) else {
        panic!("expected AlterExtensionContentsStmt");
    };
    assert_eq!(n.objtype, ObjectType::OpFamily);

    // CAST / DOMAIN / TRANSFORM / TYPE。
    let t = roundtrip_canonical("ALTER EXTENSION ext1 ADD CAST (INTEGER AS BIGINT)");
    let Node::AlterExtensionContentsStmt(n) = stmt(&t) else {
        panic!("expected AlterExtensionContentsStmt");
    };
    assert_eq!(n.objtype, ObjectType::Cast);

    let t = roundtrip_canonical("ALTER EXTENSION ext1 ADD DOMAIN d1");
    let Node::AlterExtensionContentsStmt(n) = stmt(&t) else {
        panic!("expected AlterExtensionContentsStmt");
    };
    assert_eq!(n.objtype, ObjectType::Domain);

    let t = roundtrip_canonical("ALTER EXTENSION ext1 ADD TRANSFORM FOR INTEGER LANGUAGE sql");
    let Node::AlterExtensionContentsStmt(n) = stmt(&t) else {
        panic!("expected AlterExtensionContentsStmt");
    };
    assert_eq!(n.objtype, ObjectType::Transform);

    let t = roundtrip_canonical("ALTER EXTENSION ext1 ADD TYPE t1");
    let Node::AlterExtensionContentsStmt(n) = stmt(&t) else {
        panic!("expected AlterExtensionContentsStmt");
    };
    assert_eq!(n.objtype, ObjectType::Type);
}

// ------------------------------------------------------------ DROP OWNED / REASSIGN OWNED

#[test]
fn drop_owned_reassign_owned() {
    let t = roundtrip_canonical("DROP OWNED BY r1, r2 CASCADE");
    let Node::DropOwnedStmt(n) = stmt(&t) else {
        panic!("expected DropOwnedStmt");
    };
    assert_eq!(n.roles.len(), 2);
    assert_eq!(n.behavior, dendro_parse::pg::ast::DropBehavior::Cascade);

    let t = roundtrip_canonical("DROP OWNED BY current_role, current_user");
    let Node::DropOwnedStmt(n) = stmt(&t) else {
        panic!("expected DropOwnedStmt");
    };
    assert_eq!(n.roles.len(), 2);

    let t = roundtrip_canonical("REASSIGN OWNED BY r1, r2 TO r3");
    let Node::ReassignOwnedStmt(n) = stmt(&t) else {
        panic!("expected ReassignOwnedStmt");
    };
    assert_eq!(n.roles.len(), 2);
    assert_eq!(n.newrole.rolename.as_deref(), Some("r3"));
}

// ------------------------------------------------------------ 保留拒绝（负例 + span）

#[test]
fn kept_rejects_with_spans() {
    // 约束侧 WITH (storage parameters)——opt_definition 转直译后由约束
    // 动作守门（上游同文案，位置指向 WITH）。
    let (msg, s, e) = syntax_error("CREATE TABLE t (a INTEGER, UNIQUE (a) WITH (fillfactor = 80))");
    assert_eq!(msg, "WITH storage parameters are not supported");
    assert_eq!((s, e), (38, 60));

    let (msg, s, e) = syntax_error("CREATE TABLE t (a INTEGER PRIMARY KEY WITH (fillfactor = 80))");
    assert_eq!(msg, "WITH storage parameters are not supported");
    assert_eq!((s, e), (38, 60));

    let (msg, s, e) = syntax_error("CREATE TABLE t (a INTEGER, PRIMARY KEY (a) WITH (fillfactor = 80))");
    assert_eq!(msg, "WITH storage parameters are not supported");
    assert_eq!((s, e), (43, 65));

    // object_type_any_name 冷对象桩臂（FOREIGN TABLE/CONVERSION）经
    // alter_extension_contents helper 精确拒绝。
    let (msg, _, _) = syntax_error("ALTER EXTENSION ext1 ADD FOREIGN TABLE ft1");
    assert_eq!(msg, "ALTER EXTENSION ADD/DROP object type is not supported");

    // publication 对象列表：首对象无关键字（preprocess 镜像，上游同文案）。
    let (msg, _, _) = syntax_error("CREATE PUBLICATION pub1 FOR t1");
    assert_eq!(msg, "invalid publication object list");

    // 续接裸名转 schema 对象后带 WHERE / 列清单（上游同文案——关键字臂
    // 后的对象经续接臂携带装饰，preprocess 镜像拒绝）。
    let (msg, _, _) = syntax_error(
        "CREATE PUBLICATION pub1 FOR TABLES IN SCHEMA s1, s2 WHERE (x > 0)",
    );
    assert_eq!(msg, "WHERE clause not allowed for schema");

    let (msg, _, _) = syntax_error("CREATE PUBLICATION pub1 FOR TABLES IN SCHEMA s1, s2 (a)");
    assert_eq!(msg, "column specification not allowed for schema");

    // 既有门不变：CREATE EXTENSION / CREATE FOREIGN TABLE / DROP EXTENSION。
    let (msg, _, _) = syntax_error("CREATE EXTENSION ext1");
    assert_eq!(msg, "CREATE EXTENSION is not supported");
    let (msg, _, _) = syntax_error("CREATE FOREIGN TABLE ft (a INTEGER) SERVER s1");
    assert_eq!(msg, "CREATE FOREIGN TABLE is not supported");
    let (msg, _, _) = syntax_error("DROP EXTENSION ext1");
    assert_eq!(
        msg,
        "only DROP SCHEMA/ACCESS METHOD/EVENT TRIGGER/SERVER/FOREIGN DATA WRAPPER/PUBLICATION is supported for name-list object types"
    );

    // DROP USER MAPPING 无 behavior（语法面拒绝——SQL 标准无此选项）。
    let (_msg, _, _) = syntax_error("DROP USER MAPPING FOR u1 SERVER s1 CASCADE");
}

// ------------------------------------------------------------ 多语句混合

#[test]
fn mixed_server_side_batch() {
    let sql = "CREATE FOREIGN DATA WRAPPER fdw1; \
               CREATE SERVER s1 FOREIGN DATA WRAPPER fdw1; \
               CREATE USER MAPPING FOR u1 SERVER s1; \
               CREATE PUBLICATION pub1 FOR TABLE t1; \
               CREATE SUBSCRIPTION sub1 CONNECTION 'host=x' PUBLICATION p1; \
               DROP OWNED BY r1; \
               ALTER EXTENSION ext1 UPDATE";
    let tree = parse(sql).expect("batch should parse");
    assert_eq!(tree.stmts.len(), 7);
    let rendered = unparse(&tree);
    let again = parse(&rendered).expect("rendered batch should reparse");
    assert_eq!(again, tree);
}

// ------------------------------------------------------------ 体积断言（D-42 口径）

#[test]
fn core_yystype_and_node_sizes() {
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

// ------------------------------------------------------------ 栈探针（16 KiB 步进）

#[test]
#[ignore = "stack probe: run with PROBE_CASE=select|fdw|pub PROBE_KB=<n> -- --ignored"]
fn stack_frame_probe() {
    let kb: usize = std::env::var("PROBE_KB")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(2048);
    let case = std::env::var("PROBE_CASE").unwrap_or_else(|_| "select".into());
    let sql = match case.as_str() {
        "select" => "SELECT a + b * c FROM t1 JOIN t2 ON t1.id = t2.id WHERE t1.x IN (1, 2, 3) GROUP BY a, b ORDER BY a DESC LIMIT 10".to_string(),
        "fdw" => {
            // 8 个 generic option + HANDLER/VALIDATOR 全展开的 CREATE FDW。
            let mut opts = Vec::new();
            for i in 0..8 {
                opts.push(format!("opt_{i} 'v{i}'"));
            }
            format!(
                "CREATE FOREIGN DATA WRAPPER big HANDLER h.a VALIDATOR v OPTIONS ({})",
                opts.join(", ")
            )
        }
        "pub" => {
            // 20 个发布对象（TABLE 前缀 + 续接裸名交替）全展开的 CREATE
            // PUBLICATION。
            let mut objs = Vec::new();
            for i in 0..20 {
                if i % 4 == 0 {
                    objs.push(format!("TABLE t{}", i));
                } else {
                    objs.push(format!("t{}", i));
                }
            }
            format!("CREATE PUBLICATION big FOR {}", objs.join(", "))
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
