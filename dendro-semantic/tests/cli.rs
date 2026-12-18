use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

fn temp_dir(name: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "dendro_semantic_cli_{name}_{}_{nanos}",
        std::process::id()
    ));
    fs::create_dir_all(&dir).expect("temp dir");
    dir
}

fn fixture(dir: &Path) {
    fs::write(
        dir.join("model.yaml"),
        r#"
apiVersion: dendro.semantic/v1
kind: Entity
id: sales.order
versioning: latest
keys: [{ fields: [id], primary: true }]
fields:
  - { id: id, type: uuid, nullable: false, writable: false }
  - { id: order_no, type: string(32), nullable: false, writable: false }
---
apiVersion: dendro.semantic/v1
kind: Binding
id: pg.sales_order
target: entity:sales.order
scope: { dialect: pg }
relation: orders
fields:
  id: id
  order_no: order_number
"#,
    )
    .expect("write fixture");
}

fn bin() -> String {
    env!("CARGO_BIN_EXE_dendro-semantic").to_string()
}

#[test]
fn cli_check_show_and_schema() {
    let dir = temp_dir("check");
    fixture(&dir);

    let out = std::process::Command::new(bin())
        .args(["check", dir.to_str().unwrap(), "--json"])
        .output()
        .expect("run check");
    assert!(out.status.success(), "stderr: {}", String::from_utf8_lossy(&out.stderr));
    let snapshot: serde_json::Value = serde_json::from_slice(&out.stdout).expect("json");
    assert!(snapshot["snapshot_id"].as_str().unwrap().starts_with("snap_"));
    assert!(snapshot["entities"]["sales.order"].is_object());

    let out = std::process::Command::new(bin())
        .args([
            "show",
            dir.to_str().unwrap(),
            "--entity",
            "sales.order",
            "--json",
        ])
        .output()
        .expect("run show");
    assert!(out.status.success(), "stderr: {}", String::from_utf8_lossy(&out.stderr));
    let shown: serde_json::Value = serde_json::from_slice(&out.stdout).expect("json");
    assert_eq!(shown["entity"]["id"], "sales.order");
    assert_eq!(shown["bindings"].as_array().unwrap().len(), 1);

    let out = std::process::Command::new(bin())
        .args(["schema"])
        .output()
        .expect("run schema");
    assert!(out.status.success());
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains("CREATE TABLE IF NOT EXISTS dendro_semantic_snapshot"));

    let out = std::process::Command::new(bin())
        .args(["schema", "--json"])
        .output()
        .expect("run schema json");
    assert!(out.status.success());
    let statements: serde_json::Value = serde_json::from_slice(&out.stdout).expect("json");
    assert!(statements.as_array().unwrap().len() >= 10);
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn cli_plan_emits_schema_and_publish_statements() {
    let dir = temp_dir("plan");
    fixture(&dir);
    let out = std::process::Command::new(bin())
        .args([
            "plan",
            dir.to_str().unwrap(),
            "--scope",
            "default",
            "--dialect",
            "pg",
            "--activate",
            "--epoch",
            "3",
            "--activated-at",
            "2026-12-18T00:00:00Z",
            "--with-schema",
        ])
        .output()
        .expect("run plan");
    assert!(out.status.success(), "stderr: {}", String::from_utf8_lossy(&out.stderr));
    let plan: serde_json::Value = serde_json::from_slice(&out.stdout).expect("json");
    assert_eq!(plan["dialect"], "pg");
    let statements = plan["statements"].as_array().expect("statements");
    assert!(statements.iter().any(|stmt| {
        stmt["sql"]
            .as_str()
            .is_some_and(|sql| sql.contains("CREATE TABLE IF NOT EXISTS dendro_semantic_snapshot"))
    }));
    assert!(statements.iter().any(|stmt| {
        stmt["sql"]
            .as_str()
            .is_some_and(|sql| sql.contains("INSERT INTO dendro_semantic_snapshot"))
    }));
    let activation = statements
        .iter()
        .find(|stmt| {
            stmt["sql"]
                .as_str()
                .is_some_and(|sql| sql.contains("INSERT INTO dendro_semantic_active"))
        })
        .expect("activation statement");
    assert!(activation["sql"]
        .as_str()
        .unwrap()
        .contains("ON CONFLICT (scope) DO UPDATE"));
    assert_eq!(activation["params"][2]["Int"], 3);
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn cli_reports_compile_errors_with_nonzero_status() {
    let dir = temp_dir("error");
    fs::write(
        dir.join("bad.yaml"),
        r#"
apiVersion: dendro.semantic/v1
kind: Entity
id: t
versioning: latest
keys: [{ fields: [id], primary: true }]
fields:
  - id: id
    type: integer
    writable: false
  - id: x
    type: integer
    writable: false
    derived: "SELECT 1"
"#,
    )
    .expect("write bad fixture");
    let out = std::process::Command::new(bin())
        .args(["check", dir.to_str().unwrap()])
        .output()
        .expect("run check");
    assert!(!out.status.success());
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("semantic_expr"), "stderr: {stderr}");
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn cli_diff_reports_compatible_and_breaking_changes() {
    let old_dir = temp_dir("diff_old");
    let ok_dir = temp_dir("diff_ok");
    let bad_dir = temp_dir("diff_bad");
    let model = |versioning: &str, fields: &str| {
        format!(
            r#"
apiVersion: dendro.semantic/v1
kind: Entity
id: t
versioning: {versioning}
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
  id: id
"#
        )
    };
    fs::write(
        old_dir.join("model.yaml"),
        model(
            "latest",
            "  - { id: id, type: integer, nullable: false, writable: false }",
        ),
    )
    .expect("write old");
    fs::write(
        ok_dir.join("model.yaml"),
        model(
            "latest",
            "  - { id: id, type: integer, nullable: false, writable: false }\n  - { id: extra, type: string(8), nullable: true, writable: false }",
        )
        .replace("  id: id\n", "  id: id\n  extra: extra\n"),
    )
    .expect("write ok");
    fs::write(
        bad_dir.join("model.yaml"),
        model(
            "latest",
            "  - { id: id, type: string(8), nullable: true, writable: false }",
        ),
    )
    .expect("write bad");

    let out = std::process::Command::new(bin())
        .args([
            "diff",
            old_dir.to_str().unwrap(),
            ok_dir.to_str().unwrap(),
            "--json",
        ])
        .output()
        .expect("run diff compatible");
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let report: serde_json::Value = serde_json::from_slice(&out.stdout).expect("json");
    assert!(report["changes"]
        .as_array()
        .unwrap()
        .iter()
        .any(|change| change["severity"] == "compatible" && change["code"] == "field_added"));

    let out = std::process::Command::new(bin())
        .args([
            "diff",
            old_dir.to_str().unwrap(),
            bad_dir.to_str().unwrap(),
            "--json",
        ])
        .output()
        .expect("run diff breaking");
    assert!(!out.status.success());
    let report: serde_json::Value = serde_json::from_slice(&out.stdout).expect("json");
    assert!(report["changes"]
        .as_array()
        .unwrap()
        .iter()
        .any(|change| change["severity"] == "breaking" && change["code"] == "field_type_changed"));
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("semantic compatibility"), "stderr: {stderr}");
    let _ = fs::remove_dir_all(old_dir);
    let _ = fs::remove_dir_all(ok_dir);
    let _ = fs::remove_dir_all(bad_dir);
}

#[test]
fn cli_migrate_plan_emits_upcast_steps() {
    let old_dir = temp_dir("migrate_old");
    let new_dir = temp_dir("migrate_new");
    fs::write(
        old_dir.join("model.yaml"),
        r#"
apiVersion: dendro.semantic/v1
kind: Entity
id: t
versioning: latest
keys: [{ fields: [id], primary: true }]
fields:
  - { id: id, type: integer, nullable: false, writable: false }
---
apiVersion: dendro.semantic/v1
kind: Binding
id: b
target: entity:t
relation: t_phys
fields:
  id: id
"#,
    )
    .expect("write old");
    fs::write(
        new_dir.join("model.yaml"),
        r#"
apiVersion: dendro.semantic/v1
kind: Entity
id: t
versioning: pinned
keys: [{ fields: [id], primary: true }]
fields:
  - { id: id, type: integer, nullable: false, writable: false }
---
apiVersion: dendro.semantic/v1
kind: Binding
id: b
target: entity:t
relation: t_phys
fields:
  id: id
"#,
    )
    .expect("write new");
    let out = std::process::Command::new(bin())
        .args([
            "migrate-plan",
            old_dir.to_str().unwrap(),
            new_dir.to_str().unwrap(),
            "--json",
        ])
        .output()
        .expect("run migrate-plan");
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let plan: serde_json::Value = serde_json::from_slice(&out.stdout).expect("json");
    assert_eq!(plan["compatible"], false);
    assert_eq!(plan["steps"][0]["kind"], "establish_version_baseline");
    assert_eq!(plan["steps"][0]["code"], "entity_versioning_changed");
    let _ = fs::remove_dir_all(old_dir);
    let _ = fs::remove_dir_all(new_dir);
}

#[test]
fn cli_migrate_execute_runs_explicit_upcast_and_emits_receipt() {
    let old_dir = temp_dir("migrate_exec_old");
    let new_dir = temp_dir("migrate_exec_new");
    let actions_path = temp_dir("migrate_exec_actions").join("actions.json");
    let records_path = temp_dir("migrate_exec_records").join("records.json");
    fs::write(
        old_dir.join("model.yaml"),
        r#"
apiVersion: dendro.semantic/v1
kind: Entity
id: t
versioning: latest
keys: [{ fields: [id], primary: true }]
fields:
  - { id: id, type: integer, nullable: false, writable: false }
---
apiVersion: dendro.semantic/v1
kind: Binding
id: b
target: entity:t
relation: t_phys
fields:
  id: id
"#,
    )
    .expect("write old");
    fs::write(
        new_dir.join("model.yaml"),
        r#"
apiVersion: dendro.semantic/v1
kind: Entity
id: t
versioning: pinned
keys: [{ fields: [id], primary: true }]
fields:
  - { id: id, type: integer, nullable: false, writable: false }
---
apiVersion: dendro.semantic/v1
kind: Binding
id: b
target: entity:t
relation: t_phys
fields:
  id: id
"#,
    )
    .expect("write new");
    fs::write(
        &actions_path,
        r#"[{
          "kind": "establish_version_baseline",
          "object": "entity:t",
          "code": "entity_versioning_changed"
        }]"#,
    )
    .expect("write actions");
    fs::write(
        &records_path,
        r#"[{
          "entity": "entity:t",
          "record_key": "r1",
          "snapshot_id": "snap_old",
          "fields": { "id": 1 }
        }]"#,
    )
    .expect("write records");
    let out = std::process::Command::new(bin())
        .args([
            "migrate-execute",
            old_dir.to_str().unwrap(),
            new_dir.to_str().unwrap(),
            actions_path.to_str().unwrap(),
            records_path.to_str().unwrap(),
            "--json",
        ])
        .output()
        .expect("run migrate-execute");
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let outcome: serde_json::Value = serde_json::from_slice(&out.stdout).expect("json");
    assert_eq!(outcome["receipt"]["compatible"], false);
    assert_eq!(outcome["receipt"]["steps"].as_array().unwrap().len(), 1);
    assert_eq!(outcome["receipt"]["steps"][0]["kind"], "establish_version_baseline");
    assert_eq!(outcome["receipt"]["record_count"], 1);
    assert_eq!(outcome["receipt"]["transformed_record_count"], 1);
    assert_eq!(
        outcome["records"][0]["snapshot_id"],
        outcome["receipt"]["next_snapshot_id"]
    );
    let _ = fs::remove_dir_all(old_dir);
    let _ = fs::remove_dir_all(new_dir);
    let _ = fs::remove_file(&actions_path);
    let _ = fs::remove_file(&records_path);
}

fn write_sync_model(dir: &Path, name_type: &str, extra: bool, extra2: bool) {
    let mut fields = format!(
        "  - {{ id: id, type: integer, nullable: false, writable: false }}\n  - {{ id: name, type: {name_type}, nullable: true, writable: false }}"
    );
    let mut bindings = "  id: id\n  name: name\n".to_string();
    if extra {
        fields.push_str("\n  - { id: extra, type: string(8), nullable: true, writable: false }");
        bindings.push_str("  extra: extra\n");
    }
    if extra2 {
        fields.push_str("\n  - { id: extra2, type: string(8), nullable: true, writable: false }");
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
    .expect("write sync model");
}

fn run_cli(args: &[&str]) -> std::process::Output {
    std::process::Command::new(bin())
        .args(args)
        .output()
        .expect("run cli")
}

#[test]
fn cli_sync_active_load_scope_activate_audit_workflow() {
    let store = temp_dir("store_workflow");
    let base = temp_dir("model_base");
    write_sync_model(&base, "string(32)", false, false);
    let store_text = store.to_str().unwrap();
    let base_text = base.to_str().unwrap();

    let out = run_cli(&[
        "sync", base_text, "--store", store_text, "--scope", "tenant-a", "--activate",
        "--activated-at", "t0", "--json",
    ]);
    assert!(out.status.success(), "stderr: {}", String::from_utf8_lossy(&out.stderr));
    let published: serde_json::Value = serde_json::from_slice(&out.stdout).expect("sync json");
    assert_eq!(published["scope"], "tenant-a");
    assert_eq!(published["inserted"], true);
    assert_eq!(published["activated"], true);
    assert_eq!(published["epoch"], 1);
    let snapshot_a = published["snapshot_id"].as_str().unwrap().to_string();

    let out = run_cli(&["active", "--store", store_text, "--scope", "tenant-a", "--json"]);
    assert!(out.status.success(), "stderr: {}", String::from_utf8_lossy(&out.stderr));
    let active: serde_json::Value = serde_json::from_slice(&out.stdout).expect("active json");
    assert_eq!(active["snapshot_id"], snapshot_a);
    assert_eq!(active["epoch"], 1);

    let out = run_cli(&["load", "--store", store_text, "--scope", "tenant-a", "--json"]);
    assert!(out.status.success(), "stderr: {}", String::from_utf8_lossy(&out.stderr));
    let loaded: serde_json::Value = serde_json::from_slice(&out.stdout).expect("load json");
    assert_eq!(loaded["snapshot_id"], snapshot_a);
    assert_eq!(loaded["scope"], "tenant-a");

    // Same declaration directory under another tenant scope is isolated.
    let out = run_cli(&[
        "sync", base_text, "--store", store_text, "--scope", "tenant-b", "--activate",
        "--activated-at", "t0", "--json",
    ]);
    assert!(out.status.success(), "stderr: {}", String::from_utf8_lossy(&out.stderr));
    let published_b: serde_json::Value = serde_json::from_slice(&out.stdout).expect("sync b");
    assert_ne!(published_b["snapshot_id"], snapshot_a);
    let snapshot_b = published_b["snapshot_id"].as_str().unwrap().to_string();

    let out = run_cli(&["scopes", "--store", store_text, "--json"]);
    assert!(out.status.success(), "stderr: {}", String::from_utf8_lossy(&out.stderr));
    let scopes: serde_json::Value = serde_json::from_slice(&out.stdout).expect("scopes json");
    let scope_names: Vec<&str> = scopes
        .as_array()
        .unwrap()
        .iter()
        .map(|record| record["scope"].as_str().unwrap())
        .collect();
    assert_eq!(scope_names, vec!["tenant-a", "tenant-b"]);

    let out = run_cli(&[
        "snapshots", "--store", store_text, "--scope", "tenant-a", "--json",
    ]);
    assert!(out.status.success(), "stderr: {}", String::from_utf8_lossy(&out.stderr));
    let snapshots: serde_json::Value = serde_json::from_slice(&out.stdout).expect("snapshots json");
    assert_eq!(snapshots.as_array().unwrap().len(), 1);

    // Breaking change activation rejected; active remains snapshot_a.
    let broken = temp_dir("model_broken");
    write_sync_model(&broken, "integer", false, false);
    let out = run_cli(&[
        "sync", broken.to_str().unwrap(), "--store", store_text, "--scope", "tenant-a",
        "--activate", "--activated-at", "t1", "--json",
    ]);
    assert!(!out.status.success());
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("semantic_compat"), "stderr: {stderr}");
    let out = run_cli(&["active", "--store", store_text, "--scope", "tenant-a", "--json"]);
    let active: serde_json::Value = serde_json::from_slice(&out.stdout).expect("active json");
    assert_eq!(active["snapshot_id"], snapshot_a);
    assert_eq!(active["epoch"], 1);

    // Compatible additive update activates.
    let compatible = temp_dir("model_compatible");
    write_sync_model(&compatible, "string(32)", true, false);
    let out = run_cli(&[
        "sync", compatible.to_str().unwrap(), "--store", store_text, "--scope", "tenant-a",
        "--activate", "--activated-at", "t2", "--json",
    ]);
    assert!(out.status.success(), "stderr: {}", String::from_utf8_lossy(&out.stderr));
    let updated: serde_json::Value = serde_json::from_slice(&out.stdout).expect("updated json");
    assert_eq!(updated["inserted"], true);
    assert_eq!(updated["activated"], true);
    assert_eq!(updated["epoch"], 2);

    // Publish compatible snapshot inactive, then activate via CLI.
    let pending_dir = temp_dir("model_pending");
    write_sync_model(&pending_dir, "string(32)", true, true);
    let out = run_cli(&[
        "sync", pending_dir.to_str().unwrap(), "--store", store_text, "--scope", "tenant-a",
        "--activated-at", "t3", "--json",
    ]);
    assert!(out.status.success(), "stderr: {}", String::from_utf8_lossy(&out.stderr));
    let pending: serde_json::Value = serde_json::from_slice(&out.stdout).expect("pending json");
    assert_eq!(pending["inserted"], true);
    assert_eq!(pending["activated"], false);
    assert_eq!(pending["epoch"], 2);
    let pending_id = pending["snapshot_id"].as_str().unwrap().to_string();
    let out = run_cli(&[
        "activate", &pending_id, "--store", store_text, "--scope", "tenant-a",
        "--activated-at", "t4", "--json",
    ]);
    assert!(out.status.success(), "stderr: {}", String::from_utf8_lossy(&out.stderr));
    let activated: serde_json::Value = serde_json::from_slice(&out.stdout).expect("activated json");
    assert_eq!(activated["activated"], true);
    assert_eq!(activated["epoch"], 3);
    assert_eq!(activated["snapshot_id"], pending_id);

    // Tenant b still points at its original snapshot.
    let out = run_cli(&["active", "--store", store_text, "--scope", "tenant-b", "--json"]);
    let active_b: serde_json::Value = serde_json::from_slice(&out.stdout).expect("active b json");
    assert_eq!(active_b["snapshot_id"], snapshot_b);

    let out = run_cli(&["audit", "--store", store_text, "--scope", "tenant-a", "--json"]);
    assert!(out.status.success(), "stderr: {}", String::from_utf8_lossy(&out.stderr));
    let audit: serde_json::Value = serde_json::from_slice(&out.stdout).expect("audit json");
    let events = audit.as_array().unwrap();
    assert!(events.iter().any(|event| event["action"] == "publish_activate"));
    assert!(events.iter().any(|event| event["action"] == "activate"));
    assert!(events.iter().all(|event| event["scope"] == "tenant-a"));

    let out = run_cli(&["active", "--store", store_text, "--scope", "missing", "--json"]);
    assert!(!out.status.success());
    let _ = fs::remove_dir_all(store);
    let _ = fs::remove_dir_all(base);
    let _ = fs::remove_dir_all(broken);
    let _ = fs::remove_dir_all(compatible);
    let _ = fs::remove_dir_all(pending_dir);
}

#[test]
fn cli_schema_json_schema_emits_declaration_and_snapshot_schemas() {
    let out = std::process::Command::new(bin())
        .args(["schema", "--json-schema"])
        .output()
        .expect("run schema --json-schema");
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let schema: serde_json::Value = serde_json::from_slice(&out.stdout).expect("json");
    assert_eq!(
        schema["$schema"],
        "https://json-schema.org/draft/2020-12/schema"
    );
    assert!(schema["$defs"]["EntityDocument"].is_object());
    assert!(schema["$defs"]["BindingDocument"].is_object());

    let out = std::process::Command::new(bin())
        .args(["schema", "--json-schema", "--snapshot"])
        .output()
        .expect("run schema --json-schema --snapshot");
    assert!(out.status.success());
    let snapshot: serde_json::Value = serde_json::from_slice(&out.stdout).expect("json");
    assert_eq!(snapshot["title"], "dendro compiled semantic snapshot v1");
    assert!(snapshot["required"]
        .as_array()
        .unwrap()
        .iter()
        .any(|value| value == "snapshot_id"));

    let out = std::process::Command::new(bin())
        .args(["schema", "--snapshot"])
        .output()
        .expect("run schema --snapshot");
    assert!(!out.status.success());
}

#[test]
fn cli_materialize_and_export_plan_are_diagnostic_only() {
    let dir = temp_dir("materialization");
    fixture(&dir);
    let output_path = dir.join("orders_export.json");

    let out = std::process::Command::new(bin())
        .args([
            "export-plan",
            dir.to_str().unwrap(),
            "entity:sales.order",
            "--fields",
            "id,order_no",
            "--format",
            "csv",
            "--roles",
            "clerk",
            "--refresh",
            "snapshot",
            "--json",
        ])
        .output()
        .expect("run export-plan");
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let plan: serde_json::Value = serde_json::from_slice(&out.stdout).expect("export plan json");
    assert_eq!(plan["plan_version"], "dendro.materialization/v1");
    assert!(plan["plan_id"].as_str().unwrap().starts_with("mat_"));
    assert_eq!(plan["plan_hash"].as_str().unwrap().len(), 64);
    assert_eq!(plan["format"], "csv");
    assert_eq!(plan["refresh_policy"], "snapshot");
    assert_eq!(plan["target"]["kind"], "entity");
    assert_eq!(plan["target"]["id"], "sales.order");
    assert_eq!(plan["columns"].as_array().unwrap().len(), 2);
    assert_eq!(plan["query"]["source_object_id"], "entity:sales.order");
    assert_eq!(plan["audit"]["roles"][0], "clerk");
    assert!(!output_path.exists());

    let out = std::process::Command::new(bin())
        .args([
            "materialize-plan",
            dir.to_str().unwrap(),
            "entity:sales.order",
            "--relation",
            "public.orders_export",
            "--fields",
            "id,order_no",
            "--json",
        ])
        .output()
        .expect("run materialize-plan");
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let plan: serde_json::Value = serde_json::from_slice(&out.stdout).expect("table plan json");
    assert_eq!(plan["format"], "table");
    assert_eq!(plan["physical_relation"], "public.orders_export");
    assert_eq!(plan["audit"]["source_relation"], "orders");

    let out = std::process::Command::new(bin())
        .args([
            "materialize-plan",
            dir.to_str().unwrap(),
            "entity:sales.order",
        ])
        .output()
        .expect("run materialize-plan missing relation");
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("--relation"));

    let out = std::process::Command::new(bin())
        .args([
            "export-plan",
            dir.to_str().unwrap(),
            "entity:sales.order",
            "--format",
            "table",
        ])
        .output()
        .expect("run export-plan table format");
    assert!(!out.status.success());
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn cli_api_projection_emits_openapi_ui_and_neutral_json() {
    let dir = temp_dir("api_projection");
    fixture(&dir);
    let out = std::process::Command::new(bin())
        .args([
            "api-projection",
            dir.to_str().unwrap(),
            "--route-prefix",
            "/v1",
            "--locale",
            "en",
            "--openapi",
        ])
        .output()
        .expect("run api-projection openapi");
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let openapi: serde_json::Value = serde_json::from_slice(&out.stdout).expect("openapi json");
    assert_eq!(openapi["openapi"], "3.1.0");
    assert!(openapi["paths"]["/v1/entities/sales.order"]["get"].is_object());
    assert_eq!(
        openapi["paths"]["/v1/entities/sales.order"]["get"]["operationId"],
        "list_entity_sales_order"
    );

    let out = std::process::Command::new(bin())
        .args(["api-projection", dir.to_str().unwrap(), "--ui"])
        .output()
        .expect("run api-projection ui");
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let ui: serde_json::Value = serde_json::from_slice(&out.stdout).expect("ui json");
    assert_eq!(ui["version"], "dendro.ui-metadata/v1");
    assert_eq!(ui["resources"].as_array().unwrap().len(), 1);

    let out = std::process::Command::new(bin())
        .args(["api-projection", dir.to_str().unwrap(), "--json"])
        .output()
        .expect("run api-projection json");
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let projection: serde_json::Value =
        serde_json::from_slice(&out.stdout).expect("projection json");
    assert_eq!(projection["projection_version"], "dendro.api-projection/v1");
    assert_eq!(projection["resources"][0]["object_id"], "entity:sales.order");
    assert!(projection["projection_hash"].as_str().unwrap().len() == 64);

    let out = std::process::Command::new(bin())
        .args([
            "api-projection",
            dir.to_str().unwrap(),
            "--openapi",
            "--ui",
        ])
        .output()
        .expect("run conflicting flags");
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("mutually exclusive"));
    let _ = fs::remove_dir_all(dir);
}
