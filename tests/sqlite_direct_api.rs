//! SQLite 直连 API（无 wire/不走网关）：顶层 `dendro_parse::sqlite` 门面测试。

use dendro_parse::sqlite::{self, unparse, unparse_batch};

#[test]
fn direct_parse_unparse_and_lower() {
    let sql = "SELECT a, b + 1 AS x FROM t WHERE id = 1 ORDER BY a DESC LIMIT 5";
    let batch = sqlite::parse(sql).expect("direct SQLite parse");
    assert!(!batch.stmts.is_empty());

    let canonical = unparse(&batch);
    let canonical2 = unparse_batch(&batch);
    assert_eq!(canonical, canonical2);
    let reparsed = sqlite::parse(&canonical).expect("canonical reparse");
    assert_eq!(unparse(&reparsed), canonical, "canonical unparse must be a fixed point");

    let (module, _root) = sqlite::parse_sqlite_to_ssa(sql).expect("direct SQLite lowering");
    dendro_ir::verify(&module).expect("direct SQLite SSA verifies");
    assert!(module.ops.iter().any(|op| op.name == "std.scan"));
    assert!(module.ops.iter().any(|op| op.name == "std.project"));
}

#[test]
fn direct_parse_errors_carry_positions() {
    let err = sqlite::parse("SELECT * FROM").expect_err("incomplete input must fail");
    let span = err.span();
    assert!(span.end.offset <= "SELECT * FROM".len());
    assert!(format!("{err}").contains("incomplete input"), "got: {err}");
}

#[test]
fn unsupported_direct_boundary_is_loud() {
    // 冻结边界（vtab）必须显式 Unsupported，携带产生式名。
    match sqlite::parse("CREATE VIRTUAL TABLE t USING module(a, b)") {
        Err(dendro_parse::ParseError::Unsupported { production, .. }) => {
            assert!(production.starts_with("create_vtab") || production.starts_with("vtab"));
        }
        other => panic!("expected Unsupported, got {other:?}"),
    }
}

#[test]
fn direct_lower_with_meta_entry_compiles() {
    use dendro_ir::meta::{InMemoryCatalog, MetaProvider};
    let catalog = InMemoryCatalog::new(true);
    let catalog_ref: &dyn MetaProvider = &catalog;
    // 空 catalog 也走同一入口（未知表保守不改写），验证门面 re-export 可用。
    let (_module, _root) = sqlite::parse_sqlite_to_ssa_with_meta(
        "SELECT DISTINCT a FROM t",
        catalog_ref,
    )
    .expect("lower with meta");
}
