//! BO rule phases/invariants, pre/post-write evaluation and injectable action
//! handler provider execution with fail-closed boundary checks.

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use dendro_ir::meta::{MetaError, MetaResult};
use dendro_aef::semantic::{
    ActionHandlerEvent, ActionHandlerInvocation, ActionHandlerOutcome, ActionHandlerProvider,
    RulePhase,
};
use dendro_semantic::{compile_directory, PackageRuntime};
use serde_json::{json, Value};

fn temp_dir(name: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "dendro_semantic_bo_rules_{name}_{}_{nanos}",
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
keys: [{ fields: [id], primary: true }]
fields:
  - { id: id, type: integer, nullable: false, writable: false }
  - { id: subtotal, type: integer, nullable: false, writable: false }
  - { id: state, type: string(16), nullable: false, writable: false }
  - { id: review_flag, type: string(16), nullable: true, writable: true }
  - { id: score, type: integer, nullable: true, writable: true }
---
apiVersion: dendro.semantic/v1
kind: Binding
id: b.order
target: entity:sales.order
relation: orders
fields: { id: id, subtotal: subtotal, state: state, review_flag: review_flag, score: score }
write: { op: update, relation: orders, keys: [id] }
---
apiVersion: dendro.semantic/v1
kind: Action
id: acme.flag
target: entity:sales.order
effect: set_field
field: review_flag
value: { op: literal, value: NEED_REVIEW }
---
apiVersion: dendro.semantic/v1
kind: Action
id: acme.calc
target: entity:sales.order
effect: invoke_handler
handler: test.calc
input:
  order_id: { op: field, ref: "entity:sales.order#id" }
  subtotal: { op: field, ref: "entity:sales.order#subtotal" }
---
apiVersion: dendro.semantic/v1
kind: Action
id: acme.bad_handler
target: entity:sales.order
effect: invoke_handler
handler: test.bad_field
---
apiVersion: dendro.semantic/v1
kind: Rule
id: acme.pre_required
target: entity:sales.order
phase: pre_write
condition:
  op: gt
  args:
    - { op: field, ref: "entity:sales.order#subtotal" }
    - { op: literal, value: 0 }
severity: error
message: subtotal must be positive
actions: [acme.flag]
---
apiVersion: dendro.semantic/v1
kind: Rule
id: acme.pre_calc
target: entity:sales.order
phase: pre_write
when:
  op: eq
  args:
    - { op: field, ref: "entity:sales.order#state" }
    - { op: literal, value: new }
condition:
  op: gt
  args:
    - { op: field, ref: "entity:sales.order#score" }
    - { op: literal, value: 0 }
severity: warning
message: score must be computed
actions: [acme.calc]
---
apiVersion: dendro.semantic/v1
kind: Rule
id: acme.post_score_matches
target: entity:sales.order
phase: post_write
condition:
  op: eq
  args:
    - { op: field, ref: "entity:sales.order#score" }
    - { op: field, ref: "entity:sales.order#subtotal" }
severity: error
message: computed score must match subtotal
---
apiVersion: dendro.semantic/v1
kind: Rule
id: acme.post_limit
target: entity:sales.order
phase: post_write
condition:
  op: lt
  args:
    - { op: field, ref: "entity:sales.order#subtotal" }
    - { op: literal, value: 100 }
severity: error
message: subtotal exceeds limit
actions: [acme.flag]
---
apiVersion: dendro.semantic/v1
kind: Rule
id: acme.invariant_state
target: entity:sales.order
condition:
  op: ne
  args:
    - { op: field, ref: "entity:sales.order#state" }
    - { op: literal, value: invalid }
severity: error
message: state must be valid
---
apiVersion: dendro.semantic/v1
kind: Package
id: acme.bo
version: "1.0.0"
rules: [acme.pre_required, acme.pre_calc, acme.post_score_matches, acme.post_limit, acme.invariant_state]
actions: [acme.flag, acme.calc, acme.bad_handler]
"#;

fn snapshot() -> dendro_aef::semantic::SemanticCatalogSnapshot {
    let dir = temp_dir("fixture");
    fs::write(dir.join("model.yaml"), MODEL).expect("write fixture");
    compile_directory(&dir, "default").expect("compile fixture")
}

fn record(subtotal: i64, state: &str) -> BTreeMap<String, Value> {
    BTreeMap::from([
        ("id".to_string(), json!(7)),
        ("subtotal".to_string(), json!(subtotal)),
        ("state".to_string(), json!(state)),
        ("review_flag".to_string(), Value::Null),
        ("score".to_string(), json!(0)),
    ])
}

#[derive(Default)]
struct TestActionHandler {
    calls: Mutex<Vec<ActionHandlerInvocation>>,
}

impl ActionHandlerProvider for TestActionHandler {
    fn invoke(&self, invocation: &ActionHandlerInvocation) -> MetaResult<ActionHandlerOutcome> {
        self.calls.lock().unwrap().push(invocation.clone());
        match invocation.handler.as_str() {
            "test.calc" => {
                let subtotal = invocation
                    .input
                    .get("subtotal")
                    .and_then(Value::as_i64)
                    .unwrap_or(0);
                let order_id = invocation
                    .input
                    .get("order_id")
                    .and_then(Value::as_i64)
                    .unwrap_or(0);
                Ok(ActionHandlerOutcome {
                    fields: BTreeMap::from([("score".to_string(), json!(subtotal))]),
                    events: vec![ActionHandlerEvent {
                        event: "acme.scored".to_string(),
                        payload: BTreeMap::from([
                            ("order_id".to_string(), json!(order_id)),
                            ("score".to_string(), json!(subtotal)),
                        ]),
                    }],
                    message: Some("score computed".to_string()),
                    payload: BTreeMap::from([("handler_version".to_string(), json!(1))]),
                })
            }
            "test.bad_field" => Ok(ActionHandlerOutcome {
                fields: BTreeMap::from([("unknown_field".to_string(), json!(1))]),
                ..Default::default()
            }),
            "test.nonwritable" => Ok(ActionHandlerOutcome {
                fields: BTreeMap::from([("subtotal".to_string(), json!(5))]),
                ..Default::default()
            }),
            other => Err(MetaError::new(format!("unknown test handler `{other}`"))),
        }
    }
}

#[test]
fn rule_phases_validate_pre_write_post_write_and_invariants() {
    let snapshot = snapshot();
    let handler = Arc::new(TestActionHandler::default());
    let runtime = PackageRuntime::new(snapshot).with_action_handler(handler.clone());
    assert!(runtime.has_action_handler());

    // Valid new record: warning pre rule triggers calc handler; post rule sees
    // the handler-patched score and invariant holds.
    let eval = runtime
        .evaluate_write("acme.bo", "entity:sales.order", &record(10, "new"))
        .expect("write evaluation");
    assert!(!eval.blocked);
    assert_eq!(eval.record.get("score"), Some(&json!(10)));
    let pre_ids: Vec<&str> = eval
        .pre_write
        .rules
        .iter()
        .map(|r| r.rule_id.as_str())
        .collect();
    assert!(pre_ids.contains(&"acme.pre_required"));
    assert!(pre_ids.contains(&"acme.pre_calc"));
    assert!(!pre_ids.contains(&"acme.post_score_matches"));
    assert!(eval
        .pre_write
        .rules
        .iter()
        .all(|rule| rule.phase != RulePhase::PostWrite));
    let post = eval.post_write.as_ref().expect("post evaluation");
    assert!(!post.blocked);
    let post_ids: Vec<&str> = post.rules.iter().map(|r| r.rule_id.as_str()).collect();
    assert!(post_ids.contains(&"acme.post_score_matches"));
    assert!(post_ids.contains(&"acme.invariant_state"));
    assert!(!post_ids.contains(&"acme.pre_calc"));
    assert_eq!(eval.pre_write.outcomes.len(), 1);
    let handler_outcome = &eval.pre_write.outcomes[0];
    assert_eq!(handler_outcome.effect, "invoke_handler");
    assert_eq!(handler_outcome.handler.as_deref(), Some("test.calc"));
    assert_eq!(handler_outcome.fields.get("score"), Some(&json!(10)));
    assert_eq!(handler_outcome.events.len(), 1);
    assert_eq!(handler_outcome.events[0].event, "acme.scored");
    assert_eq!(
        handler_outcome.events[0].payload.get("order_id"),
        Some(&json!(7))
    );
    assert_eq!(handler_outcome.message.as_deref(), Some("score computed"));
    let calls = handler.calls.lock().unwrap();
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].handler, "test.calc");
    assert_eq!(calls[0].input.get("order_id"), Some(&json!(7)));
    assert_eq!(calls[0].record.get("subtotal"), Some(&json!(10)));
    drop(calls);

    // Pre-write error blocks before post-write and runs pre actions.
    let blocked_pre = runtime
        .evaluate_write("acme.bo", "entity:sales.order", &record(0, "new"))
        .expect("pre blocked");
    assert!(blocked_pre.blocked);
    assert!(blocked_pre.post_write.is_none());
    assert_eq!(
        blocked_pre.record.get("review_flag"),
        Some(&json!("NEED_REVIEW"))
    );
    assert!(blocked_pre
        .pre_write
        .violations
        .iter()
        .any(|violation| violation.rule_id == "acme.pre_required"));

    // Post-write error blocks after handler patch and runs post actions.
    let blocked_post = runtime
        .evaluate_write("acme.bo", "entity:sales.order", &record(200, "new"))
        .expect("post blocked");
    assert!(blocked_post.blocked);
    assert_eq!(blocked_post.record.get("score"), Some(&json!(200)));
    assert_eq!(
        blocked_post.record.get("review_flag"),
        Some(&json!("NEED_REVIEW"))
    );
    let post = blocked_post.post_write.as_ref().expect("post result");
    assert!(post
        .violations
        .iter()
        .any(|violation| violation.rule_id == "acme.post_limit"));

    // Invariant runs in both phases; violation blocks in pre.
    let invariant_block = runtime
        .evaluate_write("acme.bo", "entity:sales.order", &record(10, "invalid"))
        .expect("invariant blocked");
    assert!(invariant_block.blocked);
    assert!(invariant_block
        .pre_write
        .violations
        .iter()
        .any(|violation| violation.rule_id == "acme.invariant_state"));
    assert!(invariant_block.post_write.is_none());

    // Default `evaluate` still evaluates all phases/actions deterministically.
    let all = runtime
        .evaluate("acme.bo", "entity:sales.order", &record(10, "new"))
        .expect("legacy evaluate");
    assert!(!all.blocked);
    let ids: Vec<&str> = all.rules.iter().map(|r| r.rule_id.as_str()).collect();
    assert!(ids.contains(&"acme.pre_calc"));
    assert!(ids.contains(&"acme.post_limit"));
    assert!(ids.contains(&"acme.invariant_state"));
}

#[test]
fn handler_provider_injection_and_field_boundary_fail_closed() {
    let snapshot = snapshot();

    // Without an injected provider, invoke_handler fails closed.
    let no_handler = PackageRuntime::new(snapshot.clone());
    let err = no_handler
        .evaluate_write("acme.bo", "entity:sales.order", &record(10, "new"))
        .expect_err("missing handler provider");
    assert_eq!(err.code, "semantic_action_handler_unavailable");

    // Handler returning unknown or non-writable fields fails closed.
    let handler = Arc::new(TestActionHandler::default());
    let runtime = PackageRuntime::new(snapshot).with_action_handler(handler);
    let base = record(10, "new");
    let err = runtime
        .execute_action("acme.bo", "acme.bad_handler", "entity:sales.order", &base)
        .expect_err("unknown field patch");
    assert_eq!(err.code, "semantic_action_handler");
    assert!(err.message.contains("unknown field"), "{}", err.message);

    // Action input scope errors fail compilation (fail-closed declarations).
    let dir = temp_dir("bad_input");
    fs::write(
        dir.join("model.yaml"),
        format!(
            r#"
{MODEL}
---
apiVersion: dendro.semantic/v1
kind: Action
id: acme.bad_input
target: entity:sales.order
effect: invoke_handler
handler: test.calc
input:
  x: {{ op: field, ref: "entity:sales.order#no_such_field" }}
"#
        ),
    )
    .unwrap();
    let err = compile_directory(&dir, "default").expect_err("bad handler input field");
    assert!(
        err.code == "semantic_expr" || err.code == "semantic_action",
        "{err}"
    );
}

#[test]
fn rule_phase_and_handler_declarations_validate_at_compile_time() {
    let cases = [
        (
            "bad_phase",
            r#"
apiVersion: dendro.semantic/v1
kind: Rule
id: acme.bad_phase
target: entity:sales.order
phase: before_commit
condition: { op: literal, value: true }
"#,
            "semantic_rule",
            "unknown phase",
        ),
        (
            "missing_handler",
            r#"
apiVersion: dendro.semantic/v1
kind: Action
id: acme.missing_handler
target: entity:sales.order
effect: invoke_handler
"#,
            "semantic_action",
            "requires `handler`",
        ),
        (
            "handler_with_field",
            r#"
apiVersion: dendro.semantic/v1
kind: Action
id: acme.handler_extra
target: entity:sales.order
effect: invoke_handler
handler: test.calc
field: score
"#,
            "semantic_action",
            "only accepts `handler` and `input`",
        ),
        (
            "whitespace_handler",
            r#"
apiVersion: dendro.semantic/v1
kind: Action
id: acme.ws_handler
target: entity:sales.order
effect: invoke_handler
handler: "test calc"
"#,
            "semantic_action",
            "cannot contain whitespace",
        ),
    ];
    for (name, extra, expected_code, expected_msg) in cases {
        let dir = temp_dir(name);
        fs::write(dir.join("model.yaml"), format!("{MODEL}\n---\n{extra}")).unwrap();
        let err = compile_directory(&dir, "default").expect_err(name);
        assert_eq!(err.code, expected_code, "{name}: {err}");
        assert!(
            err.message.contains(expected_msg),
            "{name}: expected `{expected_msg}` in `{}`",
            err.message
        );
    }
}
