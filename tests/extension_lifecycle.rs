//! Extension lifecycle/tombstone/field-group lowering provenance.

use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use dendro_ir::channel::Dialect;
use dendro_ir::meta::InMemoryCatalog;
use dendro_ir::observe::RewriteContext;
use dendro_ir::Attr;
use dendro_parse::parse_to_ssa;
use dendro_semantic::{compile_directory, InMemorySemanticProvider};

fn temp_dir(name: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "dendro_parse_extension_lifecycle_{name}_{}_{nanos}",
        std::process::id()
    ));
    fs::create_dir_all(&dir).expect("temp dir");
    dir
}

#[test]
fn semantic_scan_exposes_deprecated_and_field_group_provenance() {
    let dir = temp_dir("lowering");
    fs::write(
        dir.join("model.yaml"),
        r#"
apiVersion: dendro.semantic/v1
kind: Entity
id: sales.order
versioning: latest
extensible: { fields: true }
keys: [{ fields: [id], primary: true }]
fields:
  - { id: id, type: integer, nullable: false, writable: false }
  - { id: order_no, type: string(16), nullable: false, writable: false }
---
apiVersion: dendro.semantic/v1
kind: Binding
id: b.order
target: entity:sales.order
relation: orders
fields: { id: id, order_no: order_number, eco_level: eco_level }
---
apiVersion: dendro.semantic/v1
kind: Extension
id: acme.esg
version: "1.1.0"
target: entity:sales.order
fields:
  - id: eco_level
    type: string(1)
    nullable: true
    writable: false
    lifecycle: deprecated
    reason: use eco_rating
fieldGroups:
  - { id: eco, fields: [eco_level] }
"#,
    )
    .expect("write model");
    let snapshot = compile_directory(&dir, "default").expect("compile model");
    let provider = InMemorySemanticProvider::new(snapshot);
    let meta = InMemoryCatalog::new(true);
    let context = RewriteContext::with_semantic(&meta, &provider);
    let parsed = parse_to_ssa(
        "SELECT order_no, eco_level FROM sales_order",
        Dialect::Pg,
        Dialect::Pg,
        Some(&context),
    )
    .expect("lower deprecated field query");
    dendro_ir::verify(&parsed.module).expect("verify");
    let scan = parsed
        .module
        .ops
        .iter()
        .find(|op| op.name == "std.scan")
        .expect("scan");
    let field_len = match scan.attrs.get("semantic.field_len") {
        Some(Attr::Int(value)) => *value as usize,
        _ => 0,
    };
    let mut saw_eco = false;
    for index in 0..field_len {
        if matches!(
            scan.attrs.get(&format!("semantic.field.{index}.field_id")),
            Some(Attr::Str(field_id)) if field_id == "eco_level"
        ) {
            assert_eq!(
                scan.attrs.get(&format!("semantic.field.{index}.deprecated")),
                Some(&Attr::Bool(true))
            );
            saw_eco = true;
        }
    }
    assert!(saw_eco, "eco_level semantic field attrs missing");
    assert_eq!(
        scan.attrs.get("semantic.field_group_len"),
        Some(&Attr::Int(1))
    );
    assert_eq!(
        scan.attrs.get("semantic.field_group.0.extension_id"),
        Some(&Attr::Str("acme.esg".into()))
    );
    assert_eq!(
        scan.attrs.get("semantic.field_group.0.id"),
        Some(&Attr::Str("eco".into()))
    );
    assert_eq!(
        scan.attrs.get("semantic.field_group.0.field_len"),
        Some(&Attr::Int(1))
    );
    assert_eq!(
        scan.attrs.get("semantic.field_group.0.field.0"),
        Some(&Attr::Str("eco_level".into()))
    );
    let sql = parsed.emit_sql().expect("emit");
    assert!(sql.contains("eco_level"), "{sql}");
    let _ = fs::remove_dir_all(dir);
}
