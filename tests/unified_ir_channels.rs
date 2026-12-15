//! Unified IR emission channels (MLIR-style): separate dialect parsers, one
//! `dendro-ir` target; `std.*` standard channel vs `<dialect>.*` dialect
//! channel.  See `docs/ADR-unified-ir-channels.md`.

use dendro_ir::{verify, Attr, Module};
use dendro_parse::lowering::channel::{check_channel, Attrs, Channel, Dialect, IrLowerer};
use dendro_parse::lowering::my::parse_my_to_ssa;
use dendro_parse::lowering::pg::parse_pg_to_ssa;
use dendro_parse::lowering::sqlite::parse_sqlite_to_ssa;

fn lower_all(sql: &str) -> ((Module, dendro_ir::ValueId), (Module, dendro_ir::ValueId), (Module, dendro_ir::ValueId)) {
    let slt = parse_sqlite_to_ssa(sql)
        .unwrap_or_else(|e| panic!("SQLite lowering failed for `{sql}`: {e}"));
    let pg = parse_pg_to_ssa(sql).unwrap_or_else(|e| panic!("PG lowering failed for `{sql}`: {e}"));
    let my = parse_my_to_ssa(sql).unwrap_or_else(|e| panic!("MySQL lowering failed for `{sql}`: {e}"));
    verify(&slt.0).unwrap_or_else(|e| panic!("SQLite verify failed for `{sql}`: {e:?}"));
    verify(&pg.0).unwrap_or_else(|e| panic!("PG verify failed for `{sql}`: {e:?}"));
    verify(&my.0).unwrap_or_else(|e| panic!("MySQL verify failed for `{sql}`: {e:?}"));
    (slt, pg, my)
}

fn without_spans(module: &Module) -> Module {
    let mut copy = module.clone();
    for op in &mut copy.ops {
        op.span = None;
    }
    copy
}

#[test]
fn standard_sql_emits_identical_std_channel_ir_across_dialects() {
    let queries = [
        "SELECT 1",
        "SELECT a, b + 1 AS x FROM t WHERE id = 1 AND name IS NOT NULL ORDER BY id DESC LIMIT 5",
        "SELECT * FROM t WHERE a IN (1, 2, 3) AND b BETWEEN 1 AND 10 AND c LIKE 'x%' ORDER BY a",
        "SELECT a FROM t WHERE NOT (a = 1 OR b <> 2)",
        "SELECT DISTINCT a FROM t ORDER BY a LIMIT 2 OFFSET 1",
        "SELECT a.id FROM a JOIN b ON a.id = b.id WHERE a.x = 1",
        "SELECT abs(a) FROM t",
    ];
    for sql in queries {
        let (slt, pg, my) = lower_all(sql);
        assert_eq!(
            without_spans(&pg.0),
            without_spans(&slt.0),
            "PG std-channel IR diverges from SQLite for `{sql}`"
        );
        assert_eq!(
            without_spans(&my.0),
            without_spans(&slt.0),
            "MySQL std-channel IR diverges from SQLite for `{sql}`"
        );
        for op in &pg.0.ops {
            assert!(
                op.name.starts_with("std."),
                "PG standard query `{sql}` leaked non-standard op `{}`",
                op.name
            );
        }
        for op in &my.0.ops {
            assert!(
                op.name.starts_with("std."),
                "MySQL standard query `{sql}` leaked non-standard op `{}`",
                op.name
            );
        }
    }
}

#[test]
fn pg_distinct_on_takes_the_pg_dialect_channel() {
    let sql = "SELECT DISTINCT ON (a) a, b FROM t ORDER BY a, b";
    let (module, root) = parse_pg_to_ssa(sql).expect("PG DISTINCT ON should lower");
    verify(&module).expect("PG DISTINCT ON module should verify");
    let op = module
        .ops
        .iter()
        .find(|op| op.name == "pg.distinct_on")
        .unwrap_or_else(|| panic!("missing pg.distinct_on in {:?}", names(&module)));
    assert_eq!(op.attrs.get("keys_len"), Some(&Attr::Int(1)));
    assert!(
        op.operands.len() >= 2,
        "pg.distinct_on should carry input + key expression operands"
    );
    assert!(
        !module.ops.iter().any(|op| op.name == "std.distinct"),
        "DISTINCT ON must not be silently mapped to std.distinct"
    );
    assert!(op.span.is_some(), "dialect op should carry a source span");
    assert!(root.0 > 0);
}

#[test]
fn mysql_on_duplicate_key_update_takes_the_mysql_dialect_channel() {
    let sql = "INSERT INTO t (a) VALUES (1) ON DUPLICATE KEY UPDATE a = a + 1";
    let (module, _root) = parse_my_to_ssa(sql).expect("MySQL upsert should lower");
    verify(&module).expect("MySQL upsert module should verify");
    let op = module
        .ops
        .iter()
        .find(|op| op.name == "mysql.on_duplicate_key_update")
        .unwrap_or_else(|| panic!(
            "missing mysql.on_duplicate_key_update in {:?}",
            names(&module)
        ));
    assert_eq!(op.attrs.get("table"), Some(&Attr::Str("t".to_string())));
    assert_eq!(op.attrs.get("columns_len"), Some(&Attr::Int(1)));
    assert_eq!(op.attrs.get("columns.0"), Some(&Attr::Str("a".to_string())));
    assert_eq!(op.attrs.get("values_rows"), Some(&Attr::Int(1)));
    assert_eq!(op.attrs.get("values_len"), Some(&Attr::Int(1)));
    assert_eq!(op.attrs.get("assignments_len"), Some(&Attr::Int(1)));
    assert_eq!(
        op.attrs.get("assignment_columns.0"),
        Some(&Attr::Str("a".to_string()))
    );
    assert!(op.operands.len() >= 3, "input + source values + assignment exprs");
    assert!(op.span.is_some(), "dialect op should carry a source span");
}

#[test]
fn channel_enforcement_rejects_wrong_namespace_and_unregistered_ops() {
    assert!(check_channel(Channel::Standard, "std.scan").is_ok());
    assert!(check_channel(Channel::Standard, "pg.distinct_on").is_err());
    assert!(check_channel(Channel::Standard, "std.not_registered").is_err());

    assert!(check_channel(Channel::Dialect(Dialect::Pg), "pg.distinct_on").is_ok());
    assert!(check_channel(Channel::Dialect(Dialect::Pg), "std.scan").is_err());
    assert!(check_channel(Channel::Dialect(Dialect::Pg), "mysql.on_duplicate_key_update").is_err());

    assert!(check_channel(Channel::Dialect(Dialect::Mysql), "mysql.on_duplicate_key_update").is_ok());
    assert!(check_channel(Channel::Dialect(Dialect::Mysql), "pg.distinct_on").is_err());

    let mut pg_ir = IrLowerer::new(Dialect::Pg, "q");
    assert!(pg_ir
        .dialect_plan("mysql.on_duplicate_key_update", Vec::new(), Attrs::new(), None)
        .is_err());
    assert!(pg_ir
        .standard_plan("pg.distinct_on", Vec::new(), Attrs::new(), None)
        .is_err());

    let mut my_ir = IrLowerer::new(Dialect::Mysql, "q");
    assert!(my_ir
        .dialect_plan("pg.distinct_on", Vec::new(), Attrs::new(), None)
        .is_err());
}

#[test]
fn unsupported_constructs_fail_loudly_with_positions() {
    for (sql, needle) in [
        ("SELECT count(*) FROM t", "aggregate function"),
        ("SELECT a FROM t RIGHT JOIN u ON t.id = u.id", "RIGHT/FULL JOIN"),
        ("SELECT 1 UNION SELECT 2", "set operation"),
    ] {
        let err = parse_pg_to_ssa(sql)
            .err()
            .unwrap_or_else(|| panic!("expected PG lowering to reject `{sql}`"));
        assert!(
            err.contains("unsupported PG SQL") && err.contains(needle) && err.contains(" at "),
            "error for `{sql}` should name `{needle}` with a position, got: {err}"
        );
    }
    for (sql, needle) in [
        ("SELECT a FROM t GROUP BY a", "GROUP BY"),
        (
            "SELECT a FROM t WHERE EXISTS (SELECT 1 FROM u)",
            "unified MySQL lowering subset",
        ),
        ("INSERT INTO t (a) VALUES (1)", "ON DUPLICATE KEY UPDATE"),
    ] {
        let err = parse_my_to_ssa(sql)
            .err()
            .unwrap_or_else(|| panic!("expected MySQL lowering to reject `{sql}`"));
        assert!(
            err.contains("unsupported MySQL SQL")
                && err.contains(needle)
                && err.contains(" at "),
            "error for `{sql}` should name `{needle}` with a position, got: {err}"
        );
    }
    assert!(parse_pg_to_ssa("").is_err());
    assert!(parse_my_to_ssa("").is_err());
}

fn names(module: &Module) -> Vec<&str> {
    module.ops.iter().map(|op| op.name.as_str()).collect()
}
