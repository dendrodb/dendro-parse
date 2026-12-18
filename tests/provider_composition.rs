//! End-to-end runtime provider composition: physical metadata + file overlay +
//! file-backed semantic storage + extension semantic provider + composite
//! observability, with transaction-fixed snapshots across active switches.

use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use dendro_ir::channel::Dialect;
use dendro_ir::meta::{
    ColumnDef, InMemoryCatalog, MetaProvider, Nullable, ObjectName, Scope, SqlType, TableDef,
    TableName,
};
use dendro_ir::observe::{
    InMemoryObservability, ObservabilityCapabilities, ObservabilityProvider, RelationObservation,
};
use dendro_aef::semantic::SemanticScopeContext;
use dendro_ir::Attr;
use dendro_parse::meta::{load_path, CompositeCatalog};
use dendro_parse::parse_to_ssa;
use dendro_semantic::{
    compile_directory, CompositeObservabilityProvider, CompositeSemanticProvider,
    InMemorySemanticProvider, ObservabilityProviderLayer, RuntimeProviderComposition,
    SemanticProviderLayer, SemanticStorageAdapter, StorageSemanticProvider,
};

fn temp_dir(name: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "dendro_parse_provider_comp_{name}_{}_{nanos}",
        std::process::id()
    ));
    fs::create_dir_all(&dir).expect("temp dir");
    dir
}

fn physical_column(name: &str) -> ColumnDef {
    ColumnDef {
        name: name.to_string(),
        ty: SqlType::Int {
            bits: 64,
            signed: true,
        },
        raw: None,
        nullable: Nullable::No,
        default: None,
        generated: false,
        collation: None,
    }
}

fn physical_table(name: &str, columns: &[&str]) -> TableDef {
    TableDef {
        name: TableName::simple(name),
        scope: Scope::Shared,
        columns: columns
            .iter()
            .map(|column| physical_column(column))
            .collect(),
        constraints: Default::default(),
        primary_key: vec!["id".to_string()],
        primary_key_provenance: dendro_ir::meta::ConstraintProvenance::PhysicalEnforced,
        indexes: vec![],
        value_types: vec![],
        ext_fields: vec![],
        checks: vec![],
        sources: vec!["introspect:test".to_string()],
    }
}

fn semantic_model(extra_binding: bool) -> String {
    let scoped_binding = if extra_binding {
        r#"---
apiVersion: dendro.semantic/v1
kind: Binding
id: b.order.t2
target: entity:sales.order
scope: { tenant: t2 }
relation: orders_t2
fields: { id: id, order_no: order_no }
"#
    } else {
        ""
    };
    format!(
        r#"
apiVersion: dendro.semantic/v1
kind: Entity
id: sales.order
versioning: latest
keys: [{{ fields: [id], primary: true }}]
fields:
  - {{ id: id, type: integer, nullable: false, writable: false }}
  - {{ id: order_no, type: string(16), nullable: true, writable: false }}
---
apiVersion: dendro.semantic/v1
kind: Binding
id: b.order
target: entity:sales.order
relation: orders
fields: {{ id: id, order_no: order_no }}
{scoped_binding}"#
    )
}

fn extension_model() -> String {
    r#"
apiVersion: dendro.semantic/v1
kind: Entity
id: analytics.invoice
versioning: latest
keys: [{ fields: [id], primary: true }]
fields:
  - { id: id, type: integer, nullable: false, writable: false }
  - { id: invoice_no, type: string(16), nullable: true, writable: false }
---
apiVersion: dendro.semantic/v1
kind: Binding
id: b.invoice
target: entity:analytics.invoice
relation: invoices
fields: { id: id, invoice_no: invoice_no }
"#
    .to_string()
}

fn attr_str<'a>(op: &'a dendro_ir::Operation, key: &str) -> Option<&'a str> {
    match op.attrs.get(key) {
        Some(Attr::Str(value)) => Some(value.as_str()),
        _ => None,
    }
}

#[test]
fn composed_providers_fix_transaction_snapshot_across_active_switch_and_scope() {
    let model_a_dir = temp_dir("model_a");
    fs::write(model_a_dir.join("model.yaml"), semantic_model(false)).unwrap();
    let model_b_dir = temp_dir("model_b");
    fs::write(model_b_dir.join("model.yaml"), semantic_model(true)).unwrap();
    let ext_dir = temp_dir("ext_model");
    fs::write(ext_dir.join("model.yaml"), extension_model()).unwrap();
    let ext_snapshot = compile_directory(&ext_dir, "extension").expect("compile extension");

    // File-backed semantic storage layer + active switch A -> B (compatible
    // addition of a tenant-scoped binding).
    let store_root = temp_dir("semantic_store");
    let storage = SemanticStorageAdapter::open(&store_root).expect("open storage");
    let snap_a = storage
        .sync_directory(&model_a_dir, "default", true, "t1")
        .expect("activate A");
    let storage_provider = StorageSemanticProvider::new(storage.clone(), "default");

    // Physical introspect base + YAML file overlay.
    let mut base_meta = InMemoryCatalog::new(true);
    base_meta.put_table(physical_table("orders", &["id", "order_no"]));
    base_meta.put_table(physical_table("orders_t2", &["id", "order_no"]));
    base_meta.put_table(physical_table("invoices", &["id", "invoice_no"]));
    let overlay_dir = temp_dir("meta_overlay");
    let overlay_path = overlay_dir.join("overlay.yaml");
    fs::write(
        &overlay_path,
        r#"
tables:
  - name: orders
    ext_fields:
      - { name: tags, strategy: sidecar_jsonb, table: orders_ext, json_path: [tags] }
"#,
    )
    .unwrap();
    let overlay = load_path(&overlay_path).expect("load file overlay");
    let metadata = Arc::new(CompositeCatalog::new(Arc::new(base_meta), overlay));
    let orders = metadata
        .table(&TableName::simple("orders"))
        .unwrap()
        .expect("orders table");
    assert_eq!(orders.columns.len(), 2);
    assert_eq!(orders.ext_fields.len(), 1);
    assert!(orders
        .sources
        .iter()
        .any(|source| source.starts_with("file:")));

    // Composite observability: first layer supplies runtime relation stats;
    // second layer adds explain capability/settings.
    let mut obs_db = InMemoryObservability::new().with_capabilities(ObservabilityCapabilities {
        server_version: Some("sqlite-test".into()),
        runtime_relation_stats: true,
        ..Default::default()
    });
    obs_db.record_relation(RelationObservation {
        relation: ObjectName::simple("orders"),
        estimated_rows: Some(500),
        live_rows: Some(480),
        ..Default::default()
    });
    let mut obs_ext = InMemoryObservability::new().with_capabilities(ObservabilityCapabilities {
        explain_analyze: true,
        server_settings: true,
        ..Default::default()
    });
    obs_ext.set_setting("custom.session", "on");
    obs_ext.record_relation(RelationObservation {
        relation: ObjectName::simple("orders"),
        estimated_rows: Some(999),
        ..Default::default()
    });
    let observability = Arc::new(
        CompositeObservabilityProvider::new(vec![
            ObservabilityProviderLayer {
                name: "db".into(),
                provider: Arc::new(obs_db),
            },
            ObservabilityProviderLayer {
                name: "external".into(),
                provider: Arc::new(obs_ext),
            },
        ])
        .expect("observability composition"),
    );
    assert!(observability.capabilities().runtime_relation_stats);
    assert!(observability.capabilities().explain_analyze);
    assert_eq!(observability.relations().len(), 1);

    let semantic = Arc::new(
        CompositeSemanticProvider::new(vec![
            SemanticProviderLayer {
                name: "file-storage".into(),
                provider: Arc::new(storage_provider),
            },
            SemanticProviderLayer {
                name: "extension".into(),
                provider: Arc::new(InMemorySemanticProvider::new(ext_snapshot)),
            },
        ])
        .expect("semantic composition"),
    );
    let bundle = RuntimeProviderComposition::new(
        metadata.clone(),
        observability.clone(),
        semantic.layers().to_vec(),
    )
    .expect("runtime composition");

    // Transaction starts while active semantic snapshot is A.
    let tx_a = bundle.begin_transaction().expect("tx A begin");
    assert_eq!(tx_a.pins().len(), 2);
    assert_eq!(tx_a.primary_pin().snapshot_id, snap_a.snapshot_id);
    assert_eq!(tx_a.pins()[1].0, "extension");

    // Another process switches active semantic snapshot to B.
    let snap_b = storage
        .sync_directory(&model_b_dir, "default", true, "t3")
        .expect("activate B");
    assert_ne!(snap_a.snapshot_id, snap_b.snapshot_id);
    assert_eq!(
        storage
            .active_record("default")
            .unwrap()
            .unwrap()
            .snapshot_id,
        snap_b.snapshot_id
    );

    let scope_t2 = SemanticScopeContext::new(Dialect::Sqlite).with_tenant("t2");
    let ctx_a = tx_a.rewrite_context().with_scope(&scope_t2);
    let parsed_a = parse_to_ssa(
        "SELECT order_no FROM sales_order",
        Dialect::Sqlite,
        Dialect::Sqlite,
        Some(&ctx_a),
    )
    .expect("query in fixed transaction A");
    let sql_a = parsed_a.emit_sql().expect("emit A");
    assert!(sql_a.contains("orders"), "{sql_a}");
    assert!(
        !sql_a.contains("orders_t2"),
        "transaction A must stay on snapshot A binding: {sql_a}"
    );
    let scan_a = parsed_a
        .module
        .ops
        .iter()
        .find(|op| op.name == "std.scan")
        .expect("scan");
    assert_eq!(
        attr_str(scan_a, "semantic.snapshot_id"),
        Some(snap_a.snapshot_id.as_str())
    );
    assert_eq!(
        attr_str(scan_a, "semantic.object_id"),
        Some("entity:sales.order")
    );
    assert_eq!(
        scan_a.attrs.get("semantic.stats.rows"),
        Some(&Attr::Int(500)),
        "composite observability first-layer relation stats must reach scan provenance"
    );
    assert_eq!(
        scan_a.attrs.get("semantic.stats.live_rows"),
        Some(&Attr::Int(480))
    );
    assert_eq!(
        scan_a.attrs.get("semantic.stats.observability_epoch"),
        Some(&Attr::Int(observability.epoch() as i64))
    );
    assert_eq!(attr_str(scan_a, "semantic.stats.source").is_some(), true);

    // Extension semantic provider layer is present in the same transaction.
    let parsed_ext = parse_to_ssa(
        "SELECT invoice_no FROM analytics_invoice",
        Dialect::Sqlite,
        Dialect::Sqlite,
        Some(&ctx_a),
    )
    .expect("extension entity query");
    let sql_ext = parsed_ext.emit_sql().expect("emit extension");
    assert!(sql_ext.contains("invoices"), "{sql_ext}");

    // A new transaction after activation sees snapshot B and the tenant t2
    // scoped binding (orders_t2).
    let tx_b = bundle.begin_transaction().expect("tx B begin");
    assert_eq!(tx_b.primary_pin().snapshot_id, snap_b.snapshot_id);
    let ctx_b = tx_b.rewrite_context().with_scope(&scope_t2);
    let parsed_b = parse_to_ssa(
        "SELECT order_no FROM sales_order",
        Dialect::Sqlite,
        Dialect::Sqlite,
        Some(&ctx_b),
    )
    .expect("query in transaction B");
    let sql_b = parsed_b.emit_sql().expect("emit B");
    assert!(sql_b.contains("orders_t2"), "{sql_b}");
    let scan_b = parsed_b
        .module
        .ops
        .iter()
        .find(|op| op.name == "std.scan")
        .expect("scan B");
    assert_eq!(
        attr_str(scan_b, "semantic.snapshot_id"),
        Some(snap_b.snapshot_id.as_str())
    );
    assert_eq!(
        attr_str(scan_b, "semantic.binding_scope.tenant"),
        Some("t2")
    );

    // Physical metadata remains authoritative: a physical table name resolves
    // through CompositeCatalog without semantic entity fallback.
    let parsed_physical = parse_to_ssa(
        "SELECT id FROM orders",
        Dialect::Sqlite,
        Dialect::Sqlite,
        Some(&ctx_b),
    )
    .expect("physical query");
    assert!(parsed_physical.emit_sql().unwrap().contains("orders"));
    let physical_scan = parsed_physical
        .module
        .ops
        .iter()
        .find(|op| op.name == "std.scan")
        .expect("physical scan");
    assert!(attr_str(physical_scan, "semantic.object_id").is_none());
}
