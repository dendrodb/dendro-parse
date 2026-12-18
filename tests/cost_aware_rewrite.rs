//! ObservabilityProvider-driven Entity/View statistics and minimal
//! cost-aware inner-join order rewrite closed loop.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use dendro_ir::channel::Dialect as IrDialect;
use dendro_ir::feedback::StatsFreshness;
use dendro_ir::meta::InMemoryCatalog;
use dendro_ir::observe::{
    InMemoryObservability,
    ObservabilityCapabilities,
    ObservabilityProvider,
    RelationObservation,
};
use dendro_aef::RewriteContext;
use dendro_ir::{Attr, Module, Operation};
use dendro_parse::parse_to_ssa;
use dendro_semantic::{compile_directory, InMemorySemanticProvider};

fn temp_dir(name: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "dendro_parse_cost_{name}_{}_{nanos}",
        std::process::id()
    ));
    fs::create_dir_all(&dir).expect("temp dir");
    dir
}

fn write_fixture(dir: &Path) {
    fs::write(
        dir.join("model.yaml"),
        r#"
apiVersion: dendro.semantic/v1
kind: Entity
id: sales.big
versioning: latest
keys: [{ fields: [id], primary: true }]
fields:
  - { id: id, type: integer, nullable: false, writable: false }
  - { id: small_id, type: integer, nullable: false, writable: false }
---
apiVersion: dendro.semantic/v1
kind: Entity
id: sales.small
versioning: latest
keys: [{ fields: [id], primary: true }]
fields:
  - { id: id, type: integer, nullable: false, writable: false }
  - { id: name, type: string(16), nullable: true, writable: false }
---
apiVersion: dendro.semantic/v1
kind: View
id: sales.small_view
target: entity:sales.small
select: ["*"]
---
apiVersion: dendro.semantic/v1
kind: Binding
id: b.big
target: entity:sales.big
relation: big_orders
fields: { id: id, small_id: small_id }
---
apiVersion: dendro.semantic/v1
kind: Binding
id: b.small
target: entity:sales.small
relation: small_orders
fields: { id: id, name: name }
"#,
    )
    .expect("write fixture");
}

fn provider() -> (PathBuf, InMemorySemanticProvider) {
    let dir = temp_dir("fixture");
    write_fixture(&dir);
    let snapshot = compile_directory(&dir, "default").expect("compile cost fixture");
    (dir, InMemorySemanticProvider::new(snapshot))
}

fn relation_stats(name: &str, rows: u64) -> RelationObservation {
    RelationObservation {
        relation: dendro_ir::meta::ObjectName::simple(name),
        estimated_rows: Some(rows),
        live_rows: Some(rows),
        stats_freshness: Some(StatsFreshness::new(rows, rows, 0.25)),
        ..Default::default()
    }
}

fn observability(big_rows: u64, small_rows: u64) -> InMemoryObservability {
    let mut obs = InMemoryObservability::new().with_capabilities(
        ObservabilityCapabilities {
            runtime_relation_stats: true,
            ..Default::default()
        },
    );
    obs.record_relation(relation_stats("big_orders", big_rows));
    obs.record_relation(relation_stats("small_orders", small_rows));
    obs
}

fn join_op(module: &Module) -> &Operation {
    module
        .ops
        .iter()
        .find(|op| op.name == "std.join")
        .expect("std.join op")
}

fn scan_ops(module: &Module) -> Vec<&Operation> {
    module
        .ops
        .iter()
        .filter(|op| op.name == "std.scan")
        .collect()
}

fn attr_str<'a>(op: &'a Operation, key: &str) -> Option<&'a str> {
    match op.attrs.get(key) {
        Some(Attr::Str(value)) => Some(value.as_str()),
        _ => None,
    }
}

#[test]
fn smaller_right_entity_is_swapped_left_and_stats_provenance_recorded() {
    let (dir, provider) = provider();
    let meta = InMemoryCatalog::new(true);
    let obs = observability(1000, 10);
    let ctx = RewriteContext::with_observability_and_semantic(&meta, &obs, &provider);
    let parsed = parse_to_ssa(
        "SELECT sales_big.id, sales_small.id FROM sales_big JOIN sales_small ON sales_big.small_id = sales_small.id",
        IrDialect::Sqlite,
        IrDialect::Sqlite,
        Some(&ctx),
    )
    .expect("cost-aware semantic query lowers");
    dendro_ir::verify(&parsed.module).expect("IR verifies after cost rewrite");
    let sql = parsed.emit_sql().expect("emit rewritten SQL");
    let small_pos = sql.find("small_orders").expect("small relation emitted");
    let big_pos = sql.find("big_orders").expect("big relation emitted");
    assert!(
        small_pos < big_pos,
        "right smaller entity should be swapped left: {sql}"
    );

    let join = join_op(&parsed.module);
    assert_eq!(join.attrs.get("cost.rewritten"), Some(&Attr::Bool(true)));
    assert_eq!(
        attr_str(join, "cost.reason"),
        Some("swap_inner_join_smaller_left")
    );
    assert_eq!(join.attrs.get("cost.before_left_rows"), Some(&Attr::Int(1000)));
    assert_eq!(join.attrs.get("cost.before_right_rows"), Some(&Attr::Int(10)));
    assert_eq!(join.attrs.get("cost.after_left_rows"), Some(&Attr::Int(10)));
    assert_eq!(join.attrs.get("cost.after_right_rows"), Some(&Attr::Int(1000)));
    assert_eq!(
        join.attrs.get("cost.nested_loop_before"),
        Some(&Attr::Int(11_000))
    );
    assert_eq!(
        join.attrs.get("cost.nested_loop_after"),
        Some(&Attr::Int(10_010))
    );
    assert_eq!(join.attrs.get("cost.stats_epoch"), Some(&Attr::Int(obs.epoch() as i64)));

    let scans = scan_ops(&parsed.module);
    assert_eq!(scans.len(), 2);
    let big = scans
        .iter()
        .find(|scan| attr_str(scan, "semantic.object_id") == Some("entity:sales.big"))
        .expect("big scan");
    assert_eq!(
        big.attrs.get("semantic.stats.rows"),
        Some(&Attr::Int(1000))
    );
    assert_eq!(
        attr_str(big, "semantic.stats.object_kind"),
        Some("entity")
    );
    assert_eq!(
        big.attrs.get("semantic.stats.usable"),
        Some(&Attr::Bool(true))
    );
    assert_eq!(
        big.attrs.get("semantic.stats.observability_epoch"),
        Some(&Attr::Int(obs.epoch() as i64))
    );
    assert_eq!(
        attr_str(big, "semantic.stats.source"),
        Some("observability")
    );
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn view_statistics_participate_in_cost_rewrite() {
    let (dir, provider) = provider();
    let meta = InMemoryCatalog::new(true);
    let obs = observability(500, 5);
    let ctx = RewriteContext::with_observability_and_semantic(&meta, &obs, &provider);
    let parsed = parse_to_ssa(
        "SELECT sales_big.id, sales_small_view.id FROM sales_big JOIN sales_small_view ON sales_big.small_id = sales_small_view.id",
        IrDialect::Sqlite,
        IrDialect::Sqlite,
        Some(&ctx),
    )
    .expect("view join lowers");
    dendro_ir::verify(&parsed.module).expect("IR verifies");
    let sql = parsed.emit_sql().expect("emit");
    assert!(
        sql.find("small_orders").unwrap() < sql.find("big_orders").unwrap(),
        "view stats should drive swap: {sql}"
    );
    let view_scan = scan_ops(&parsed.module)
        .into_iter()
        .find(|scan| attr_str(scan, "semantic.object_kind") == Some("view"))
        .expect("view scan");
    assert_eq!(
        attr_str(view_scan, "semantic.object_id"),
        Some("view:sales.small_view")
    );
    assert_eq!(
        view_scan.attrs.get("semantic.stats.rows"),
        Some(&Attr::Int(5))
    );
    assert_eq!(
        view_scan.attrs.get("semantic.stats.usable"),
        Some(&Attr::Bool(true))
    );
    assert_eq!(
        attr_str(view_scan, "semantic.stats.object_kind"),
        Some("view")
    );
    assert_eq!(
        attr_str(join_op(&parsed.module), "cost.reason"),
        Some("swap_inner_join_smaller_left")
    );
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn stale_missing_and_unaligned_stats_fail_closed_without_swapping() {
    let (dir, provider) = provider();
    let meta = InMemoryCatalog::new(true);

    // Stale statistics (estimated 10 vs live 1000) must not drive rewrite.
    let mut stale_obs = InMemoryObservability::new().with_capabilities(
        ObservabilityCapabilities {
            runtime_relation_stats: true,
            ..Default::default()
        },
    );
    stale_obs.record_relation(relation_stats("big_orders", 1000));
    stale_obs.record_relation(RelationObservation {
        relation: dendro_ir::meta::ObjectName::simple("small_orders"),
        estimated_rows: Some(10),
        live_rows: Some(1000),
        stats_freshness: Some(StatsFreshness::new(10, 1000, 0.25)),
        ..Default::default()
    });
    let ctx = RewriteContext::with_observability_and_semantic(&meta, &stale_obs, &provider);
    let parsed = parse_to_ssa(
        "SELECT sales_big.id, sales_small.id FROM sales_big JOIN sales_small ON sales_big.small_id = sales_small.id",
        IrDialect::Sqlite,
        IrDialect::Sqlite,
        Some(&ctx),
    )
    .expect("stale-stats query lowers");
    dendro_ir::verify(&parsed.module).expect("IR verifies");
    let sql = parsed.emit_sql().expect("emit");
    assert!(
        sql.find("big_orders").unwrap() < sql.find("small_orders").unwrap(),
        "stale stats must keep original order: {sql}"
    );
    let join = join_op(&parsed.module);
    assert!(join.attrs.get("cost.rewritten").is_none());
    let stale_small = scan_ops(&parsed.module)
        .into_iter()
        .find(|scan| attr_str(scan, "semantic.object_id") == Some("entity:sales.small"))
        .unwrap();
    assert_eq!(
        stale_small.attrs.get("semantic.stats.stale"),
        Some(&Attr::Bool(true))
    );
    assert_eq!(
        stale_small.attrs.get("semantic.stats.usable"),
        Some(&Attr::Bool(false))
    );

    // Explicit stricter threshold can mark otherwise usable estimates stale.
    let mut fresh_obs = observability(1000, 10);
    fresh_obs.record_relation(RelationObservation {
        relation: dendro_ir::meta::ObjectName::simple("small_orders"),
        estimated_rows: Some(10),
        live_rows: Some(11),
        stats_freshness: Some(StatsFreshness::new(10, 11, 0.25)),
        ..Default::default()
    });
    let strict = RewriteContext::with_observability_and_semantic(&meta, &fresh_obs, &provider)
        .with_stats_staleness_threshold(0.0);
    let parsed = parse_to_ssa(
        "SELECT sales_big.id, sales_small.id FROM sales_big JOIN sales_small ON sales_big.small_id = sales_small.id",
        IrDialect::Sqlite,
        IrDialect::Sqlite,
        Some(&strict),
    )
    .expect("threshold query lowers");
    let sql = parsed.emit_sql().expect("emit");
    assert!(
        sql.find("big_orders").unwrap() < sql.find("small_orders").unwrap(),
        "strict threshold should disable swap: {sql}"
    );

    // No observability provider: no stats attrs, no rewrite.
    let no_obs = RewriteContext::with_semantic(&meta, &provider);
    let parsed = parse_to_ssa(
        "SELECT sales_big.id, sales_small.id FROM sales_big JOIN sales_small ON sales_big.small_id = sales_small.id",
        IrDialect::Sqlite,
        IrDialect::Sqlite,
        Some(&no_obs),
    )
    .expect("provider-only query lowers");
    let sql = parsed.emit_sql().expect("emit");
    assert!(sql.find("big_orders").unwrap() < sql.find("small_orders").unwrap());
    let scan = scan_ops(&parsed.module)
        .into_iter()
        .find(|scan| attr_str(scan, "semantic.object_id") == Some("entity:sales.small"))
        .unwrap();
    assert!(scan.attrs.get("semantic.stats.usable").is_none());
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn wildcard_left_join_and_non_smaller_right_never_reorder() {
    let (dir, provider) = provider();
    let meta = InMemoryCatalog::new(true);
    let obs = observability(1000, 10);
    let ctx = RewriteContext::with_observability_and_semantic(&meta, &obs, &provider);

    // Explicit ordered projection would be fine, but wildcard column order is
    // observable, so wildcard queries keep original join order.
    let parsed = parse_to_ssa(
        "SELECT * FROM sales_big JOIN sales_small ON sales_big.small_id = sales_small.id",
        IrDialect::Sqlite,
        IrDialect::Sqlite,
        Some(&ctx),
    )
    .expect("wildcard join lowers");
    let sql = parsed.emit_sql().expect("emit");
    assert!(sql.contains("SELECT *"), "{sql}");
    assert!(
        sql.find("big_orders").unwrap() < sql.find("small_orders").unwrap(),
        "wildcard join must not reorder: {sql}"
    );
    assert!(join_op(&parsed.module).attrs.get("cost.rewritten").is_none());

    // Outer joins are not commutative and must never be swapped.
    let parsed = parse_to_ssa(
        "SELECT sales_big.id, sales_small.id FROM sales_big LEFT JOIN sales_small ON sales_big.small_id = sales_small.id",
        IrDialect::Sqlite,
        IrDialect::Sqlite,
        Some(&ctx),
    )
    .expect("left join lowers");
    let sql = parsed.emit_sql().expect("emit");
    assert!(sql.contains("LEFT JOIN"), "{sql}");
    assert!(sql.find("big_orders").unwrap() < sql.find("small_orders").unwrap());
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn equal_or_already_smaller_order_is_preserved() {
    let (dir, provider) = provider();
    let meta = InMemoryCatalog::new(true);
    let equal = observability(50, 50);
    let ctx = RewriteContext::with_observability_and_semantic(&meta, &equal, &provider);
    let parsed = parse_to_ssa(
        "SELECT sales_big.id, sales_small.id FROM sales_big JOIN sales_small ON sales_big.small_id = sales_small.id",
        IrDialect::Sqlite,
        IrDialect::Sqlite,
        Some(&ctx),
    )
    .expect("equal stats join lowers");
    let sql = parsed.emit_sql().expect("emit");
    assert!(sql.find("big_orders").unwrap() < sql.find("small_orders").unwrap());
    assert!(join_op(&parsed.module).attrs.get("cost.rewritten").is_none());

    // Small is already on the left; right side is bigger.
    let parsed = parse_to_ssa(
        "SELECT sales_small.id, sales_big.id FROM sales_small JOIN sales_big ON sales_big.small_id = sales_small.id",
        IrDialect::Sqlite,
        IrDialect::Sqlite,
        Some(&ctx),
    )
    .expect("already optimal join lowers");
    let sql = parsed.emit_sql().expect("emit");
    assert!(sql.find("small_orders").unwrap() < sql.find("big_orders").unwrap());
    assert!(join_op(&parsed.module).attrs.get("cost.rewritten").is_none());
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn cost_rewrite_applies_across_output_dialects() {
    let (dir, provider) = provider();
    let meta = InMemoryCatalog::new(true);
    let obs = observability(1000, 10);
    let ctx = RewriteContext::with_observability_and_semantic(&meta, &obs, &provider);
    for dialect in [IrDialect::Pg, IrDialect::Mysql, IrDialect::Duckdb] {
        let parsed = parse_to_ssa(
            "SELECT sales_big.id, sales_small.id FROM sales_big JOIN sales_small ON sales_big.small_id = sales_small.id",
            IrDialect::Sqlite,
            dialect,
            Some(&ctx),
        )
        .unwrap_or_else(|error| panic!("{dialect:?}: {error}"));
        dendro_ir::verify(&parsed.module)
            .unwrap_or_else(|errors| panic!("{dialect:?} verify: {errors:?}"));
        let sql = parsed.emit_sql().expect("emit");
        assert!(
            sql.find("small_orders").unwrap() < sql.find("big_orders").unwrap(),
            "{dialect:?}: {sql}"
        );
        assert_eq!(
            join_op(&parsed.module).attrs.get("cost.rewritten"),
            Some(&Attr::Bool(true)),
            "{dialect:?}"
        );
    }
    let _ = fs::remove_dir_all(dir);
}
