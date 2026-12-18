//! Extension lifecycle, field tombstones/deprecation and field-group semantics.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use dendro_ir::channel::Dialect;
use dendro_aef::semantic::ExtensionLifecycle;
use dendro_semantic::{
    build_migration_plan, check_snapshot_compatibility, compile_directory, ChangeSeverity,
};

fn temp_dir(name: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "dendro_extension_lifecycle_{name}_{}_{nanos}",
        std::process::id()
    ));
    fs::create_dir_all(&dir).expect("temp dir");
    dir
}

const ENTITY_ONLY: &str = r#"
apiVersion: dendro.semantic/v1
kind: Entity
id: sales.order
versioning: latest
extensible: { fields: true, fieldPolicies: true, indexHints: true }
keys: [{ fields: [id], primary: true }]
fields:
  - { id: id, type: integer, nullable: false, writable: false }
  - { id: order_no, type: string(16), nullable: false, writable: false }
"#;

const BINDING_ALL_FIELDS: &str = r#"  id: id
  order_no: order_number
  eco_level: eco_level
  legacy_code: legacy_code"#;
const BINDING_ECO_ONLY: &str = r#"  id: id
  order_no: order_number
  eco_level: eco_level"#;
const BINDING_BASE_ONLY: &str = r#"  id: id
  order_no: order_number"#;

fn write_model(dir: &Path, binding_fields: &str, extension_yaml: &str) {
    let mut model = String::from(ENTITY_ONLY);
    model.push_str("---\napiVersion: dendro.semantic/v1\nkind: Binding\nid: b.order\ntarget: entity:sales.order\nrelation: orders\nfields:\n");
    model.push_str(binding_fields);
    model.push('\n');
    if !extension_yaml.is_empty() {
        model.push_str("---\napiVersion: dendro.semantic/v1\nkind: Extension\nid: acme.esg\ntarget: entity:sales.order\n");
        model.push_str(extension_yaml);
        model.push('\n');
    }
    fs::write(dir.join("model.yaml"), model).expect("write model");
}

fn active_extension() -> PathBuf {
    let dir = temp_dir("active");
    write_model(
        &dir,
        BINDING_ALL_FIELDS,
        r#"version: "1.0.0"
namespace: acme
lifecycle: active
fields:
  - { id: eco_level, type: string(1), nullable: true, writable: false }
  - { id: legacy_code, type: string(16), nullable: true, writable: false }
fieldGroups:
  - { id: eco, fields: [eco_level, legacy_code] }
policies:
  - id: acme.esg.deny_eco
    fields: [extension:acme.esg#eco_level]
    actions: [read]
    effect: deny"#,
    );
    dir
}

#[test]
fn field_deprecation_and_tombstone_filter_resolution_and_break_compatibility() {
    let old_dir = active_extension();
    let old = compile_directory(&old_dir, "default").expect("compile old");
    let old_ext = &old.extensions["acme.esg"];
    assert_eq!(old_ext.lifecycle, ExtensionLifecycle::Active);
    assert_eq!(old_ext.fields.len(), 2);
    assert_eq!(old_ext.field_groups.len(), 1);
    assert!(old.policies.contains_key("acme.esg.deny_eco"));
    let old_relation = old
        .resolve_relation("sales_order", Dialect::Pg)
        .expect("resolve old")
        .expect("old entity resolves");
    assert_eq!(old_relation.field_groups.len(), 1);
    assert_eq!(
        old_relation.field_groups[0].fields,
        vec!["eco_level", "legacy_code"]
    );
    assert!(old_relation.column("eco_level").is_some());
    assert!(!old_relation.column("eco_level").unwrap().deprecated);
    assert!(old_relation.column("legacy_code").is_some());

    let new_dir = temp_dir("deprecated");
    write_model(
        &new_dir,
        BINDING_ECO_ONLY,
        r#"version: "1.1.0"
namespace: acme
lifecycle: active
fields:
  - id: eco_level
    type: string(1)
    nullable: true
    writable: false
    lifecycle: deprecated
    reason: use eco_rating
  - id: legacy_code
    type: string(16)
    nullable: true
    writable: false
    lifecycle: tombstoned
    replacedBy: eco_level
    reason: legacy layout retired
fieldGroups:
  - { id: eco, fields: [eco_level] }
policies:
  - id: acme.esg.deny_eco
    fields: [extension:acme.esg#eco_level]
    actions: [read]
    effect: deny"#,
    );
    let new = compile_directory(&new_dir, "default").expect("compile deprecated/tombstoned");
    let extension = &new.extensions["acme.esg"];
    assert_eq!(extension.fields.len(), 1);
    assert_eq!(extension.fields[0].id, "eco_level");
    assert_eq!(extension.field_lifecycle.len(), 2);
    assert_eq!(
        extension.field_lifecycle_state("legacy_code"),
        ExtensionLifecycle::Tombstoned
    );
    assert_eq!(
        extension.field_lifecycle_state("eco_level"),
        ExtensionLifecycle::Deprecated
    );
    assert_eq!(
        extension
            .tombstone_for("legacy_code")
            .and_then(|entry| entry.replaced_by.as_deref()),
        Some("eco_level")
    );
    assert!(new.policies.contains_key("acme.esg.deny_eco"));

    let relation = new
        .resolve_relation("sales_order", Dialect::Pg)
        .expect("resolve new")
        .expect("new entity resolves");
    assert!(relation.column("eco_level").is_some());
    assert!(relation.column("eco_level").unwrap().deprecated);
    assert!(relation.column("legacy_code").is_none());
    assert_eq!(relation.field_groups.len(), 1);
    assert_eq!(relation.field_groups[0].fields, vec!["eco_level"]);

    let report = check_snapshot_compatibility(&old, &new);
    assert!(report.changes.iter().any(|change| {
        change.code == "extension_field_deprecated"
            && change.severity == ChangeSeverity::Compatible
    }));
    assert!(report.changes.iter().any(|change| {
        change.code == "extension_field_tombstoned"
            && change.severity == ChangeSeverity::Breaking
    }));
    assert!(report
        .breaking_changes()
        .iter()
        .any(|change| change.code == "field_removed" && change.object.contains("legacy_code")));
    assert!(build_migration_plan(&old, &new).requires_migration());

    let _ = fs::remove_dir_all(old_dir);
    let _ = fs::remove_dir_all(new_dir);
}

#[test]
fn deprecated_and_tombstoned_extension_lifecycle_removes_active_surface() {
    let old_dir = active_extension();
    let old = compile_directory(&old_dir, "default").expect("compile old");

    let deprecated_dir = temp_dir("ext_deprecated");
    write_model(
        &deprecated_dir,
        BINDING_ALL_FIELDS,
        r#"version: "1.2.0"
lifecycle: deprecated
fields:
  - { id: eco_level, type: string(1), nullable: true, writable: false }
  - { id: legacy_code, type: string(16), nullable: true, writable: false }
fieldGroups:
  - { id: eco, fields: [eco_level, legacy_code] }
policies:
  - id: acme.esg.deny_eco
    fields: [extension:acme.esg#eco_level]
    actions: [read]
    effect: deny"#,
    );
    let deprecated = compile_directory(&deprecated_dir, "default").expect("compile deprecated ext");
    let ext = &deprecated.extensions["acme.esg"];
    assert_eq!(ext.lifecycle, ExtensionLifecycle::Deprecated);
    assert_eq!(ext.fields.len(), 2);
    assert!(ext.is_field_deprecated("eco_level"));
    assert!(ext.is_field_deprecated("legacy_code"));
    let relation = deprecated
        .resolve_relation("sales_order", Dialect::Pg)
        .unwrap()
        .unwrap();
    assert!(relation.column("eco_level").unwrap().deprecated);
    let report = check_snapshot_compatibility(&old, &deprecated);
    assert!(report.compatible());
    assert!(report
        .changes
        .iter()
        .any(|change| change.code == "extension_deprecated"));
    let _ = fs::remove_dir_all(deprecated_dir);

    let tombstone_dir = temp_dir("ext_tombstone");
    write_model(
        &tombstone_dir,
        BINDING_ALL_FIELDS,
        r#"version: "1.3.0"
lifecycle: tombstoned
fields:
  - { id: eco_level, type: string(1), nullable: true, writable: false }
  - { id: legacy_code, type: string(16), nullable: true, writable: false }
fieldGroups:
  - { id: eco, fields: [eco_level, legacy_code] }"#,
    );
    let err = compile_directory(&tombstone_dir, "default")
        .expect_err("binding still maps tombstoned fields");
    assert_eq!(err.code, "semantic_binding");

    write_model(
        &tombstone_dir,
        BINDING_BASE_ONLY,
        r#"version: "1.3.0"
lifecycle: tombstoned
fields:
  - { id: eco_level, type: string(1), nullable: true, writable: false }
  - { id: legacy_code, type: string(16), nullable: true, writable: false }
fieldGroups:
  - { id: eco, fields: [eco_level, legacy_code] }
policies:
  - id: acme.esg.deny_eco
    fields: [extension:acme.esg#eco_level]
    actions: [read]
    effect: deny"#,
    );
    let tombstoned = compile_directory(&tombstone_dir, "default").expect("compile tombstoned ext");
    let ext = &tombstoned.extensions["acme.esg"];
    assert_eq!(ext.lifecycle, ExtensionLifecycle::Tombstoned);
    assert!(ext.fields.is_empty());
    assert!(ext.expose.is_empty());
    assert!(ext.members.is_empty());
    assert!(ext.field_groups.is_empty());
    assert_eq!(ext.field_lifecycle.len(), 2);
    assert!(ext
        .field_lifecycle
        .iter()
        .all(|entry| entry.lifecycle == ExtensionLifecycle::Tombstoned));
    assert!(!tombstoned.policies.contains_key("acme.esg.deny_eco"));
    let relation = tombstoned
        .resolve_relation("sales_order", Dialect::Pg)
        .unwrap()
        .unwrap();
    assert!(relation.column("eco_level").is_none());
    assert!(relation.column("legacy_code").is_none());
    assert!(relation.field_groups.is_empty());
    let report = check_snapshot_compatibility(&old, &tombstoned);
    assert!(!report.compatible());
    assert!(report.changes.iter().any(|change| {
        change.code == "extension_tombstoned" && change.severity == ChangeSeverity::Breaking
    }));
    assert!(report
        .changes
        .iter()
        .any(|change| change.code == "policy_removed"));
    assert!(build_migration_plan(&old, &tombstoned).requires_migration());

    let _ = fs::remove_dir_all(old_dir);
    let _ = fs::remove_dir_all(tombstone_dir);
}

#[test]
fn invalid_lifecycle_tombstones_and_field_groups_fail_closed() {
    let cases = [
        (
            "bad_lifecycle",
            "lifecycle: retired\nfields:\n  - { id: f, type: string(8), nullable: true, writable: false }",
            "unknown lifecycle",
        ),
        (
            "unknown_replaced_by",
            "fields:\n  - { id: f, type: string(8), nullable: true, writable: false, lifecycle: tombstoned, replacedBy: nope }",
            "replacedBy `nope` is not declared",
        ),
        (
            "self_replace",
            "fields:\n  - { id: f, type: string(8), nullable: true, writable: false, lifecycle: tombstoned, replacedBy: f }",
            "cannot replace itself",
        ),
        (
            "active_reason",
            "fields:\n  - { id: f, type: string(8), nullable: true, writable: false, reason: should fail }",
            "require deprecated or tombstoned lifecycle",
        ),
        (
            "group_unknown",
            "fields:\n  - { id: f, type: string(8), nullable: true, writable: false }\nfieldGroups:\n  - { id: g, fields: [f, missing] }",
            "references unknown field",
        ),
        (
            "group_tombstoned",
            "fields:\n  - { id: f, type: string(8), nullable: true, writable: false }\n  - { id: old, type: string(8), nullable: true, writable: false, lifecycle: tombstoned }\nfieldGroups:\n  - { id: g, fields: [f, old] }",
            "cannot reference tombstoned field",
        ),
        (
            "duplicate_group",
            "fields:\n  - { id: f, type: string(8), nullable: true, writable: false }\nfieldGroups:\n  - { id: g, fields: [f] }\n  - { id: g, fields: [f] }",
            "duplicate field group",
        ),
        (
            "double_membership",
            "fields:\n  - { id: a, type: string(8), nullable: true, writable: false }\n  - { id: b, type: string(8), nullable: true, writable: false }\nfieldGroups:\n  - { id: g1, fields: [a] }\n  - { id: g2, fields: [a, b] }",
            "belongs to more than one field group",
        ),
    ];
    for (name, extension_yaml, needle) in cases {
        let dir = temp_dir(name);
        // Bind no extension fields because most cases are invalid before binding validation.
        write_model(&dir, BINDING_BASE_ONLY, extension_yaml);
        let err = compile_directory(&dir, "default")
            .expect_err(&format!("case {name} must fail closed"));
        assert_eq!(err.code, "semantic_extension", "case {name}: {err}");
        assert!(
            err.message.contains(needle),
            "case {name}: expected `{needle}` in `{}`",
            err.message
        );
        let _ = fs::remove_dir_all(dir);
    }

    // Entity/view fields cannot declare extension lifecycle metadata.
    let dir = temp_dir("entity_lifecycle");
    fs::write(
        dir.join("model.yaml"),
        r#"
apiVersion: dendro.semantic/v1
kind: Entity
id: sales.order
versioning: latest
keys: [{ fields: [id], primary: true }]
fields:
  - { id: id, type: integer, nullable: false, writable: false }
  - { id: legacy, type: string(8), nullable: true, writable: false, lifecycle: deprecated }
---
apiVersion: dendro.semantic/v1
kind: Binding
id: b.order
target: entity:sales.order
relation: orders
fields: { id: id, legacy: legacy }
"#,
    )
    .expect("write model");
    let err = compile_directory(&dir, "default").expect_err("base field lifecycle must fail");
    assert_eq!(err.code, "semantic_extension");
    assert!(err.message.contains("only valid on extension fields"), "{err}");
    let _ = fs::remove_dir_all(dir);
}
