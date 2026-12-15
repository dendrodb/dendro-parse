//! PP10b 第三十片 golden：ALTER RENAME / SET SCHEMA / OWNER 全对象族（PA8）。
//!
//! 断言口径（与上游 PG 16 `gram.y` / `parsenodes.h` 对齐）：
//! - `ALTER … RENAME TO`（`RenameStmt{renameType, relationType, relation,
//!   object, subname, newname, behavior, missing_ok}`）全对象形态——本片
//!   37 桩臂全译（AGGREGATE/COLLATION/CONVERSION/DATABASE/DOMAIN/
//!   DOMCONSTRAINT/FDW/FUNCTION/LANGUAGE/OPCLASS/OPFAMILY/POLICY ×2/
//!   PROCEDURE/PUBLICATION/ROUTINE/SCHEMA/SERVER/SUBSCRIPTION/FOREIGN
//!   TABLE ×2/VIEW|MATVIEW|FOREIGN TABLE 的 COLUMN ×6/RULE/EVENT TRIGGER/
//!   TABLESPACE/STATISTICS/TEXT SEARCH ×4/TYPE/ATTRIBUTE + 片 21/26/27
//!   既有 TABLE/VIEW/INDEX/SEQUENCE/MATVIEW/TRIGGER/ROLE 面）；
//! - `ALTER … SET SCHEMA`（`AlterObjectSchemaStmt{objectType, relation,
//!   object, newschema, missing_ok}`）27 臂全译；
//! - `ALTER … OWNER TO`（`AlterOwnerStmt{objectType, relation, object,
//!   newowner: RoleSpec}`）24 臂全译（含 SERVER/FOREIGN DATA WRAPPER）。
//!
//! 字段分工镜像上游：关系对象走 `relation`，宿主对象（TRIGGER/POLICY/
//! RULE）走 `relation`+`subname`，非关系对象走 `object`（makeString 单名 /
//! any_name 列表 / lcons（am 名前插）/ ObjectWithArgs 签名 / NumericOnly
//! 大对象号），DATABASE/SCHEMA/TABLESPACE/ROLE 走 `subname`。
//!
//! canonical 化要点：`ALTER USER|GROUP … RENAME` 与 ROLE 同 AST → 取
//! `ALTER ROLE`（片 27 口径）；`RENAME COLUMN` 与省略 COLUMN 同 AST →
//! canonical 保留 COLUMN 关键字（与片 21 ALTER TABLE 口径一致）；
//! `RESTRICT` 缺省语义 → 省略（仅 `CASCADE` 显式渲染）。
//!
//! 保留拒绝面（上游即无语法或他族冷对象）：
//! - 上游无 `ALTER OPERATOR (l,r) RENAME TO` / `ALTER ROLE … OWNER TO` /
//!   `ALTER TRIGGER … OWNER TO`（语法错误）；
//! - RENAME TO 臂不带 `opt_drop_behavior`（尾随 CASCADE 语法错误）；
//! - `ALTER INDEX … SET SCHEMA`（上游 AlterObjectSchemaStmt 无 INDEX 臂）；
//! - `ALTER TABLE|SEQUENCE … OWNER TO` 走 `alter_table_cmds`
//!   （`AlterTableCmd`，他族，仍经 "ALTER TABLE subcommand" 门拒绝）；
//! - `ALTER FUNCTION|PROCEDURE|ROUTINE … DEPENDS ON EXTENSION`（片 26 仅
//!   TRIGGER 形态，门保留）；`ALTER TYPE … SET (…)`（AlterTypeStmt 门保留）；
//! - `DROP CONVERSION`（object_type_any_name CONVERSION 桩臂，DropStmt 门
//!   保留精确拒绝）。

use dendro_parse::pg::ast::{
    AlterObjectSchemaStmt, AlterOwnerStmt, Node, ObjectType, ParseTree, RenameStmt, RoleSpecType,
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

fn rename_of(tree: &ParseTree) -> &RenameStmt {
    let Node::RenameStmt(r) = stmt(tree) else {
        panic!("expected RenameStmt, got {:?}", stmt(tree));
    };
    r
}

fn schema_of(tree: &ParseTree) -> &AlterObjectSchemaStmt {
    let Node::AlterObjectSchemaStmt(r) = stmt(tree) else {
        panic!("expected AlterObjectSchemaStmt, got {:?}", stmt(tree));
    };
    r
}

fn owner_of(tree: &ParseTree) -> &AlterOwnerStmt {
    let Node::AlterOwnerStmt(r) = stmt(tree) else {
        panic!("expected AlterOwnerStmt, got {:?}", stmt(tree));
    };
    r
}

// ------------------------------------------------------------ RENAME 全对象

#[test]
fn rename_signature_forms() {
    // 签名形态（ObjectWithArgs 承载，object 字段）。
    let t = roundtrip_canonical("ALTER AGGREGATE agg1(*) RENAME TO agg2");
    let r = rename_of(&t);
    assert_eq!(r.rename_type, ObjectType::Aggregate);
    assert!(matches!(r.object.as_ref(), Node::ObjectWithArgs(_)));
    assert!(r.relation.relname.is_empty(), "non-relation form: relation stays default");
    assert_eq!(r.subname, None);
    assert_eq!(r.newname, "agg2");
    assert_eq!(r.missing_ok, false);

    roundtrip_canonical("ALTER FUNCTION f(INTEGER) RENAME TO g");
    roundtrip_canonical("ALTER FUNCTION s.f(TEXT, INTEGER) RENAME TO g");
    roundtrip_canonical("ALTER PROCEDURE p(INTEGER) RENAME TO q");
    roundtrip_canonical("ALTER ROUTINE r(INTEGER, TEXT) RENAME TO s");

    // 上游无 `ALTER OPERATOR (l,r) RENAME TO` 语法面（保留语法错误）。
    let (msg, _, _) = syntax_error("ALTER OPERATOR +(INTEGER, INTEGER) RENAME TO q");
    assert!(msg.starts_with("syntax error"), "{msg}");
}

#[test]
fn rename_any_name_and_string_forms() {
    // any_name 承载（限定名列表）。
    for (sql, ty) in [
        ("ALTER COLLATION coll1 RENAME TO coll2", ObjectType::Collation),
        ("ALTER CONVERSION conv1 RENAME TO conv2", ObjectType::Conversion),
        ("ALTER DOMAIN d1 RENAME TO d2", ObjectType::Domain),
        ("ALTER STATISTICS st1 RENAME TO st2", ObjectType::StatisticExt),
        ("ALTER TEXT SEARCH PARSER tsp1 RENAME TO tsp2", ObjectType::TsParser),
        (
            "ALTER TEXT SEARCH DICTIONARY tsd1 RENAME TO tsd2",
            ObjectType::TsDictionary,
        ),
        (
            "ALTER TEXT SEARCH TEMPLATE tst1 RENAME TO tst2",
            ObjectType::TsTemplate,
        ),
        (
            "ALTER TEXT SEARCH CONFIGURATION tsc1 RENAME TO tsc2",
            ObjectType::TsConfiguration,
        ),
        ("ALTER TYPE ty1 RENAME TO ty2", ObjectType::Type),
    ] {
        let t = roundtrip_canonical(sql);
        let r = rename_of(&t);
        assert_eq!(r.rename_type, ty, "{sql}");
        let Node::List(names) = r.object.as_ref() else {
            panic!("expected List object for {sql}");
        };
        assert!(matches!(names[0], Node::String(_)), "{sql}");
    }
    // 限定名形态：object = [schema, name]。
    let t = roundtrip_canonical("ALTER DOMAIN s.d1 RENAME TO d2");
    let r = rename_of(&t);
    let Node::List(names) = r.object.as_ref() else {
        panic!("expected List object");
    };
    assert_eq!(names.len(), 2);

    // 单名字符串承载（上游 makeString）。
    for (sql, ty) in [
        (
            "ALTER FOREIGN DATA WRAPPER fdw1 RENAME TO fdw2",
            ObjectType::Fdw,
        ),
        ("ALTER LANGUAGE plpgsql RENAME TO plpgsql2", ObjectType::Language),
        (
            "ALTER PUBLICATION pub1 RENAME TO pub2",
            ObjectType::Publication,
        ),
        ("ALTER SERVER srv1 RENAME TO srv2", ObjectType::ForeignServer),
        (
            "ALTER SUBSCRIPTION sub1 RENAME TO sub2",
            ObjectType::Subscription,
        ),
        (
            "ALTER EVENT TRIGGER et1 RENAME TO et2",
            ObjectType::EventTrigger,
        ),
    ] {
        let t = roundtrip_canonical(sql);
        let r = rename_of(&t);
        assert_eq!(r.rename_type, ty, "{sql}");
        let Node::String(name) = r.object.as_ref() else {
            panic!("expected String object for {sql}");
        };
        assert!(!name.is_empty(), "{sql}");
        assert_eq!(r.subname, None, "{sql}");
    }

    // lcons 承载（OpClass/OpFamily：object = [am, …name]）。
    for sql in [
        "ALTER OPERATOR CLASS opc1 USING btree RENAME TO opc2",
        "ALTER OPERATOR FAMILY opf1 USING gist RENAME TO opf2",
    ] {
        roundtrip_canonical(sql);
        let t = parse(sql).unwrap();
        let r = rename_of(&t);
        let Node::List(parts) = r.object.as_ref() else {
            panic!("expected lcons List for {sql}");
        };
        assert_eq!(parts.len(), 2, "{sql} lcons = [am, name]");
        let Node::String(am) = &parts[0] else {
            panic!("lcons head should be am name");
        };
        assert!(am == "btree" || am == "gist", "{am}");
    }
}

#[test]
fn rename_subname_and_relation_forms() {
    // 裸名形态（subname 承载）。
    let t = roundtrip_canonical("ALTER DATABASE db1 RENAME TO db2");
    assert_eq!(rename_of(&t).subname.as_deref(), Some("db1"));
    let t = roundtrip_canonical("ALTER SCHEMA sch1 RENAME TO sch2");
    assert_eq!(rename_of(&t).subname.as_deref(), Some("sch1"));
    let t = roundtrip_canonical("ALTER TABLESPACE ts1 RENAME TO ts2");
    assert_eq!(rename_of(&t).subname.as_deref(), Some("ts1"));

    // ROLE：USER/GROUP 同 AST → canonical 取 ALTER ROLE（片 27 口径不变）。
    let t = roundtrip_canonical("ALTER ROLE old_role RENAME TO new_role");
    assert_eq!(rename_of(&t).rename_type, ObjectType::Role);
    assert_canonical("ALTER USER old_role RENAME TO new_role", "ALTER ROLE old_role RENAME TO new_role");
    assert_canonical("ALTER GROUP old_role RENAME TO new_role", "ALTER ROLE old_role RENAME TO new_role");

    // 关系形态（relation 承载）+ IF EXISTS 组合（含既有面回归）。
    for sql in [
        "ALTER TABLE t1 RENAME TO t2",
        "ALTER TABLE IF EXISTS s.t1 RENAME TO t2",
        "ALTER VIEW v1 RENAME TO v2",
        "ALTER VIEW IF EXISTS v1 RENAME TO v2",
        "ALTER INDEX i1 RENAME TO i2",
        "ALTER INDEX IF EXISTS i1 RENAME TO i2",
        "ALTER SEQUENCE seq1 RENAME TO seq2",
        "ALTER SEQUENCE IF EXISTS seq1 RENAME TO seq2",
        "ALTER MATERIALIZED VIEW mv1 RENAME TO mv2",
        "ALTER MATERIALIZED VIEW IF EXISTS mv1 RENAME TO mv2",
    ] {
        roundtrip_canonical(sql);
    }
    // 第三十片：FOREIGN TABLE 两臂。
    let t = roundtrip_canonical("ALTER FOREIGN TABLE ft1 RENAME TO ft2");
    let r = rename_of(&t);
    assert_eq!(r.rename_type, ObjectType::ForeignTable);
    assert_eq!(r.relation_type, ObjectType::ForeignTable);
    assert_eq!(r.relation.relname, "ft1");
    roundtrip_canonical("ALTER FOREIGN TABLE IF EXISTS ft1 RENAME TO ft2");
}

#[test]
fn rename_host_object_and_column_forms() {
    // 宿主对象形态（relation + subname）：POLICY/RULE 同 TRIGGER 书写序。
    let t = roundtrip_canonical("ALTER POLICY p1 ON my_table RENAME TO p2");
    let r = rename_of(&t);
    assert_eq!(r.rename_type, ObjectType::Policy);
    assert_eq!(r.subname.as_deref(), Some("p1"));
    assert_eq!(r.relation.relname, "my_table");
    assert_eq!(r.newname, "p2");
    roundtrip_canonical("ALTER POLICY IF EXISTS p1 ON s.t RENAME TO p2");

    let t = roundtrip_canonical("ALTER RULE r1 ON my_table RENAME TO r2");
    let r = rename_of(&t);
    assert_eq!(r.rename_type, ObjectType::Rule);
    assert_eq!(r.subname.as_deref(), Some("r1"));
    assert_eq!(r.relation.relname, "my_table");

    roundtrip_canonical("ALTER TRIGGER trg1 ON my_table RENAME TO trg2");

    // 列形态：VIEW/MATVIEW/FOREIGN TABLE 并入（TABLE 片 21 既有面）。
    let t = roundtrip_canonical("ALTER VIEW v1 RENAME COLUMN a TO b");
    let r = rename_of(&t);
    assert_eq!(r.rename_type, ObjectType::Column);
    assert_eq!(r.relation_type, ObjectType::View);
    assert_eq!(r.subname.as_deref(), Some("a"));
    roundtrip_canonical("ALTER VIEW IF EXISTS v1 RENAME COLUMN a TO b");
    roundtrip_canonical("ALTER MATERIALIZED VIEW mv1 RENAME COLUMN a TO b");
    assert_canonical(
        "ALTER MATERIALIZED VIEW IF EXISTS mv1 RENAME a TO b",
        "ALTER MATERIALIZED VIEW IF EXISTS mv1 RENAME COLUMN a TO b",
    );
    let t = roundtrip_canonical("ALTER FOREIGN TABLE ft1 RENAME COLUMN a TO b");
    let r = rename_of(&t);
    assert_eq!(r.relation_type, ObjectType::ForeignTable);
    assert_canonical(
        "ALTER FOREIGN TABLE IF EXISTS ft1 RENAME a TO b",
        "ALTER FOREIGN TABLE IF EXISTS ft1 RENAME COLUMN a TO b",
    );
    // 非 canonical 省略 COLUMN → canonical 补回（TABLE/VIEW 同 AST）。
    assert_canonical("ALTER TABLE t1 RENAME a TO b", "ALTER TABLE t1 RENAME COLUMN a TO b");
    roundtrip_canonical("ALTER TABLE IF EXISTS t1 RENAME COLUMN a TO b");

    // 约束形态（TABLE 片 21 既有面）+ 域约束（第三十片）。
    roundtrip_canonical("ALTER TABLE t1 RENAME CONSTRAINT c1 TO c2");
    roundtrip_canonical("ALTER TABLE IF EXISTS t1 RENAME CONSTRAINT c1 TO c2");
    let t = roundtrip_canonical("ALTER DOMAIN d1 RENAME CONSTRAINT c1 TO c2");
    let r = rename_of(&t);
    assert_eq!(r.rename_type, ObjectType::DomConstraint);
    let Node::List(names) = r.object.as_ref() else {
        panic!("expected domain name list");
    };
    assert_eq!(names.len(), 1);
    assert_eq!(r.subname.as_deref(), Some("c1"));
    assert_eq!(r.newname, "c2");

    // 属性形态（behavior 字段：CASCADE 渲染，RESTRICT 缺省省略）。
    let t = roundtrip_canonical("ALTER TYPE ty1 RENAME ATTRIBUTE a TO b");
    let r = rename_of(&t);
    assert_eq!(r.rename_type, ObjectType::Attribute);
    assert_eq!(r.relation_type, ObjectType::Type);
    assert_eq!(r.relation.relname, "ty1");
    assert_eq!(r.subname.as_deref(), Some("a"));
    roundtrip_canonical("ALTER TYPE s.ty1 RENAME ATTRIBUTE a TO b CASCADE");
}

// ------------------------------------------------------------ SET SCHEMA 全对象

#[test]
fn set_schema_all_objects() {
    // 关系形态（relation 承载 + IF EXISTS；INDEX 无此语法面——保留拒绝）。
    for sql in [
        "ALTER TABLE t1 SET SCHEMA s2",
        "ALTER TABLE IF EXISTS s.t1 SET SCHEMA s2",
        "ALTER SEQUENCE seq1 SET SCHEMA s2",
        "ALTER SEQUENCE IF EXISTS seq1 SET SCHEMA s2",
        "ALTER VIEW v1 SET SCHEMA s2",
        "ALTER VIEW IF EXISTS v1 SET SCHEMA s2",
        "ALTER MATERIALIZED VIEW mv1 SET SCHEMA s2",
        "ALTER MATERIALIZED VIEW IF EXISTS mv1 SET SCHEMA s2",
        "ALTER FOREIGN TABLE ft1 SET SCHEMA s2",
        "ALTER FOREIGN TABLE IF EXISTS ft1 SET SCHEMA s2",
    ] {
        let t = roundtrip_canonical(sql);
        let a = schema_of(&t);
        assert_eq!(a.newschema, "s2", "{sql}");
    }
    let t = roundtrip_canonical("ALTER TABLE t1 SET SCHEMA s2");
    let a = schema_of(&t);
    assert_eq!(a.object_type, ObjectType::Table);
    assert_eq!(a.relation.relname, "t1");
    assert_eq!(a.newschema, "s2");
    assert!(matches!(a.object.as_ref(), Node::Empty));

    let (msg, s, e) = syntax_error("ALTER INDEX i1 SET SCHEMA s1");
    assert!(msg.starts_with("syntax error"), "{msg}");
    assert_eq!((s, e), (19, 25));

    // 签名形态。
    for sql in [
        "ALTER AGGREGATE agg1(*) SET SCHEMA s2",
        "ALTER FUNCTION f(INTEGER) SET SCHEMA s2",
        "ALTER PROCEDURE p(INTEGER) SET SCHEMA s2",
        "ALTER ROUTINE r(INTEGER) SET SCHEMA s2",
        "ALTER OPERATOR +(INTEGER, INTEGER) SET SCHEMA s2",
    ] {
        roundtrip_canonical(sql);
    }
    let t = roundtrip_canonical("ALTER FUNCTION s.f(INTEGER) SET SCHEMA s2");
    let a = schema_of(&t);
    assert_eq!(a.object_type, ObjectType::Function);
    assert!(matches!(a.object.as_ref(), Node::ObjectWithArgs(_)));

    // any_name 形态。
    for sql in [
        "ALTER COLLATION coll1 SET SCHEMA s2",
        "ALTER CONVERSION conv1 SET SCHEMA s2",
        "ALTER DOMAIN d1 SET SCHEMA s2",
        "ALTER STATISTICS st1 SET SCHEMA s2",
        "ALTER TEXT SEARCH PARSER tsp1 SET SCHEMA s2",
        "ALTER TEXT SEARCH DICTIONARY tsd1 SET SCHEMA s2",
        "ALTER TEXT SEARCH TEMPLATE tst1 SET SCHEMA s2",
        "ALTER TEXT SEARCH CONFIGURATION tsc1 SET SCHEMA s2",
        "ALTER TYPE ty1 SET SCHEMA s2",
    ] {
        roundtrip_canonical(sql);
    }

    // 单名（EXTENSION）与 lcons（OPCLASS/OPFAMILY）形态。
    roundtrip_canonical("ALTER EXTENSION ext1 SET SCHEMA s2");
    let t = roundtrip_canonical("ALTER OPERATOR CLASS opc1 USING btree SET SCHEMA s2");
    let a = schema_of(&t);
    assert_eq!(a.object_type, ObjectType::OpClass);
    let Node::List(parts) = a.object.as_ref() else {
        panic!("expected lcons List");
    };
    assert_eq!(parts.len(), 2);
    roundtrip_canonical("ALTER OPERATOR FAMILY opf1 USING gist SET SCHEMA s2");
}

// ------------------------------------------------------------ OWNER TO 全对象

#[test]
fn owner_to_all_objects() {
    // 签名/大对象号形态。
    let t = roundtrip_canonical("ALTER AGGREGATE agg1(*) OWNER TO r1");
    let o = owner_of(&t);
    assert_eq!(o.object_type, ObjectType::Aggregate);
    assert_eq!(o.newowner.roletype, RoleSpecType::Cstring);
    assert_eq!(o.newowner.rolename.as_deref(), Some("r1"));
    assert!(matches!(o.object.as_ref(), Node::ObjectWithArgs(_)));

    for sql in [
        "ALTER FUNCTION f(INTEGER) OWNER TO r1",
        "ALTER PROCEDURE p(INTEGER) OWNER TO r1",
        "ALTER ROUTINE r(INTEGER) OWNER TO r1",
        "ALTER OPERATOR +(INTEGER, INTEGER) OWNER TO r1",
        "ALTER LARGE OBJECT 42 OWNER TO r1",
    ] {
        roundtrip_canonical(sql);
    }
    let t = roundtrip_canonical("ALTER LARGE OBJECT 42 OWNER TO r1");
    let o = owner_of(&t);
    assert_eq!(o.object_type, ObjectType::LargeObject);
    assert!(matches!(o.object.as_ref(), Node::AConst(_)));

    // any_name 形态。
    for sql in [
        "ALTER COLLATION coll1 OWNER TO r1",
        "ALTER CONVERSION conv1 OWNER TO r1",
        "ALTER DOMAIN d1 OWNER TO r1",
        "ALTER STATISTICS st1 OWNER TO r1",
        "ALTER TEXT SEARCH DICTIONARY tsd1 OWNER TO r1",
        "ALTER TEXT SEARCH CONFIGURATION tsc1 OWNER TO r1",
        "ALTER TYPE ty1 OWNER TO r1",
    ] {
        roundtrip_canonical(sql);
    }

    // 单名字符串形态（含 SERVER / FOREIGN DATA WRAPPER）。
    for sql in [
        "ALTER DATABASE db1 OWNER TO r1",
        "ALTER LANGUAGE plpgsql OWNER TO r1",
        "ALTER PUBLICATION pub1 OWNER TO r1",
        "ALTER SCHEMA sch1 OWNER TO r1",
        "ALTER SERVER srv1 OWNER TO r1",
        "ALTER SUBSCRIPTION sub1 OWNER TO r1",
        "ALTER TABLESPACE ts1 OWNER TO r1",
        "ALTER EVENT TRIGGER et1 OWNER TO r1",
        "ALTER FOREIGN DATA WRAPPER fdw1 OWNER TO r1",
    ] {
        roundtrip_canonical(sql);
    }

    // lcons 形态。
    roundtrip_canonical("ALTER OPERATOR CLASS opc1 USING btree OWNER TO r1");
    roundtrip_canonical("ALTER OPERATOR FAMILY opf1 USING gist OWNER TO r1");

    // 上游无 `ALTER ROLE … OWNER TO`（ROLE 不在 AlterOwnerStmt 清单）。
    let (msg, s, e) = syntax_error("ALTER ROLE r1 OWNER TO r2");
    assert!(msg.starts_with("syntax error"), "{msg}");
    assert_eq!((s, e), (14, 19));

    // `ALTER TABLE|SEQUENCE … OWNER TO` 走 AlterTableCmd（第三十二片已直译；
    // 正例见 tests/pg_final32_pa8_roundtrip.rs）。尾随 CASCADE 仍是语法错误
    //（OWNER TO 臂无 opt_drop_behavior）。
    roundtrip_canonical("ALTER TABLE t1 OWNER TO r2");
    roundtrip_canonical("ALTER SEQUENCE s1 OWNER TO r1");
    let src = "ALTER TABLE t1 OWNER TO r2 CASCADE";
    let (msg, s, e) = syntax_error(src);
    assert!(msg.starts_with("syntax error"), "{msg}");
    let idx = src.find("CASCADE").unwrap();
    assert_eq!((s, e), (idx, idx + "CASCADE".len()));
    // 触发器无 OWNER（上游无语法面）。
    let (msg, _, _) = syntax_error("ALTER TRIGGER t1 ON my_table OWNER TO r1");
    assert!(msg.starts_with("syntax error"), "{msg}");
}

// ------------------------------------------------------------ 负例与保留拒绝面（带 span）

#[test]
fn kept_rejects_with_spans() {
    // RENAME TO 臂不带 opt_drop_behavior（上游同）——各对象形态统一语法错误。
    let (msg, s, e) = syntax_error("ALTER TABLE t1 RENAME TO t2 CASCADE");
    assert!(msg.starts_with("syntax error"), "{msg}");
    assert_eq!((s, e), (28, 35));
    let (msg, s, e) = syntax_error("ALTER VIEW v RENAME TO v2 CASCADE");
    assert_eq!((s, e), (26, 33));
    let (msg, s, e) = syntax_error("ALTER TABLESPACE ts1 RENAME TO ts2 CASCADE");
    assert_eq!((s, e), (35, 42));
    let (msg, s, e) = syntax_error("ALTER DOMAIN d1 RENAME CONSTRAINT c1 TO c2 CASCADE");
    assert_eq!((s, e), (43, 50));
    let (msg, s, e) = syntax_error("ALTER FUNCTION f(INTEGER) RENAME TO g CASCADE");
    assert_eq!((s, e), (38, 45));

    // SET SCHEMA 臂同样不带 CASCADE。
    let (msg, s, e) = syntax_error("ALTER AGGREGATE agg1(*) SET SCHEMA s2 CASCADE");
    assert_eq!((s, e), (38, 45));

    // FUNCTION/PROCEDURE/ROUTINE/MATERIALIZED VIEW/INDEX 的 DEPENDS ON
    // EXTENSION 与 ALTER TYPE … SET (…) 自第三十一片转正
    // （见 tests/pg_objects_final_pa8_roundtrip.rs）。
    roundtrip_canonical("ALTER FUNCTION f(INTEGER) DEPENDS ON EXTENSION ext1");
    roundtrip_canonical("ALTER TYPE ty1 SET (n_distinct = 1)");

    // DROP CONVERSION（object_type_any_name 冷臂，DropStmt 门保留）。
    let (msg, s, e) = syntax_error("DROP CONVERSION conv1");
    assert_eq!(msg, "only DROP TABLE/VIEW/INDEX/SEQUENCE/STATISTICS is supported");
    assert_eq!((s, e), (5, 15));
}

// ------------------------------------------------------------ 混合与体积

#[test]
fn multi_statement_mix() {
    let sql = "ALTER AGGREGATE agg1(*) RENAME TO agg2; ALTER COLLATION coll1 SET SCHEMA s2; ALTER CONVERSION conv1 OWNER TO r1; \
        ALTER DOMAIN d1 RENAME CONSTRAINT c1 TO c2; ALTER EXTENSION ext1 SET SCHEMA s2; ALTER FUNCTION f(INTEGER) RENAME TO g; \
        ALTER OPERATOR CLASS opc1 USING btree RENAME TO opc2; ALTER POLICY p1 ON t RENAME TO p2; ALTER PUBLICATION pub1 OWNER TO r1; \
        ALTER ROUTINE r(INTEGER) SET SCHEMA s2; ALTER SCHEMA sch1 RENAME TO sch2; ALTER SERVER srv1 OWNER TO r1; \
        ALTER SUBSCRIPTION sub1 RENAME TO sub2; ALTER FOREIGN TABLE ft1 SET SCHEMA s2; ALTER RULE r1 ON t RENAME TO r2; \
        ALTER EVENT TRIGGER et1 RENAME TO et2; ALTER TABLESPACE ts1 RENAME TO ts2; ALTER STATISTICS st1 SET SCHEMA s2; \
        ALTER TEXT SEARCH CONFIGURATION tsc1 OWNER TO r1; ALTER TYPE ty1 RENAME ATTRIBUTE a TO b; ALTER LARGE OBJECT 42 OWNER TO r1; \
        ALTER TABLE IF EXISTS t1 SET SCHEMA s2; ALTER INDEX IF EXISTS i1 RENAME TO i2; ALTER VIEW v1 RENAME COLUMN a TO b; \
        ALTER MATERIALIZED VIEW mv1 RENAME TO mv2";
    let tree = roundtrip_canonical(sql);
    assert_eq!(tree.stmts.len(), 25);
}

#[test]
fn node_size_stable() {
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
#[ignore = "stack probe: run with PROBE_CASE=alter_all PROBE_KB=<n> -- --ignored"]
fn stack_frame_probe() {
    let kb: usize = std::env::var("PROBE_KB")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(2048);
    let case = std::env::var("PROBE_CASE").unwrap_or_else(|_| "alter_all".into());
    let sql = match case.as_str() {
        "alter_all" => "ALTER OPERATOR FAMILY deep_family USING gist RENAME TO renamed_family".to_string(),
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
