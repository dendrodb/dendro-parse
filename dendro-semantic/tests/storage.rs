use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use dendro_semantic::SemanticStorageAdapter;

fn temp_dir(name: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "dendro_semantic_storage_it_{name}_{}_{nanos}",
        std::process::id()
    ));
    fs::create_dir_all(&dir).expect("temp dir");
    dir
}

fn write_model(dir: &Path, name_type: &str, extra: bool, extra2: bool) {
    let mut fields = format!(
        "  - {{ id: id, type: integer, nullable: false, writable: false }}\n  - {{ id: name, type: {name_type}, nullable: true, writable: false }}"
    );
    let mut bindings = "  id: id\n  name: name\n".to_string();
    if extra {
        fields.push_str(
            "\n  - { id: extra, type: string(8), nullable: true, writable: false }",
        );
        bindings.push_str("  extra: extra\n");
    }
    if extra2 {
        fields.push_str(
            "\n  - { id: extra2, type: string(8), nullable: true, writable: false }",
        );
        bindings.push_str("  extra2: extra2\n");
    }
    fs::write(
        dir.join("model.yaml"),
        format!(
            r#"
apiVersion: dendro.semantic/v1
kind: Entity
id: t
versioning: latest
keys: [{{ fields: [id], primary: true }}]
fields:
{fields}
---
apiVersion: dendro.semantic/v1
kind: Binding
id: b
target: entity:t
relation: t_phys
fields:
{bindings}"#
        ),
    )
    .expect("write model");
}

#[test]
fn publish_activate_load_audit_and_idempotent_resync() {
    let store_root = temp_dir("store");
    let model = temp_dir("model");
    write_model(&model, "string(32)", false, false);
    let adapter = SemanticStorageAdapter::open(&store_root).expect("open store");
    assert!(adapter.list_scopes().unwrap().is_empty());

    let published = adapter
        .sync_directory(&model, "default", false, "t0")
        .expect("publish inactive");
    assert!(published.inserted);
    assert!(!published.activated);
    assert_eq!(published.epoch, 0);
    assert_eq!(published.active_snapshot_id, None);
    assert!(adapter.load_active_snapshot("default").unwrap().is_none());
    assert!(adapter.load_snapshot(&published.snapshot_id).unwrap().is_some());
    assert_eq!(adapter.audit_log(None).unwrap()[0].action, "publish");

    let activated = adapter
        .sync_directory(&model, "default", true, "t1")
        .expect("activate existing");
    assert!(!activated.inserted);
    assert!(activated.activated);
    assert_eq!(activated.epoch, 1);
    assert_eq!(
        activated.active_snapshot_id.as_deref(),
        Some(published.snapshot_id.as_str())
    );
    let record = adapter.active_record("default").unwrap().unwrap();
    assert_eq!(record.snapshot_id, published.snapshot_id);
    assert_eq!(record.epoch, 1);
    assert_eq!(record.activated_at, "t1");
    let active = adapter.load_active_snapshot("default").unwrap().unwrap();
    assert_eq!(active.snapshot_id, published.snapshot_id);
    let provider = adapter.active_provider("default").unwrap().unwrap();
    assert_eq!(provider.snapshot_id(), published.snapshot_id);

    let resync = adapter
        .sync_directory(&model, "default", true, "t2")
        .expect("idempotent activate");
    assert!(!resync.inserted);
    assert!(!resync.activated);
    assert_eq!(resync.epoch, 1);
    assert_eq!(adapter.audit_log(None).unwrap().len(), 2);
    assert_eq!(
        adapter
            .list_scopes()
            .unwrap()
            .into_iter()
            .map(|record| record.scope)
            .collect::<Vec<_>>(),
        vec!["default".to_string()]
    );
    let _ = fs::remove_dir_all(store_root);
    let _ = fs::remove_dir_all(model);
}

#[test]
fn multi_scope_isolation_breaking_gate_and_activation() {
    let store_root = temp_dir("multi_store");
    let base = temp_dir("base_model");
    write_model(&base, "string(32)", false, false);
    let store = SemanticStorageAdapter::open(&store_root).expect("open store");

    let tenant_a_old = store
        .sync_directory(&base, "tenant-a", true, "t0")
        .expect("sync tenant-a");
    let tenant_b_old = store
        .sync_directory(&base, "tenant-b", true, "t0")
        .expect("sync tenant-b");
    assert_ne!(tenant_a_old.snapshot_id, tenant_b_old.snapshot_id);
    assert_eq!(store.list_scopes().unwrap().len(), 2);
    assert_eq!(
        store
            .active_record("tenant-b")
            .unwrap()
            .unwrap()
            .snapshot_id,
        tenant_b_old.snapshot_id
    );

    // Breaking change rejected for active activation; other scope untouched.
    let broken = temp_dir("broken_model");
    write_model(&broken, "integer", false, false);
    let err = store
        .sync_directory(&broken, "tenant-a", true, "t1")
        .expect_err("breaking change must fail activation");
    assert_eq!(err.code, "semantic_compat");
    assert_eq!(
        store.load_active_snapshot("tenant-a").unwrap().unwrap().snapshot_id,
        tenant_a_old.snapshot_id
    );
    assert_eq!(
        store.active_record("tenant-b").unwrap().unwrap().snapshot_id,
        tenant_b_old.snapshot_id
    );

    // Compatible additive change activates for tenant-a with next epoch.
    let compatible = temp_dir("compatible_model");
    write_model(&compatible, "string(32)", true, false);
    let tenant_a_new = store
        .sync_directory(&compatible, "tenant-a", true, "t2")
        .expect("compatible activation");
    assert!(tenant_a_new.inserted && tenant_a_new.activated);
    assert_eq!(tenant_a_new.epoch, 2);
    assert_eq!(
        store.active_record("tenant-b").unwrap().unwrap().snapshot_id,
        tenant_b_old.snapshot_id
    );
    assert!(store.load_snapshot(&tenant_a_old.snapshot_id).unwrap().is_some());

    // Publish a second compatible snapshot inactive, then activate it.
    let compatible2 = temp_dir("compatible2_model");
    write_model(&compatible2, "string(32)", true, true);
    let pending = store
        .sync_directory(&compatible2, "tenant-a", false, "t3")
        .expect("publish inactive");
    assert!(pending.inserted && !pending.activated);
    assert_eq!(pending.epoch, 2);
    assert_eq!(
        store.active_record("tenant-a").unwrap().unwrap().snapshot_id,
        tenant_a_new.snapshot_id
    );
    let activated = store
        .activate_snapshot("tenant-a", &pending.snapshot_id, "t4")
        .expect("activate published snapshot");
    assert!(activated.activated);
    assert_eq!(activated.epoch, 3);
    assert_eq!(
        store.active_record("tenant-a").unwrap().unwrap().snapshot_id,
        pending.snapshot_id
    );
    // Cross-scope activation fails closed.
    let err = store
        .activate_snapshot("tenant-b", &pending.snapshot_id, "t5")
        .expect_err("wrong scope activation must fail");
    assert!(err.message.contains("belongs to scope `tenant-a`"), "{err}");

    assert_eq!(store.list_scopes().unwrap().len(), 2);
    assert_eq!(store.list_snapshots(Some("tenant-b")).unwrap().len(), 1);
    assert_eq!(store.list_snapshots(Some("tenant-a")).unwrap().len(), 3);
    let audit_a = store.audit_log(Some("tenant-a")).unwrap();
    assert!(audit_a.iter().any(|event| event.action == "activate"));
    assert!(store
        .audit_log(None)
        .unwrap()
        .iter()
        .all(|event| event.scope == "tenant-a" || event.scope == "tenant-b"));

    let _ = fs::remove_dir_all(store_root);
    let _ = fs::remove_dir_all(base);
    let _ = fs::remove_dir_all(broken);
    let _ = fs::remove_dir_all(compatible);
    let _ = fs::remove_dir_all(compatible2);
}
