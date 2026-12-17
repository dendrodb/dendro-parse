//! Stage-4 optimizer provenance gate: only physically enforced, local unique
//! facts may trigger DISTINCT or LEFT JOIN elimination rewrites.

use dendro_ir::meta::{
    ColumnDef, ConstraintProvenance, InMemoryCatalog, IndexDef, IndexMethod, MetaProvider,
    Nullable, Scope, SqlType, TableDef, TableName,
};
use dendro_ir::Module;
use dendro_parse::lowering::sqlite::parse_sqlite_to_ssa_with_meta;

fn col(name: &str) -> ColumnDef {
    ColumnDef {
        name: name.into(),
        ty: SqlType::Int { bits: 64, signed: true },
        raw: None,
        nullable: Nullable::Yes,
        default: None,
        generated: false,
        collation: None,
    }
}

fn catalog(
    primary_key_provenance: ConstraintProvenance,
    index_provenance: ConstraintProvenance,
) -> InMemoryCatalog {
    let mut cat = InMemoryCatalog::new(true);
    cat.put_table(TableDef {
        name: TableName::simple("users"),
        scope: Scope::Shared,
        columns: vec![col("id"), col("a"), col("name")],
        constraints: Default::default(),
        primary_key: vec!["id".into()],
        primary_key_provenance,
        indexes: vec![IndexDef {
            name: "users_a".into(),
            columns: vec!["a".into()],
            unique: true,
            method: IndexMethod::BTree,
            provenance: index_provenance,
        }],
        value_types: vec![],
        ext_fields: vec![],
        checks: vec![],
        sources: vec!["introspect:sqlite".into()],
    });
    cat.put_table(TableDef {
        name: TableName::simple("profiles"),
        scope: Scope::Shared,
        columns: vec![col("id"), col("user_id"), col("bio")],
        constraints: Default::default(),
        primary_key: vec!["id".into()],
        primary_key_provenance,
        indexes: vec![IndexDef {
            name: "profiles_user".into(),
            columns: vec!["user_id".into()],
            unique: true,
            method: IndexMethod::BTree,
            provenance: index_provenance,
        }],
        value_types: vec![],
        ext_fields: vec![],
        checks: vec![],
        sources: vec!["introspect:sqlite".into()],
    });
    cat
}

fn lower(sql: &str, meta: &dyn MetaProvider) -> Module {
    parse_sqlite_to_ssa_with_meta(sql, meta)
        .unwrap_or_else(|error| panic!("lower `{sql}`: {error}"))
        .0
}

fn has_op(module: &Module, name: &str) -> bool {
    module.ops.iter().any(|op| op.name == name)
}

#[test]
fn physical_enforced_facts_still_enable_distinct_and_join_rewrites() {
    let meta = catalog(
        ConstraintProvenance::PhysicalEnforced,
        ConstraintProvenance::PhysicalEnforced,
    );
    assert!(!has_op(
        &lower("SELECT DISTINCT id FROM users", &meta),
        "std.distinct"
    ));
    assert!(!has_op(
        &lower("SELECT DISTINCT a FROM users", &meta),
        "std.distinct"
    ));
    assert!(!has_op(
        &lower(
            "SELECT users.id FROM users LEFT JOIN profiles ON users.id = profiles.user_id",
            &meta,
        ),
        "std.join"
    ));
}

#[test]
fn logical_and_inherited_facts_fail_closed_without_rewriting() {
    for (primary, index) in [
        (ConstraintProvenance::Logical, ConstraintProvenance::Logical),
        (ConstraintProvenance::Inherited, ConstraintProvenance::Inherited),
        (ConstraintProvenance::Logical, ConstraintProvenance::PhysicalEnforced),
        (ConstraintProvenance::PhysicalEnforced, ConstraintProvenance::Logical),
        (ConstraintProvenance::Inherited, ConstraintProvenance::PhysicalEnforced),
    ] {
        let meta = catalog(primary, index);
        // DISTINCT remains unless the specific projected key is safe.
        if primary != ConstraintProvenance::PhysicalEnforced {
            assert!(
                has_op(&lower("SELECT DISTINCT id FROM users", &meta), "std.distinct"),
                "unsafe primary key (`{primary:?}`) must not eliminate DISTINCT"
            );
            assert!(
                has_op(
                    &lower(
                        "SELECT users.id FROM users LEFT JOIN profiles ON users.id = profiles.id",
                        &meta,
                    ),
                    "std.join"
                ),
                "unsafe profile primary key (`{primary:?}`) must not eliminate LEFT JOIN"
            );
        }
        if index != ConstraintProvenance::PhysicalEnforced {
            assert!(
                has_op(&lower("SELECT DISTINCT a FROM users", &meta), "std.distinct"),
                "unsafe unique index (`{index:?}`) must not eliminate DISTINCT"
            );
            assert!(
                has_op(
                    &lower(
                        "SELECT users.id FROM users LEFT JOIN profiles ON users.id = profiles.user_id",
                        &meta,
                    ),
                    "std.join"
                ),
                "unsafe unique index (`{index:?}`) must not eliminate LEFT JOIN"
            );
        }
    }
}

#[test]
fn wildcard_distinct_requires_any_rewrite_safe_unique_key() {
    let mut meta = InMemoryCatalog::new(true);
    meta.put_table(TableDef {
        name: TableName::simple("unkeyed"),
        scope: Scope::Shared,
        columns: vec![col("id"), col("name")],
        constraints: Default::default(),
        primary_key: vec!["id".into()],
        primary_key_provenance: ConstraintProvenance::Logical,
        indexes: vec![IndexDef {
            name: "unkeyed_id".into(),
            columns: vec!["id".into()],
            unique: true,
            method: IndexMethod::BTree,
            provenance: ConstraintProvenance::Logical,
        }],
        value_types: vec![],
        ext_fields: vec![],
        checks: vec![],
        sources: vec!["file:model.yaml".into()],
    });
    assert!(has_op(&lower("SELECT DISTINCT * FROM unkeyed", &meta), "std.distinct"));
}
