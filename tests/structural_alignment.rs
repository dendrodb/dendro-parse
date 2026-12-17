//! Phase-2 SQL rewrite structural alignment gate:
//! orig sql -> ir_A -> target sql -> ir_B, requiring ir_A == ir_B (ignoring
//! spans) and both modules encoding-style-free.

use dendro_ir::channel::Dialect;
use dendro_parse::restore::{
    module_has_encoding_style, parse_ir, structural_align, E2eStrategy,
};

#[test]
fn structural_alignment_is_canonical_and_style_free_for_all_dialects() {
    let cases = [
        (
            Dialect::Pg,
            "select  /* c */ a,b+1 as x\tfrom t where id=1 order by id limit 5",
        ),
        (
            Dialect::Mysql,
            "# h\nselect `select`, 'x' from t where id=1 order by id limit 5",
        ),
        (
            Dialect::Sqlite,
            "select a,b from t where id=1 order by id limit 5 -- tail\n",
        ),
        (
            Dialect::Duckdb,
            "SELECT * EXCLUDE (a) FROM t ORDER BY id LIMIT 5",
        ),
    ];
    for (dialect, sql) in cases {
        let a = parse_ir(sql, dialect, E2eStrategy::Structural).expect("parse ir_A");
        assert!(
            !module_has_encoding_style(&a.module),
            "{dialect:?}: structural mode must not attach style IR"
        );
        let alignment = structural_align(sql, dialect, dialect)
            .unwrap_or_else(|e| panic!("{dialect:?} structural alignment failed: {e}"));
        assert!(alignment.is_aligned(), "{dialect:?}: ir_A != ir_B");
        assert_ne!(alignment.target_sql, sql, "{dialect:?}: expected canonical target SQL");
        assert!(!module_has_encoding_style(&alignment.ir_a));
        assert!(!module_has_encoding_style(&alignment.ir_b));
        let mut a_mod = alignment.ir_a.clone();
        for op in &mut a_mod.ops {
            op.span = None;
        }
        let mut b_mod = alignment.ir_b.clone();
        for op in &mut b_mod.ops {
            op.span = None;
        }
        assert_eq!(a_mod, b_mod, "{dialect:?}: phase-2 IR mismatch");
    }
}

#[test]
fn phase2_structural_alignment_cross_dialect_standard_subset() {
    let queries = [
        "SELECT 1",
        "SELECT a, b + 1 AS x FROM t WHERE id = 1 AND name IS NOT NULL ORDER BY id DESC LIMIT 5",
        "SELECT a FROM t WHERE a IN (1, 2, 3) AND b BETWEEN 1 AND 10 AND c LIKE 'x%' ORDER BY a",
    ];
    let dialects = [Dialect::Pg, Dialect::Mysql, Dialect::Sqlite, Dialect::Duckdb];
    for sql in queries {
        for source in dialects {
            for target in dialects {
                let alignment = structural_align(sql, source, target).unwrap_or_else(|e| {
                    panic!("phase-2 alignment failed `{sql}` {source:?} -> {target:?}: {e}")
                });
                assert!(alignment.is_aligned(), "{source:?}->{target:?}: {sql}");
                assert!(
                    !alignment.target_sql.is_empty(),
                    "{source:?}->{target:?}: empty target SQL"
                );
            }
        }
    }
}

#[test]
fn phase2_same_dialect_alignment_does_not_replay_raw_sql() {
    let sql = "SELECT   a+1 AS x FROM t WHERE a=2";
    let alignment = structural_align(sql, Dialect::Pg, Dialect::Pg).expect("align");
    assert_ne!(alignment.target_sql, sql);
    for op in alignment.ir_a.ops_in_order() {
        let op = &alignment.ir_a.ops[op.0 as usize];
        assert!(!op.attrs.keys().any(|k| k.contains("raw_sql")));
        assert_ne!(op.name, "std.encoding_style");
    }
}
