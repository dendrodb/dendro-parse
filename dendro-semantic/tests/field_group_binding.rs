//! Field-group level Binding mappings: shared extmap/JSON paths, joined
//! extension-table columns, conflict detection, provenance and compatibility.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use dendro_ir::channel::Dialect;
use dendro_aef::semantic::{PolicyEffect, SemanticAccessContext};
use dendro_semantic::{
    apply_read_masks, build_migration_plan, check_snapshot_compatibility, compile_directory,
    SemanticResult,
};
use serde_json::{json, Value};

fn temp_dir(name: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "dendro_semantic_field_group_{name}_{}_{nanos}",
        std::process::id()
    ));
    fs::create_dir_all(&dir).expect("temp dir");
    dir
}

const GROUP_BLOCK: &str = r#"fieldGroups:
  - extension: acme.esg
    group: extmap_group
    column: extmap
    jsonPath: esg
    fields:
      eco_level: eco
      carbon_score: { jsonPath: metrics.carbon }
  - extension: acme.esg
    group: table_group
    join: esg_table
    fields:
      esg_order_id: esg_order_id
      esg_note: { column: note }
"#;

const MODEL: &str = r#"
apiVersion: dendro.semantic/v1
kind: Entity
id: sales.order
versioning: latest
extensible: { fields: true, fieldPolicies: true, indexHints: true }
keys: [{ fields: [id], primary: true }]
fields:
  - { id: id, type: integer, nullable: false, writable: true }
  - { id: order_no, type: string(16), nullable: false, writable: true }
  - { id: status, type: string(16), nullable: true, writable: true }
---
apiVersion: dendro.semantic/v1
kind: Extension
id: acme.esg
version: "1.0.0"
namespace: acme
target: entity:sales.order
fields:
  - { id: eco_level, type: string(1), nullable: true, writable: false }
  - id: carbon_score
    type: "decimal(10,2)"
    nullable: true
    writable: false
    indexHints:
      - { id: ix_carbon, fields: ["extension:acme.esg#carbon_score"], unique: false }
  - { id: esg_order_id, type: integer, nullable: false, writable: true }
  - id: esg_note
    type: string(64)
    nullable: true
    writable: true
    indexHints:
      - { id: ix_note, fields: ["extension:acme.esg#esg_note"], unique: false }
fieldGroups:
  - { id: extmap_group, fields: [eco_level, carbon_score] }
  - { id: table_group, fields: [esg_order_id, esg_note] }
policies:
  - id: acme.esg.deny_eco_read
    fields: [extension:acme.esg#eco_level]
    actions: [read]
    effect: deny
    roles: [analyst]
---
apiVersion: dendro.semantic/v1
kind: Binding
id: b.order
target: entity:sales.order
relation: orders
joins:
  - id: esg_table
    relation: order_esg
    kind: left
    on:
      - { left: id, right: order_id }
fields:
  id: id
  order_no: order_number
  status: status
fieldGroups:
  - extension: acme.esg
    group: extmap_group
    column: extmap
    jsonPath: esg
    fields:
      eco_level: eco
      carbon_score: { jsonPath: metrics.carbon }
  - extension: acme.esg
    group: table_group
    join: esg_table
    fields:
      esg_order_id: esg_order_id
      esg_note: { column: note }
write:
  steps:
    - op: upsert
      keys: [id]
      conflictKeys: [id]
      assignments: [order_no, status]
    - op: merge
      relation: order_esg
      keys: [esg_order_id]
      conflictKeys: [esg_order_id]
      assignments: [esg_note]
---
apiVersion: dendro.semantic/v1
kind: Policy
id: mask.carbon
resource: entity:sales.order
fields: [extension:acme.esg#carbon_score]
actions: [read]
effect: allow
roles: [clerk]
mask:
  kind: redact
  replacement: "***"
---
apiVersion: dendro.semantic/v1
kind: View
id: sales.order.view
target: entity:sales.order
select: ["*"]
"#;

fn explicit_model() -> String {
    MODEL
        .replace(GROUP_BLOCK, "")
        .replace(
            "  status: status\nwrite:",
            "  status: status\n  eco_level: { column: extmap, jsonPath: esg.eco }\n  carbon_score: { column: extmap, jsonPath: esg.metrics.carbon }\n  esg_order_id: { join: esg_table, column: esg_order_id }\n  esg_note: { join: esg_table, column: note }\nwrite:",
        )
}

fn compile_model(
    name: &str,
    model: &str,
) -> SemanticResult<dendro_aef::semantic::SemanticCatalogSnapshot> {
    let dir = temp_dir(name);
    fs::write(dir.join("model.yaml"), model).expect("write model");
    compile_directory(&dir, "default")
}

fn compile_in_dir(
    dir: &Path,
    model: &str,
) -> SemanticResult<dendro_aef::semantic::SemanticCatalogSnapshot> {
    fs::write(dir.join("model.yaml"), model).expect("write model");
    compile_directory(dir, "default")
}

#[test]
fn field_group_bindings_expand_mappings_and_preserve_provenance() {
    let snapshot = compile_model("expand", MODEL).expect("compile field-group binding model");
    let binding = snapshot.bindings.get("b.order").expect("binding");
    assert_eq!(binding.field_groups.len(), 2);
    let extmap_group = binding
        .field_groups
        .iter()
        .find(|group| group.group_id == "extmap_group")
        .expect("extmap group");
    assert_eq!(extmap_group.extension_id, "acme.esg");
    assert_eq!(extmap_group.column.as_deref(), Some("extmap"));
    assert_eq!(extmap_group.json_path.as_deref(), Some("esg"));
    assert!(extmap_group.shared_column());
    assert_eq!(
        extmap_group.fields["eco_level"].json_path.as_deref(),
        Some("eco")
    );
    assert_eq!(
        extmap_group.fields["carbon_score"].json_path.as_deref(),
        Some("metrics.carbon")
    );
    let table_group = binding
        .field_groups
        .iter()
        .find(|group| group.group_id == "table_group")
        .expect("table group");
    assert!(table_group.table_columns());
    assert_eq!(table_group.join.as_deref(), Some("esg_table"));
    assert_eq!(
        table_group.fields["esg_note"].column.as_deref(),
        Some("note")
    );

    // Expanded fields are equivalent to explicit per-field mappings.
    let eco = binding.fields.get("eco_level").expect("expanded eco");
    assert_eq!(eco.column.as_deref(), Some("extmap"));
    assert_eq!(eco.json_path.as_deref(), Some("esg.eco"));
    let carbon = binding.fields.get("carbon_score").expect("expanded carbon");
    assert_eq!(carbon.column.as_deref(), Some("extmap"));
    assert_eq!(carbon.json_path.as_deref(), Some("esg.metrics.carbon"));
    let note = binding.fields.get("esg_note").expect("expanded note");
    assert_eq!(note.column.as_deref(), Some("note"));
    assert_eq!(note.join.as_deref(), Some("esg_table"));

    let resolved = snapshot
        .resolve_relation("sales_order", Dialect::Pg)
        .expect("resolve")
        .expect("entity resolves");
    let eco = resolved.column("eco_level").expect("resolved eco");
    assert_eq!(eco.physical_column.as_deref(), Some("extmap"));
    assert_eq!(eco.json_path.as_deref(), Some("esg.eco"));
    assert_eq!(eco.field_group_id.as_deref(), Some("extmap_group"));
    assert_eq!(eco.field_group_extension_id.as_deref(), Some("acme.esg"));
    let carbon = resolved.column("carbon_score").expect("resolved carbon");
    assert_eq!(carbon.json_path.as_deref(), Some("esg.metrics.carbon"));
    assert_eq!(carbon.field_group_extension_id.as_deref(), Some("acme.esg"));
    let note = resolved.column("esg_note").expect("resolved note");
    let join = note.join.as_ref().expect("joined note");
    assert_eq!(join.join_id, "esg_table");
    assert_eq!(note.field_group_id.as_deref(), Some("table_group"));
    assert_eq!(note.physical_column.as_deref(), Some("note"));

    let resolved_group = resolved
        .field_groups
        .iter()
        .find(|group| group.id == "extmap_group")
        .expect("resolved extmap group");
    assert_eq!(resolved_group.binding_id.as_deref(), Some("b.order"));
    assert_eq!(resolved_group.column.as_deref(), Some("extmap"));
    assert_eq!(resolved_group.json_path.as_deref(), Some("esg"));
    let table_group = resolved
        .field_groups
        .iter()
        .find(|group| group.id == "table_group")
        .expect("resolved table group");
    assert_eq!(table_group.join.as_deref(), Some("esg_table"));
    assert_eq!(table_group.binding_id.as_deref(), Some("b.order"));

    let view = snapshot
        .resolve_relation("sales.order.view", Dialect::Pg)
        .expect("resolve view")
        .expect("view resolves");
    let view_carbon = view.column("carbon_score").expect("view carbon");
    assert_eq!(view_carbon.json_path.as_deref(), Some("esg.metrics.carbon"));
    assert_eq!(view_carbon.field_group_id.as_deref(), Some("extmap_group"));
    assert_eq!(
        view_carbon.field_group_extension_id.as_deref(),
        Some("acme.esg")
    );

    // Index hints safely fail closed for JSON-path group mappings, while
    // direct joined-column group members expose their physical column.
    let catalog = dendro_ir::meta::InMemoryCatalog::new(true);
    let hints = dendro_aef::semantic_index::resolve_entity_index_hints_from_provider(
        &snapshot,
        "sales.order",
        Dialect::Pg,
        &catalog,
    )
    .expect("resolve index hints");
    let carbon_hint = hints
        .iter()
        .find(|hint| hint.hint_id == "ix_carbon")
        .expect("carbon index hint");
    assert!(carbon_hint
        .issues
        .iter()
        .any(|issue| issue.contains("expression/JSON-path mapped")));
    let note_hint = hints
        .iter()
        .find(|hint| hint.hint_id == "ix_note")
        .expect("note index hint");
    assert_eq!(note_hint.mapped_columns, vec!["note".to_string()]);
    assert!(!note_hint
        .issues
        .iter()
        .any(|issue| issue.contains("expression/JSON-path mapped")));

    // Field-group mapped extension field still participates in field policy and
    // read masking exactly like its per-field equivalent.
    let policies = resolved
        .policies
        .iter()
        .filter(|policy| policy.resource == "entity:sales.order")
        .collect::<Vec<_>>();
    assert!(
        policies
            .iter()
            .any(|policy| policy.id == "acme.esg.deny_eco_read"
                && policy.effect == PolicyEffect::Deny)
    );
    let row: BTreeMap<String, Value> = BTreeMap::from([
        ("id".into(), json!(1)),
        ("order_no".into(), json!("SO-1")),
        ("carbon_score".into(), json!(12.5)),
    ]);
    let (masked, apps) = apply_read_masks(
        &snapshot,
        "sales.order",
        &row,
        &SemanticAccessContext::with_roles(["clerk"]),
    )
    .expect("apply read masks");
    assert_eq!(masked["carbon_score"], json!("***"));
    assert!(apps.iter().any(|app| {
        app.field_id == "carbon_score" && app.policy_id == "mask.carbon" && app.kind == "redact"
    }));
}

#[test]
fn field_group_binding_conflicts_and_invalid_mappings_fail_closed() {
    let cases: Vec<(&str, String, &str)> = vec![
        (
            "explicit_conflict",
            MODEL.replace(
                "  status: status\nfieldGroups:",
                "  status: status\n  eco_level: { column: extmap, jsonPath: esg.eco }\nfieldGroups:",
            ),
            "both `fields` and `fieldGroups`",
        ),
        (
            "duplicate_group",
            MODEL.replace("    group: table_group", "    group: extmap_group"),
            "maps field group `acme.esg#extmap_group` more than once",
        ),
        (
            "unknown_extension",
            MODEL.replace(
                "  - extension: acme.esg\n    group: extmap_group",
                "  - extension: missing\n    group: extmap_group",
            ),
            "extension `missing` does not exist",
        ),
        (
            "unknown_group",
            MODEL.replace("    group: extmap_group", "    group: missing_group"),
            "has no field group `missing_group`",
        ),
        (
            "unknown_member",
            MODEL.replace(
                "      eco_level: eco\n",
                "      eco_level: eco\n      ghost: ghost\n",
            ),
            "maps unknown member field `ghost`",
        ),
        (
            "non_group_member",
            MODEL.replace(
                "      esg_order_id: esg_order_id\n",
                "      carbon_score: carbon_score\n",
            ),
            "is not a member of the declared field group",
        ),
        (
            "missing_member",
            MODEL.replace("      carbon_score: { jsonPath: metrics.carbon }\n", ""),
            "missing `carbon_score`",
        ),
        (
            "missing_column_or_join",
            MODEL.replace("    join: esg_table\n", ""),
            "needs `column` for a shared JSON column or `join` for extension-table columns",
        ),
        (
            "bad_join",
            MODEL.replace("    join: esg_table\n", "    join: missing_join\n"),
            "references unknown join `missing_join`",
        ),
        (
            "bad_relative_json_path",
            MODEL.replace(
                "      carbon_score: { jsonPath: metrics.carbon }",
                "      carbon_score: { jsonPath: \"metrics..carbon\" }",
            ),
            "jsonPath",
        ),
        (
            "rooted_relative_json_path",
            MODEL.replace("      eco_level: eco\n", "      eco_level: \"$eco\"\n"),
            "relative jsonPath must not start with `$`",
        ),
        (
            "shared_member_column",
            MODEL.replace(
                "      eco_level: eco\n",
                "      eco_level: { column: eco }\n",
            ),
            "cannot specify `column` when the group has a shared `column`",
        ),
        (
            "table_member_json_path",
            MODEL.replace(
                "      esg_note: { column: note }",
                "      esg_note: { column: note, jsonPath: note_path }",
            ),
            "cannot specify `jsonPath` without a group shared `column`",
        ),
    ];
    for (name, model, expected) in cases {
        assert_ne!(model, MODEL, "{name}: replacement did not apply");
        let err = compile_model(name, &model).expect_err(name);
        assert_eq!(err.code, "semantic_binding", "{name}: {err}");
        assert!(
            err.message.contains(expected),
            "{name}: expected `{expected}` in `{}`",
            err.message
        );
    }
}

#[test]
fn field_group_binding_compatibility_classifies_mapping_changes() {
    let compat_dir = temp_dir("compat");
    let explicit = compile_in_dir(&compat_dir, &explicit_model()).expect("explicit base");
    let grouped = compile_in_dir(&compat_dir, MODEL).expect("grouped next");
    let report = check_snapshot_compatibility(&explicit, &grouped);
    assert!(report.compatible(), "{:?}", report.changes);
    assert!(report
        .changes
        .iter()
        .any(|change| change.code == "binding_field_group_added"));
    assert!(!report
        .changes
        .iter()
        .any(|change| change.code == "binding_field_changed"));

    let base = compile_in_dir(&compat_dir, MODEL).expect("grouped base");
    let changed = MODEL
        .replace("    jsonPath: esg\n", "    jsonPath: esg_v2\n")
        .replace(
            "      carbon_score: { jsonPath: metrics.carbon }",
            "      carbon_score: { jsonPath: metrics.carbon_v2 }",
        );
    let changed_snapshot = compile_in_dir(&compat_dir, &changed).expect("changed snapshot");
    let report = check_snapshot_compatibility(&base, &changed_snapshot);
    assert!(!report.compatible());
    assert!(report
        .changes
        .iter()
        .any(|change| change.code == "binding_field_group_changed"));
    assert!(report
        .changes
        .iter()
        .any(|change| change.code == "binding_field_changed"));
    let plan = build_migration_plan(&base, &changed_snapshot);
    assert!(plan.requires_migration());
    assert!(plan
        .steps
        .iter()
        .any(|step| step.code == "binding_field_group_changed"));

    let explicit_next = compile_in_dir(&compat_dir, &explicit_model()).expect("explicit next");
    let report = check_snapshot_compatibility(&base, &explicit_next);
    assert!(!report.compatible());
    assert_eq!(
        report
            .changes
            .iter()
            .filter(|change| change.code == "binding_field_group_removed")
            .count(),
        2
    );
    assert!(!report
        .changes
        .iter()
        .any(|change| change.code == "binding_field_changed"));
}
