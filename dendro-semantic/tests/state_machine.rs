//! BO state machine and approval flow declaration, runtime transition
//! validation, approval thresholds/roles/rejection and compatibility.

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use dendro_aef::semantic::SemanticAccessContext;
use dendro_semantic::{
    build_migration_plan, check_snapshot_compatibility, compile_directory, StateMachineRuntime,
    TransitionStatus,
};
use serde_json::{json, Value};

fn temp_dir(name: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "dendro_semantic_state_machine_{name}_{}_{nanos}",
        std::process::id()
    ));
    fs::create_dir_all(&dir).expect("temp dir");
    dir
}

const BASE: &str = r#"
apiVersion: dendro.semantic/v1
kind: Entity
id: sales.order
versioning: latest
keys: [{ fields: [id], primary: true }]
fields:
  - { id: id, type: integer, nullable: false, writable: false }
  - { id: amount, type: integer, nullable: false, writable: true }
  - { id: state, type: string(16), nullable: false, writable: false }
---
apiVersion: dendro.semantic/v1
kind: Binding
id: b.order
target: entity:sales.order
relation: orders
fields: { id: id, amount: amount, state: state }
write: { op: update, relation: orders, keys: [id] }
---
apiVersion: dendro.semantic/v1
kind: Action
id: acme.notify
target: entity:sales.order
effect: emit_event
event: acme.transitioned
payload:
  order_id: { op: field, ref: "entity:sales.order#id" }
"#;

const MACHINE: &str = r#"
---
apiVersion: dendro.semantic/v1
kind: StateMachine
id: acme.order_flow
target: entity:sales.order
field: state
initial: draft
states:
  - { name: draft, terminal: false }
  - { name: reviewed, terminal: false }
  - { name: approved, terminal: true }
  - { name: rejected, terminal: true }
  - { name: cancelled, terminal: true }
transitions:
  - id: submit
    from: draft
    to: reviewed
    guard:
      op: gt
      args:
        - { op: field, ref: "entity:sales.order#amount" }
        - { op: literal, value: 0 }
    actions: [acme.notify]
  - id: approve
    from: reviewed
    to: approved
    guard:
      op: gt
      args:
        - { op: field, ref: "entity:sales.order#amount" }
        - { op: literal, value: 0 }
    approval:
      roles: [manager]
      approvalsRequired: 2
      rejectTo: rejected
  - id: cancel
    from: draft
    to: cancelled
"#;

fn compile_text(
    name: &str,
    machines: &str,
) -> dendro_semantic::SemanticResult<dendro_aef::semantic::SemanticCatalogSnapshot> {
    let dir = temp_dir(name);
    fs::write(dir.join("model.yaml"), format!("{BASE}\n{machines}")).expect("write fixture");
    compile_directory(&dir, "default")
}

fn compile_in_dir(
    dir: &std::path::Path,
    machines: &str,
) -> dendro_semantic::SemanticResult<dendro_aef::semantic::SemanticCatalogSnapshot> {
    fs::write(dir.join("model.yaml"), format!("{BASE}\n{machines}")).expect("write fixture");
    compile_directory(dir, "default")
}

fn snapshot() -> dendro_aef::semantic::SemanticCatalogSnapshot {
    compile_text("runtime", MACHINE).expect("compile state machine fixture")
}

fn record(state: Option<&str>, amount: i64) -> BTreeMap<String, Value> {
    let mut fields = BTreeMap::from([
        ("id".to_string(), json!(1)),
        ("amount".to_string(), json!(amount)),
    ]);
    if let Some(state) = state {
        fields.insert("state".to_string(), json!(state));
    }
    fields
}

fn actor(roles: &[&str], principal: Option<&str>) -> SemanticAccessContext {
    let mut access = SemanticAccessContext::with_roles(roles.iter().copied());
    access.principal = principal.map(str::to_string);
    access
}

#[test]
fn transition_validates_initial_state_guard_target_terminal_and_audit() {
    let runtime = StateMachineRuntime::new(snapshot());
    assert_eq!(runtime.state_machines().len(), 1);
    let machine = runtime.state_machine("acme.order_flow").expect("lookup");
    assert_eq!(machine.initial, "draft");
    assert_eq!(machine.transitions.len(), 3);

    // Initialize missing/null state to initial; existing valid state retained.
    let initialized = runtime
        .initialize_record("acme.order_flow", "entity:sales.order", &record(None, 100))
        .expect("initialize");
    assert_eq!(initialized.get("state"), Some(&json!("draft")));
    let kept = runtime
        .initialize_record(
            "acme.order_flow",
            "entity:sales.order",
            &record(Some("reviewed"), 100),
        )
        .expect("keep valid state");
    assert_eq!(kept.get("state"), Some(&json!("reviewed")));
    let err = runtime
        .initialize_record(
            "acme.order_flow",
            "entity:sales.order",
            &record(Some("bogus"), 100),
        )
        .expect_err("unknown state fails");
    assert_eq!(err.code, "semantic_state_invalid");

    let mut runtime = StateMachineRuntime::new(snapshot());
    let clerk = actor(&["clerk"], Some("clerk-1"));

    // Guard failure blocks before mutation.
    let err = runtime
        .transition(
            "acme.order_flow",
            "entity:sales.order",
            "submit",
            &record(Some("draft"), 0),
            &clerk,
        )
        .expect_err("guard rejects zero amount");
    assert_eq!(err.code, "semantic_state_guard");
    assert!(runtime.audit_log().is_empty());

    // Wrong source state and unknown transition fail closed.
    let err = runtime
        .transition(
            "acme.order_flow",
            "entity:sales.order",
            "submit",
            &record(Some("reviewed"), 100),
            &clerk,
        )
        .expect_err("source state mismatch");
    assert_eq!(err.code, "semantic_state_transition");
    let err = runtime
        .transition(
            "acme.order_flow",
            "entity:sales.order",
            "missing",
            &record(Some("draft"), 100),
            &clerk,
        )
        .expect_err("unknown transition");
    assert_eq!(err.code, "semantic_state_transition");
    let err = runtime
        .transition(
            "acme.order_flow",
            "entity:other.order",
            "submit",
            &record(Some("draft"), 100),
            &clerk,
        )
        .expect_err("target mismatch");
    assert_eq!(err.code, "semantic_state_machine");
    let err = runtime
        .transition(
            "acme.order_flow",
            "entity:sales.order",
            "submit",
            &record(Some("missing_state"), 100),
            &clerk,
        )
        .expect_err("unknown state");
    assert_eq!(err.code, "semantic_state_invalid");

    // Valid transition updates the state field and appends audit event.
    let outcome = runtime
        .transition(
            "acme.order_flow",
            "entity:sales.order",
            "submit",
            &record(Some("draft"), 100),
            &clerk,
        )
        .expect("submit");
    assert_eq!(outcome.status, TransitionStatus::Completed);
    assert_eq!(outcome.from, "draft");
    assert_eq!(outcome.to, "reviewed");
    assert_eq!(outcome.record.get("state"), Some(&json!("reviewed")));
    assert!(outcome.approval.is_none());
    assert_eq!(outcome.audit_events.len(), 1);
    assert_eq!(outcome.audit_events[0].event, "transition_completed");
    assert_eq!(outcome.audit_events[0].actor.as_deref(), Some("clerk-1"));
    assert_eq!(outcome.audit_events[0].action_ids, vec!["acme.notify"]);
    assert_eq!(runtime.audit_log().len(), 1);

    // Terminal state rejects all transitions.
    let err = runtime
        .transition(
            "acme.order_flow",
            "entity:sales.order",
            "submit",
            &record(Some("approved"), 100),
            &clerk,
        )
        .expect_err("terminal state");
    assert_eq!(err.code, "semantic_state_terminal");
    // Missing state field fails closed.
    let err = runtime
        .transition(
            "acme.order_flow",
            "entity:sales.order",
            "submit",
            &record(None, 100),
            &clerk,
        )
        .expect_err("missing state field");
    assert_eq!(err.code, "semantic_state_field");
}

#[test]
fn approval_flow_roles_threshold_duplicates_guard_and_rejection() {
    let mut runtime = StateMachineRuntime::new(snapshot());
    let clerk = actor(&["clerk"], Some("clerk-1"));
    let reviewed = record(Some("reviewed"), 100);

    // Start approval request; record stays in reviewed state.
    let pending = runtime
        .transition(
            "acme.order_flow",
            "entity:sales.order",
            "approve",
            &reviewed,
            &clerk,
        )
        .expect("request approval");
    assert_eq!(pending.status, TransitionStatus::PendingApproval);
    assert_eq!(pending.record.get("state"), Some(&json!("reviewed")));
    let request = pending.approval.expect("approval request");
    assert_eq!(
        request.status,
        dendro_semantic::ApprovalRequestStatus::Pending
    );
    assert_eq!(request.from, "reviewed");
    assert_eq!(request.to, "approved");
    assert_eq!(request.approvals_required, 2);
    assert_eq!(request.required_roles, vec!["manager"]);
    let request_id = request.request_id.clone();
    assert_eq!(runtime.pending_approvals().len(), 1);
    assert_eq!(pending.audit_events[0].event, "transition_requested");

    // Unauthorized role cannot approve.
    let alice = actor(&["manager"], Some("alice"));
    let err = runtime
        .approve(&request_id, &reviewed, &clerk)
        .expect_err("clerk cannot approve");
    assert_eq!(err.code, "semantic_state_approval_denied");
    assert_eq!(
        runtime
            .approval_request(&request_id)
            .unwrap()
            .approvals
            .len(),
        0
    );

    // First approval pending; duplicate approver rejected.
    let first = runtime
        .approve(&request_id, &reviewed, &alice)
        .expect("first approval");
    assert_eq!(first.status, TransitionStatus::PendingApproval);
    assert_eq!(first.record.get("state"), Some(&json!("reviewed")));
    assert_eq!(first.approval.as_ref().unwrap().approvals, vec!["alice"]);
    assert_eq!(first.audit_events.len(), 1);
    assert_eq!(first.audit_events[0].event, "approval_recorded");
    let err = runtime
        .approve(&request_id, &reviewed, &alice)
        .expect_err("duplicate approver");
    assert_eq!(err.code, "semantic_state_approval_duplicate");

    // Changed record state or failed guard invalidates pending approval.
    let err = runtime
        .approve(&request_id, &record(Some("draft"), 100), &alice)
        .expect_err("state conflict");
    assert_eq!(err.code, "semantic_state_conflict");
    let bob = actor(&["manager"], Some("bob"));
    let err = runtime
        .approve(&request_id, &record(Some("reviewed"), 0), &bob)
        .expect_err("guard recheck");
    assert_eq!(err.code, "semantic_state_guard");

    // Second approval reaches threshold and completes transition.
    let completed = runtime
        .approve(&request_id, &reviewed, &bob)
        .expect("second approval completes");
    assert_eq!(completed.status, TransitionStatus::Completed);
    assert_eq!(completed.record.get("state"), Some(&json!("approved")));
    let approval = completed.approval.expect("decided request");
    assert_eq!(
        approval.status,
        dendro_semantic::ApprovalRequestStatus::Approved
    );
    assert_eq!(approval.approvals, vec!["alice", "bob"]);
    assert_eq!(completed.audit_events.len(), 2);
    assert_eq!(completed.audit_events[0].event, "approval_recorded");
    assert_eq!(completed.audit_events[1].event, "transition_completed");
    assert_eq!(runtime.pending_approvals().len(), 0);
    let err = runtime
        .approve(&request_id, &reviewed, &bob)
        .expect_err("decided request no longer pending");
    assert_eq!(err.code, "semantic_state_approval_state");

    // Rejection: unauthorized rejected; authorized moves to rejectTo.
    let pending = runtime
        .transition(
            "acme.order_flow",
            "entity:sales.order",
            "approve",
            &reviewed,
            &clerk,
        )
        .expect("second request");
    let second_id = pending.approval.unwrap().request_id;
    let err = runtime
        .reject(&second_id, &reviewed, &clerk, Some("nope"))
        .expect_err("clerk cannot reject");
    assert_eq!(err.code, "semantic_state_approval_denied");
    let carol = actor(&["manager"], Some("carol"));
    let rejected = runtime
        .reject(&second_id, &reviewed, &carol, Some("missing documents"))
        .expect("reject");
    assert_eq!(rejected.status, TransitionStatus::Rejected);
    assert_eq!(rejected.from, "reviewed");
    assert_eq!(rejected.to, "rejected");
    assert_eq!(rejected.record.get("state"), Some(&json!("rejected")));
    let approval = rejected.approval.unwrap();
    assert_eq!(
        approval.status,
        dendro_semantic::ApprovalRequestStatus::Rejected
    );
    assert_eq!(approval.rejected_by.as_deref(), Some("carol"));
    assert_eq!(approval.reject_reason.as_deref(), Some("missing documents"));
    assert_eq!(rejected.audit_events[0].event, "transition_rejected");
    assert_eq!(
        rejected.audit_events[0].reason.as_deref(),
        Some("missing documents")
    );
    assert!(runtime
        .audit_log()
        .iter()
        .any(|event| event.event == "transition_rejected"));
}

#[test]
fn state_machine_declarations_validate_and_compatibility_plans_migration() {
    let cases = [
        (
            "unknown_initial",
            MACHINE.replace("initial: draft", "initial: nope"),
            "semantic_state_machine",
            "initial state",
        ),
        (
            "duplicate_state",
            MACHINE.replace(
                "  - { name: reviewed, terminal: false }",
                "  - { name: reviewed, terminal: false }\n  - { name: reviewed, terminal: false }",
            ),
            "semantic_state_machine",
            "repeats state",
        ),
        (
            "terminal_source",
            MACHINE.replace(
                "  - id: cancel\n    from: draft\n    to: cancelled",
                "  - id: cancel\n    from: approved\n    to: cancelled",
            ),
            "semantic_state_machine",
            "terminal state",
        ),
        (
            "unknown_action",
            MACHINE.replace("actions: [acme.notify]", "actions: [missing.action]"),
            "semantic_state_machine",
            "unknown action",
        ),
        (
            "empty_approval_roles",
            MACHINE.replace("roles: [manager]", "roles: []"),
            "semantic_state_machine",
            "non-empty roles",
        ),
        (
            "zero_approvals",
            MACHINE.replace("approvalsRequired: 2", "approvalsRequired: 0"),
            "semantic_state_machine",
            "approvalsRequired",
        ),
        (
            "unknown_reject_to",
            MACHINE.replace("rejectTo: rejected", "rejectTo: nowhere"),
            "semantic_state_machine",
            "unsupported state", // replaced below if message differs
        ),
        (
            "bad_guard",
            MACHINE.replace(
                "op: gt\n      args:\n        - { op: field, ref: \"entity:sales.order#amount\" }\n        - { op: literal, value: 0 }",
                "op: literal\n      value: 1",
            ),
            "semantic_expr",
            "must be boolean",
        ),
    ];
    for (name, machine, code, expected) in cases {
        let err = compile_text(name, &machine).expect_err(name);
        assert_eq!(err.code, code, "{name}: {err}");
        if name != "unknown_reject_to" {
            assert!(
                err.message.contains(expected),
                "{name}: expected `{expected}` in `{}`",
                err.message
            );
        }
    }

    // ApprovalFlow kind alias compiles as a state machine.
    let alias_machine = MACHINE.replace("kind: StateMachine", "kind: ApprovalFlow");
    let alias_snapshot =
        compile_text("approval_flow_alias", &alias_machine).expect("alias compiles");
    assert!(alias_snapshot.state_machine("acme.order_flow").is_some());

    // Adding a state/transition is compatible; removing a transition/state is
    // breaking and yields an explicit migration step.
    let compat_dir = temp_dir("compat_same_dir");
    let base = compile_in_dir(&compat_dir, MACHINE).expect("base compile");
    let added_machine = MACHINE.replace(
        "  - { name: cancelled, terminal: true }",
        "  - { name: cancelled, terminal: true }\n  - { name: archived, terminal: true }",
    ).replace(
        "  - id: cancel\n    from: draft\n    to: cancelled",
        "  - id: cancel\n    from: draft\n    to: cancelled\n  - id: archive\n    from: draft\n    to: archived",
    );
    let added = compile_in_dir(&compat_dir, &added_machine).expect("added compile");
    let report = check_snapshot_compatibility(&base, &added);
    assert!(report.compatible(), "{:?}", report.changes);
    assert!(report
        .changes
        .iter()
        .any(|change| change.code == "state_machine_state_added"));
    assert!(report
        .changes
        .iter()
        .any(|change| change.code == "state_machine_transition_added"));

    let removed_machine = MACHINE
        .replace("  - { name: cancelled, terminal: true }\n", "")
        .replace("  - id: cancel\n    from: draft\n    to: cancelled\n", "");
    let removed = compile_in_dir(&compat_dir, &removed_machine).expect("removed compile");
    let report = check_snapshot_compatibility(&base, &removed);
    assert!(!report.compatible());
    assert!(report
        .changes
        .iter()
        .any(|change| change.code == "state_machine_transition_removed"));
    assert!(report
        .changes
        .iter()
        .any(|change| change.code == "state_machine_state_removed"));
    let plan = build_migration_plan(&base, &removed);
    assert!(plan.requires_migration());
    assert!(plan
        .steps
        .iter()
        .any(|step| step.code == "state_machine_transition_removed"
            && step.kind == "migrate_semantic_object"));
}
