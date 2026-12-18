//! ObservabilityProvider wired into SQLite lowering rewrite context.

use dendro_ir::meta::{
    ColumnDef, InMemoryCatalog, Nullable, ObjectName, Scope, SqlType, TableDef, TableName,
};
use dendro_ir::observe::{
    InMemoryObservability,
    RelationObservation,
};
use dendro_aef::RewriteContext;
use dendro_ir::verify;
use dendro_parse::meta::ObservabilityCapabilities;
use dendro_ir::channel::Dialect;
use dendro_parse::parse_to_ssa;

fn catalog() -> InMemoryCatalog {
    let mut cat = InMemoryCatalog::new(true);
    cat.put_table(TableDef {
        name: TableName::simple("users"),
        scope: Scope::Shared,
        columns: vec![ColumnDef {
            name: "id".into(),
            ty: SqlType::Int {
                bits: 64,
                signed: true,
            },
            raw: None,
            nullable: Nullable::No,
            default: None,
            generated: false,
            collation: None,
        }],
        constraints: Default::default(),
        primary_key: vec!["id".into()],
        primary_key_provenance: dendro_ir::meta::ConstraintProvenance::PhysicalEnforced,
        indexes: vec![],
        value_types: vec![],
        ext_fields: vec![],
        checks: vec![],
        sources: vec!["introspect:sqlite".into()],
    });
    cat
}

#[test]
fn rewrite_context_carries_observability_into_lowering() {
    let meta = catalog();
    let mut obs = InMemoryObservability::new().with_capabilities(ObservabilityCapabilities {
        server_version: Some("sqlite-3.50".into()),
        runtime_relation_stats: true,
        explain_analyze: true,
        ..Default::default()
    });
    obs.record_relation(RelationObservation {
        relation: ObjectName::simple("users"),
        estimated_rows: Some(100),
        live_rows: Some(1000),
        ..Default::default()
    });
    let ctx = RewriteContext::with_observability(&meta, &obs);
    assert!(ctx.capabilities().runtime_relation_stats);
    assert!(ctx.stats_stale(&ObjectName::simple("users"), 1000, 0.1));
    assert_eq!(
        ctx.observability
            .and_then(|provider| provider.relation(&ObjectName::simple("users")))
            .and_then(|relation| relation.live_rows),
        Some(1000)
    );

    let parsed = parse_to_ssa(
        "SELECT DISTINCT id FROM users",
        Dialect::Sqlite,
        Dialect::Sqlite,
        Some(&ctx),
    )
    .expect("lowering with rewrite context");
    assert_eq!(parsed.input_dialect, Dialect::Sqlite);
    assert_eq!(parsed.output_dialect, Dialect::Sqlite);
    verify(&parsed.module).expect("deferred module verifies");
    assert!(
        !parsed.module.ops.iter().any(|op| op.name == "std.distinct"),
        "PK-covered DISTINCT rewrite still applies with observability context"
    );

    let plain = RewriteContext::new(&meta);
    assert!(!plain.capabilities().runtime_relation_stats);
    assert!(!plain.stats_stale(&ObjectName::simple("users"), 1000, 0.1));
    let parsed = parse_to_ssa(
        "SELECT DISTINCT id FROM users",
        Dialect::Sqlite,
        Dialect::Sqlite,
        Some(&plain),
    )
    .expect("lowering with metadata-only context");
    verify(&parsed.module).expect("deferred module verifies");
    assert!(!parsed.module.ops.iter().any(|op| op.name == "std.distinct"));
}
