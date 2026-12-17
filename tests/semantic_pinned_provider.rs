//! Pinned record resolution: write-time historical structure/binding with
//! policies always taken from the current active snapshot.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use dendro_ir::channel::Dialect as IrDialect;
use dendro_ir::meta::InMemoryCatalog;
use dendro_ir::observe::RewriteContext;
use dendro_ir::semantic::{PinnedRecordVersion, SemanticProvider};
use dendro_parse::parse_to_ssa;
use dendro_semantic::{compile_directory, InMemorySemanticProvider, PinnedSemanticProvider};
use std::sync::Arc;

fn temp_dir(name: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "dendro_parse_pinned_{name}_{}_{nanos}",
        std::process::id()
    ));
    fs::create_dir_all(&dir).expect("temp dir");
    dir
}

fn write_model(dir: &Path, order_column: &str, tenant_column: &str, legacy_policy: bool) {
    let mut yaml = format!(
        r#"
apiVersion: dendro.semantic/v1
kind: Entity
id: sales.order
versioning: pinned
keys: [{{ fields: [id], primary: true }}]
fields:
  - {{ id: id, type: integer, nullable: false, writable: false }}
  - {{ id: tenant_id, type: integer, nullable: false, writable: false }}
  - {{ id: order_no, type: string(16), nullable: false, writable: false }}
---
apiVersion: dendro.semantic/v1
kind: Binding
id: any.sales_order
target: entity:sales.order
relation: orders
fields:
  id: id
  tenant_id: {tenant_column}
  order_no: {order_column}
"#
    );
    if legacy_policy {
        yaml.push_str(
            r#"
---
apiVersion: dendro.semantic/v1
kind: Policy
id: legacy.allow_all
resource: entity:sales.order
actions: [read]
effect: allow
roles: []
"#,
        );
    } else {
        yaml.push_str(
            r#"
---
apiVersion: dendro.semantic/v1
kind: Policy
id: current.tenant_filter
resource: entity:sales.order
actions: [read]
effect: allow
roles: []
condition:
  op: eq
  args:
    - { op: field, ref: "entity:sales.order#tenant_id" }
    - { op: literal, value: 42 }
"#,
        );
    }
    fs::write(dir.join("model.yaml"), yaml).expect("write model");
}

#[test]
fn pinned_provider_uses_historical_binding_and_current_policy() {
    let root = temp_dir("history");
    let old_dir = root.join("old");
    let new_dir = root.join("new");
    fs::create_dir_all(&old_dir).unwrap();
    fs::create_dir_all(&new_dir).unwrap();
    write_model(&old_dir, "order_number_old", "tenant_col_old", true);
    write_model(&new_dir, "order_number_new", "tenant_col_new", false);
    let old = compile_directory(&old_dir, "default").expect("compile old");
    let new = compile_directory(&new_dir, "default").expect("compile new");
    assert_ne!(old.snapshot_id, new.snapshot_id);
    // Sanity: old snapshot's own resolution uses its legacy policy.
    assert_eq!(
        old.resolve_relation("sales_order", IrDialect::Sqlite)
            .unwrap()
            .unwrap()
            .policies
            .iter()
            .map(|p| p.id.as_str())
            .collect::<Vec<_>>(),
        vec!["legacy.allow_all"]
    );

    let base: Arc<dyn SemanticProvider> = Arc::new(
        InMemorySemanticProvider::new(new.clone()).with_snapshot(old.clone()),
    );
    assert_eq!(
        base.snapshot(old.snapshot_id.as_str())
            .unwrap()
            .unwrap()
            .snapshot_id,
        old.snapshot_id
    );
    assert_eq!(
        base.snapshot(new.snapshot_id.as_str())
            .unwrap()
            .unwrap()
            .snapshot_id,
        new.snapshot_id
    );

    let version = PinnedRecordVersion::new(
        "entity:sales.order",
        "id=1",
        old.snapshot_id.clone(),
        old.content_hash.clone(),
    );
    let pinned = Arc::new(PinnedSemanticProvider::new(base.clone(), version.clone()).expect("pinned provider"));
    assert_eq!(pinned.version(), &version);
    let meta = InMemoryCatalog::new(true);
    let ctx = RewriteContext::with_semantic(&meta, pinned.as_ref() as &dyn SemanticProvider);
    let parsed = parse_to_ssa(
        "SELECT order_no FROM sales_order",
        IrDialect::Sqlite,
        IrDialect::Sqlite,
        Some(&ctx),
    )
    .expect("pinned semantic query lowers");
    dendro_ir::verify(&parsed.module).expect("IR verifies");
    let sql = parsed.emit_sql().expect("emit pinned SQL");
    // Historical structure/binding comes from the old snapshot.
    assert!(sql.contains("order_number_old"), "sql: {sql}");
    assert!(!sql.contains("order_number_new"), "sql: {sql}");
    // Current policy is applied, referencing the historical logical field
    // mapping (tenant_col_old), and legacy allow_all row policy is not used.
    assert!(sql.contains("tenant_col_old = 42"), "sql: {sql}");

    // A non-pinned object or wrong hash fails closed.
    let latest_dir = root.join("latest");
    fs::create_dir_all(&latest_dir).unwrap();
    write_model(&latest_dir, "order_number_new", "tenant_col_new", false);
    let latest_text = fs::read_to_string(latest_dir.join("model.yaml"))
        .unwrap()
        .replace("versioning: pinned", "versioning: latest");
    fs::write(latest_dir.join("model.yaml"), latest_text).unwrap();
    let latest = compile_directory(&latest_dir, "default").unwrap();
    let latest_base = Arc::new(InMemorySemanticProvider::new(latest.clone()));
    let mut bad = version.clone();
    bad.snapshot_id = latest.snapshot_id.clone();
    bad.content_hash = latest.content_hash.clone();
    let error = PinnedSemanticProvider::new(latest_base, bad)
        .expect_err("pinned provider requires pinned snapshot");
    assert_eq!(error.code, "semantic_pinned");
    let mut wrong_hash = version;
    wrong_hash.content_hash = "deadbeef".into();
    let error = PinnedSemanticProvider::new(base, wrong_hash).expect_err("hash mismatch");
    assert!(error.message.contains("content hash mismatch"), "{error}");
    let _ = fs::remove_dir_all(root);
}
