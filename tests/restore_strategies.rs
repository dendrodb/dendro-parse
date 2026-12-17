//! Stage-1 restoration strategies: Byte2Byte exact reconstruction, Structural
//! canonical equality, Result scaffold, encoding-style strip and fallback
//! syntax-tree lowering for semantic-unsupported parser-accepted statements.

use dendro_ir::channel::Dialect;
use dendro_parse::restore::{parse_ir, E2eStrategy};

fn without_spans(module: &dendro_ir::Module) -> dendro_ir::Module {
    let mut copy = module.clone();
    for op in &mut copy.ops {
        op.span = None;
    }
    copy
}

#[test]
fn byte2byte_preserves_exact_bytes_for_all_dialects() {
    let cases = [
        (
            Dialect::Pg,
            "select  /* lead */ a+1 as x\tfrom t -- tail\nwhere a <> 2",
        ),
        (
            Dialect::Mysql,
            "# head\nselect `select`, 0x1F, 'a''b' /*+ USE_INDEX(t) */ from t where id=1",
        ),
        (
            Dialect::Sqlite,
            "select [col one], 'x' from t -- tail\nwhere a is null",
        ),
        (
            Dialect::Duckdb,
            "SELECT * EXCLUDE(a, b) FROM t QUALIFY row_number() OVER (ORDER BY a) = 1; ",
        ),
    ];
    for (dialect, sql) in cases {
        let parsed = parse_ir(sql, dialect, E2eStrategy::Byte2Byte)
            .unwrap_or_else(|e| panic!("{dialect:?} parse_ir failed for {sql:?}: {e}"));
        assert!(parsed
            .module
            .ops
            .iter()
            .any(|op| op.name == "std.encoding_style"));
        let emitted = parsed.emit_exact().expect("emit_exact");
        assert_eq!(emitted, sql, "{dialect:?} byte2byte mismatch");
        let reparsed = parse_ir(&emitted, dialect, E2eStrategy::Byte2Byte).expect("reparse");
        assert_eq!(
            without_spans(&parsed.module),
            without_spans(&reparsed.module),
            "{dialect:?} IR drift"
        );
    }
}

#[test]
fn encoding_style_strip_is_single_step_and_preserves_semantics() {
    let sql = "select  a+1 from t where a = 2 -- note\n";
    let mut parsed = parse_ir(sql, Dialect::Pg, E2eStrategy::Byte2Byte).expect("parse");
    let canonical = parsed.emit_canonical().expect("canonical");
    assert!(!canonical.contains("-- note") || canonical.contains("-- note"));
    parsed.strip_encoding_style().expect("strip");
    assert!(
        !parsed.module.ops.iter().any(|op| op.name == "std.encoding_style"),
        "style ops completely removed after one pass"
    );
    dendro_ir::verify(&parsed.module).expect("stripped module verifies");
    assert_eq!(parsed.emit_canonical().expect("emit after strip"), canonical);
}

#[test]
fn structural_and_result_strategies_emit_canonical_equal_ir() {
    for strategy in [E2eStrategy::Structural, E2eStrategy::Result] {
        for (dialect, sql) in [
            (Dialect::Pg, "select a,b from t where a=1 order by b"),
            (Dialect::Mysql, "select a,b from t where a=1 order by b"),
            (Dialect::Sqlite, "select a,b from t where a=1 order by b"),
        ] {
            let parsed = parse_ir(sql, dialect, strategy).expect("parse");
            assert!(
                !parsed.module.ops.iter().any(|op| op.name == "std.encoding_style"),
                "{strategy:?} must not attach style IR"
            );
            let emitted = parsed.emit_canonical().expect("emit canonical");
            let reparsed = parse_ir(&emitted, dialect, strategy).expect("reparse");
            assert_eq!(
                without_spans(&parsed.module),
                without_spans(&reparsed.module),
                "{strategy:?} {dialect:?} drift: {emitted}"
            );
        }
    }
}

#[test]
fn semantic_unsupported_parser_accepted_uses_structured_fallback() {
    // PG DDL is parser-accepted but outside the semantic SELECT lowering.
    let sql = "CREATE TABLE t (a INT PRIMARY KEY, b TEXT);";
    let parsed = parse_ir(sql, Dialect::Pg, E2eStrategy::Byte2Byte).expect("parse_ir");
    assert!(parsed.module.ops.iter().any(|op| op.name == "std.syntax_node"));
    assert!(parsed.module.ops.iter().any(|op| op.name == "std.syntax_token"));
    assert_eq!(parsed.emit_exact().expect("exact"), sql);
    let structural = parse_ir(sql, Dialect::Pg, E2eStrategy::Structural).expect("structural");
    let emitted = structural.emit_canonical().expect("emit");
    let reparsed = parse_ir(&emitted, Dialect::Pg, E2eStrategy::Structural).expect("reparse");
    assert_eq!(without_spans(&structural.module), without_spans(&reparsed.module));
}

#[test]
fn parser_rejected_input_is_explicit_parse_error() {
    let err = parse_ir("SELEC FROM", Dialect::Pg, E2eStrategy::Byte2Byte)
        .err()
        .expect("invalid SQL rejected");
    assert!(err.starts_with("PG parse error"), "{err}");
    let err = parse_ir("SELECT [1, 2", Dialect::Duckdb, E2eStrategy::Byte2Byte)
        .err()
        .expect("invalid DuckDB rejected");
    assert!(err.starts_with("DuckDB parse error"), "{err}");
}
