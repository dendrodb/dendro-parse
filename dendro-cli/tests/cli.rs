use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

fn temp_dir(name: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "dendro_cli_{name}_{}_{nanos}",
        std::process::id()
    ));
    fs::create_dir_all(&dir).expect("temp dir");
    dir
}

#[test]
fn dendro_cli_runs_sync_and_scope_workflow() {
    let store = temp_dir("store");
    let model = temp_dir("model");
    fs::write(
        model.join("model.yaml"),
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
fields: { id: id }
"#,
    )
    .expect("write model");
    let bin = env!("CARGO_BIN_EXE_dendro-cli");
    let out = std::process::Command::new(bin)
        .args([
            "sync",
            model.to_str().unwrap(),
            "--store",
            store.to_str().unwrap(),
            "--scope",
            "tenant-cli",
            "--activate",
            "--activated-at",
            "t0",
            "--json",
        ])
        .output()
        .expect("run dendro-cli sync");
    assert!(out.status.success(), "stderr: {}", String::from_utf8_lossy(&out.stderr));
    let outcome: serde_json::Value = serde_json::from_slice(&out.stdout).expect("json");
    assert_eq!(outcome["scope"], "tenant-cli");
    assert_eq!(outcome["activated"], true);
    let snapshot_id = outcome["snapshot_id"].as_str().unwrap().to_string();

    let out = std::process::Command::new(bin)
        .args([
            "active",
            "--store",
            store.to_str().unwrap(),
            "--scope",
            "tenant-cli",
            "--json",
        ])
        .output()
        .expect("run dendro-cli active");
    assert!(out.status.success(), "stderr: {}", String::from_utf8_lossy(&out.stderr));
    let active: serde_json::Value = serde_json::from_slice(&out.stdout).expect("json");
    assert_eq!(active["snapshot_id"], snapshot_id);

    let out = std::process::Command::new(bin)
        .args(["help"])
        .output()
        .expect("run dendro-cli help");
    assert!(out.status.success());
    assert!(String::from_utf8_lossy(&out.stdout).contains("dendro-cli sync"));
    let _ = fs::remove_dir_all(store);
    let _ = fs::remove_dir_all(model);
}
