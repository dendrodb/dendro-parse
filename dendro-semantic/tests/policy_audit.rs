//! Policy audit matrix across semantic filter, masked and native RLS policies,
//! including fail-closed reporting and the `policy-audit` CLI command.

use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use dendro_ir::channel::Dialect;
use dendro_aef::semantic::NativeRlsAttestation;
use dendro_semantic::{build_policy_audit_matrix, compile_directory};
use serde_json::Value as Json;

fn temp_dir(name: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "dendro_semantic_policy_audit_{name}_{}_{nanos}",
        std::process::id()
    ));
    fs::create_dir_all(&dir).expect("temp dir");
    dir
}

fn fixture() -> PathBuf {
    let dir = temp_dir("fixture");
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
  - { id: order_no, type: string(16), nullable: false, writable: false }
  - { id: tenant_id, type: integer, nullable: false, writable: false }
---
apiVersion: dendro.semantic/v1
kind: Binding
id: b.order
target: entity:sales.order
relation: orders
fields: { id: id, order_no: order_number, tenant_id: tenant_id }
---
apiVersion: dendro.semantic/v1
kind: Policy
id: p.semantic
resource: entity:sales.order
actions: [read]
effect: allow
roles: [clerk]
condition:
  op: eq
  args:
    - { op: field, ref: "entity:sales.order#tenant_id" }
    - { op: literal, value: 42 }
---
apiVersion: dendro.semantic/v1
kind: Policy
id: p.mask
resource: entity:sales.order
fields: [entity:sales.order#order_no]
actions: [read]
effect: allow
roles: [clerk]
mask:
  kind: redact
  replacement: "***"
---
apiVersion: dendro.semantic/v1
kind: Policy
id: p.native
resource: entity:sales.order
actions: [read, write]
effect: allow
roles: [clerk]
lane: native_rls
condition:
  op: eq
  args:
    - { op: field, ref: "entity:sales.order#tenant_id" }
    - { op: literal, value: 42 }
"#,
    )
    .expect("write audit fixture");
    dir
}

#[test]
fn policy_audit_matrix_tracks_lanes_masks_and_fail_closed() {
    let dir = fixture();
    let snapshot = compile_directory(&dir, "default").expect("compile audit fixture");
    let attestation = NativeRlsAttestation::new(Dialect::Pg, ["p.native"])
        .with_relation("orders")
        .with_provenance(["deployment:pg-rls"]);

    let matrix = build_policy_audit_matrix(&snapshot, Dialect::Pg, Some(&attestation));
    assert_eq!(matrix.entries.len(), 3);
    assert_eq!(matrix.semantic_filter_count, 2);
    assert_eq!(matrix.native_rls_count, 1);
    assert_eq!(matrix.fail_closed_count, 0);
    assert_eq!(matrix.masked_count, 1);
    assert_eq!(matrix.row_condition_count, 2);
    assert_eq!(matrix.field_policy_count, 1);
    assert_eq!(matrix.lanes.len(), 4);
    let native = matrix.entries.iter().find(|e| e.policy_id == "p.native").unwrap();
    assert!(native.attested && !native.fail_closed);
    assert_eq!(
        native.effective_lane,
        Some(dendro_semantic::RlsLane::NativeRls)
    );

    // Without attestation, native entry is fail-closed with its reason.
    let matrix = build_policy_audit_matrix(&snapshot, Dialect::Pg, None);
    assert_eq!(matrix.fail_closed_count, 1);
    assert_eq!(matrix.native_rls_count, 0);
    let native = matrix.entries.iter().find(|e| e.policy_id == "p.native").unwrap();
    assert!(native.fail_closed && native.effective_lane.is_none());
    assert!(native.reason.as_deref().unwrap_or("").contains("attestation"));

    // Non-PG dialect fails closed as unsupported even when attested.
    let sqlite_attestation = NativeRlsAttestation::new(Dialect::Sqlite, ["p.native"])
        .with_relation("orders");
    let matrix = build_policy_audit_matrix(&snapshot, Dialect::Sqlite, Some(&sqlite_attestation));
    assert_eq!(matrix.fail_closed_count, 1);
    let native = matrix.entries.iter().find(|e| e.policy_id == "p.native").unwrap();
    assert!(native.fail_closed);
    assert!(native
        .reason
        .as_deref()
        .unwrap_or("")
        .contains("unsupported for dialect"));

    // CLI policy-audit is a gate: attested PG succeeds, missing attestation
    // returns nonzero while still emitting JSON.
    let bin = env!("CARGO_BIN_EXE_dendro-semantic");
    let out = std::process::Command::new(bin)
        .args([
            "policy-audit",
            dir.to_str().unwrap(),
            "--dialect",
            "pg",
            "--attest-policy",
            "p.native",
            "--attest-relation",
            "orders",
            "--json",
        ])
        .output()
        .expect("run policy-audit");
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let payload: Json = serde_json::from_slice(&out.stdout).expect("audit json");
    assert_eq!(payload["native_rls_count"], 1);
    assert_eq!(payload["fail_closed_count"], 0);

    let out = std::process::Command::new(bin)
        .args([
            "policy-audit",
            dir.to_str().unwrap(),
            "--dialect",
            "pg",
            "--json",
        ])
        .output()
        .expect("run failing policy-audit");
    assert!(!out.status.success());
    let payload: Json = serde_json::from_slice(&out.stdout).expect("audit failure json");
    assert_eq!(payload["fail_closed_count"], 1);
    let _ = fs::remove_dir_all(dir);
}
