//! Field-group Binding lowering: shared extmap JSON paths, joined
//! extension-table columns, provenance, policies/masking and write plans.

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use dendro_ir::channel::Dialect as IrDialect;
use dendro_ir::meta::InMemoryCatalog;
use dendro_ir::observe::RewriteContext;
use dendro_ir::semantic::{BindingWriteRequest, SemanticAccessContext};
use dendro_ir::{Attr, Operation};
use dendro_parse::{lower_binding_write_plan, parse_to_ssa, ParsedSsa};
use dendro_semantic::{compile_directory, InMemorySemanticProvider};
use serde_json::json;

fn temp_dir(name: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "dendro_parse_field_group_{name}_{}_{nanos}",
        std::process::id()
    ));
    fs::create_dir_all(&dir).expect("temp dir");
    dir
}

const MODEL: &str = r#"
apiVersion: dendro.semantic/v1
kind: Entity
id: sales.order
versioning: latest
extensible: { fields: true, fieldPolicies: true }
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
  - { id: carbon_score, type: "decimal(10,2)", nullable: true, writable: false }
  - { id: esg_order_id, type: integer, nullable: false, writable: true }
  - { id: esg_note, type: string(64), nullable: true, writable: true }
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

fn fixture(name: &str) -> (PathBuf, InMemorySemanticProvider) {
    let dir = temp_dir(name);
    fs::write(dir.join("model.yaml"), MODEL).expect("write model");
    let snapshot = compile_directory(&dir, "default").expect("compile model");
    (dir, InMemorySemanticProvider::new(snapshot))
}

fn lower(
    sql: &str,
    provider: &InMemorySemanticProvider,
    roles: &[&str],
    output: IrDialect,
) -> Result<ParsedSsa, String> {
    let meta = InMemoryCatalog::new(true);
    let access = SemanticAccessContext::with_roles(roles.iter().copied());
    let ctx = RewriteContext::with_semantic(&meta, provider).with_access_context(&access);
    let parsed = parse_to_ssa(sql, IrDialect::Pg, output, Some(&ctx))?;
    dendro_ir::verify(&parsed.module).map_err(|errors| format!("{errors:?}"))?;
    Ok(parsed)
}

fn attr_str<'a>(op: &'a Operation, key: &str) -> Option<&'a str> {
    match op.attrs.get(key) {
        Some(Attr::Str(value)) => Some(value.as_str()),
        _ => None,
    }
}

#[test]
fn field_group_binding_lowers_scan_view_policy_and_mask() {
    let (dir, provider) = fixture("read");
    let parsed = lower(
        "SELECT id, order_no, eco_level, carbon_score, esg_note FROM sales_order",
        &provider,
        &[],
        IrDialect::Sqlite,
    )
    .expect("lower field-group query");
    let sql = parsed.emit_sql().expect("emit sql");
    assert!(sql.contains("extmap"), "{sql}");
    assert!(sql.contains("order_esg"), "{sql}");
    assert!(
        sql.contains("esg.eco") || sql.contains("$.esg.eco"),
        "{sql}"
    );
    assert!(
        sql.contains("esg.metrics.carbon") || sql.contains("$.esg.metrics.carbon"),
        "{sql}"
    );
    assert!(sql.contains("note"), "{sql}");

    let scan = parsed
        .module
        .ops
        .iter()
        .find(|op| op.name == "std.scan" && op.attrs.contains_key("semantic.field_group_len"))
        .expect("semantic scan");
    assert_eq!(
        scan.attrs.get("semantic.field_group_len"),
        Some(&Attr::Int(2))
    );
    let mut saw_eco = false;
    let mut saw_carbon = false;
    let mut saw_note = false;
    for index in 0..7 {
        let field_id = attr_str(scan, &format!("semantic.field.{index}.field_id"));
        match field_id {
            Some("eco_level") => {
                saw_eco = true;
                assert_eq!(
                    attr_str(scan, &format!("semantic.field.{index}.field_group_id")),
                    Some("extmap_group")
                );
                assert_eq!(
                    attr_str(
                        scan,
                        &format!("semantic.field.{index}.field_group_extension_id")
                    ),
                    Some("acme.esg")
                );
                assert_eq!(
                    attr_str(scan, &format!("semantic.field.{index}.physical")),
                    Some("extmap")
                );
                assert_eq!(
                    attr_str(scan, &format!("semantic.field.{index}.json_path")),
                    Some("esg.eco")
                );
            }
            Some("carbon_score") => {
                saw_carbon = true;
                assert_eq!(
                    attr_str(scan, &format!("semantic.field.{index}.json_path")),
                    Some("esg.metrics.carbon")
                );
                assert_eq!(
                    attr_str(scan, &format!("semantic.field.{index}.field_group_id")),
                    Some("extmap_group")
                );
            }
            Some("esg_note") => {
                saw_note = true;
                assert_eq!(
                    attr_str(scan, &format!("semantic.field.{index}.field_group_id")),
                    Some("table_group")
                );
                assert_eq!(
                    attr_str(scan, &format!("semantic.field.{index}.join_id")),
                    Some("esg_table")
                );
                assert_eq!(
                    attr_str(scan, &format!("semantic.field.{index}.join_relation")),
                    Some("order_esg")
                );
                assert_eq!(
                    attr_str(scan, &format!("semantic.field.{index}.physical")),
                    Some("note")
                );
            }
            _ => {}
        }
    }
    assert!(
        saw_eco && saw_carbon && saw_note,
        "missing field group attrs"
    );

    let mut extmap_seen = false;
    let mut table_seen = false;
    for group_index in 0..2 {
        let base = format!("semantic.field_group.{group_index}");
        assert_eq!(
            attr_str(scan, &format!("{base}.binding_id")),
            Some("b.order")
        );
        match attr_str(scan, &format!("{base}.id")) {
            Some("extmap_group") => {
                extmap_seen = true;
                assert_eq!(
                    attr_str(scan, &format!("{base}.extension_id")),
                    Some("acme.esg")
                );
                assert_eq!(attr_str(scan, &format!("{base}.column")), Some("extmap"));
                assert_eq!(attr_str(scan, &format!("{base}.json_path")), Some("esg"));
            }
            Some("table_group") => {
                table_seen = true;
                assert_eq!(
                    attr_str(scan, &format!("{base}.join_id")),
                    Some("esg_table")
                );
            }
            other => panic!("unexpected field group {other:?}"),
        }
    }
    assert!(extmap_seen && table_seen);

    // View expansion reuses the group-mapped extension fields and paths.
    let view = lower(
        "SELECT id, carbon_score FROM sales_order_view",
        &provider,
        &[],
        IrDialect::Sqlite,
    )
    .expect("lower view query");
    let view_sql = view.emit_sql().expect("emit view sql");
    assert!(view_sql.contains("extmap"), "{view_sql}");
    assert!(
        view_sql.contains("esg.metrics.carbon") || view_sql.contains("$.esg.metrics.carbon"),
        "{view_sql}"
    );
    assert!(
        !view_sql.contains("'***'"),
        "mask requires clerk role: {view_sql}"
    );

    // Field policy from the extension denies eco_level for analyst role.
    let denied = lower(
        "SELECT eco_level FROM sales_order",
        &provider,
        &["analyst"],
        IrDialect::Sqlite,
    )
    .expect_err("analyst denied eco_level");
    assert!(
        denied.contains("semantic policy denied field `eco_level`"),
        "{denied}"
    );
    assert!(denied.contains("acme.esg.deny_eco_read"), "{denied}");

    // Read mask rewrites the JSON-path projection for the clerk role.
    let masked = lower(
        "SELECT carbon_score FROM sales_order",
        &provider,
        &["clerk"],
        IrDialect::Sqlite,
    )
    .expect("masked carbon read");
    let mask_sql = masked.emit_sql().expect("emit mask sql");
    assert!(mask_sql.contains("'***' AS carbon_score"), "{mask_sql}");
    let project = masked
        .module
        .ops
        .iter()
        .find(|op| op.name == "std.project")
        .expect("project");
    assert_eq!(
        attr_str(project, "semantic.mask.0.field_id"),
        Some("carbon_score")
    );
    assert_eq!(
        attr_str(project, "semantic.mask.0.policy_id"),
        Some("mask.carbon")
    );
    assert_eq!(attr_str(project, "semantic.mask.0.kind"), Some("redact"));

    let _ = fs::remove_dir_all(dir);
}

#[test]
fn field_group_binding_write_plan_and_json_write_fail_closed() {
    let (dir, provider) = fixture("write");
    let meta = InMemoryCatalog::new(true);
    let access = SemanticAccessContext::with_roles(["clerk"]);
    let ctx = RewriteContext::with_semantic(&meta, &provider).with_access_context(&access);
    let request = BindingWriteRequest {
        target: "sales.order".into(),
        binding_id: None,
        key: BTreeMap::new(),
        values: BTreeMap::from([
            ("id".to_string(), json!(1)),
            ("order_no".to_string(), json!("SO-1")),
            ("status".to_string(), json!("open")),
            ("esg_order_id".to_string(), json!(1)),
            ("esg_note".to_string(), json!("ok")),
        ]),
    };
    let plan = lower_binding_write_plan(&request, IrDialect::Sqlite, Some(&ctx))
        .expect("group-mapped direct columns write plan");
    plan.verify().expect("verify write plan");
    assert_eq!(plan.steps.len(), 2);
    assert_eq!(plan.steps[0].relation, "orders");
    assert_eq!(plan.steps[1].relation, "order_esg");
    let sqls = plan.emit_sqls().expect("emit write sqls");
    assert!(sqls[0].starts_with("INSERT INTO orders"), "{}", sqls[0]);
    assert!(sqls[1].starts_with("INSERT INTO order_esg"), "{}", sqls[1]);
    assert!(
        sqls[1].contains("ON CONFLICT (esg_order_id)"),
        "{}",
        sqls[1]
    );
    assert!(sqls[1].contains("note"), "{}", sqls[1]);

    let mut json_request = request.clone();
    json_request
        .values
        .insert("eco_level".to_string(), json!("A"));
    let err = lower_binding_write_plan(&json_request, IrDialect::Sqlite, Some(&ctx))
        .expect_err("json/group shared column write must fail closed");
    assert!(
        err.contains("expression/json/member mapping"),
        "unexpected error: {err}"
    );
    let _ = fs::remove_dir_all(dir);
}
