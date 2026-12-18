//! Runtime BindingScope resolution by deployment/tenant and scoped lowering.

use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use dendro_ir::channel::Dialect;
use dendro_ir::meta::InMemoryCatalog;
use dendro_ir::observe::RewriteContext;
use dendro_ir::semantic::SemanticScopeContext;
use dendro_ir::Attr;
use dendro_parse::parse_to_ssa;
use dendro_semantic::{compile_directory, InMemorySemanticProvider};

fn temp_dir(name: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "dendro_binding_scope_{name}_{}_{nanos}",
        std::process::id()
    ));
    fs::create_dir_all(&dir).expect("temp dir");
    dir
}

fn scoped_fixture() -> (PathBuf, InMemorySemanticProvider) {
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
---
apiVersion: dendro.semantic/v1
kind: Binding
id: b.pg.prod.t1
target: entity:sales.order
scope: { dialect: pg, deployment: prod, tenant: t1 }
relation: orders_prod_t1
fields: { id: id, order_no: order_number }
---
apiVersion: dendro.semantic/v1
kind: Binding
id: b.pg.prod
target: entity:sales.order
scope: { dialect: pg, deployment: prod }
relation: orders_prod
fields: { id: id, order_no: order_number }
---
apiVersion: dendro.semantic/v1
kind: Binding
id: b.pg.wild
target: entity:sales.order
scope: { dialect: pg }
relation: orders_pg
fields: { id: id, order_no: order_number }
---
apiVersion: dendro.semantic/v1
kind: Binding
id: b.mysql.wild
target: entity:sales.order
scope: { dialect: mysql }
relation: orders_mysql
fields: { id: id, order_no: order_number }
"#,
    )
    .expect("write fixture");
    let snapshot = compile_directory(&dir, "default").expect("compile fixture");
    (dir, InMemorySemanticProvider::new(snapshot))
}

#[test]
fn snapshot_selects_most_specific_scoped_binding_and_fails_closed_when_missing() {
    let (dir, provider) = scoped_fixture();
    let snapshot = provider.snapshot();

    let scope = SemanticScopeContext::new(Dialect::Pg)
        .with_deployment("prod")
        .with_tenant("t1");
    let binding = snapshot
        .binding_for_entity_in_scope("sales.order", &scope)
        .unwrap()
        .expect("tenant binding");
    assert_eq!(binding.id, "b.pg.prod.t1");
    let resolved = snapshot
        .resolve_relation_in_scope("sales_order", &scope)
        .unwrap()
        .expect("resolved");
    assert_eq!(resolved.physical_relation.name, "orders_prod_t1");
    assert_eq!(
        resolved.binding_scope.as_ref().unwrap().tenant.as_deref(),
        Some("t1")
    );

    let scope = SemanticScopeContext::new(Dialect::Pg)
        .with_deployment("prod")
        .with_tenant("t2");
    let binding = snapshot
        .binding_for_entity_in_scope("sales.order", &scope)
        .unwrap()
        .expect("default tenant binding");
    assert_eq!(binding.id, "b.pg.prod");

    let scope = SemanticScopeContext::new(Dialect::Pg).with_tenant("t1");
    let binding = snapshot
        .binding_for_entity_in_scope("sales.order", &scope)
        .unwrap()
        .expect("pg wildcard binding");
    assert_eq!(binding.id, "b.pg.wild");

    let scope = SemanticScopeContext::new(Dialect::Mysql).with_deployment("prod");
    let binding = snapshot
        .binding_for_entity_in_scope("sales.order", &scope)
        .unwrap()
        .expect("mysql binding");
    assert_eq!(binding.id, "b.mysql.wild");

    let staging = SemanticScopeContext::new(Dialect::Pg).with_deployment("staging");
    let fallback = snapshot
        .resolve_relation_in_scope("sales_order", &staging)
        .expect("unconstrained dialect binding remains a fallback")
        .expect("pg wildcard binding");
    assert_eq!(fallback.binding_id.as_deref(), Some("b.pg.wild"));

    // Without an unconstrained fallback, a scope missing a required dimension
    // fails closed rather than reusing another deployment's binding.
    let mut constrained = snapshot.clone();
    constrained.bindings.remove("b.pg.wild");
    constrained.bindings.remove("b.mysql.wild");
    let err = constrained
        .resolve_relation_in_scope("sales_order", &staging)
        .expect_err("missing deployment binding must fail closed");
    assert!(err.message.contains("no binding for scope"), "{err}");
    assert!(err.message.contains("deployment=staging"), "{err}");

    let _ = fs::remove_dir_all(dir);
}

#[test]
fn equal_specificity_scope_tie_fails_closed_as_ambiguous() {
    let dir = temp_dir("tie");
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
---
apiVersion: dendro.semantic/v1
kind: Binding
id: b.prod
target: entity:sales.order
scope: { dialect: pg, deployment: prod }
relation: orders_prod
fields: { id: id }
---
apiVersion: dendro.semantic/v1
kind: Binding
id: b.t1
target: entity:sales.order
scope: { dialect: pg, tenant: t1 }
relation: orders_t1
fields: { id: id }
"#,
    )
    .expect("write model");
    let snapshot = compile_directory(&dir, "default").expect("compile tie fixture");
    let scope = SemanticScopeContext::new(Dialect::Pg)
        .with_deployment("prod")
        .with_tenant("t1");
    let err = snapshot
        .binding_for_entity_in_scope("sales.order", &scope)
        .expect_err("tie must be ambiguous");
    assert!(err.message.contains("ambiguous semantic bindings"), "{err}");
    assert!(err.message.contains("b.prod"), "{err}");
    assert!(err.message.contains("b.t1"), "{err}");
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn lowering_uses_scoped_binding_and_rejects_scope_dialect_mismatch() {
    let (dir, provider) = scoped_fixture();
    let meta = InMemoryCatalog::new(true);
    let scope = SemanticScopeContext::new(Dialect::Pg)
        .with_deployment("prod")
        .with_tenant("t1");
    let context = RewriteContext::with_semantic(&meta, &provider).with_scope(&scope);
    let parsed = parse_to_ssa(
        "SELECT id, order_no FROM sales_order",
        Dialect::Pg,
        Dialect::Pg,
        Some(&context),
    )
    .expect("scoped lowering");
    dendro_ir::verify(&parsed.module).expect("verify");
    let sql = parsed.emit_sql().expect("emit");
    assert!(sql.contains("orders_prod_t1"), "{sql}");
    assert!(!sql.contains("orders_prod "), "{sql}");
    let scan = parsed
        .module
        .ops
        .iter()
        .find(|op| op.name == "std.scan")
        .expect("scan");
    assert_eq!(
        scan.attrs.get("semantic.binding_scope.dialect"),
        Some(&Attr::Str("pg".into()))
    );
    assert_eq!(
        scan.attrs.get("semantic.binding_scope.deployment"),
        Some(&Attr::Str("prod".into()))
    );
    assert_eq!(
        scan.attrs.get("semantic.binding_scope.tenant"),
        Some(&Attr::Str("t1".into()))
    );

    let err = parse_to_ssa(
        "SELECT order_no FROM sales_order",
        Dialect::Pg,
        Dialect::Sqlite,
        Some(&context),
    )
    .expect_err("scope dialect mismatch fails closed");
    assert!(err.contains("does not match output dialect"), "{err}");
    let _ = fs::remove_dir_all(dir);
}
