//! Business object / extension package layer: text declarations, extension
//! tables, rules/actions runtime, publish metadata and compatibility.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use dendro_ir::channel::Dialect;
use dendro_aef::semantic::RuleSeverity;
use dendro_semantic::{
    build_publish_plan, check_snapshot_compatibility, compile_directory, PackageRuntime,
    SemanticResult,
};
use serde_json::{json, Value};
use std::collections::BTreeMap;

fn temp_dir(name: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "dendro_semantic_package_{name}_{}_{nanos}",
        std::process::id()
    ));
    fs::create_dir_all(&dir).expect("temp dir");
    dir
}

fn write(path: &Path, text: &str) {
    fs::write(path, text).expect("write file");
}

const MODEL: &str = r#"
apiVersion: dendro.semantic/v1
kind: Entity
id: sales.order
versioning: latest
extensible: { fields: true }
keys: [{ fields: [id], primary: true }]
fields:
  - { id: id, type: integer, nullable: false, writable: false }
  - { id: subtotal, type: integer, nullable: false, writable: false }
  - { id: state, type: string(16), nullable: false, writable: false }
  - { id: review_flag, type: string(16), nullable: true, writable: true }
---
apiVersion: dendro.semantic/v1
kind: Extension
id: acme.esg.fields
version: "1.0.0"
namespace: acme
target: entity:sales.order
fields:
  - { id: eco_level, type: string(8), nullable: true, writable: false }
---
apiVersion: dendro.semantic/v1
kind: View
id: acme.esg.order_view
target: entity:sales.order
select: ["*"]
extensible: { fields: true }
fields:
  - id: state_upper
    type: string(16)
    nullable: false
    writable: false
    derived:
      op: upper
      args:
        - { op: field, ref: "entity:sales.order#state" }
---
apiVersion: dendro.semantic/v1
kind: Extension
id: acme.esg.view_ext
version: "1.0.0"
namespace: acme
target: view:acme.esg.order_view
fields:
  - id: eco_display
    type: string(8)
    nullable: true
    writable: false
    derived:
      op: upper
      args:
        - { op: field, ref: "entity:sales.order#eco_level" }
---
apiVersion: dendro.semantic/v1
kind: Binding
id: acme.esg.order_binding
target: entity:sales.order
relation: orders
fields:
  id: id
  subtotal: subtotal
  state: state
  review_flag: review_flag
  eco_level: eco_level
write:
  { op: update, relation: orders, keys: [id] }
---
apiVersion: dendro.semantic/v1
kind: ExtensionTable
id: acme.esg.audit
label: ESG Audit
fields:
  - { id: order_id, type: integer, nullable: false, writable: false }
  - { id: note, type: string(64), nullable: true, writable: true, sensitive: true }
---
apiVersion: dendro.semantic/v1
kind: Binding
id: acme.esg.audit_binding
target: extension_table:acme.esg.audit
scope: { dialect: sqlite }
relation: acme_order_audit
fields:
  order_id: order_id
  note: audit_note
write:
  { op: update, relation: acme_order_audit, keys: [order_id] }
---
apiVersion: dendro.semantic/v1
kind: Action
id: acme.esg.action_flag
target: entity:sales.order
effect: set_field
field: review_flag
value: { op: literal, value: NEED_REVIEW }
---
apiVersion: dendro.semantic/v1
kind: Action
id: acme.esg.action_emit
target: entity:sales.order
effect: emit_event
event: acme.esg.audit
payload:
  order_id: { op: field, ref: "entity:sales.order#id" }
  state: { op: field, ref: "entity:sales.order#state" }
---
apiVersion: dendro.semantic/v1
kind: Action
id: acme.esg.action_reject
target: entity:sales.order
effect: reject
message: rejected by ESG action
---
apiVersion: dendro.semantic/v1
kind: Rule
id: acme.esg.rule_eco
target: entity:sales.order
when:
  op: eq
  args:
    - { op: field, ref: "entity:sales.order#state" }
    - { op: literal, value: confirmed }
condition:
  op: eq
  args:
    - { op: field, ref: "entity:sales.order#eco_level" }
    - { op: literal, value: A }
severity: error
message: confirmed orders need eco level A
actions: [acme.esg.action_flag]
---
apiVersion: dendro.semantic/v1
kind: Rule
id: acme.esg.rule_warn
target: entity:sales.order
condition:
  op: ne
  args:
    - { op: field, ref: "entity:sales.order#subtotal" }
    - { op: literal, value: 0 }
severity: warning
message: subtotal should be non-zero
---
apiVersion: dendro.semantic/v1
kind: Package
id: core.erp
version: "1.0.0"
label: Core ERP
namespace: core
---
apiVersion: dendro.semantic/v1
kind: Package
id: acme.esg
version: "1.2.0"
namespace: acme
label: ESG Extension Pack
description: ESG extension fields, view, audit table, rules and actions
dependencies:
  - { id: core.erp, version: "1.0.0" }
extensions: [acme.esg.fields, acme.esg.view_ext]
views: [acme.esg.order_view]
bindings: [acme.esg.order_binding, acme.esg.audit_binding]
extensionTables: [acme.esg.audit]
rules: [acme.esg.rule_eco, acme.esg.rule_warn]
actions: [acme.esg.action_flag, acme.esg.action_emit, acme.esg.action_reject]
"#;

#[test]
fn package_text_compiles_links_publishes_and_resolves_extension_table() {
    let dir = temp_dir("fixture");
    write(&dir.join("model.yaml"), MODEL);
    let snapshot = compile_directory(&dir, "default").expect("compile package model");
    assert_eq!(snapshot.packages.len(), 2);
    let esg = snapshot.package("package:acme.esg").expect("package lookup");
    assert_eq!(esg.version.as_deref(), Some("1.2.0"));
    assert_eq!(esg.extensions.len(), 2);
    assert_eq!(esg.extension_tables, vec!["acme.esg.audit".to_string()]);
    assert_eq!(snapshot.rules.len(), 2);
    assert_eq!(snapshot.actions.len(), 3);
    assert_eq!(snapshot.extension_tables.len(), 1);
    assert_eq!(
        snapshot.rule("acme.esg.rule_warn").unwrap().severity,
        RuleSeverity::Warning
    );
    assert_eq!(
        snapshot.action("acme.esg.action_emit").unwrap().effect.kind(),
        "emit_event"
    );

    let runtime = PackageRuntime::new(snapshot.clone());
    assert_eq!(runtime.packages().len(), 2);
    assert_eq!(runtime.package_rules("acme.esg").unwrap().len(), 2);
    assert_eq!(runtime.package_actions("acme.esg").unwrap().len(), 3);
    assert_eq!(runtime.package_extension_tables("acme.esg").unwrap().len(), 1);

    let table = runtime
        .resolve_extension_table("acme.esg.audit", Dialect::Sqlite)
        .expect("resolve extension table")
        .expect("table exists");
    assert_eq!(table.binding_id.as_deref(), Some("acme.esg.audit_binding"));
    assert_eq!(table.physical_relation.as_ref().unwrap().name, "acme_order_audit");
    assert_eq!(table.columns.len(), 2);
    assert_eq!(table.columns[0].physical_column.as_deref(), Some("order_id"));
    assert_eq!(table.columns[1].physical_column.as_deref(), Some("audit_note"));
    assert!(table.columns[1].sensitive);
    // Different dialect has no physical binding but logical schema remains.
    let logical = runtime
        .resolve_extension_table("acme.esg.audit", Dialect::Pg)
        .unwrap()
        .unwrap();
    assert!(logical.physical_relation.is_none());

    let plan = build_publish_plan(&snapshot, Dialect::Pg, false, 0, "t0").expect("publish plan");
    for table_name in [
        "dendro_semantic_package",
        "dendro_semantic_extension_table",
        "dendro_semantic_rule",
        "dendro_semantic_action",
    ] {
        assert!(
            plan.statements
                .iter()
                .any(|stmt| stmt.sql.contains(table_name)),
            "missing publish rows for {table_name}"
        );
    }
    assert!(plan.statements.iter().any(|stmt| {
        stmt.sql.contains("dendro_semantic_field")
            && stmt
                .params
                .iter()
                .any(|param| matches!(param, dendro_semantic::SqlParam::Text(text) if text == "extension_table"))
            && stmt
                .params
                .iter()
                .any(|param| matches!(param, dendro_semantic::SqlParam::Text(text) if text == "acme.esg.audit"))
    }));
    let _ = fs::remove_dir_all(dir);
}

fn record(eco: &str, state: &str, subtotal: i64) -> BTreeMap<String, Value> {
    BTreeMap::from([
        ("id".to_string(), json!(1)),
        ("subtotal".to_string(), json!(subtotal)),
        ("state".to_string(), json!(state)),
        ("eco_level".to_string(), json!(eco)),
        ("review_flag".to_string(), Value::Null),
    ])
}

#[test]
fn package_runtime_evaluates_rules_and_actions_deterministically() {
    let dir = temp_dir("runtime");
    write(&dir.join("model.yaml"), MODEL);
    let snapshot = compile_directory(&dir, "default").expect("compile package model");
    let runtime = PackageRuntime::new(snapshot);

    // Violated error rule triggers set_field action and blocks.
    let violated = runtime
        .evaluate("acme.esg", "entity:sales.order", &record("C", "confirmed", 0))
        .expect("evaluate violated record");
    assert!(violated.blocked);
    assert_eq!(violated.rules.len(), 2);
    assert!(violated.rules[0].fired && !violated.rules[0].passed);
    // Second rule (warning) also violated, but does not add error block.
    assert!(violated.rules[1].fired && !violated.rules[1].passed);
    assert_eq!(violated.violations.len(), 2);
    assert_eq!(violated.violations[0].rule_id, "acme.esg.rule_eco");
    assert_eq!(violated.violations[1].rule_id, "acme.esg.rule_warn");
    assert_eq!(
        violated.record.get("review_flag"),
        Some(&json!("NEED_REVIEW"))
    );
    assert_eq!(violated.outcomes.len(), 1);
    assert_eq!(violated.outcomes[0].action_id, "acme.esg.action_flag");
    assert_eq!(violated.outcomes[0].effect, "set_field");
    assert_eq!(violated.outcomes[0].field.as_deref(), Some("review_flag"));

    // Passing rule/condition stays unblocked and leaves record unchanged.
    let mut ok = record("A", "confirmed", 10);
    ok.insert("review_flag".into(), json!("OK"));
    let passed = runtime
        .evaluate("acme.esg", "entity:sales.order", &ok)
        .expect("evaluate passing record");
    assert!(!passed.blocked);
    assert!(passed.violations.is_empty());
    assert!(passed.outcomes.is_empty());
    assert_eq!(passed.record.get("review_flag"), Some(&json!("OK")));

    // `when` false skips both evaluation and action triggering.
    let skipped = runtime
        .evaluate("acme.esg", "entity:sales.order", &record("C", "draft", 0))
        .expect("evaluate skipped rule");
    assert_eq!(skipped.rules.len(), 2);
    assert!(!skipped.rules[0].fired);
    assert!(skipped.rules[0].passed);
    assert_eq!(skipped.violations.len(), 1);
    assert_eq!(skipped.violations[0].rule_id, "acme.esg.rule_warn");
    assert!(!skipped.blocked, "warning severity must not block");
    assert_eq!(skipped.outcomes.len(), 0);

    // Direct action execution: emit_event payload and reject effect.
    let base = record("A", "confirmed", 10);
    let (emit, unchanged) = runtime
        .execute_action("acme.esg", "acme.esg.action_emit", "entity:sales.order", &base)
        .expect("emit action");
    assert!(emit.applied);
    assert_eq!(emit.effect, "emit_event");
    assert_eq!(emit.event.as_deref(), Some("acme.esg.audit"));
    assert_eq!(emit.payload.get("order_id"), Some(&json!(1)));
    assert_eq!(emit.payload.get("state"), Some(&json!("confirmed")));
    assert_eq!(unchanged, base);
    let (reject, _) = runtime
        .execute_action("acme.esg", "acme.esg.action_reject", "entity:sales.order", &base)
        .expect("reject action");
    assert!(reject.applied);
    assert_eq!(reject.effect, "reject");
    assert_eq!(reject.message.as_deref(), Some("rejected by ESG action"));

    let err = runtime
        .execute_action("core.erp", "acme.esg.action_flag", "entity:sales.order", &base)
        .expect_err("undeclared action must fail closed");
    assert_eq!(err.code, "semantic_package");
    let _ = fs::remove_dir_all(dir);
}

fn compile_package_text(name: &str, extra: &str) -> SemanticResult<dendro_aef::semantic::SemanticCatalogSnapshot> {
    let dir = temp_dir(name);
    write(&dir.join("model.yaml"), &format!("{}\n{}", MODEL, extra));
    let result = compile_directory(&dir, "default");
    let _ = fs::remove_dir_all(dir);
    result
}

#[test]
fn package_validation_and_compatibility_gate() {
    // Unknown reference fails closed.
    let err = compile_package_text(
        "unknown_ref",
        r#"
---
apiVersion: dendro.semantic/v1
kind: Package
id: bad.ref
version: "1.0.0"
extensions: [missing.extension]
"#,
    )
    .expect_err("unknown package ref");
    assert_eq!(err.code, "semantic_package");

    // Duplicate ownership across packages fails closed.
    let err = compile_package_text(
        "dup_owner",
        r#"
---
apiVersion: dendro.semantic/v1
kind: Package
id: other.pack
version: "1.0.0"
views: [acme.esg.order_view]
"#,
    )
    .expect_err("duplicate ownership");
    assert_eq!(err.code, "semantic_package");

    // Dependency version mismatch fails closed.
    let err = compile_package_text(
        "dep_mismatch",
        r#"
---
apiVersion: dendro.semantic/v1
kind: Package
id: extra.dep
version: "1.0.0"
dependencies: [{ id: core.erp, version: "2.0.0" }]
"#,
    )
    .expect_err("dependency version mismatch");
    assert_eq!(err.code, "semantic_package");

    // Rule referencing unknown action fails closed.
    let err = compile_package_text(
        "bad_rule_action",
        r#"
---
apiVersion: dendro.semantic/v1
kind: Rule
id: extra.bad_rule
target: entity:sales.order
condition: { op: literal, value: true }
actions: [missing.action]
"#,
    )
    .expect_err("unknown rule action");
    assert_eq!(err.code, "semantic_rule");

    // SetField on non-writable field fails closed.
    let err = compile_package_text(
        "bad_action_field",
        r#"
---
apiVersion: dendro.semantic/v1
kind: Action
id: extra.bad_action
target: entity:sales.order
effect: set_field
field: state
value: { op: literal, value: x }
"#,
    )
    .expect_err("non-writable action field");
    assert_eq!(err.code, "semantic_action");

    // Missing extension table binding fails closed.
    let err = compile_package_text(
        "unbound_table",
        r#"
---
apiVersion: dendro.semantic/v1
kind: ExtensionTable
id: extra.unbound
fields:
  - { id: id, type: integer, nullable: false, writable: false }
"#,
    )
    .expect_err("unbound extension table");
    assert_eq!(err.code, "semantic_binding");

    // Compatibility: adding package objects is compatible; changing package
    // version or removing a rule is breaking.
    let base_dir = temp_dir("compat_base");
    write(&base_dir.join("model.yaml"), MODEL);
    let base = compile_directory(&base_dir, "default").expect("base compile");

    let next_dir = temp_dir("compat_next");
    let next_model = MODEL
        .replace("version: \"1.2.0\"", "version: \"2.0.0\"")
        .replace("rules: [acme.esg.rule_eco, acme.esg.rule_warn]", "rules: [acme.esg.rule_eco]");
    write(&next_dir.join("model.yaml"), &next_model);
    let next = compile_directory(&next_dir, "default").expect("next compile");
    let report = check_snapshot_compatibility(&base, &next);
    assert!(!report.compatible());
    assert!(report
        .changes
        .iter()
        .any(|change| change.code == "package_version_changed"));
    assert!(report.changes.iter().any(|change| change.code == "package_changed"));

    let _ = fs::remove_dir_all(base_dir);
    let _ = fs::remove_dir_all(next_dir);
}
