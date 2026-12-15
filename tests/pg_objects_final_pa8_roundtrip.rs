//! PP10b 第三十一片 golden：对象管理收尾（PA8，AST 镜像）。
//!
//! 覆盖：
//! - `COMMENT ON` 全对象型族（CommentStmt ×18 + object_type_any_name
//!   FOREIGN TABLE/CONVERSION + comment_text NULL + object_type_name_on_any_name
//!   RULE + type_name_list）；
//! - `DROP ROLE|USER|GROUP [IF EXISTS] role_list`（DropRoleStmt）；
//! - `CREATE DOMAIN`（CreateDomainStmt + SplitColQualList）与 `ALTER DOMAIN`
//!   七形态（AlterDomainStmt{'T','N','O','C','X','V'}）；
//! - `CREATE [OR REPLACE] [TRUSTED] [PROCEDURAL] LANGUAGE`（CreatePLangStmt +
//!   参数缺失形态 → CreateExtensionStmt）；
//! - `CREATE EXTENSION [IF NOT EXISTS] … [SCHEMA|VERSION|CASCADE]`；
//! - `CREATE FOREIGN TABLE` 四形态（CreateForeignTableStmt.base.relkind =
//!   RELKIND_FOREIGN_TABLE）；
//! - `ALTER GROUP … {ADD|DROP} USER`（上游产出 AlterRoleStmt，action ±1）；
//! - `CREATE ASSERTION`（CreateAssertionStmt{constraint{contype = Assertion}}）；
//! - `ALTER TYPE … SET (…)`（AlterTypeStmt）与 `ALTER … DEPENDS ON EXTENSION`
//!   （FUNCTION/PROCEDURE/ROUTINE/MATERIALIZED VIEW/INDEX + 既有 TRIGGER）；
//! - `TABLESAMPLE` FROM 装饰（RangeTableSample + REPEATABLE）。
//!
//! canonical 化要点：`DROP USER/GROUP` → `DROP ROLE`；`CREATE DOMAIN` 补
//! `AS`、COLLATE 置于约束前；`CREATE LANGUAGE` 参数缺失形态 canonical 为
//! `CREATE EXTENSION [IF NOT EXISTS]`；`AlterRoleStmt` 的 ALTER GROUP ADD/DROP
//! 形态按 action 与 rolemembers DefElem.location∈role_list 起点还原；`CREATE
//! FOREIGN TABLE` 的 `base` 保留 relkind `'f'`。

use dendro_parse::pg::ast::{
    AlterDomainStmt, CommentStmt, ConstrType, CreateDomainStmt, CreateExtensionStmt,
    CreateForeignTableStmt, Node, ObjectType, ParseTree, RELKIND_FOREIGN_TABLE,
    RELKIND_RELATION,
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

fn comment_of(tree: &ParseTree) -> &CommentStmt {
    let Node::CommentStmt(c) = stmt(tree) else {
        panic!("expected CommentStmt, got {:?}", stmt(tree));
    };
    c
}

fn domain_of(tree: &ParseTree) -> &CreateDomainStmt {
    let Node::CreateDomainStmt(d) = stmt(tree) else {
        panic!("expected CreateDomainStmt, got {:?}", stmt(tree));
    };
    d
}

fn alter_domain_of(tree: &ParseTree) -> &AlterDomainStmt {
    let Node::AlterDomainStmt(d) = stmt(tree) else {
        panic!("expected AlterDomainStmt, got {:?}", stmt(tree));
    };
    d
}

fn extension_of(tree: &ParseTree) -> &CreateExtensionStmt {
    let Node::CreateExtensionStmt(e) = stmt(tree) else {
        panic!("expected CreateExtensionStmt, got {:?}", stmt(tree));
    };
    e
}

fn foreign_of(tree: &ParseTree) -> &CreateForeignTableStmt {
    let Node::CreateForeignTableStmt(f) = stmt(tree) else {
        panic!("expected CreateForeignTableStmt, got {:?}", stmt(tree));
    };
    f
}

// ------------------------------------------------------------ COMMENT ON

#[test]
fn comment_on_any_name_family() {
    for (sql, ty, want_name_count) in [
        ("COMMENT ON TABLE t1 IS 'c'", ObjectType::Table, 1),
        ("COMMENT ON TABLE s.t1 IS 'c'", ObjectType::Table, 2),
        ("COMMENT ON SEQUENCE seq1 IS 'c'", ObjectType::Sequence, 1),
        ("COMMENT ON VIEW v1 IS 'c'", ObjectType::View, 1),
        ("COMMENT ON MATERIALIZED VIEW mv1 IS 'c'", ObjectType::MatView, 1),
        ("COMMENT ON INDEX i1 IS 'c'", ObjectType::Index, 1),
        ("COMMENT ON FOREIGN TABLE ft1 IS 'c'", ObjectType::ForeignTable, 1),
        ("COMMENT ON COLLATION coll1 IS 'c'", ObjectType::Collation, 1),
        ("COMMENT ON CONVERSION conv1 IS 'c'", ObjectType::Conversion, 1),
        ("COMMENT ON STATISTICS st1 IS 'c'", ObjectType::StatisticExt, 1),
        ("COMMENT ON TEXT SEARCH PARSER tsp1 IS 'c'", ObjectType::TsParser, 1),
        ("COMMENT ON TEXT SEARCH DICTIONARY tsd1 IS 'c'", ObjectType::TsDictionary, 1),
        ("COMMENT ON TEXT SEARCH TEMPLATE tst1 IS 'c'", ObjectType::TsTemplate, 1),
        ("COMMENT ON TEXT SEARCH CONFIGURATION tsc1 IS 'c'", ObjectType::TsConfiguration, 1),
        ("COMMENT ON COLUMN s.t1.c1 IS 'c'", ObjectType::Column, 3),
    ] {
        let t = roundtrip_canonical(sql);
        let c = comment_of(&t);
        assert_eq!(c.objtype, ty, "{sql}");
        assert_eq!(c.comment.as_deref(), Some("c"), "{sql}");
        let Node::List(parts) = c.object.as_ref() else {
            panic!("expected List object for {sql}");
        };
        assert_eq!(parts.len(), want_name_count, "{sql}");
    }
}

#[test]
fn comment_on_name_and_typed_family() {
    for (sql, ty) in [
        ("COMMENT ON ACCESS METHOD am1 IS 'c'", ObjectType::AccessMethod),
        ("COMMENT ON EVENT TRIGGER et1 IS 'c'", ObjectType::EventTrigger),
        ("COMMENT ON EXTENSION ext1 IS 'c'", ObjectType::Extension),
        ("COMMENT ON FOREIGN DATA WRAPPER fdw1 IS 'c'", ObjectType::Fdw),
        ("COMMENT ON LANGUAGE lang1 IS 'c'", ObjectType::Language),
        ("COMMENT ON PUBLICATION pub1 IS 'c'", ObjectType::Publication),
        ("COMMENT ON SCHEMA sch1 IS 'c'", ObjectType::Schema),
        ("COMMENT ON SERVER srv1 IS 'c'", ObjectType::ForeignServer),
        ("COMMENT ON DATABASE db1 IS 'c'", ObjectType::Database),
        ("COMMENT ON ROLE r1 IS 'c'", ObjectType::Role),
        ("COMMENT ON SUBSCRIPTION sub1 IS 'c'", ObjectType::Subscription),
        ("COMMENT ON TABLESPACE ts1 IS 'c'", ObjectType::Tablespace),
    ] {
        let t = roundtrip_canonical(sql);
        let c = comment_of(&t);
        assert_eq!(c.objtype, ty, "{sql}");
        assert!(matches!(c.object.as_ref(), Node::String(_)), "{sql}");
    }

    let t = roundtrip_canonical("COMMENT ON TYPE s.ty1 IS 't'");
    let c = comment_of(&t);
    assert_eq!(c.objtype, ObjectType::Type);
    assert!(matches!(c.object.as_ref(), Node::TypeName(_)));

    let t = roundtrip_canonical("COMMENT ON DOMAIN d1 IS 'd'");
    let c = comment_of(&t);
    assert_eq!(c.objtype, ObjectType::Domain);
    assert!(matches!(c.object.as_ref(), Node::TypeName(_)));

    // comment_text NULL → comment = None。
    let t = roundtrip_canonical("COMMENT ON TABLE t1 IS NULL");
    assert_eq!(comment_of(&t).comment, None);

    // 非 canonical：双引号/多余空格 canonical 化。
    assert_canonical("COMMENT ON   TABLE   t1   IS   'x'", "COMMENT ON TABLE t1 IS 'x'");
    assert_canonical("COMMENT ON ROLE r1 IS NULL", "COMMENT ON ROLE r1 IS NULL");
}

#[test]
fn comment_on_function_and_special_objects() {
    for (sql, ty) in [
        ("COMMENT ON AGGREGATE agg1(*) IS 'c'", ObjectType::Aggregate),
        ("COMMENT ON AGGREGATE agg1(INTEGER) IS 'c'", ObjectType::Aggregate),
        ("COMMENT ON FUNCTION f1(INTEGER) IS 'c'", ObjectType::Function),
        ("COMMENT ON FUNCTION s.f1(TEXT, INTEGER) IS 'c'", ObjectType::Function),
        ("COMMENT ON PROCEDURE p1(INTEGER) IS 'c'", ObjectType::Procedure),
        ("COMMENT ON ROUTINE r1(INTEGER) IS 'c'", ObjectType::Routine),
        ("COMMENT ON OPERATOR +(INTEGER, INTEGER) IS 'c'", ObjectType::Operator),
    ] {
        let t = roundtrip_canonical(sql);
        let c = comment_of(&t);
        assert_eq!(c.objtype, ty, "{sql}");
        assert!(matches!(c.object.as_ref(), Node::ObjectWithArgs(_)), "{sql}");
    }

    // CONSTRAINT ON table：object = 表名段 + 约束名（lappend）。
    let t = roundtrip_canonical("COMMENT ON CONSTRAINT c1 ON s.t1 IS 'c'");
    let c = comment_of(&t);
    assert_eq!(c.objtype, ObjectType::TabConstraint);
    let Node::List(parts) = c.object.as_ref() else {
        panic!("constraint object shape");
    };
    assert_eq!(parts.len(), 3);
    assert!(matches!(parts.last(), Some(Node::String(s)) if s == "c1"));

    // CONSTRAINT ON DOMAIN：object = [TypeName, String(cname)]。
    let t = roundtrip_canonical("COMMENT ON CONSTRAINT c1 ON DOMAIN s.d1 IS 'dc'");
    let c = comment_of(&t);
    assert_eq!(c.objtype, ObjectType::DomConstraint);
    let Node::List(pair) = c.object.as_ref() else {
        panic!("domconstraint object shape");
    };
    assert_eq!(pair.len(), 2);
    assert!(matches!(pair[0], Node::TypeName(_)));
    assert!(matches!(&pair[1], Node::String(s) if s == "c1"));

    for (sql, ty) in [
        ("COMMENT ON POLICY p1 ON t1 IS 'c'", ObjectType::Policy),
        ("COMMENT ON RULE r1 ON t1 IS 'c'", ObjectType::Rule),
        ("COMMENT ON TRIGGER tr1 ON t1 IS 'c'", ObjectType::Trigger),
    ] {
        let t = roundtrip_canonical(sql);
        let c = comment_of(&t);
        assert_eq!(c.objtype, ty, "{sql}");
        let Node::List(parts) = c.object.as_ref() else {
            panic!("object shape for {sql}");
        };
        assert!(parts.len() >= 2, "{sql}");
        assert!(matches!(parts.last(), Some(Node::String(_))), "{sql}");
    }

    let t = roundtrip_canonical("COMMENT ON TRANSFORM FOR INTEGER LANGUAGE plpgsql IS 'tr'");
    let c = comment_of(&t);
    assert_eq!(c.objtype, ObjectType::Transform);
    assert!(matches!(c.object.as_ref(), Node::List(p) if p.len() == 2));

    for (sql, ty) in [
        ("COMMENT ON OPERATOR CLASS oc1 USING btree IS 'oc'", ObjectType::OpClass),
        ("COMMENT ON OPERATOR CLASS s.oc1 USING gist IS 'oc'", ObjectType::OpClass),
        ("COMMENT ON OPERATOR FAMILY of1 USING gist IS 'of'", ObjectType::OpFamily),
    ] {
        let t = roundtrip_canonical(sql);
        let c = comment_of(&t);
        assert_eq!(c.objtype, ty, "{sql}");
        let Node::List(parts) = c.object.as_ref() else {
            panic!("opclass shape");
        };
        assert!(matches!(&parts[0], Node::String(am) if am == "btree" || am == "gist"));
    }

    let t = roundtrip_canonical("COMMENT ON LARGE OBJECT 42 IS 'lo'");
    let c = comment_of(&t);
    assert_eq!(c.objtype, ObjectType::LargeObject);
    assert!(matches!(c.object.as_ref(), Node::AConst(_)));

    let t = roundtrip_canonical("COMMENT ON CAST (INTEGER AS TEXT) IS 'cast'");
    let c = comment_of(&t);
    assert_eq!(c.objtype, ObjectType::Cast);
    assert!(matches!(c.object.as_ref(), Node::List(p) if p.len() == 2));
}

// ------------------------------------------------------------ DROP ROLE

#[test]
fn drop_role_forms() {
    let t = roundtrip_canonical("DROP ROLE r1");
    let Node::DropRoleStmt(d) = stmt(&t) else {
        panic!("expected DropRoleStmt");
    };
    assert!(!d.missing_ok);
    assert_eq!(d.roles.len(), 1);

    let t = roundtrip_canonical("DROP ROLE IF EXISTS r1, r2, r3");
    let Node::DropRoleStmt(d) = stmt(&t) else {
        panic!("expected DropRoleStmt");
    };
    assert!(d.missing_ok);
    assert_eq!(d.roles.len(), 3);
    assert!(d.roles.iter().all(|r| matches!(r, Node::RoleSpec(_))));

    // USER/GROUP 同 AST → canonical 取 ROLE。
    let t = assert_canonical("DROP USER r1", "DROP ROLE r1");
    assert!(matches!(stmt(&t), Node::DropRoleStmt(_)));
    assert_canonical("DROP USER IF EXISTS r1, r2", "DROP ROLE IF EXISTS r1, r2");
    assert_canonical("DROP GROUP g1", "DROP ROLE g1");
    assert_canonical("DROP GROUP IF EXISTS g1", "DROP ROLE IF EXISTS g1");
}

// ------------------------------------------------------------ DOMAIN

#[test]
fn create_domain_forms() {
    let t = roundtrip_canonical("CREATE DOMAIN d1 AS INTEGER");
    let d = domain_of(&t);
    assert_eq!(d.domainname.len(), 1);
    assert!(d.constraints.is_empty());
    assert!(d.coll_clause.is_empty());

    let t = assert_canonical("CREATE DOMAIN d1 INTEGER", "CREATE DOMAIN d1 AS INTEGER");
    assert!(matches!(stmt(&t), Node::CreateDomainStmt(_)));

    let t = roundtrip_canonical("CREATE DOMAIN s.d1 AS VARCHAR(20) NOT NULL DEFAULT 'x'");
    let d = domain_of(&t);
    assert_eq!(d.domainname.len(), 2);
    assert_eq!(d.constraints.len(), 2);

    let t = roundtrip_canonical("CREATE DOMAIN d2 AS TEXT COLLATE c NOT NULL");
    let d = domain_of(&t);
    let Node::CollateClause(cc) = d.coll_clause.as_ref() else {
        panic!("expected CollateClause");
    };
    assert!(cc.arg.is_empty());
    assert_eq!(cc.collname.len(), 1);
    assert_eq!(d.constraints.len(), 1);

    let t = roundtrip_canonical("CREATE DOMAIN d3 AS TEXT CONSTRAINT pos CHECK (value > 0)");
    let d = domain_of(&t);
    assert_eq!(d.constraints.len(), 1);
    let Node::Constraint(c) = &d.constraints[0] else {
        panic!("expected Constraint");
    };
    assert_eq!(c.conname.as_deref(), Some("pos"));
    assert_eq!(c.contype, ConstrType::Check);

    // 多 COLLATE 拒绝（上游 SplitColQualList 同文案）。
    let (msg, _, _) = syntax_error("CREATE DOMAIN d4 AS TEXT COLLATE c COLLATE c2");
    assert_eq!(msg, "multiple COLLATE clauses not allowed");
}

#[test]
fn alter_domain_forms() {
    for (sql, subtype) in [
        ("ALTER DOMAIN d1 SET DEFAULT 1", 'T'),
        ("ALTER DOMAIN d1 DROP DEFAULT", 'T'),
        ("ALTER DOMAIN d1 DROP NOT NULL", 'N'),
        ("ALTER DOMAIN d1 SET NOT NULL", 'O'),
        ("ALTER DOMAIN d1 ADD CHECK (value > 0)", 'C'),
        ("ALTER DOMAIN d1 ADD CONSTRAINT c1 CHECK (value > 0)", 'C'),
        ("ALTER DOMAIN d1 DROP CONSTRAINT c1", 'X'),
        ("ALTER DOMAIN d1 DROP CONSTRAINT c1 CASCADE", 'X'),
        ("ALTER DOMAIN d1 DROP CONSTRAINT IF EXISTS c1", 'X'),
        ("ALTER DOMAIN d1 VALIDATE CONSTRAINT c1", 'V'),
    ] {
        let t = roundtrip_canonical(sql);
        let d = alter_domain_of(&t);
        assert_eq!(d.subtype, subtype, "{sql}");
        assert_eq!(d.type_name.len(), 1, "{sql}");
    }

    let t = assert_canonical("ALTER DOMAIN d1 DROP CONSTRAINT c1 RESTRICT", "ALTER DOMAIN d1 DROP CONSTRAINT c1");
    let d = alter_domain_of(&t);
    assert!(!d.missing_ok);
    assert!(matches!(d.behavior, dendro_parse::pg::ast::DropBehavior::Restrict));
    let _ = assert_canonical(
        "ALTER DOMAIN d1 DROP CONSTRAINT IF EXISTS c1 RESTRICT",
        "ALTER DOMAIN d1 DROP CONSTRAINT IF EXISTS c1",
    );

    let t = roundtrip_canonical("ALTER DOMAIN d1 DROP CONSTRAINT IF EXISTS c1 CASCADE");
    let d = alter_domain_of(&t);
    assert!(d.missing_ok);
    assert!(matches!(d.behavior, dendro_parse::pg::ast::DropBehavior::Cascade));
    assert_eq!(d.name.as_deref(), Some("c1"));

    let t = roundtrip_canonical("ALTER DOMAIN d1 SET DEFAULT 'x'");
    let d = alter_domain_of(&t);
    assert!(!d.def.is_empty());
    let t = roundtrip_canonical("ALTER DOMAIN d1 DROP DEFAULT");
    let d = alter_domain_of(&t);
    assert!(d.def.is_empty());

    let t = roundtrip_canonical("ALTER DOMAIN d1 ADD CONSTRAINT c1 CHECK (value > 0)");
    let d = alter_domain_of(&t);
    assert!(matches!(d.def.as_ref(), Node::Constraint(_)));
}

// ------------------------------------------------------------ LANGUAGE / EXTENSION

#[test]
fn create_language_forms() {
    let t = roundtrip_canonical("CREATE LANGUAGE plfoo HANDLER h1");
    let Node::CreatePLangStmt(l) = stmt(&t) else {
        panic!("expected CreatePLangStmt");
    };
    assert_eq!(l.plname, "plfoo");
    assert!(!l.replace);
    assert!(!l.pltrusted);
    assert_eq!(l.plhandler.len(), 1);
    assert!(l.plinline.is_empty());
    assert!(l.plvalidator.is_empty());

    let t = roundtrip_canonical(
        "CREATE OR REPLACE TRUSTED LANGUAGE plfoo HANDLER s.h1 INLINE i1 VALIDATOR v1",
    );
    let Node::CreatePLangStmt(l) = stmt(&t) else {
        panic!("expected CreatePLangStmt");
    };
    assert!(l.replace);
    assert!(l.pltrusted);
    assert_eq!(l.plname, "plfoo");
    assert_eq!(l.plhandler.len(), 2);
    assert_eq!(l.plinline.len(), 1);
    assert_eq!(l.plvalidator.len(), 1);

    // PROCEDURAL 无 AST 痕迹；NO VALIDATOR / 省略同 NIL → canonical 省略。
    assert_canonical(
        "CREATE PROCEDURAL LANGUAGE plfoo HANDLER h1 NO VALIDATOR",
        "CREATE LANGUAGE plfoo HANDLER h1",
    );

    // 参数缺失形态 → 上游 CreateExtensionStmt（OR REPLACE → if_not_exists）。
    let t = roundtrip_canonical("CREATE EXTENSION plpgsql");
    let e = extension_of(&t);
    assert_eq!(e.extname, "plpgsql");
    assert!(!e.if_not_exists);
    assert!(e.options.is_empty());

    let t = assert_canonical("CREATE LANGUAGE plpgsql", "CREATE EXTENSION plpgsql");
    assert!(matches!(stmt(&t), Node::CreateExtensionStmt(_)));
    let t = assert_canonical(
        "CREATE OR REPLACE LANGUAGE plpgsql",
        "CREATE EXTENSION IF NOT EXISTS plpgsql",
    );
    assert!(extension_of(&t).if_not_exists);
}

#[test]
fn create_extension_forms() {
    let t = roundtrip_canonical("CREATE EXTENSION ext1");
    let e = extension_of(&t);
    assert_eq!(e.extname, "ext1");
    assert!(!e.if_not_exists);
    assert!(e.options.is_empty());

    let t = roundtrip_canonical("CREATE EXTENSION IF NOT EXISTS ext1");
    assert!(extension_of(&t).if_not_exists);

    let t = roundtrip_canonical(
        "CREATE EXTENSION IF NOT EXISTS ext1 SCHEMA s1 VERSION '1.0' CASCADE",
    );
    let e = extension_of(&t);
    assert_eq!(e.options.len(), 3);
    assert_eq!(e.extname, "ext1");
    let Node::DefElem(d0) = &e.options[0] else {
        panic!("option 0");
    };
    assert_eq!(d0.defname, "schema");
    assert!(matches!(d0.arg.as_ref(), Node::String(s) if s == "s1"));
    let Node::DefElem(d1) = &e.options[1] else {
        panic!("option 1");
    };
    assert_eq!(d1.defname, "new_version");
    assert!(matches!(d1.arg.as_ref(), Node::String(s) if s == "1.0"));
    let Node::DefElem(d2) = &e.options[2] else {
        panic!("option 2");
    };
    assert_eq!(d2.defname, "cascade");
    assert!(matches!(
        d2.arg.as_ref(),
        Node::AConst(c) if c.bool == Some(true)
    ));

    // WITH 噪音省略 / 非 canonical 引号识别。
    assert_canonical(
        "CREATE EXTENSION ext1 WITH VERSION '1.0' SCHEMA s1",
        "CREATE EXTENSION ext1 VERSION '1.0' SCHEMA s1",
    );
    assert_canonical(
        "CREATE EXTENSION ext1 VERSION foo SCHEMA s1",
        "CREATE EXTENSION ext1 VERSION 'foo' SCHEMA s1",
    );
    assert_canonical(
        "CREATE EXTENSION IF NOT EXISTS ext1 WITH SCHEMA s1 VERSION '1.0' CASCADE",
        "CREATE EXTENSION IF NOT EXISTS ext1 SCHEMA s1 VERSION '1.0' CASCADE",
    );

    // FROM 形态上游同文案拒绝。
    let src = "CREATE EXTENSION ext1 FROM '0.9'";
    let (msg, s, e) = syntax_error(src);
    assert_eq!(msg, "CREATE EXTENSION ... FROM is no longer supported");
    assert_eq!((s, e), (22, 26));
}

// ------------------------------------------------------------ FOREIGN TABLE

#[test]
fn create_foreign_table_forms() {
    let t = roundtrip_canonical("CREATE FOREIGN TABLE ft1 (a INTEGER, b TEXT) SERVER srv1");
    let f = foreign_of(&t);
    assert_eq!(f.servername, "srv1");
    assert_eq!(f.base.relkind, RELKIND_FOREIGN_TABLE);
    assert_ne!(f.base.relkind, RELKIND_RELATION);
    assert_eq!(f.base.relation.relname, "ft1");
    assert!(!f.base.if_not_exists);
    assert_eq!(f.base.table_elts.len(), 2);
    assert!(f.base.inh_relations.is_empty());
    assert!(f.options.is_empty());

    let t = roundtrip_canonical(
        "CREATE FOREIGN TABLE IF NOT EXISTS ft2 (a INTEGER NOT NULL) INHERITS (p1, p2) SERVER srv2 OPTIONS (host 'h', port '5432')",
    );
    let f = foreign_of(&t);
    assert!(f.base.if_not_exists);
    assert_eq!(f.base.relation.relname, "ft2");
    assert_eq!(f.base.inh_relations.len(), 2);
    assert_eq!(f.options.len(), 2);
    assert_eq!(f.servername, "srv2");

    assert_canonical(
        "CREATE FOREIGN TABLE ft3 PARTITION OF parent1 (a WITH OPTIONS NOT NULL) FOR VALUES IN (1) SERVER srv3",
        "CREATE FOREIGN TABLE ft3 PARTITION OF parent1 (a NOT NULL) FOR VALUES IN (1) SERVER srv3",
    );
    let t = roundtrip_canonical(
        "CREATE FOREIGN TABLE ft3 PARTITION OF parent1 (a NOT NULL) FOR VALUES IN (1) SERVER srv3",
    );
    let f = foreign_of(&t);
    assert_eq!(f.base.relkind, RELKIND_FOREIGN_TABLE);
    assert_eq!(f.base.relation.relname, "ft3");
    assert_eq!(f.base.inh_relations.len(), 1);
    assert_eq!(f.base.table_elts.len(), 1);
    assert!(matches!(f.base.partbound.as_ref(), Node::PartitionBoundSpec(_)));
    assert!(!f.base.if_not_exists);

    let t = roundtrip_canonical(
        "CREATE FOREIGN TABLE IF NOT EXISTS ft4 PARTITION OF parent1 FOR VALUES FROM (1) TO (10) SERVER srv4",
    );
    let f = foreign_of(&t);
    assert!(f.base.if_not_exists);
    assert!(f.base.table_elts.is_empty());
    assert!(matches!(f.base.partbound.as_ref(), Node::PartitionBoundSpec(_)));

    // 空列清单合法且 canonical 保留 `()`。
    let t = roundtrip_canonical("CREATE FOREIGN TABLE ft5 () SERVER srv1");
    assert!(foreign_of(&t).base.table_elts.is_empty());
}

// ------------------------------------------------------------ ALTER GROUP / ASSERTION

#[test]
fn alter_group_forms() {
    let t = roundtrip_canonical("ALTER GROUP g1 ADD USER r1, r2");
    let Node::AlterRoleStmt(a) = stmt(&t) else {
        panic!("expected AlterRoleStmt");
    };
    assert_eq!(a.action, 1);
    assert_eq!(a.role.rolename.as_deref(), Some("g1"));
    assert_eq!(a.options.len(), 1);
    let Node::DefElem(d) = &a.options[0] else {
        panic!("expected DefElem");
    };
    assert_eq!(d.defname, "rolemembers");
    let Node::List(roles) = d.arg.as_ref() else {
        panic!("expected role list");
    };
    assert_eq!(roles.len(), 2);
    // DefElem.location 锚 role_list 起点（上游 @6），与首个 RoleSpec 同位。
    let Node::RoleSpec(first) = &roles[0] else {
        panic!("expected RoleSpec");
    };
    assert_eq!(d.location, first.location);

    let t = roundtrip_canonical("ALTER GROUP g1 DROP USER r1");
    let Node::AlterRoleStmt(a) = stmt(&t) else {
        panic!("expected AlterRoleStmt");
    };
    assert_eq!(a.action, -1);
    assert_eq!(a.role.rolename.as_deref(), Some("g1"));

    // ALTER ROLE … USER 与 ALTER GROUP ADD 的 AST 差异仅在 DefElem.location，
    // canonical 分别还原为各自书写形态。
    let t = roundtrip_canonical("ALTER ROLE r1 USER r2");
    let Node::AlterRoleStmt(a) = stmt(&t) else {
        panic!("expected AlterRoleStmt");
    };
    let Node::DefElem(d) = &a.options[0] else {
        panic!("expected DefElem");
    };
    let Node::List(roles) = d.arg.as_ref() else {
        panic!("expected roles");
    };
    let Node::RoleSpec(first) = &roles[0] else {
        panic!("expected RoleSpec");
    };
    assert_ne!(d.location, first.location);
}

#[test]
fn create_assertion_forms() {
    let t = roundtrip_canonical("CREATE ASSERTION a1 CHECK (x > 0)");
    let Node::CreateAssertionStmt(a) = stmt(&t) else {
        panic!("expected CreateAssertionStmt");
    };
    assert_eq!(a.constraint.contype, ConstrType::Assertion);
    assert_eq!(a.constraint.conname.as_deref(), Some("a1"));
    assert!(matches!(a.constraint.raw_expr.as_ref(), Node::AExpr(_)));
    assert!(!a.constraint.deferrable);
    assert!(!a.constraint.skip_validation);

    let t = roundtrip_canonical(
        "CREATE ASSERTION s.a1 CHECK (x > 0) DEFERRABLE INITIALLY DEFERRED NOT VALID",
    );
    let Node::CreateAssertionStmt(a) = stmt(&t) else {
        panic!("expected CreateAssertionStmt");
    };
    assert_eq!(a.constraint.conname.as_deref(), Some("s.a1"));
    assert!(a.constraint.deferrable);
    assert!(a.constraint.initdeferred);
    assert!(a.constraint.skip_validation);
    assert!(!a.constraint.initially_valid);

    // 非 canonical：仅 INITIALLY DEFERRED（上游位语义 deferrable=true）。
    let t = roundtrip_canonical("CREATE ASSERTION a2 CHECK (TRUE) DEFERRABLE");
    let Node::CreateAssertionStmt(a) = stmt(&t) else {
        panic!("expected CreateAssertionStmt");
    };
    assert!(a.constraint.deferrable);
    assert!(!a.constraint.initdeferred);
}

// ------------------------------------------------------------ ALTER TYPE SET / DEPENDS

#[test]
fn alter_type_set_and_depends_forms() {
    let t = roundtrip_canonical("ALTER TYPE mytype SET (n_distinct = 1, n_distinct_inherited = NONE)");
    let Node::AlterTypeStmt(a) = stmt(&t) else {
        panic!("expected AlterTypeStmt");
    };
    assert_eq!(a.type_name.len(), 1);
    assert_eq!(a.options.len(), 2);
    let Node::DefElem(d0) = &a.options[0] else {
        panic!("option 0");
    };
    assert_eq!(d0.defname, "n_distinct");
    assert!(matches!(d0.arg.as_ref(), Node::AConst(c) if c.ival == 1));
    let Node::DefElem(d1) = &a.options[1] else {
        panic!("option 1");
    };
    assert_eq!(d1.defname, "n_distinct_inherited");
    assert!(d1.arg.is_empty());

    assert_canonical(
        "ALTER TYPE s.ty1 SET (a = 1, b = 'x')",
        "ALTER TYPE s.ty1 SET (a = 1, b = 'x')",
    );

    for (sql, ty, expect_rel) in [
        (
            "ALTER FUNCTION f(INTEGER) DEPENDS ON EXTENSION ext1",
            ObjectType::Function,
            false,
        ),
        (
            "ALTER FUNCTION f(INTEGER) NO DEPENDS ON EXTENSION ext1",
            ObjectType::Function,
            false,
        ),
        (
            "ALTER PROCEDURE p(INTEGER) DEPENDS ON EXTENSION ext1",
            ObjectType::Procedure,
            false,
        ),
        (
            "ALTER ROUTINE r(INTEGER, TEXT) DEPENDS ON EXTENSION ext1",
            ObjectType::Routine,
            false,
        ),
        (
            "ALTER MATERIALIZED VIEW mv1 DEPENDS ON EXTENSION ext1",
            ObjectType::MatView,
            true,
        ),
        (
            "ALTER MATERIALIZED VIEW mv1 NO DEPENDS ON EXTENSION ext1",
            ObjectType::MatView,
            true,
        ),
        (
            "ALTER INDEX i1 DEPENDS ON EXTENSION ext1",
            ObjectType::Index,
            true,
        ),
        (
            "ALTER INDEX s.i1 NO DEPENDS ON EXTENSION ext1",
            ObjectType::Index,
            true,
        ),
        (
            "ALTER TRIGGER tr1 ON t1 DEPENDS ON EXTENSION ext1",
            ObjectType::Trigger,
            true,
        ),
    ] {
        let t = roundtrip_canonical(sql);
        let Node::AlterObjectDependsStmt(d) = stmt(&t) else {
            panic!("expected AlterObjectDependsStmt for {sql}");
        };
        assert_eq!(d.object_type, ty, "{sql}");
        assert_eq!(d.extname, "ext1", "{sql}");
        assert_eq!(d.remove, sql.contains("NO DEPENDS"), "{sql}");
        if expect_rel {
            assert!(matches!(d.relation.as_ref(), Node::RangeVar(_)), "{sql}");
        } else {
            assert!(matches!(d.object.as_ref(), Node::ObjectWithArgs(_)), "{sql}");
        }
    }
}

// ------------------------------------------------------------ TABLESAMPLE

#[test]
fn tablesample_forms() {
    let t = roundtrip_canonical("SELECT * FROM t1 TABLESAMPLE system (10)");
    let Node::SelectStmt(sel) = stmt(&t) else {
        panic!("expected SelectStmt");
    };
    let Node::RangeTableSample(ts) = &sel.from_clause[0] else {
        panic!("expected RangeTableSample, got {:?}", sel.from_clause[0]);
    };
    let Node::RangeVar(rel) = ts.relation.as_ref() else {
        panic!("expected RangeVar relation");
    };
    assert_eq!(rel.relname, "t1");
    assert_eq!(ts.method.len(), 1);
    assert_eq!(ts.args.len(), 1);
    assert!(ts.repeatable.is_empty());
    assert_eq!(ts.location, 29);

    let t = roundtrip_canonical(
        "SELECT * FROM s.t1 AS x TABLESAMPLE bernoulli (50, 1) REPEATABLE (42)",
    );
    let Node::SelectStmt(sel) = stmt(&t) else {
        panic!("expected SelectStmt");
    };
    let Node::RangeTableSample(ts) = &sel.from_clause[0] else {
        panic!("expected RangeTableSample");
    };
    let Node::RangeVar(rel) = ts.relation.as_ref() else {
        panic!("expected RangeVar");
    };
    assert_eq!(rel.schemaname.as_deref(), Some("s"));
    assert_eq!(rel.relname, "t1");
    assert_eq!(rel.alias.as_ref().map(|a| a.aliasname.as_str()), Some("x"));
    assert_eq!(ts.args.len(), 2);
    assert!(!ts.repeatable.is_empty());
    assert_eq!(ts.location, 36);

    let t = roundtrip_canonical("SELECT * FROM t1 TABLESAMPLE s.system (1)");
    let Node::SelectStmt(sel) = stmt(&t) else {
        panic!("expected SelectStmt");
    };
    let Node::RangeTableSample(ts) = &sel.from_clause[0] else {
        panic!("expected RangeTableSample");
    };
    assert_eq!(ts.method.len(), 2);

    // 参与 JOIN/子查询等 FROM 项链。
    roundtrip_canonical(
        "SELECT * FROM t1 TABLESAMPLE system (1) JOIN t2 ON t1.id = t2.id",
    );
    roundtrip_canonical("SELECT * FROM (SELECT * FROM t1 TABLESAMPLE system (1)) AS q");
}

// ------------------------------------------------------------ 负例 / 保留拒绝 / 体积

#[test]
fn negative_spans_and_kept_rejects() {
    // CREATE EXTENSION FROM（见上）；补几条语法/语义拒绝。
    let (msg, s, e) = syntax_error("COMMENT ON TABLE");
    assert!(msg.starts_with("syntax error"), "{msg}");
    assert_eq!((s, e), (11, 16));

    let (msg, s, e) = syntax_error("DROP ROLE");
    assert!(msg.starts_with("syntax error"), "{msg}");
    assert_eq!((s, e), (5, 9));

    let (msg, _, _) = syntax_error("CREATE FOREIGN TABLE ft1 (a INTEGER)");
    assert!(msg.starts_with("syntax error"), "{msg}");

    let (msg, _, _) = syntax_error("ALTER GROUP g1 ADD USER");
    assert!(msg.starts_with("syntax error"), "{msg}");

    let (msg, _, _) = syntax_error("ALTER DOMAIN d1 DROP CONSTRAINT");
    assert!(msg.starts_with("syntax error"), "{msg}");

    let (msg, _, _) = syntax_error("CREATE ASSERTION a1 CHECK");
    assert!(msg.starts_with("syntax error"), "{msg}");

    let (msg, _, _) = syntax_error("SELECT * FROM t TABLESAMPLE system");
    assert!(msg.starts_with("syntax error"), "{msg}");

    // 仍然拒绝的相邻家族（不被本片放行）：
    let (msg, s, e) = syntax_error("CREATE CONVERSION c1 FOR 'UTF8' TO 'LATIN1' FROM f1");
    assert_eq!(msg, "CREATE CONVERSION is not supported");
    assert_eq!((s, e), (0, 51));

    let (msg, s, e) = syntax_error("DROP CONVERSION conv1");
    assert_eq!(msg, "only DROP TABLE/VIEW/INDEX/SEQUENCE/STATISTICS is supported");
    assert_eq!((s, e), (5, 15));

    let (msg, s, e) = syntax_error("DROP TYPE ty1");
    assert_eq!(msg, "only DROP TABLE is supported");
    assert_eq!((s, e), (5, 9));

    let (msg, s, e) = syntax_error("DROP DOMAIN d1");
    assert_eq!(msg, "only DROP TABLE is supported");
    assert_eq!((s, e), (5, 11));

    let (msg, _, _) = syntax_error("SELECT * FROM XMLTABLE('/r' PASSING 1 COLUMNS a TEXT)");
    assert_eq!(msg, "XMLTABLE in FROM is not supported");

    let (msg, s, e) = syntax_error("ALTER TABLE t1 ALTER COLUMN c1 SET STATISTICS 100");
    assert_eq!(msg, "ALTER TABLE subcommand is not supported");
    assert_eq!((s, e), (15, 49));
}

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

// ------------------------------------------------------------ 栈探针（PA9 帧恒定 64 KiB）

#[test]
#[ignore = "stack probe: run with PROBE_CASE=select|comment|domain|foreign|tablesample PROBE_KB=<n> -- --ignored"]
fn stack_frame_probe() {
    let kb: usize = std::env::var("PROBE_KB")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(2048);
    let case = std::env::var("PROBE_CASE").unwrap_or_else(|_| "select".into());
    let sql = match case.as_str() {
        "select" => "SELECT a + b * c FROM t1 JOIN t2 ON t1.id = t2.id WHERE t1.x IN (1, 2, 3) GROUP BY a, b ORDER BY a DESC LIMIT 10".to_string(),
        "comment" => {
            let mut objs = Vec::new();
            for i in 0..20 {
                objs.push(format!("TABLE t{i}"));
            }
            let mut sqls = Vec::new();
            for (i, obj) in objs.iter().enumerate() {
                if let Some(rest) = obj.strip_prefix("TABLE ") {
                    sqls.push(format!("COMMENT ON TABLE {rest} IS 'c{i}'"));
                }
            }
            sqls.join("; ")
        }
        "domain" => {
            let mut cols = Vec::new();
            for i in 0..20 {
                cols.push(format!("CONSTRAINT c{i} CHECK (VALUE > {i})"));
            }
            format!("CREATE DOMAIN big AS INTEGER {}", cols.join(" "))
        }
        "foreign" => {
            let mut cols = Vec::new();
            for i in 0..20 {
                cols.push(format!("c{i} INTEGER"));
            }
            format!(
                "CREATE FOREIGN TABLE big ({}) SERVER srv OPTIONS (a '1', b '2')",
                cols.join(", ")
            )
        }
        "tablesample" => {
            let mut args = Vec::new();
            for i in 0..20 {
                args.push(i.to_string());
            }
            format!(
                "SELECT * FROM t1 TABLESAMPLE system ({}) REPEATABLE (42)",
                args.join(", ")
            )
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
