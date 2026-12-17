//! SQLite direct e2e reconstructibility (in-process; not a gateway dialect).

use dendro_ir::Module;
use dendro_parse::sqlite::{emit_sql, parse_sqlite_to_ssa};

fn without_spans(module: &Module) -> Module {
    let mut copy = module.clone();
    for op in &mut copy.ops {
        op.span = None;
    }
    copy
}

fn roundtrip(sql: &str) -> String {
    let (module1, root1) =
        parse_sqlite_to_ssa(sql).unwrap_or_else(|e| panic!("lower `{sql}`: {e}"));
    let emitted = emit_sql(&module1, root1).unwrap_or_else(|e| panic!("emit `{sql}`: {e}"));
    let (module2, _root2) = parse_sqlite_to_ssa(&emitted).unwrap_or_else(|e| {
        panic!("reparse emitted SQL failed: {e}\noriginal: {sql}\nemitted: {emitted}")
    });
    assert_eq!(
        without_spans(&module1),
        without_spans(&module2),
        "IR mismatch after SQLite e2e roundtrip\noriginal: {sql}\nemitted: {emitted}"
    );
    emitted
}

#[test]
fn sqlite_supported_shapes_reconstruct_from_ir() {
    for sql in [
        "SELECT 1",
        "SELECT a, b + 1 AS x FROM t WHERE id = 1 AND name IS NOT NULL ORDER BY id DESC LIMIT 5",
        "SELECT * FROM t WHERE a IN (1, 2, 3) AND b BETWEEN 1 AND 10 AND c LIKE 'x%' ORDER BY a",
        "SELECT a FROM t WHERE NOT (a = 1 OR b <> 2)",
        "SELECT DISTINCT a FROM t ORDER BY a LIMIT 2 OFFSET 1",
        "SELECT a.id FROM a JOIN b ON a.id = b.id WHERE a.x = 1",
        "SELECT abs(a) FROM t",
        "SELECT k, count(*) FROM t GROUP BY k HAVING count(*) > 1",
        "SELECT CASE WHEN x > 0 THEN 1 ELSE 0 END FROM t",
        "SELECT CAST(x AS varchar(10)) FROM t",
        "SELECT 1 UNION ALL SELECT 2",
        "WITH w AS (SELECT id FROM t) SELECT * FROM w",
    ] {
        roundtrip(sql);
    }
}

#[test]
fn sqlite_comments_reconstruct_through_ir() {
    let sql = "/* lead */ SELECT a, b + 1 AS x FROM t WHERE id = 1 -- tail\n";
    let emitted = roundtrip(sql);
    assert!(emitted.contains("/* lead */"), "{emitted}");
    assert!(emitted.contains("-- tail"), "{emitted}");
    let internal = "SELECT /* before-a */ a, b /* between */ + 1 FROM t WHERE /* pred */ id = 1 ORDER BY id";
    let emitted = roundtrip(internal);
    assert!(emitted.contains("/* before-a */"), "{emitted}");
    assert!(emitted.contains("/* between */"), "{emitted}");
    assert!(emitted.contains("/* pred */"), "{emitted}");
    let (module, _root) = parse_sqlite_to_ssa(internal).expect("lower");
    assert!(module.ops.iter().any(|op| op.name == "std.comment"));
}
