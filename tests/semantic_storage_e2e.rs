//! End-to-end coverage for the transactional semantic storage adapter:
//! declared model -> synced active snapshot -> parser resolution through the
//! storage-loaded provider, including immutable history and scope isolation.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use dendro_ir::channel::Dialect as IrDialect;
use dendro_ir::meta::InMemoryCatalog;
use dendro_ir::observe::RewriteContext;
use dendro_parse::parse_to_ssa;
use dendro_semantic::{InMemorySemanticProvider, SemanticStorageAdapter};

fn temp_dir(name: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "dendro_parse_semantic_storage_{name}_{}_{nanos}",
        std::process::id()
    ));
    fs::create_dir_all(&dir).expect("temp dir");
    dir
}

fn write_model(dir: &Path, include_amount: bool) {
    let amount_field = if include_amount {
        "\n  - { id: amount, type: integer, nullable: true, writable: false }"
    } else {
        ""
    };
    let amount_mapping = if include_amount {
        "\n  amount: amount_col"
    } else {
        ""
    };
    fs::write(
        dir.join("model.yaml"),
        format!(
            r#"
apiVersion: dendro.semantic/v1
kind: Entity
id: sales.order
versioning: latest
fields:
  - {{ id: id, type: integer, nullable: false, writable: false }}
  - {{ id: order_no, type: string(32), nullable: false, writable: false }}{amount_field}
---
apiVersion: dendro.semantic/v1
kind: Binding
id: any.sales_order
target: entity:sales.order
relation: orders
fields:
  id: id
  order_no: order_number{amount_mapping}
"#
        ),
    )
    .expect("write model");
}

fn attr_str<'a>(op: &'a dendro_ir::Operation, key: &str) -> Option<&'a str> {
    match op.attrs.get(key) {
        Some(dendro_ir::Attr::Str(value)) => Some(value.as_str()),
        _ => None,
    }
}

fn parse_with_provider(sql: &str, provider: &InMemorySemanticProvider) -> (String, String, String) {
    let meta = InMemoryCatalog::new(true);
    let ctx = RewriteContext::with_semantic(&meta, provider);
    let parsed = parse_to_ssa(sql, IrDialect::Sqlite, IrDialect::Sqlite, Some(&ctx))
        .expect("parse through storage-loaded semantic provider");
    dendro_ir::verify(&parsed.module).expect("IR verifies");
    let scan = parsed
        .module
        .ops
        .iter()
        .find(|op| op.name == "std.scan")
        .expect("semantic scan");
    let snapshot_id = attr_str(scan, "semantic.snapshot_id")
        .expect("snapshot id on scan")
        .to_string();
    let sql = parsed.emit_sql().expect("emit SQL");
    (sql, snapshot_id, String::new())
}

#[test]
fn storage_active_provider_resolves_parser_and_tracks_scope_history() {
    let root = temp_dir("root");
    let store_root = root.join("store");
    let model_v1 = root.join("model_v1");
    let model_v2 = root.join("model_v2");
    fs::create_dir_all(&model_v1).unwrap();
    fs::create_dir_all(&model_v2).unwrap();
    write_model(&model_v1, false);
    write_model(&model_v2, true);

    {
        let store = SemanticStorageAdapter::open(&store_root).expect("open store");

        let first = store
            .sync_directory(&model_v1, "tenant-a", true, "2026-01-01T00:00:00Z")
            .expect("publish v1");
        assert!(first.inserted);
        assert!(first.activated);
        assert_eq!(first.epoch, 1);
        let v1_id = first.snapshot_id.clone();

        // Same declaration directory in another scope is a distinct immutable snapshot.
        let other = store
            .sync_directory(&model_v1, "tenant-b", true, "2026-01-01T00:00:00Z")
            .expect("publish tenant-b");
        assert_ne!(other.snapshot_id, v1_id);
        assert_eq!(other.scope, "tenant-b");
        assert_eq!(store.list_scopes().unwrap().len(), 2);

        // Idempotent resync does not add an epoch or new snapshot.
        let replay = store
            .sync_directory(&model_v1, "tenant-a", true, "2026-01-01T00:00:01Z")
            .expect("idempotent resync");
        assert!(!replay.inserted);
        assert_eq!(replay.epoch, 1);
        assert_eq!(replay.snapshot_id, v1_id);

        let provider_v1 = store
            .active_provider("tenant-a")
            .expect("load active provider")
            .expect("active snapshot exists");
        let (sql, snapshot_id, _) = parse_with_provider("SELECT order_no FROM sales_order", &provider_v1);
        assert_eq!(snapshot_id, v1_id);
        assert!(sql.contains("order_number"), "sql: {sql}");
        assert!(sql.contains("FROM orders AS sales_order"), "sql: {sql}");

        // Publishing a compatible update without activation keeps v1 active.
        let stale = store
            .sync_directory(&model_v2, "tenant-a", false, "2026-01-02T00:00:00Z")
            .expect("publish inactive v2");
        assert!(stale.inserted);
        assert!(!stale.activated);
        assert_eq!(stale.epoch, 1);
        let v2_id = stale.snapshot_id.clone();
        let active_after_inactive = store
            .active_provider("tenant-a")
            .unwrap()
            .expect("active still v1");
        assert_eq!(active_after_inactive.snapshot_id(), v1_id);

        // Activation advances epoch and switches the provider used by the parser.
        let activated = store
            .activate_snapshot("tenant-a", &v2_id, "2026-01-02T00:00:01Z")
            .expect("activate v2");
        assert!(activated.activated);
        assert_eq!(activated.epoch, 2);
        let provider_v2 = store
            .active_provider("tenant-a")
            .unwrap()
            .expect("active v2");
        assert!(provider_v2.history_len() >= 1, "scope history retained for pinned reads");
        let (sql, snapshot_id, _) = parse_with_provider("SELECT amount FROM sales_order", &provider_v2);
        assert_eq!(snapshot_id, v2_id);
        assert!(sql.contains("amount_col"), "sql: {sql}");
        assert!(sql.contains("FROM orders AS sales_order"), "sql: {sql}");

        // The older snapshot remains loadable as an immutable address.
        let historical = store
            .load_snapshot(&v1_id)
            .expect("load v1 history")
            .expect("v1 exists");
        let historical_provider = InMemorySemanticProvider::new(historical);
        let (sql, snapshot_id, _) =
            parse_with_provider("SELECT order_no FROM sales_order", &historical_provider);
        assert_eq!(snapshot_id, v1_id);
        assert!(sql.contains("order_number"), "sql: {sql}");

        // Tenant-b remains pinned to its own v1 snapshot.
        let provider_b = store
            .active_provider("tenant-b")
            .unwrap()
            .expect("tenant-b active");
        assert_eq!(provider_b.snapshot_id(), other.snapshot_id);
        let audit_a = store.audit_log(Some("tenant-a")).unwrap();
        assert!(audit_a.iter().any(|event| event.action == "activate"));
        assert!(audit_a.iter().all(|event| event.scope == "tenant-a"));
    }

    // Reopening recovers the durable active pointers and audit history.
    let reopened = SemanticStorageAdapter::open(&store_root).expect("reopen store");
    let provider = reopened
        .active_provider("tenant-a")
        .unwrap()
        .expect("recovered active v2");
    let (sql, _, _) = parse_with_provider("SELECT order_no FROM sales_order", &provider);
    assert!(sql.contains("order_number"), "sql: {sql}");
    assert!(reopened.audit_log(Some("tenant-a")).unwrap().len() >= 3);

    let _ = fs::remove_dir_all(&root);
}
