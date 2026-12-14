//! PP10b 第二十七片 golden：角色 / 权限 / 安全族（PA8）。
//!
//! 断言口径（与上游 PG 16 `gram.y` / `parsenodes.h` 对齐）：
//! - `CREATE ROLE|USER|GROUP`（`CreateRoleStmt{stmt_type, role, options}`，
//!   options = `OptRoleList` 的 `DefElem` 列表：`superuser`/`createrole`/
//!   `isreplication`/`createdb`/`canlogin`/`bypassrls`/`inherit`/
//!   `connectionlimit`/`validUntil`/`password`/`rolemembers`/`addroleto`/
//!   `adminmembers`/`sysid`——键名与上游 `makeDefElem` 一致）；
//! - `ALTER ROLE|USER`（`AlterRoleStmt{role, action=+1, options}`）与
//!   `ALTER ROLE|USER … [IN DATABASE db] SET|RESET …`（`AlterRoleSetStmt`，
//!   `ALTER ROLE ALL` 的 role = NULL）；
//! - `ALTER ROLE|USER|GROUP … RENAME TO`（`RenameStmt{OBJECT_ROLE}`，
//!   三形态同 AST——canonical 取 `ALTER ROLE`）；
//! - `GRANT/REVOKE`（`GrantStmt{is_grant, targtype, objtype, objects,
//!   privileges, grantees, grant_option, grantor, behavior}`；
//!   `privilege_target` 21 臂 + `AccessPriv`；`ALL [PRIVILEGES]` =
//!   privileges NIL）；
//! - `GRANT/REVOKE role TO/FROM role`（`GrantRoleStmt`；上游
//!   `granted_roles` 承载 `privilege_list` 产物——元素为 `AccessPriv`，
//!   角色名在 `priv_name`，`grantee_roles` 才是 `RoleSpec` 列表，镜像照录；
//!   `WITH opt[, …]` 的 DefElem 值布尔化：`OPTION|TRUE` = true）；
//! - `ALTER DEFAULT PRIVILEGES`（`DefACLOptionList` + `DefACLAction` →
//!   `GrantStmt{ACL_TARGET_DEFAULTS, objects = NIL}`；上游 ROUTINES 与
//!   FUNCTIONS 同映射 OBJECT_FUNCTION——canonical 取 FUNCTIONS）；
//! - `CREATE|ALTER POLICY`（`CreatePolicyStmt`/`AlterPolicyStmt`；缺省
//!   PERMISSIVE/`FOR ALL` 与显式同 AST → canonical 省略；缺省 roles =
//!   `[RoleSpec{PUBLIC, -1}]` 哨兵——显式 `TO public` 位置不同，可区分）；
//! - `DROP [IF EXISTS] POLICY … ON …`（`DropStmt{OBJECT_POLICY}`，objects =
//!   表名段 + 策略名）；
//! - `SECURITY LABEL [FOR provider] ON … IS 'label'`（`SecLabelStmt`；对象
//!   类型白名单 = 已有 ObjectType 承载的形态；FOREIGN TABLE/CONVERSION/
//!   STATISTICS/EXTENSION/PUBLICATION/SUBSCRIPTION 冷对象精确拒绝）。
//!
//! canonical 化要点：`CREATE USER`/`ALTER USER` 与 ROLE 同 AST（上游无
//! stmt_type 的 ALTER）→ ALTER 族取 `ALTER ROLE`；`WITH`（opt_with）无
//! AST 痕迹 → 省略；`ALL PRIVILEGES` → `ALL`；`GROUP grantee`/`TABLE`
//! 目标关键字等冗余拼写 → 短形；`IN GROUP` → `IN ROLE`；`FOR USER` →
//! `FOR ROLE`；`ON ROUTINES`（defacl）→ `ON FUNCTIONS`；`WITH <opt>
//! TRUE` → `<opt> OPTION`；缺省 PERMISSIVE/`FOR ALL` → 省略。
//!
//! 注意：上游 REL_16_16 无 `ALTER ROLE … OWNER TO` / `ALTER GROUP ADD|DROP
//! USER` 独立语法面（`AlterGroupStmt` 为桩经门拒绝；`AlterOwnerStmt` 全族
//! 已随第三十片转直译，但 `ALTER ROLE … OWNER TO` 本身不在其对象清单——
//! 上游即无该形态）。

use dendro_parse::pg::ast::{
    AccessPriv, CreatePolicyStmt, CreateRoleStmt, DefElem, GrantRoleStmt, GrantStmt,
    GrantTargetType, Node, ObjectType, ParseTree, RoleSpecType, RoleStmtType, SecLabelStmt,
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

fn role_option<'a>(n: &'a CreateRoleStmt, defname: &str) -> &'a DefElem {
    n.options
        .iter()
        .find_map(|o| match o {
            Node::DefElem(d) if d.defname == defname => Some(d.as_ref()),
            _ => None,
        })
        .unwrap_or_else(|| panic!("option {defname} missing in {:?}", n.options))
}

fn option_bool(d: &DefElem) -> bool {
    let Node::AConst(c) = d.arg.as_ref() else {
        panic!("expected bool arg for {}", d.defname);
    };
    c.bool.expect("bool value")
}

// ------------------------------------------------------------ CREATE ROLE

#[test]
fn create_role_user_group_forms() {
    // 最小形态：无选项。
    let t = roundtrip_canonical("CREATE ROLE app_user");
    let Node::CreateRoleStmt(c) = stmt(&t) else {
        panic!("expected CreateRoleStmt");
    };
    assert_eq!(c.stmt_type, RoleStmtType::Role);
    assert_eq!(c.role, "app_user");
    assert!(c.options.is_empty());

    // USER / GROUP 同节点，stmt_type 区分。
    let t = roundtrip_canonical("CREATE USER boss PASSWORD 'pw' LOGIN");
    let Node::CreateRoleStmt(c) = stmt(&t) else {
        panic!("expected CreateRoleStmt");
    };
    assert_eq!(c.stmt_type, RoleStmtType::User);
    assert_eq!(
        role_option(&c, "password").arg.as_ref(),
        &dendro_parse::pg::ast::make_string_const("pw", -1)
    );
    let d = role_option(&c, "canlogin");
    assert!(option_bool(d));

    let t = roundtrip_canonical("CREATE GROUP analysts");
    let Node::CreateRoleStmt(c) = stmt(&t) else {
        panic!("expected CreateRoleStmt");
    };
    assert_eq!(c.stmt_type, RoleStmtType::Group);

    // 全布尔旗标 + CONNECTION LIMIT + VALID UNTIL（选项按书写顺序）。
    let t = roundtrip_canonical(
        "CREATE ROLE r1 SUPERUSER CREATEDB CREATEROLE REPLICATION BYPASSRLS INHERIT CONNECTION LIMIT 5 VALID UNTIL '2030-01-01'",
    );
    let Node::CreateRoleStmt(c) = stmt(&t) else {
        panic!("expected CreateRoleStmt");
    };
    // 上游 makeDefElem 键名：isreplication / connectionlimit / validUntil。
    for (name, want) in [
        ("superuser", true),
        ("createdb", true),
        ("createrole", true),
        ("isreplication", true),
        ("bypassrls", true),
        ("inherit", true),
    ] {
        assert_eq!(option_bool(role_option(&c, name)), want, "{name}");
    }
    let d = role_option(&c, "connectionlimit");
    let Node::AConst(cst) = d.arg.as_ref() else {
        panic!("connectionlimit arg");
    };
    assert_eq!(cst.ival, 5);
    let d = role_option(&c, "validUntil");
    let Node::AConst(cst) = d.arg.as_ref() else {
        panic!("validUntil arg");
    };
    assert_eq!(cst.sval.as_deref(), Some("2030-01-01"));
    // 否定旗标走 IDENT 分发臂（nosuperuser 等非关键字）。
    let t = roundtrip_canonical(
        "CREATE ROLE r2 NOSUPERUSER NOCREATEDB NOCREATEROLE NOREPLICATION NOBYPASSRLS NOINHERIT NOLOGIN",
    );
    let Node::CreateRoleStmt(c) = stmt(&t) else {
        panic!("expected CreateRoleStmt");
    };
    for name in [
        "superuser",
        "createdb",
        "createrole",
        "isreplication",
        "bypassrls",
        "inherit",
        "canlogin",
    ] {
        assert!(!option_bool(role_option(&c, name)), "{name}");
    }

    // SYSID（仅 CREATE 族支持）。
    roundtrip_canonical("CREATE ROLE old_style SYSID 42");

    // 成员关系：ADMIN / ROLE / IN ROLE（IN GROUP 同 AST → canonical IN ROLE）。
    let t = roundtrip_canonical("CREATE ROLE r3 ADMIN r1, r2 ROLE r4 IN ROLE r5, r6");
    let Node::CreateRoleStmt(c) = stmt(&t) else {
        panic!("expected CreateRoleStmt");
    };
    let Node::List(admins) = role_option(&c, "adminmembers").arg.as_ref() else {
        panic!("adminmembers arg");
    };
    assert_eq!(admins.len(), 2);
    let Node::List(members) = role_option(&c, "rolemembers").arg.as_ref() else {
        panic!("rolemembers arg");
    };
    assert_eq!(members.len(), 1);
    let Node::List(addto) = role_option(&c, "addroleto").arg.as_ref() else {
        panic!("addroleto arg");
    };
    assert_eq!(addto.len(), 2);
    assert_canonical("CREATE ROLE r3 ADMIN r1, r2 USER r4 IN GROUP r5, r6", "CREATE ROLE r3 ADMIN r1, r2 ROLE r4 IN ROLE r5, r6");
}

// ------------------------------------------------------------ ALTER ROLE

#[test]
fn alter_role_forms() {
    // 选项形态（ALTER ROLE 与 ALTER USER 同 AST → canonical 取 ALTER ROLE；
    // rolemembers 按 ALTER 族书写形式还原 USER）。
    let t = roundtrip_canonical("ALTER ROLE r1 PASSWORD NULL LOGIN CONNECTION LIMIT 3");
    let Node::AlterRoleStmt(a) = stmt(&t) else {
        panic!("expected AlterRoleStmt");
    };
    assert_eq!(a.action, 1);
    assert_eq!(a.role.rolename.as_deref(), Some("r1"));
    let Node::Empty = role_option_ref(&a.options, "password").arg.as_ref() else {
        panic!("PASSWORD NULL arg should be Empty (上游 NULL)");
    };
    assert!(matches!(
        a.options.iter().find(|o| matches!(o, Node::DefElem(d) if d.defname == "canlogin")),
        Some(_)
    ));
    assert_canonical("ALTER USER boss NOLOGIN", "ALTER ROLE boss NOLOGIN");

    // SET 形态：ALTER ROLE SET（复用 VariableSetStmt）。
    let t = roundtrip_canonical("ALTER ROLE boss SET search_path TO 'public'");
    let Node::AlterRoleSetStmt(a) = stmt(&t) else {
        panic!("expected AlterRoleSetStmt");
    };
    assert!(a.database.is_none());
    assert!(a.role.is_some());
    assert!(matches!(a.setstmt.as_ref(), Node::VariableSetStmt(_)));

    // ALL + IN DATABASE + RESET。
    let t = roundtrip_canonical("ALTER ROLE ALL IN DATABASE mydb RESET ALL");
    let Node::AlterRoleSetStmt(a) = stmt(&t) else {
        panic!("expected AlterRoleSetStmt");
    };
    assert!(a.role.is_none(), "ALTER ROLE ALL → role = NULL");
    assert_eq!(a.database.as_deref(), Some("mydb"));
    roundtrip_canonical("ALTER ROLE r1 IN DATABASE mydb SET work_mem TO '4MB'");

    // RENAME TO（ROLE/USER/GROUP 三形态同 RenameStmt{OBJECT_ROLE}）。
    let t = roundtrip_canonical("ALTER ROLE old_role RENAME TO new_role");
    let Node::RenameStmt(r) = stmt(&t) else {
        panic!("expected RenameStmt");
    };
    assert_eq!(r.rename_type, ObjectType::Role);
    assert_eq!(r.subname.as_deref(), Some("old_role"));
    assert_eq!(r.newname, "new_role");
    assert_canonical("ALTER USER old_role RENAME TO new_role", "ALTER ROLE old_role RENAME TO new_role");
    assert_canonical("ALTER GROUP old_role RENAME TO new_role", "ALTER ROLE old_role RENAME TO new_role");
}

fn role_option_ref<'a>(options: &'a [Node], defname: &str) -> &'a DefElem {
    options
        .iter()
        .find_map(|o| match o {
            Node::DefElem(d) if d.defname == defname => Some(d.as_ref()),
            _ => None,
        })
        .unwrap_or_else(|| panic!("option {defname} missing in {options:?}"))
}

// ------------------------------------------------------------ GRANT / REVOKE

#[test]
fn grant_object_forms() {
    // 裸 qualified_name_list = OBJECT_TABLE（TABLE 关键字同 objtype → 短形）。
    let t = roundtrip_canonical("GRANT SELECT ON t1, s.t2 TO r1, public");
    let Node::GrantStmt(g) = stmt(&t) else {
        panic!("expected GrantStmt");
    };
    assert!(g.is_grant);
    assert_eq!(g.targtype, GrantTargetType::Object);
    assert_eq!(g.objtype, ObjectType::Table);
    assert_eq!(g.objects.len(), 2);
    let [Node::AccessPriv(p)] = g.privileges.as_slice() else {
        panic!("privileges shape");
    };
    assert_eq!(p.priv_name.as_deref(), Some("select"));
    assert!(p.cols.is_empty());
    assert_eq!(g.grantees.len(), 2);
    assert!(!g.grant_option);
    assert!(matches!(g.grantor.as_ref(), Node::Empty));
    assert_canonical("GRANT SELECT ON TABLE t1 TO GROUP r1", "GRANT SELECT ON t1 TO r1");
    assert_canonical("GRANT ALL PRIVILEGES ON t1 TO r1", "GRANT ALL ON t1 TO r1");

    // 列级权限 + WITH GRANT OPTION。
    roundtrip_canonical("GRANT SELECT, UPDATE (a, b) ON t1, t2 TO r1, r2 WITH GRANT OPTION");

    // 各对象类型形态。
    for sql in [
        "GRANT USAGE ON SEQUENCE s1 TO r1",
        "GRANT ALL ON SCHEMA s1, s2 TO public",
        "GRANT USAGE ON DOMAIN d1 TO r1",
        "GRANT USAGE ON TYPE t1 TO r1",
        "GRANT USAGE ON FOREIGN DATA WRAPPER fdw1 TO r1",
        "GRANT USAGE ON FOREIGN SERVER srv1 TO r1",
        "GRANT USAGE ON LANGUAGE plpgsql TO r1",
        "GRANT ALL ON LARGE OBJECT 42, 43 TO r1",
        "GRANT READ ON TABLESPACE ts1 TO r1",
        "GRANT READ ON PARAMETER pg_catalog.a.b TO r1",
        "GRANT USAGE ON DATABASE db1 TO r1",
    ] {
        roundtrip_canonical(sql);
    }

    // 函数形态（ObjectWithArgs）。
    let t = roundtrip_canonical("GRANT EXECUTE ON FUNCTION f(INTEGER), s.g(TEXT) TO r1");
    let Node::GrantStmt(g) = stmt(&t) else {
        panic!("expected GrantStmt");
    };
    assert_eq!(g.objtype, ObjectType::Function);
    assert_eq!(g.objects.len(), 2);
    roundtrip_canonical("GRANT EXECUTE ON PROCEDURE p(INTEGER) TO r1");
    roundtrip_canonical("GRANT USAGE ON ROUTINE r(INTEGER) TO r1");
    // ALTER SYSTEM 权限（上游特名 "alter system"）。
    roundtrip_canonical("GRANT ALTER SYSTEM ON DATABASE db1 TO r1");

    // ALL IN SCHEMA（targtype = ACL_TARGET_ALL_IN_SCHEMA）。
    let t = roundtrip_canonical("GRANT SELECT ON ALL TABLES IN SCHEMA s1, s2 TO r1");
    let Node::GrantStmt(g) = stmt(&t) else {
        panic!("expected GrantStmt");
    };
    assert_eq!(g.targtype, GrantTargetType::AllInSchema);
    assert_eq!(g.objtype, ObjectType::Table);
    assert_eq!(g.objects.len(), 2);
    for sql in [
        "GRANT USAGE ON ALL SEQUENCES IN SCHEMA s1 TO r1",
        "GRANT EXECUTE ON ALL FUNCTIONS IN SCHEMA s1 TO public",
        "GRANT EXECUTE ON ALL PROCEDURES IN SCHEMA s1 TO public",
        "GRANT EXECUTE ON ALL ROUTINES IN SCHEMA s1 TO public",
    ] {
        roundtrip_canonical(sql);
    }

    // REVOKE 全形态（GRANT OPTION FOR / GRANTED BY / CASCADE）。
    roundtrip_canonical("REVOKE SELECT ON t1 FROM r1, public CASCADE");
    roundtrip_canonical("REVOKE GRANT OPTION FOR SELECT ON t1 FROM r1 GRANTED BY admin");
    roundtrip_canonical("REVOKE ALL ON SCHEMA s1 FROM r1");
    roundtrip_canonical("REVOKE SELECT ON ALL TABLES IN SCHEMA s1 FROM r1");
}

#[test]
fn grant_role_membership_forms() {
    let t = roundtrip_canonical("GRANT r1, r2 TO r3 GRANTED BY admin");
    let Node::GrantRoleStmt(g) = stmt(&t) else {
        panic!("expected GrantRoleStmt");
    };
    assert!(g.is_grant);
    assert!(g.opt.is_empty());
    // 上游 granted_roles 承载 privilege_list 产物（AccessPriv，角色名在
    // priv_name）——镜像照录。
    let [Node::AccessPriv(p1), Node::AccessPriv(p2)] = g.granted_roles.as_slice() else {
        panic!("granted_roles should be AccessPriv list");
    };
    assert_eq!(p1.priv_name.as_deref(), Some("r1"));
    assert_eq!(p2.priv_name.as_deref(), Some("r2"));
    assert_eq!(g.grantee_roles.len(), 1);
    let Node::RoleSpec(grantor) = g.grantor.as_ref() else {
        panic!("grantor");
    };
    assert_eq!(grantor.rolename.as_deref(), Some("admin"));

    // WITH opt 族（OPTION / TRUE 同 AST → canonical OPTION；FALSE 保留）。
    roundtrip_canonical("GRANT r1 TO r2 WITH admin OPTION, inherit OPTION, set FALSE");
    assert_canonical(
        "GRANT r1 TO r2 WITH ADMIN TRUE",
        "GRANT r1 TO r2 WITH admin OPTION",
    );

    // REVOKE 角色两形态。
    roundtrip_canonical("REVOKE r1 FROM r2 CASCADE");
    let t = roundtrip_canonical("REVOKE admin OPTION FOR r1 FROM r2 GRANTED BY admin");
    let Node::GrantRoleStmt(g) = stmt(&t) else {
        panic!("expected GrantRoleStmt");
    };
    assert!(!g.is_grant);
    let [Node::DefElem(d)] = g.opt.as_slice() else {
        panic!("opt shape");
    };
    assert_eq!(d.defname, "admin");
    assert!(!option_bool(d));
}

// ------------------------------------------------------------ ALTER DEFAULT PRIVILEGES

#[test]
fn alter_default_privileges_forms() {
    let t = roundtrip_canonical(
        "ALTER DEFAULT PRIVILEGES IN SCHEMA s1, s2 FOR ROLE r1 GRANT SELECT ON TABLES TO r2",
    );
    let Node::AlterDefaultPrivilegesStmt(a) = stmt(&t) else {
        panic!("expected AlterDefaultPrivilegesStmt");
    };
    assert_eq!(a.options.len(), 2);
    let Node::DefElem(d) = &a.options[0] else {
        panic!("options[0]");
    };
    assert_eq!(d.defname, "schemas");
    let Node::DefElem(d) = &a.options[1] else {
        panic!("options[1]");
    };
    assert_eq!(d.defname, "roles");
    let Node::GrantStmt(g) = a.action.as_ref() else {
        panic!("action should be GrantStmt");
    };
    assert_eq!(g.targtype, GrantTargetType::Defaults);
    assert_eq!(g.objtype, ObjectType::Table);
    assert!(g.objects.is_empty());

    // FOR USER 同 AST → FOR ROLE；ON ROUTINES 同 OBJECT_FUNCTION → FUNCTIONS。
    assert_canonical(
        "ALTER DEFAULT PRIVILEGES FOR USER r1 GRANT ALL ON ROUTINES TO r2",
        "ALTER DEFAULT PRIVILEGES FOR ROLE r1 GRANT ALL ON FUNCTIONS TO r2",
    );
    for sql in [
        "ALTER DEFAULT PRIVILEGES GRANT ALL ON SEQUENCES TO r1",
        "ALTER DEFAULT PRIVILEGES REVOKE ALL ON TYPES FROM public CASCADE",
        "ALTER DEFAULT PRIVILEGES IN SCHEMA s1 REVOKE CREATE ON SCHEMAS FROM public",
        "ALTER DEFAULT PRIVILEGES FOR ROLE r1 GRANT ALL ON FUNCTIONS TO r2 WITH GRANT OPTION",
    ] {
        roundtrip_canonical(sql);
    }
}

// ------------------------------------------------------------ POLICY / RLS

#[test]
fn policy_forms() {
    let t = roundtrip_canonical("CREATE POLICY p1 ON my_table USING (TRUE)");
    let Node::CreatePolicyStmt(c) = stmt(&t) else {
        panic!("expected CreatePolicyStmt");
    };
    assert_eq!(c.policy_name, "p1");
    assert_eq!(c.table.relname, "my_table");
    assert!(c.permissive, "缺省 = PERMISSIVE");
    assert_eq!(c.cmd_name, "all");
    // 缺省 roles = [RoleSpec{PUBLIC, -1}] 哨兵。
    assert_eq!(c.roles.len(), 1);
    let Node::RoleSpec(pub_spec) = &c.roles[0] else {
        panic!("roles[0]");
    };
    assert_eq!(pub_spec.roletype, RoleSpecType::Public);
    assert_eq!(pub_spec.location, -1);
    assert!(!c.qual.is_empty());
    assert!(c.with_check.is_empty());

    // 全形态（AS RESTRICTIVE / FOR cmd / TO roles / USING / WITH CHECK）。
    roundtrip_canonical(
        "CREATE POLICY p2 ON s.t AS RESTRICTIVE FOR UPDATE TO r1, r2 USING (x > 0) WITH CHECK (x < 9)",
    );
    for sql in [
        "CREATE POLICY p3 ON t FOR SELECT TO public USING (TRUE)",
        "CREATE POLICY p4 ON t FOR INSERT WITH CHECK (a > 0)",
        "CREATE POLICY p5 ON t FOR DELETE TO r1 USING (b)",
        // 显式 AS PERMISSIVE / FOR ALL 与缺省同 AST → canonical 省略。
    ] {
        roundtrip_canonical(sql);
    }
    assert_canonical(
        "CREATE POLICY p6 ON t AS PERMISSIVE FOR ALL USING (TRUE)",
        "CREATE POLICY p6 ON t USING (TRUE)",
    );
    // 显式 TO public 带位置 → 保留渲染。
    roundtrip_canonical("CREATE POLICY p7 ON t TO public USING (TRUE)");

    let t = roundtrip_canonical("ALTER POLICY p1 ON my_table TO r1 USING (FALSE) WITH CHECK (FALSE)");
    let Node::AlterPolicyStmt(a) = stmt(&t) else {
        panic!("expected AlterPolicyStmt");
    };
    assert_eq!(a.roles.len(), 1);
    roundtrip_canonical("ALTER POLICY p1 ON my_table USING (TRUE)");
    roundtrip_canonical("ALTER POLICY p1 ON my_table TO r1, r2");

    // DROP POLICY（DropStmt{OBJECT_POLICY}，objects = 表名段 + 策略名）。
    let t = roundtrip_canonical("DROP POLICY p1 ON my_table");
    let Node::DropStmt(d) = stmt(&t) else {
        panic!("expected DropStmt");
    };
    assert_eq!(d.remove_type, ObjectType::Policy);
    assert_eq!(d.objects.len(), 1);
    roundtrip_canonical("DROP POLICY IF EXISTS p2 ON s.t CASCADE");
}

// ------------------------------------------------------------ SECURITY LABEL

#[test]
fn security_label_forms() {
    let t = roundtrip_canonical("SECURITY LABEL ON TABLE t1 IS 'classified'");
    let Node::SecLabelStmt(s) = stmt(&t) else {
        panic!("expected SecLabelStmt");
    };
    assert_eq!(s.provider, None);
    assert_eq!(s.objtype, ObjectType::Table);
    assert_eq!(s.label.as_deref(), Some("classified"));

    roundtrip_canonical("SECURITY LABEL FOR selinux ON COLUMN t.c IS 'secret'");
    for sql in [
        "SECURITY LABEL ON TABLE s.t IS 'x'",
        "SECURITY LABEL ON SEQUENCE seq1 IS 'x'",
        "SECURITY LABEL ON VIEW v1 IS 'x'",
        "SECURITY LABEL ON MATERIALIZED VIEW mv1 IS 'x'",
        "SECURITY LABEL ON INDEX i1 IS 'x'",
        "SECURITY LABEL ON COLLATION coll1 IS 'x'",
        "SECURITY LABEL ON TEXT SEARCH PARSER tsp1 IS 'x'",
        "SECURITY LABEL ON TEXT SEARCH DICTIONARY tsd1 IS 'x'",
        "SECURITY LABEL ON TEXT SEARCH TEMPLATE tst1 IS 'x'",
        "SECURITY LABEL ON TEXT SEARCH CONFIGURATION tsc1 IS 'x'",
        "SECURITY LABEL ON COLUMN s.t.c IS 'x'",
        "SECURITY LABEL ON TYPE mytype IS 'x'",
        "SECURITY LABEL ON DOMAIN mydomain IS 'x'",
        "SECURITY LABEL ON AGGREGATE agg1(*) IS 'x'",
        "SECURITY LABEL ON FUNCTION f(INTEGER) IS 'x'",
        "SECURITY LABEL ON PROCEDURE p(INTEGER) IS 'x'",
        "SECURITY LABEL ON ROUTINE r(INTEGER) IS 'x'",
        "SECURITY LABEL ON LARGE OBJECT 42 IS 'x'",
        "SECURITY LABEL ON SCHEMA sch1 IS 'x'",
        "SECURITY LABEL ON DATABASE db1 IS 'x'",
        "SECURITY LABEL ON ROLE r1 IS 'x'",
        "SECURITY LABEL ON TABLESPACE ts1 IS 'x'",
        "SECURITY LABEL ON LANGUAGE plpgsql IS 'x'",
        "SECURITY LABEL ON SERVER srv1 IS 'x'",
        "SECURITY LABEL ON FOREIGN DATA WRAPPER fdw1 IS 'x'",
        "SECURITY LABEL ON EVENT TRIGGER et1 IS 'x'",
        "SECURITY LABEL ON ACCESS METHOD am1 IS 'x'",
    ] {
        roundtrip_canonical(sql);
    }
    // IS NULL（label = NULL，上游 NULL 指针语义）。
    roundtrip_canonical("SECURITY LABEL ON TABLE t IS NULL");
    // provider 可为字符串字面量（简单标识符形态 → canonical 裸写）。
    assert_canonical(
        "SECURITY LABEL FOR 'sepgsql' ON TABLE t IS 'x'",
        "SECURITY LABEL FOR sepgsql ON TABLE t IS 'x'",
    );
}

// ------------------------------------------------------------ 负例与保留拒绝面（带 span）

#[test]
fn negatives_and_kept_rejects_with_spans() {
    // 1. 保留角色名（RoleId 上游同文案；span = RoleSpec 名字 token）。
    let (msg, s, e) = syntax_error("CREATE ROLE public");
    assert_eq!(msg, "role name \"public\" is reserved");
    assert_eq!((s, e), (12, 18));
    let (msg, _, _) = syntax_error("CREATE ROLE none");
    assert_eq!(msg, "role name \"none\" is reserved");
    // CURRENT_USER/SESSION_USER/CURRENT_ROLE 作为角色名：上游同文案。
    let (msg, _, _) = syntax_error("CREATE ROLE current_user");
    assert_eq!(msg, "CURRENT_USER cannot be used as a role name here");
    let (msg, _, _) = syntax_error("CREATE ROLE session_user");
    assert_eq!(msg, "SESSION_USER cannot be used as a role name here");
    let (msg, _, _) = syntax_error("CREATE ROLE current_role");
    assert_eq!(msg, "CURRENT_ROLE cannot be used as a role name here");

    // 2. 未知角色选项（IDENT 分发臂，上游同文案，span = 选项名）。
    let (msg, s, e) = syntax_error("CREATE ROLE x WHATEVER");
    assert_eq!(msg, "unrecognized role option \"whatever\"");
    assert_eq!((s, e), (14, 22));

    // 3. UNENCRYPTED PASSWORD（上游 ereport FEATURE_NOT_SUPPORTED 同文案）。
    let (msg, s, e) = syntax_error("CREATE ROLE x UNENCRYPTED PASSWORD 'pw'");
    assert_eq!(msg, "UNENCRYPTED PASSWORD is no longer supported");
    assert_eq!((s, e), (14, 25));

    // 4. 未识别行安全选项（上游同文案）。
    let (msg, s, e) = syntax_error("CREATE POLICY p ON t AS SIDEWAYS");
    assert_eq!(msg, "unrecognized row security option \"sideways\"");
    assert_eq!((s, e), (24, 32));

    // 5. SECURITY LABEL 冷对象（无 ObjectType 承载 → 动作臂精确拒绝；
    //    span = 对象类型关键字）。
    let (msg, s, e) = syntax_error("SECURITY LABEL ON EXTENSION ext1 IS 'x'");
    assert_eq!(msg, "SECURITY LABEL is not supported for this object type");
    assert_eq!((s, e), (18, 27));
    let (msg, _, _) = syntax_error("SECURITY LABEL ON FOREIGN TABLE ft IS 'x'");
    assert_eq!(msg, "SECURITY LABEL is not supported for this object type");
    let (msg, _, _) = syntax_error("SECURITY LABEL ON SUBSCRIPTION sub IS 'x'");
    assert_eq!(msg, "SECURITY LABEL is not supported for this object type");
    let (msg, _, _) = syntax_error("SECURITY LABEL ON CONVERSION conv1 IS 'x'");
    assert_eq!(msg, "SECURITY LABEL is not supported for this object type");

    // 6. DROP RULE：on_any_name 门（TRIGGER/POLICY 放行，RULE 拒绝；
    //    文案随第二十七片更新）。
    let (msg, s, e) = syntax_error("DROP RULE r1 ON my_table");
    assert_eq!(
        msg,
        "only DROP TRIGGER/POLICY is supported for table-attached object types"
    );
    assert_eq!((s, e), (5, 9));

    // 7. 上游无 ALTER ROLE … OWNER TO（ALTER ROLE 只有选项 / SET 两形态）。
    let (msg, _, _) = syntax_error("ALTER ROLE r1 OWNER TO r2");
    assert!(msg.starts_with("syntax error"), "{msg}");

    // 8. stmt: 门保留拒绝（span = 全语句）。
    let (msg, s, e) = syntax_error("DROP ROLE r1");
    assert_eq!(msg, "DROP ROLE/USER/GROUP is not supported");
    assert_eq!((s, e), (0, 12));
    let (msg, _, _) = syntax_error("ALTER GROUP g1 ADD USER r1");
    assert_eq!(msg, "ALTER GROUP is not supported");
    // RenameStmt 门已随第三十片全对象族转直译退役——EVENT TRIGGER RENAME
    // 现为已支持面；此处改为 RENAME TO 尾随 CASCADE（上游该臂无
    // opt_drop_behavior）仍为语法错误。
    let (msg, _, _) = syntax_error("ALTER TABLE t1 RENAME TO t2 CASCADE");
    assert!(msg.starts_with("syntax error"), "{msg}");
    let (msg, _, _) = syntax_error("COMMENT ON ROLE r1 IS 'x'");
    assert_eq!(msg, "COMMENT ON is not supported");
}

// ------------------------------------------------------------ 混合与体积

#[test]
fn multi_statement_mix() {
    let sql = "CREATE ROLE r1 LOGIN; CREATE USER u1 PASSWORD 'pw'; CREATE GROUP g1; ALTER ROLE r1 NOLOGIN; ALTER ROLE u1 SET search_path TO 'public'; ALTER ROLE ALL IN DATABASE db1 RESET ALL; ALTER ROLE r1 RENAME TO r1b; GRANT SELECT ON t TO r1b WITH GRANT OPTION; GRANT r1b TO u1 WITH admin OPTION GRANTED BY admin; REVOKE GRANT OPTION FOR SELECT ON t FROM u1 CASCADE; ALTER DEFAULT PRIVILEGES IN SCHEMA s1 GRANT ALL ON TABLES TO public; CREATE POLICY p1 ON t USING (TRUE); ALTER POLICY p1 ON t TO public; DROP POLICY p1 ON t; SECURITY LABEL ON TABLE t IS 'x'; SECURITY LABEL ON ROLE r1b IS NULL";
    let tree = roundtrip_canonical(sql);
    assert_eq!(tree.stmts.len(), 16);
}

#[test]
fn access_priv_and_defelem_sizes_stable() {
    // 新增节点全部 Box 承载，`Node` 体积不变（D-42/D-41 口径）。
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
#[ignore = "stack probe: run with PROBE_CASE=select|grant|policy PROBE_KB=<n> -- --ignored"]
fn stack_frame_probe() {
    let kb: usize = std::env::var("PROBE_KB")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(2048);
    let case = std::env::var("PROBE_CASE").unwrap_or_else(|_| "select".into());
    let sql = match case.as_str() {
        "select" => "SELECT a + b * c FROM t1 JOIN t2 ON t1.id = t2.id WHERE t1.x IN (1, 2, 3) GROUP BY a, b ORDER BY a DESC LIMIT 10".to_string(),
        "grant" => {
            // 20 表 × 5 权限的 GRANT：privilege_list / grantee_list /
            // qualified_name_list 三列表全展开。
            let mut privs = Vec::new();
            for i in 0..5 {
                privs.push(if i == 0 {
                    "SELECT".to_string()
                } else {
                    format!("priv_{i}")
                });
            }
            let mut tables = Vec::new();
            for i in 0..20 {
                tables.push(format!("t{i}"));
            }
            let mut roles = Vec::new();
            for i in 0..12 {
                roles.push(format!("role_{i}"));
            }
            format!(
                "GRANT {} ON {} TO {} WITH GRANT OPTION GRANTED BY grantor_role",
                privs.join(", "),
                tables.join(", "),
                roles.join(", ")
            )
        }
        "policy" => {
            let mut roles = Vec::new();
            for i in 0..12 {
                roles.push(format!("role_{i}"));
            }
            format!(
                "CREATE POLICY big_policy ON my_table AS RESTRICTIVE FOR UPDATE TO {} USING (a > 0 AND b < 9) WITH CHECK (c <> 0)",
                roles.join(", ")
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
