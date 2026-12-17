//! SLT(Duck) bridge: SQLite-compatible SQL keeps std.* lowering; DuckDB
//! syntax goes through the generated PEG parse tree into duckdb.* dialect IR.

use dendro_ir::{verify, Attr};
use dendro_parse::lowering::duckdb::{parse_duckdb_to_ssa, parse_duckdb_tree_to_ssa};
use dendro_parse::duckdb_dialect::{parse_tree_with_trivia, scan_comments, DialectProfile};

fn op_names(module: &dendro_ir::Module) -> Vec<String> {
    module.ops.iter().map(|op| op.name.clone()).collect()
}

#[test]
fn sqlite_compatible_sql_still_uses_standard_channel() {
    let (module, _root) = parse_duckdb_to_ssa("SELECT a + 1 FROM t WHERE a = 2").expect("lower");
    verify(&module).expect("verify");
    assert!(module.ops.iter().any(|op| op.name == "std.scan"));
    assert!(!module.ops.iter().any(|op| op.name.starts_with("duckdb.")));
}

#[test]
fn duckdb_extensions_lower_through_parse_tree_bridge_with_features() {
    for (sql, feature) in [
        ("SELECT * EXCLUDE (a) FROM t", "star_exclude"),
        ("SELECT a, sum(b) FROM t GROUP BY a QUALIFY row_number() OVER (PARTITION BY a ORDER BY b) = 1", "qualify"),
        ("SELECT a, sum(b) FROM t GROUP BY ALL ORDER BY ALL", "group_by_all"),
        ("FROM t SELECT a", "from_first"),
        ("SELECT * FROM t LIMIT 10 PERCENT", "limit_percent"),
        ("SELECT TRY_CAST('x' AS INT)", "try_cast"),
        ("SELECT INTERVAL 1 DAY", "interval"),
        ("SELECT {'a': 1, 'b': 2}", "struct_literal"),
        ("SELECT MAP {'a': 1}", "map_literal"),
        ("SELECT [1, 2, 3]", "list_literal"),
        ("SELECT * FROM tbl PIVOT (sum(x) FOR y IN ('a', 'b'))", "pivot"),
        ("SELECT * FROM tbl UNPIVOT (v FOR k IN (a, b))", "unpivot"),
    ] {
        let (module, _root) = parse_duckdb_tree_to_ssa(sql, DialectProfile::DuckDb)
            .unwrap_or_else(|e| panic!("lower `{sql}`: {e}"));
        verify(&module).unwrap_or_else(|e| panic!("verify `{sql}`: {e:?}"));
        let names = op_names(&module);
        assert!(names.iter().any(|n| n == "duckdb.rule"), "{sql}: {names:?}");
        assert!(names.iter().any(|n| n == "duckdb.token"), "{sql}: {names:?}");
        let found = module.ops.iter().any(|op| {
            op.name == "duckdb.option"
                && op.attrs.get("value") == Some(&Attr::Str(feature.to_string()))
        });
        assert!(found, "{sql}: missing feature {feature} in {names:?}");
    }
}

#[test]
fn duckdb_comments_are_structured_trivia_anchored_to_tokens() {
    let sql = "-- lead\nSELECT /* mid */ * EXCLUDE (a) FROM t /* tail */";
    let (tree, comments) = parse_tree_with_trivia(sql, DialectProfile::DuckDb).expect("parse");
    assert_eq!(comments.len(), 3, "{comments:?}");
    let (module, _root) = parse_duckdb_tree_to_ssa(sql, DialectProfile::DuckDb).expect("lower");
    verify(&module).expect("verify");
    let trivia: Vec<_> = module
        .ops
        .iter()
        .filter(|op| op.name == "duckdb.trivia")
        .collect();
    assert_eq!(trivia.len(), 3);
    assert_eq!(trivia[0].attrs.get("kind"), Some(&Attr::Str("line_dash".into())));
    assert_eq!(trivia[0].attrs.get("before_token"), Some(&Attr::Int(0)));
    assert_eq!(trivia[1].attrs.get("kind"), Some(&Attr::Str("block".into())));
    assert_eq!(trivia[2].attrs.get("before_token"), Some(&Attr::Int(tree.tokens.len() as i64 - 1)));
    assert_eq!(trivia[2].attrs.get("text"), Some(&Attr::Str("/* tail */".into())));
}

#[test]
fn scanner_skips_quotes_dollar_bodies_and_handles_nested_blocks() {
    let sql = "SELECT '-- no', \"/* no */\", $$ -- no $$ /* outer /* inner */ */ -- yes\n FROM t";
    let comments = scan_comments(sql);
    let texts: Vec<&str> = comments.iter().map(|c| c.text.as_str()).collect();
    assert_eq!(texts, vec!["/* outer /* inner */ */", "-- yes"]);
}

#[test]
fn keyword_helper_covers_duckdb_keywords_and_quotes_absent() {
    assert!(dendro_parse::duckdb_dialect::is_keyword_word("select"));
    assert!(dendro_parse::duckdb_dialect::is_keyword_word("QUALIFY"));
    assert!(!dendro_parse::duckdb_dialect::is_keyword_word("my_table"));
}

#[test]
fn negative_syntax_and_unsupported_parse_errors_are_explicit() {
    let err = parse_duckdb_to_ssa("SELEC FROM").unwrap_err();
    assert!(err.contains("parse error"), "{err}");
    let err = parse_duckdb_tree_to_ssa("SELECT * FROM", DialectProfile::DuckDb).unwrap_err();
    assert!(err.starts_with("DuckDB parse error"), "{err}");
    assert!(err.contains("offset"), "{err}");
}

#[test]
fn duckdb_feature_smoke_lowers_and_verifies() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../dendro-peg/tests/duckdb_feature_smoke.txt");
    let text = std::fs::read_to_string(&path).expect("read duckdb smoke");
    let mut failures = Vec::new();
    let mut total = 0usize;
    for line in text.lines() {
        let sql = line.trim();
        if sql.is_empty() || sql.starts_with('#') || sql.starts_with("--") {
            continue;
        }
        total += 1;
        match parse_duckdb_to_ssa(sql) {
            Ok((module, _root)) => {
                if let Err(errors) = verify(&module) {
                    failures.push(format!("{sql}\n  verify: {errors:?}"));
                }
            }
            Err(err) => failures.push(format!("{sql}\n  lower: {err}")),
        }
    }
    assert_eq!(total, 156);
    assert!(failures.is_empty(), "{} failures:\n{}", failures.len(), failures.join("\n"));
}

#[test]
fn sqlite_profile_tree_bridge_lowers_sqlite_specific_syntax() {
    let sql = "CREATE TABLE t(a INTEGER PRIMARY KEY AUTOINCREMENT) WITHOUT ROWID";
    let (module, _root) = parse_duckdb_tree_to_ssa(sql, DialectProfile::Sqlite)
        .expect("sqlite profile tree should parse and lower");
    verify(&module).expect("verify");
    assert!(module.ops.iter().any(|op| op.name == "duckdb.rule"));
    assert!(module.ops.iter().any(|op| op.name == "duckdb.token"));
    // Auto path falls back to the sqlite profile when DuckDB profile rejects.
    let (auto, _) = parse_duckdb_to_ssa(sql).expect("auto fallback lower");
    verify(&auto).expect("verify auto");
}
