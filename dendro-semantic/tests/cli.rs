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
