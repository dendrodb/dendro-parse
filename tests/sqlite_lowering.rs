//! P0（C2=B）SQLite sltAST → dendro-ir lowering（dendro-parse 侧）。
//!
//! 本文件只做**自包含**断言（verify + 形状/属性 + 显式 Unsupported）；
//! 与 v1 `parse_batch`+`build_plan` 的差分奇偶仍留在 dendro-sql（需要 sqlparser）。
//! 支持子集与 dendro-sql `sqlite_frontend` 对齐；不支持项必须响亮。

use dendro_ir::{verify, Attr, Module, Operation, ValueId};
use dendro_parse::lowering::sqlite::parse_sqlite_to_ssa;

fn lower(sql: &str) -> (Module, ValueId) {
    let (module, root) =
        parse_sqlite_to_ssa(sql).unwrap_or_else(|e| panic!("lower failed for `{sql}`: {e}"));
    verify(&module).unwrap_or_else(|errors| panic!("SSA does not verify for `{sql}`: {errors:?}"));
    (module, root)
}

fn op_names(module: &Module) -> Vec<&str> {
    module.ops.iter().map(|op| op.name.as_str()).collect()
}

fn strip<'a>(op: &'a Operation, key: &str) -> &'a str {
    match op.attrs.get(key) {
        Some(Attr::Str(v)) => v,
        other => panic!("expected Str attr `{key}`, got {other:?}"),
    }
}

fn find<'a>(module: &'a Module, name: &str) -> &'a Operation {
    module
        .ops
        .iter()
        .find(|op| op.name == name)
        .unwrap_or_else(|| panic!("missing op `{name}` in {:?}", op_names(module)))
}

#[test]
fn select_star_lowers_to_scan_project() {
    let (module, _root) = lower("SELECT * FROM t");
    assert!(op_names(&module).contains(&"std.scan"));
    let project = find(&module, "std.project");
    assert_eq!(project.attrs.get("wildcard"), Some(&Attr::Bool(true)));
}

#[test]
fn projection_names_and_aliases() {
    let (module, _root) = lower("SELECT abs(x), t.id, y AS n FROM t");
    let project = find(&module, "std.project");
    assert_eq!(strip(project, "names.0"), "abs(x)");
    assert_eq!(strip(project, "names.1"), "t.id");
    assert_eq!(strip(project, "names.2"), "n");
}

#[test]
fn where_comparison_and_null_test() {
    let (module, _root) = lower("SELECT * FROM t WHERE id = 1 AND name IS NULL");
    assert!(op_names(&module).contains(&"std.filter"));
    assert!(op_names(&module).contains(&"std.compare"));
    assert!(op_names(&module).contains(&"std.logic"));
    assert!(op_names(&module).contains(&"std.is_null"));
    assert!(!op_names(&module).contains(&"std.binary"));
}

#[test]
fn unary_and_boolean_literals_use_new_std_ops() {
    let (module, _root) = lower("SELECT -a, TRUE, NOT b FROM t");
    let names = op_names(&module);
    assert!(names.contains(&"std.neg"));
    assert!(names.contains(&"std.bool_literal"));
    assert!(names.contains(&"std.not"));
    assert!(!names.contains(&"std.unary"));
    assert!(!names.contains(&"std.const"));
    let field = find(&module, "std.field");
    assert_eq!(field.operands.len(), 1, "std.field binds its input relation");
}

#[test]
fn group_by_aggregate_count_star_display() {
    let (module, _root) = lower("SELECT k, count(*) FROM t GROUP BY k");
    let agg = find(&module, "std.aggregate");
    assert_eq!(strip(agg, "aggs.0.func"), "count");
    assert_eq!(strip(agg, "aggs.0.display"), "count(*)");
    assert_eq!(agg.attrs.get("aggs.0.is_star"), Some(&Attr::Bool(true)));
}

#[test]
fn aggregate_count_distinct_display() {
    let (module, _root) = lower("SELECT count(DISTINCT x) FROM t");
    let agg = find(&module, "std.aggregate");
    assert_eq!(strip(agg, "aggs.0.display"), "count(DISTINCT x)");
    assert_eq!(agg.attrs.get("aggs.0.distinct"), Some(&Attr::Bool(true)));
}

#[test]
fn join_and_order_limit() {
    let (module, _root) =
        lower("SELECT * FROM a JOIN b ON a.id = b.id ORDER BY a.id DESC LIMIT 3");
    assert!(op_names(&module).contains(&"std.join"));
    assert!(op_names(&module).contains(&"std.sort"));
    assert!(op_names(&module).contains(&"std.limit"));
}

#[test]
fn unsupported_is_explicit() {
    for (sql, needle) in [
        ("SELECT * FROM t WHERE x IN (SELECT y FROM u)", "IN (SELECT"),
        ("SELECT count(*) OVER () FROM t", "window"),
        ("SELECT total(x) FROM t", "total"),
    ] {
        let err = parse_sqlite_to_ssa(sql)
            .err()
            .unwrap_or_else(|| panic!("expected `{sql}` to be rejected"));
        assert!(
            err.contains(needle),
            "error for `{sql}` should mention `{needle}`, got: {err}"
        );
    }
}

#[test]
fn empty_query_is_explicit_error() {
    assert!(parse_sqlite_to_ssa("").is_err());
}

#[test]
fn window_shapes_do_not_panic() {
    // 回归：此前 `WINDOW` 相关输入会 panic（窗口定义值 / 词法器空尾越界）。
    for sql in [
        "SELECT * FROM t WINDOW w AS ()",
        "SELECT count(*) FROM t WINDOW",
    ] {
        let r = std::panic::catch_unwind(|| parse_sqlite_to_ssa(sql));
        assert!(r.is_ok(), "parser/lowering panicked for `{sql}`");
    }
    // 命名窗口子句不被 P3a 支持：必须响亮失败（非 panic）。
    assert!(parse_sqlite_to_ssa("SELECT * FROM t WINDOW w AS ()").is_err());
}

// ---------------------------------------------------------------------------
// C2=B / C4：元数据驱动改写（唯一键覆盖 → DISTINCT 消除），保守边界
// ---------------------------------------------------------------------------

mod meta_rewrite {
    use dendro_ir::meta::{
        ColumnDef, InMemoryCatalog, IndexDef, IndexMethod, MetaProvider, Nullable, Scope, SqlType,
        TableDef, TableName,
    };
    use dendro_ir::Module;
    use dendro_parse::lowering::sqlite::parse_sqlite_to_ssa_with_meta;

    fn col(name: &str, ty: SqlType, nullable: bool) -> ColumnDef {
        ColumnDef {
            name: name.into(),
            ty,
            raw: None,
            nullable: if nullable { Nullable::Yes } else { Nullable::No },
            default: None,
            generated: false,
            collation: None,
        }
    }

    fn catalog() -> InMemoryCatalog {
        let mut cat = InMemoryCatalog::new(true);
        cat.put_table(TableDef {
            name: TableName::simple("users"),
            scope: Scope::Shared,
            columns: vec![
                col("id", SqlType::Int { bits: 64, signed: true }, false),
                col("name", SqlType::Text { max: None, padded: false }, true),
                col("a", SqlType::Int { bits: 64, signed: true }, true),
                col("b", SqlType::Int { bits: 64, signed: true }, true),
            ],
            constraints: dendro_ir::meta::TableConstraints::default(),
            primary_key: vec!["id".into()],
            primary_key_provenance: dendro_ir::meta::ConstraintProvenance::PhysicalEnforced,
            indexes: vec![
                IndexDef {
                    name: "users_ab".into(),
                    columns: vec!["a".into(), "b".into()],
                    unique: true,
                    method: IndexMethod::BTree,
                    provenance: dendro_ir::meta::ConstraintProvenance::PhysicalEnforced,
                },
                IndexDef {
                    name: "users_name".into(),
                    columns: vec!["name".into()],
                    unique: false,
                    method: IndexMethod::BTree,
                    provenance: dendro_ir::meta::ConstraintProvenance::PhysicalEnforced,
                },
            ],
            value_types: vec![],
            ext_fields: vec![],
            checks: vec![],
            sources: vec!["introspect:sqlite".into()],
        });
        cat
    }

    fn has_distinct(module: &Module) -> bool {
        module.ops.iter().any(|op| op.name == "std.distinct")
    }

    fn lower(sql: &str, meta: &dyn MetaProvider) -> Module {
        parse_sqlite_to_ssa_with_meta(sql, meta)
            .unwrap_or_else(|e| panic!("lower failed for `{sql}`: {e}"))
            .0
    }

    #[test]
    fn pk_covered_distinct_is_eliminated() {
        let cat = catalog();
        assert!(!has_distinct(&lower("SELECT DISTINCT id FROM users", &cat)));
        assert!(!has_distinct(&lower("SELECT DISTINCT * FROM users", &cat)));
        assert!(!has_distinct(&lower(
            "SELECT DISTINCT id, name FROM users",
            &cat
        )));
    }

    #[test]
    fn unique_index_covered_distinct_is_eliminated() {
        let cat = catalog();
        assert!(!has_distinct(&lower("SELECT DISTINCT a, b FROM users", &cat)));
    }

    #[test]
    fn non_covered_or_unknown_keeps_distinct() {
        let cat = catalog();
        assert!(has_distinct(&lower("SELECT DISTINCT name FROM users", &cat)));
        assert!(has_distinct(&lower("SELECT DISTINCT a FROM users", &cat)));
        // 表达式投影不贡献“纯列”，保守保留
        assert!(has_distinct(&lower("SELECT DISTINCT a + b FROM users", &cat)));
        // 未知表 fail-safe
        assert!(has_distinct(&lower("SELECT DISTINCT id FROM nope", &cat)));
    }

    #[test]
    fn joins_and_nometa_keep_distinct() {
        let cat = catalog();
        assert!(has_distinct(&lower(
            "SELECT DISTINCT users.id FROM users JOIN t ON users.id = t.id",
            &cat
        )));
        // 无 meta 路径行为不变（R6）
        let m = dendro_parse::lowering::sqlite::parse_sqlite_to_ssa(
            "SELECT DISTINCT id FROM users",
        )
        .unwrap()
        .0;
        assert!(has_distinct(&m));
    }
}

// ---------------------------------------------------------------------------
// 元数据驱动改写：LEFT JOIN 消除（右表唯一匹配 + 列未被引用）
// ---------------------------------------------------------------------------

mod join_elim {
    use dendro_ir::meta::{
        ColumnDef, InMemoryCatalog, IndexDef, IndexMethod, MetaProvider, Nullable, Scope, SqlType,
        TableDef, TableName,
    };
    use dendro_ir::Module;
    use dendro_parse::lowering::sqlite::parse_sqlite_to_ssa_with_meta;

    fn col(name: &str, ty: SqlType, nullable: bool) -> ColumnDef {
        ColumnDef {
            name: name.into(),
            ty,
            raw: None,
            nullable: if nullable { Nullable::Yes } else { Nullable::No },
            default: None,
            generated: false,
            collation: None,
        }
    }

    fn null_int() -> SqlType {
        SqlType::Int { bits: 64, signed: true }
    }

    fn catalog() -> InMemoryCatalog {
        let mut cat = InMemoryCatalog::new(true);
        cat.put_table(TableDef {
            name: TableName::simple("users"),
            scope: Scope::Shared,
            columns: vec![col("id", null_int(), false), col("name", SqlType::Text { max: None, padded: false }, true)],
            constraints: dendro_ir::meta::TableConstraints::default(),
            primary_key: vec!["id".into()],
            primary_key_provenance: dendro_ir::meta::ConstraintProvenance::PhysicalEnforced,
            indexes: vec![],
            value_types: vec![],
            ext_fields: vec![],
            checks: vec![],
            sources: vec!["introspect:sqlite".into()],
        });
        cat.put_table(TableDef {
            name: TableName::simple("profiles"),
            scope: Scope::Shared,
            columns: vec![
                col("id", null_int(), false),
                col("user_id", null_int(), false),
                col("kind", null_int(), true),
                col("bio", SqlType::Text { max: None, padded: false }, true),
            ],
            constraints: dendro_ir::meta::TableConstraints::default(),
            primary_key: vec!["id".into()],
            primary_key_provenance: dendro_ir::meta::ConstraintProvenance::PhysicalEnforced,
            indexes: vec![
                IndexDef {
                    name: "profiles_user".into(),
                    columns: vec!["user_id".into()],
                    unique: true,
                    method: IndexMethod::BTree,
                    provenance: dendro_ir::meta::ConstraintProvenance::PhysicalEnforced,
                },
                IndexDef {
                    name: "profiles_kind".into(),
                    columns: vec!["kind".into()],
                    unique: false,
                    method: IndexMethod::BTree,
                    provenance: dendro_ir::meta::ConstraintProvenance::PhysicalEnforced,
                },
            ],
            value_types: vec![],
            ext_fields: vec![],
            checks: vec![],
            sources: vec!["introspect:sqlite".into()],
        });
        cat
    }

    fn has_join(module: &Module) -> bool {
        module.ops.iter().any(|op| op.name == "std.join")
    }

    fn lower(sql: &str, meta: &dyn MetaProvider) -> Module {
        parse_sqlite_to_ssa_with_meta(sql, meta)
            .unwrap_or_else(|e| panic!("lower failed for `{sql}`: {e}"))
            .0
    }

    #[test]
    fn unused_unique_left_join_is_eliminated() {
        let cat = catalog();
        let m = lower("SELECT users.id FROM users LEFT JOIN profiles ON users.id = profiles.user_id", &cat);
        assert!(!has_join(&m), "expected LEFT JOIN elimination");
    }

    #[test]
    fn used_right_column_keeps_join() {
        let cat = catalog();
        let m = lower(
            "SELECT users.id, profiles.bio FROM users LEFT JOIN profiles ON users.id = profiles.user_id",
            &cat,
        );
        assert!(has_join(&m));
    }

    #[test]
    fn non_unique_right_key_keeps_join() {
        let cat = catalog();
        let m = lower(
            "SELECT users.id FROM users LEFT JOIN profiles ON users.id = profiles.kind",
            &cat,
        );
        assert!(has_join(&m));
    }

    #[test]
    fn inner_join_and_wildcard_keep_join() {
        let cat = catalog();
        assert!(has_join(&lower(
            "SELECT users.id FROM users JOIN profiles ON users.id = profiles.user_id",
            &cat
        )));
        assert!(has_join(&lower(
            "SELECT * FROM users LEFT JOIN profiles ON users.id = profiles.user_id",
            &cat
        )));
    }

    #[test]
    fn ambiguous_unqualified_reference_keeps_join() {
        let cat = catalog();
        // `bio` 与右表列同名（未限定）：可能指右表 → 保守保留。
        assert!(has_join(&lower(
            "SELECT bio FROM users LEFT JOIN profiles ON users.id = profiles.user_id",
            &cat
        )));
    }
}

mod predicate_simplify {
    use dendro_ir::Module;
    use dendro_parse::lowering::sqlite::parse_sqlite_to_ssa;

    fn lower(sql: &str) -> Module {
        parse_sqlite_to_ssa(sql)
            .unwrap_or_else(|e| panic!("lower failed for `{sql}`: {e}"))
            .0
    }

    fn has_filter(m: &Module) -> bool {
        m.ops.iter().any(|o| o.name == "std.filter")
    }

    #[test]
    fn trivially_true_filters_are_dropped() {
        assert!(!has_filter(&lower("SELECT * FROM t WHERE 1=1")));
        assert!(!has_filter(&lower("SELECT * FROM t WHERE TRUE")));
        assert!(!has_filter(&lower("SELECT * FROM t WHERE 1=1 AND TRUE")));
    }

    #[test]
    fn mixed_conjuncts_are_kept_after_simplification() {
        let m = lower("SELECT * FROM t WHERE 1=1 AND x = 2");
        assert!(has_filter(&m));
        // 假常量必须保留（不改变语义）
        assert!(has_filter(&lower("SELECT * FROM t WHERE 1=2")));
    }
}

mod case_expr {
    use dendro_ir::{Attr, Module};
    use dendro_parse::lowering::sqlite::parse_sqlite_to_ssa;

    fn lower(sql: &str) -> Module {
        parse_sqlite_to_ssa(sql)
            .unwrap_or_else(|e| panic!("lower failed for `{sql}`: {e}"))
            .0
    }

    fn case_op(m: &Module) -> &dendro_ir::Operation {
        m.ops
            .iter()
            .find(|o| o.name == "std.case")
            .expect("std.case op")
    }

    #[test]
    fn searched_case_lowers() {
        let m = lower("SELECT CASE WHEN x > 0 THEN 1 ELSE 0 END FROM t");
        let op = case_op(&m);
        assert_eq!(op.attrs.get("operand"), Some(&Attr::Bool(false)));
        assert_eq!(op.attrs.get("when_count"), Some(&Attr::Int(1)));
        assert_eq!(op.attrs.get("has_else"), Some(&Attr::Bool(true)));
    }

    #[test]
    fn operand_case_without_else_lowers() {
        let m = lower("SELECT CASE x WHEN 1 THEN 'a' END FROM t");
        let op = case_op(&m);
        assert_eq!(op.attrs.get("operand"), Some(&Attr::Bool(true)));
        assert_eq!(op.attrs.get("has_else"), Some(&Attr::Bool(false)));
    }
}

mod cast_expr {
    use dendro_ir::Attr;
    use dendro_parse::lowering::sqlite::parse_sqlite_to_ssa;

    #[test]
    fn cast_lowers_with_canonical_type_text() {
        let (m, _) = parse_sqlite_to_ssa("SELECT CAST(x AS varchar(10)) FROM t").unwrap();
        let op = m
            .ops
            .iter()
            .find(|o| o.name == "std.cast")
            .expect("std.cast");
        assert_eq!(op.attrs.get("kind"), Some(&Attr::Str("cast".into())));
        assert_eq!(
            op.attrs.get("target_type"),
            Some(&Attr::Str("VARCHAR(10)".into()))
        );
        // dendro-ir execution lowering still reads the legacy alias.
        assert_eq!(
            op.attrs.get("data_type"),
            Some(&Attr::Str("VARCHAR(10)".into()))
        );
    }
}

mod compound {
    use dendro_ir::{Attr, Module};
    use dendro_parse::lowering::sqlite::parse_sqlite_to_ssa;

    #[test]
    fn union_lowers_to_setop() {
        let (m, _) = parse_sqlite_to_ssa("SELECT 1 UNION ALL SELECT 2").unwrap();
        let op = m
            .ops
            .iter()
            .find(|o| o.name == "std.setop")
            .expect("std.setop");
        assert_eq!(op.attrs.get("kind"), Some(&Attr::Str("union".into())));
        assert_eq!(op.attrs.get("all"), Some(&Attr::Bool(true)));
        assert_eq!(op.operands.len(), 2);
    }

    #[test]
    fn compound_keeps_outer_order_limit() {
        let (m, _): (Module, _) =
            parse_sqlite_to_ssa("SELECT 1 UNION SELECT 2 ORDER BY 1 LIMIT 1").unwrap();
        assert!(m.ops.iter().any(|o| o.name == "std.setop"));
        assert!(m.ops.iter().any(|o| o.name == "std.sort"));
        assert!(m.ops.iter().any(|o| o.name == "std.limit"));
    }
}

mod cte {
    use dendro_ir::{Attr, Module};
    use dendro_parse::lowering::sqlite::parse_sqlite_to_ssa;

    #[test]
    fn simple_cte_lowers_to_std_cte() {
        let (m, _): (Module, _) =
            parse_sqlite_to_ssa("WITH w AS (SELECT id FROM t) SELECT * FROM w").unwrap();
        let op = m
            .ops
            .iter()
            .find(|o| o.name == "std.cte")
            .expect("std.cte");
        assert_eq!(op.attrs.get("name"), Some(&Attr::Str("w".into())));
        assert!(op.operands.is_empty(), "std.cte body is a region, not an operand");
        assert_eq!(op.regions.len(), 1);
        let body = &m.regions[op.regions[0].0 as usize];
        assert_eq!(body.blocks.len(), 1);
        let block = &m.blocks[body.blocks[0].0 as usize];
        assert!(block
            .ops
            .iter()
            .any(|op_id| m.ops[op_id.0 as usize].name == "std.return"));
    }

    #[test]
    fn cte_with_column_aliases_and_chain() {
        let (m, _): (Module, _) = parse_sqlite_to_ssa(
            "WITH a(x) AS (SELECT 1), b AS (SELECT x FROM a) SELECT * FROM b",
        )
        .unwrap();
        let ctes: Vec<_> = m.ops.iter().filter(|o| o.name == "std.cte").collect();
        assert_eq!(ctes.len(), 2);
        assert!(ctes.iter().any(|o| {
            o.attrs.get("name") == Some(&Attr::Str("a".into()))
                && o.attrs.get("names.0") == Some(&Attr::Str("x".into()))
        }));
    }
}
