use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use dendro_ir::channel::Dialect;
use dendro_aef::semantic::{
    RecordVersioning, ResolvedColumnKind, SemanticObjectKind, SemanticProvider,
};
use dendro_semantic::{
    activation_statement, build_migration_plan, build_publish_plan, check_snapshot_compatibility,
    compile_directory, ensure_schema_statements, execute_migration, plan_directory_sync,
    ChangeSeverity, InMemorySemanticProvider, MetaPublishPlan, MigrationAction,
    MigrationActionKind, MigrationRecord, SemanticSqlExecutor, SqlMetaStore, SqlParam, SqlRows,
};

fn temp_dir(name: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "dendro_semantic_{name}_{}_{nanos}",
        std::process::id()
    ));
    fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

fn write(dir: &Path, name: &str, text: &str) {
    fs::write(dir.join(name), text).expect("write fixture");
}

fn fixture() -> PathBuf {
    let dir = temp_dir("compile");
    write(
        &dir,
        "entity.yaml",
        r#"
apiVersion: dendro.semantic/v1
kind: Entity
id: sales.order
label: Sales Order
versioning: latest
extensible:
  fields: true
  fieldPolicies: false
  indexHints: true
keys:
  - fields: [id]
    primary: true
fields:
  - { id: id, type: uuid, nullable: false, writable: false }
  - { id: order_no, type: string(32), nullable: false, writable: false }
  - { id: subtotal, type: "decimal(18,2)", nullable: false, writable: false }
  - { id: tax, type: "decimal(18,2)", nullable: false, writable: false }
  - { id: credit_limit, type: "decimal(18,2)", nullable: true, writable: false, sensitive: true }
  - id: total_with_tax
    type: "decimal(18,2)"
    nullable: false
    writable: false
    derived:
      op: add
      args:
        - { op: field, ref: "entity:sales.order#subtotal" }
        - { op: field, ref: "entity:sales.order#tax" }
---
apiVersion: dendro.semantic/v1
kind: Entity
id: sales.order_line
versioning: inherit
keys:
  - fields: [id]
    primary: true
fields:
  - { id: id, type: uuid, nullable: false, writable: false }
  - { id: order_id, type: uuid, nullable: false, writable: false }
  - { id: line_no, type: integer, nullable: false, writable: false }
  - { id: qty, type: integer, nullable: false, writable: false }
---
apiVersion: dendro.semantic/v1
kind: Entity
id: sales.order_loyalty
versioning: inherit
keys:
  - fields: [id]
    primary: true
fields:
  - { id: id, type: uuid, nullable: false, writable: false }
  - { id: order_id, type: uuid, nullable: false, writable: false }
  - { id: tier, type: "enum(standard, silver, gold)", nullable: true, writable: false }
---
apiVersion: dendro.semantic/v1
kind: Aggregate
id: sales.order
label: Sales Order Aggregate
root: entity:sales.order
extensible:
  members: true
members:
  - entity: entity:sales.order_line
    role: child
    parent: entity:sales.order
    ownership: owned
    collection: lines
    cardinality: many
    versioning: inherit
    join:
      member_fields: [entity:sales.order_line#order_id]
      parent_fields: [entity:sales.order#id]
  - entity: entity:sales.order_loyalty
    role: extension
    parent: entity:sales.order
    ownership: owned
    collection: loyalty
    cardinality: one
    versioning: inherit
    join:
      member_fields: [entity:sales.order_loyalty#order_id]
      parent_fields: [entity:sales.order#id]
---
apiVersion: dendro.semantic/v1
kind: View
id: sales.order.form
label: Sales Order Form
target: aggregate:sales.order
select:
  - "*"
  - field: "lines.*"
    as: line
  - field: "extension:acme.esg#eco_level"
    as: eco_level
fields:
  - id: line_count
    type: integer
    nullable: false
    writable: false
    derived:
      op: count
      input: { op: collection, ref: lines }
persistence: inline
extensible:
  fields: false
---
apiVersion: dendro.semantic/v1
kind: Policy
id: finance.read_credit_limit
resource: entity:sales.order
fields: [entity:sales.order#credit_limit]
actions: [read]
effect: allow
roles: [finance.reader]
"#,
    );
    write(
        &dir,
        "extension.yaml",
        r#"
apiVersion: dendro.semantic/v1
kind: Extension
id: acme.esg
version: "1.0.0"
namespace: acme
owner: ACME Industry Team
target: entity:sales.order
fields:
  - id: eco_level
    name: eco_level
    type: string(1)
    nullable: true
    writable: false
    indexHints:
      - id: ix_sales_order_eco_level
        fields: [entity:sales.order#eco_level]
        unique: false
"#,
    );
    write(
        &dir,
        "bindings.yaml",
        r#"
apiVersion: dendro.semantic/v1
kind: Binding
id: prod.pg.sales_order
target: entity:sales.order
scope:
  dialect: pg
relation: orders
fields:
  id: id
  order_no: order_number
  subtotal: subtotal
  tax: tax
  credit_limit: credit_limit
  eco_level: extmap
---
apiVersion: dendro.semantic/v1
kind: Binding
id: prod.pg.sales_order_line
target: entity:sales.order_line
scope:
  dialect: pg
relation: order_lines
fields:
  id: id
  order_id: order_id
  line_no: line_no
  qty: qty
---
apiVersion: dendro.semantic/v1
kind: Binding
id: prod.pg.sales_order_loyalty
target: entity:sales.order_loyalty
scope:
  dialect: pg
relation: order_loyalty
fields:
  id: id
  order_id: order_id
  tier: tier
"#,
    );
    write(
        &dir,
        "type.yaml",
        r#"
apiVersion: dendro.semantic/v1
kind: Type
id: common.Money
form: struct
fields:
  - { id: amount, type: "decimal(18,2)", nullable: false }
  - { id: currency, type: string(3), nullable: false }
"#,
    );
    dir
}

fn assert_clean(dir: &Path) {
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn compiles_directory_and_resolves_semantic_entity_binding() {
    let dir = fixture();
    let snapshot = compile_directory(&dir, "default").expect("compile fixture");
    assert_eq!(snapshot.api_version, "dendro.semantic/v1");
    assert_eq!(snapshot.scope, "default");
    assert!(snapshot.snapshot_id.starts_with("snap_"));
    assert_eq!(snapshot.content_hash.len(), 64);
    assert_eq!(snapshot.entities.len(), 3);
    assert_eq!(snapshot.aggregates.len(), 1);
    assert_eq!(snapshot.views.len(), 1);
    assert_eq!(snapshot.extensions.len(), 1);
    assert_eq!(snapshot.bindings.len(), 3);
    assert_eq!(snapshot.policies.len(), 1);
    assert_eq!(snapshot.types.len(), 1);
    assert_eq!(snapshot.aggregates["sales.order"].root, "entity:sales.order");
    assert_eq!(
        snapshot.entities["sales.order_line"].versioning,
        RecordVersioning::Inherit
    );

    let resolved = snapshot
        .resolve_relation("sales_order", Dialect::Pg)
        .expect("resolve")
        .expect("entity resolved");
    assert_eq!(resolved.object_kind, SemanticObjectKind::Entity);
    assert_eq!(resolved.object_id, "entity:sales.order");
    assert_eq!(resolved.physical_relation.name, "orders");
    assert_eq!(resolved.binding_id.as_deref(), Some("prod.pg.sales_order"));
    assert_eq!(resolved.versioning, RecordVersioning::Latest);

    let order_no = resolved.column("order_no").expect("base field");
    assert_eq!(order_no.kind, ResolvedColumnKind::Base);
    assert_eq!(order_no.physical_column.as_deref(), Some("order_number"));

    let eco = resolved.column("eco_level").expect("extension field");
    assert_eq!(eco.kind, ResolvedColumnKind::Extension);
    assert_eq!(eco.extension_id.as_deref(), Some("acme.esg"));
    assert_eq!(eco.physical_column.as_deref(), Some("extmap"));

    let derived = resolved.column("total_with_tax").expect("derived field");
    assert_eq!(derived.kind, ResolvedColumnKind::Derived);
    assert_eq!(derived.physical_column, None);

    let view_resolved = snapshot
        .resolve_relation("sales_order_form", Dialect::Pg)
        .expect("resolve view")
        .expect("view resolves");
    assert_eq!(view_resolved.object_kind, SemanticObjectKind::View);
    assert!(view_resolved.column("line_count").expect("view count").expr.is_some());
    assert_eq!(view_resolved.collections.len(), 1);
    let collection = &view_resolved.collections[0];
    assert_eq!(collection.name, "lines");
    assert_eq!(collection.member_entity, "entity:sales.order_line");
    assert_eq!(collection.binding_id.as_deref(), Some("prod.pg.sales_order_line"));
    assert_eq!(collection.physical_relation.name, "order_lines");
    assert_eq!(collection.member_columns, vec!["order_id".to_string()]);
    assert_eq!(
        collection.parent_fields,
        vec!["entity:sales.order#id".to_string()]
    );

    let provider = InMemorySemanticProvider::new(snapshot.clone());
    let via_provider = provider
        .resolve_relation("sales_order", Dialect::Pg)
        .unwrap()
        .unwrap();
    assert_eq!(via_provider.snapshot_id, snapshot.snapshot_id);
    assert_eq!(provider.epoch(), 1);
    assert_clean(&dir);
}

#[test]
fn rejects_raw_sql_expressions_and_extension_conflicts() {
    // Raw SQL string in an expression slot must fail closed.
    let dir = temp_dir("raw_sql");
    write(
        &dir,
        "entity.yaml",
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
---
apiVersion: dendro.semantic/v1
kind: Binding
id: b
target: entity:t
relation: t_phys
fields:
  id: id
"#,
    );
    let err = compile_directory(&dir, "default").expect_err("raw SQL must fail");
    assert_eq!(err.code, "semantic_expr");
    assert_clean(&dir);

    // Extension on a non-extensible entity must fail.
    let dir = temp_dir("not_extensible");
    write(
        &dir,
        "entity.yaml",
        r#"
apiVersion: dendro.semantic/v1
kind: Entity
id: t
versioning: latest
keys: [{ fields: [id], primary: true }]
fields:
  - { id: id, type: integer, writable: false }
---
apiVersion: dendro.semantic/v1
kind: Binding
id: b
target: entity:t
relation: t_phys
fields: { id: id }
---
apiVersion: dendro.semantic/v1
kind: Extension
id: ext.one
version: "1"
target: entity:t
fields:
  - { id: extra, type: string, writable: false }
"#,
    );
    let err = compile_directory(&dir, "default").expect_err("closed target must fail");
    assert_eq!(err.code, "semantic_extension");
    assert_clean(&dir);

    // Duplicate exposed field name after extension must fail.
    let dir = temp_dir("conflict");
    write(
        &dir,
        "entity.yaml",
        r#"
apiVersion: dendro.semantic/v1
kind: Entity
id: t
versioning: latest
extensible: { fields: true }
keys: [{ fields: [id], primary: true }]
fields:
  - { id: id, type: integer, writable: false }
---
apiVersion: dendro.semantic/v1
kind: Binding
id: b
target: entity:t
relation: t_phys
fields: { id: id }
---
apiVersion: dendro.semantic/v1
kind: Extension
id: ext.one
version: "1"
target: entity:t
fields:
  - { id: id, type: integer, writable: false }
"#,
    );
    let err = compile_directory(&dir, "default").expect_err("conflict must fail");
    assert_eq!(err.code, "semantic_extension");
    assert_clean(&dir);
}

#[test]
fn rejects_inherit_outside_owned_member_and_root_inherit() {
    let dir = temp_dir("inherit");
    write(
        &dir,
        "entity.yaml",
        r#"
apiVersion: dendro.semantic/v1
kind: Entity
id: orphan
versioning: inherit
keys: [{ fields: [id], primary: true }]
fields:
  - { id: id, type: integer, writable: false }
---
apiVersion: dendro.semantic/v1
kind: Binding
id: b
target: entity:orphan
relation: orphan_phys
fields: { id: id }
"#,
    );
    let err = compile_directory(&dir, "default").expect_err("orphan inherit must fail");
    assert_eq!(err.code, "semantic_versioning");
    assert_clean(&dir);
}

#[test]
fn build_publish_plan_writes_versioned_meta_rows_and_active_pointer() {
    let dir = fixture();
    let (snapshot, plan) = plan_directory_sync(
        &dir,
        "default",
        Dialect::Pg,
        true,
        7,
        "2026-12-18T00:00:00Z",
    )
    .expect("plan");
    assert_eq!(plan.snapshot_id, snapshot.snapshot_id);
    assert_eq!(plan.content_hash, snapshot.content_hash);
    assert!(!plan.statements.is_empty());
    assert!(plan.statements[0].sql.contains("INSERT INTO dendro_semantic_snapshot"));
    assert!(
        plan.statements
            .iter()
            .any(|stmt| stmt.sql.contains("INSERT INTO dendro_semantic_entity"))
    );
    assert!(plan.statements.iter().any(|stmt| {
        stmt.sql.contains("INSERT INTO dendro_semantic_field")
            && stmt.params.iter().any(|param| matches!(param, SqlParam::Text(v) if v == "extension"))
    }));
    assert!(plan
        .statements
        .iter()
        .any(|stmt| stmt.sql.contains("INSERT INTO dendro_semantic_aggregate_member")));
    assert!(plan
        .statements
        .iter()
        .any(|stmt| stmt.sql.contains("INSERT INTO dendro_semantic_policy_field")));
    let last = plan.statements.last().unwrap();
    assert!(last.sql.contains("ON CONFLICT (scope) DO UPDATE"));
    assert!(last.sql.contains("$1"));
    assert_eq!(
        last.params,
        vec![
            SqlParam::Text("default".into()),
            SqlParam::Text(snapshot.snapshot_id.clone()),
            SqlParam::Int(7),
            SqlParam::Text("2026-12-18T00:00:00Z".into()),
        ]
    );

    let mysql_activation =
        activation_statement(Dialect::Mysql, "default", "snap_x", 3, "2026-12-18T00:00:00Z");
    assert!(mysql_activation.sql.contains("ON DUPLICATE KEY UPDATE"));
    assert!(mysql_activation.sql.contains('?'));
    let ddl = ensure_schema_statements();
    assert!(ddl.len() >= 10);
    assert!(ddl
        .iter()
        .all(|statement| statement.sql.starts_with("CREATE TABLE IF NOT EXISTS")));
    assert_clean(&dir);
}

#[derive(Default)]
struct MockMetaDb {
    snapshots: std::collections::BTreeMap<String, (String, String, String)>, // id -> (scope, hash, document)
    active: std::collections::BTreeMap<String, (String, i64)>,
    executed: usize,
}

impl SemanticSqlExecutor for MockMetaDb {
    fn execute(&mut self, sql: &str, params: &[SqlParam]) -> dendro_semantic::SemanticResult<u64> {
        self.executed += 1;
        if sql.starts_with("CREATE TABLE") {
            return Ok(0);
        }
        if sql.contains("INSERT INTO dendro_semantic_snapshot") {
            let text = |index: usize| match &params[index] {
                SqlParam::Text(value) => value.clone(),
                _ => String::new(),
            };
            self.snapshots
                .insert(text(0), (text(1), text(2), text(5)));
            return Ok(1);
        }
        if sql.contains("INSERT INTO dendro_semantic_active") {
            let scope = match &params[0] {
                SqlParam::Text(v) => v.clone(),
                _ => String::new(),
            };
            let snapshot = match &params[1] {
                SqlParam::Text(v) => v.clone(),
                _ => String::new(),
            };
            let epoch = match &params[2] {
                SqlParam::Int(v) => *v,
                _ => 0,
            };
            self.active.insert(scope, (snapshot, epoch));
            return Ok(1);
        }
        Ok(1)
    }

    fn query(&mut self, sql: &str, params: &[SqlParam]) -> dendro_semantic::SemanticResult<SqlRows> {
        let text = |index: usize| match params.get(index) {
            Some(SqlParam::Text(value)) => value.as_str(),
            _ => "",
        };
        if sql.contains("SELECT content_hash FROM dendro_semantic_snapshot WHERE snapshot_id") {
            let id = text(0);
            let rows = self
                .snapshots
                .get(id)
                .map(|(_, hash, _)| vec![vec![Some(hash.clone())]])
                .unwrap_or_default();
            return Ok(SqlRows {
                columns: vec!["content_hash".into()],
                rows,
            });
        }
        if sql.contains("SELECT snapshot_id, epoch FROM dendro_semantic_active WHERE scope") {
            let scope = text(0);
            let rows = self
                .active
                .get(scope)
                .map(|(id, epoch)| vec![vec![Some(id.clone()), Some(epoch.to_string())]])
                .unwrap_or_default();
            return Ok(SqlRows {
                columns: vec!["snapshot_id".into(), "epoch".into()],
                rows,
            });
        }
        if sql.contains("JOIN dendro_semantic_active") && sql.contains("WHERE a.scope") {
            let scope = text(0);
            let rows = self
                .active
                .get(scope)
                .and_then(|(id, _)| self.snapshots.get(id))
                .and_then(|(scope, hash, doc)| self.active.get(scope).map(|(id, _)| (id, hash, doc)))
                .map(|(id, hash, doc)| {
                    vec![vec![
                        Some(id.clone()),
                        Some(hash.clone()),
                        Some(doc.clone()),
                    ]]
                })
                .unwrap_or_default();
            return Ok(SqlRows {
                columns: vec!["snapshot_id".into(), "content_hash".into(), "document".into()],
                rows,
            });
        }
        Ok(SqlRows::default())
    }
}

#[test]
fn syncs_directory_into_database_and_loads_active_snapshot() {
    let dir = fixture();
    let mut db = MockMetaDb::default();
    let store = SqlMetaStore::new(Dialect::Pg);
    let (snapshot, inserted) = store
        .sync_directory(
            &mut db,
            &dir,
            "default",
            true,
            "2026-12-18T00:00:00Z",
        )
        .expect("sync directory");
    assert!(inserted);
    assert!(db.executed > 10);
    let active = store
        .load_active_snapshot(&mut db, "default")
        .expect("load active")
        .expect("active snapshot exists");
    assert_eq!(active.snapshot_id, snapshot.snapshot_id);
    assert_eq!(active.content_hash, snapshot.content_hash);
    assert_eq!(active.entities.len(), 3);

    // Re-sync of the same content-addressed snapshot is idempotent.
    let (_, inserted_again) = store
        .sync_directory(&mut db, &dir, "default", true, "2026-12-18T00:00:01Z")
        .expect("resync");
    assert!(!inserted_again);
    let active_record = store
        .active_record(&mut db, "default")
        .expect("active record")
        .expect("active exists");
    assert_eq!(active_record.snapshot_id, snapshot.snapshot_id);
    assert_eq!(active_record.epoch, 1);
    assert_clean(&dir);
}

#[test]
fn empty_plan_is_typed_and_snapshot_compiles_deterministically() {
    let dir = fixture();
    let first = compile_directory(&dir, "default").unwrap();
    let second = compile_directory(&dir, "default").unwrap();
    assert_eq!(first.snapshot_id, second.snapshot_id);
    assert_eq!(first.content_hash, second.content_hash);
    let plan: MetaPublishPlan =
        build_publish_plan(&first, Dialect::Sqlite, false, 0, "never").unwrap();
    assert!(!plan.statements.iter().any(|statement| statement
        .sql
        .contains("INSERT INTO dendro_semantic_active")));
    assert_clean(&dir);
}

#[test]
fn extension_adds_aggregate_member_and_view_field() {
    let dir = temp_dir("extensions");
    write(
        &dir,
        "model.yaml",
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
kind: Entity
id: acme.esg.order_esg
versioning: inherit
keys: [{ fields: [id], primary: true }]
fields:
  - { id: id, type: uuid, nullable: false, writable: false }
  - { id: order_id, type: uuid, nullable: false, writable: false }
---
apiVersion: dendro.semantic/v1
kind: Aggregate
id: sales.order
root: entity:sales.order
extensible: { members: true }
---
apiVersion: dendro.semantic/v1
kind: View
id: sales.order.form
target: entity:sales.order
select: ["*"]
extensible: { fields: true }
---
apiVersion: dendro.semantic/v1
kind: Binding
id: pg.sales_order
target: entity:sales.order
scope: { dialect: pg }
relation: orders
fields: { id: id, order_no: order_number }
---
apiVersion: dendro.semantic/v1
kind: Binding
id: pg.order_esg
target: entity:acme.esg.order_esg
scope: { dialect: pg }
relation: order_esg
fields: { id: id, order_id: order_id }
---
apiVersion: dendro.semantic/v1
kind: Extension
id: acme.esg.agg
version: "1.0"
target: aggregate:sales.order
members:
  - entity: entity:acme.esg.order_esg
    role: extension
    parent: entity:sales.order
    ownership: owned
    collection: esg
    cardinality: one
    versioning: inherit
    join:
      member_fields: [entity:acme.esg.order_esg#order_id]
      parent_fields: [entity:sales.order#id]
---
apiVersion: dendro.semantic/v1
kind: Extension
id: acme.esg.view
version: "1.0"
target: view:sales.order.form
fields:
  - id: normalized_order_no
    type: string(32)
    nullable: false
    writable: false
    derived: { op: upper, args: [{ op: field, ref: "entity:sales.order#order_no" }] }
expose:
  - field: entity:sales.order#order_no
    alias: order_code
"#,
    );
    let snapshot = compile_directory(&dir, "default").expect("extensions compile");
    let plan = build_publish_plan(&snapshot, Dialect::Pg, false, 0, "never").expect("plan");
    assert!(plan.statements.iter().any(|statement| {
        statement.sql.contains("INSERT INTO dendro_semantic_aggregate_member")
            && statement
                .params
                .iter()
                .any(|param| matches!(param, SqlParam::Text(value) if value == "acme.esg.agg"))
    }));
    assert_eq!(snapshot.extensions["acme.esg.agg"].members.len(), 1);
    assert_eq!(snapshot.extensions["acme.esg.view"].fields.len(), 1);
    assert_eq!(snapshot.extensions["acme.esg.view"].expose.len(), 1);
    assert_clean(&dir);
}

#[test]
fn writable_field_requires_binding_write_plan() {
    let dir = temp_dir("write_plan");
    write(
        &dir,
        "model.yaml",
        r#"
apiVersion: dendro.semantic/v1
kind: Entity
id: t
versioning: latest
keys: [{ fields: [id], primary: true }]
fields:
  - { id: id, type: integer, nullable: false, writable: false }
  - { id: value, type: string, nullable: true, writable: true }
---
apiVersion: dendro.semantic/v1
kind: Binding
id: b
target: entity:t
relation: t_phys
fields: { id: id, value: value }
"#,
    );
    let err = compile_directory(&dir, "default").expect_err("missing write plan must fail");
    assert_eq!(err.code, "semantic_binding");
    assert_clean(&dir);
}

fn write_single_entity_model(dir: &Path, body: &str) {
    write(
        dir,
        "model.yaml",
        &format!(
            r#"
apiVersion: dendro.semantic/v1
kind: Entity
id: t
versioning: latest
keys: [{{ fields: [id], primary: true }}]
fields:
{body}
---
apiVersion: dendro.semantic/v1
kind: Binding
id: b
target: entity:t
relation: t_phys
fields: {{ id: id }}
"#
        ),
    );
}

#[test]
fn validates_expression_schema_references_types_and_cycles() {
    // Unknown op.
    let dir = temp_dir("expr_unknown");
    write_single_entity_model(
        &dir,
        r#"  - { id: id, type: integer, nullable: false, writable: false }
  - id: x
    type: integer
    writable: false
    derived: { op: mystery, args: [] }"#,
    );
    let err = compile_directory(&dir, "default").expect_err("unknown op must fail");
    assert_eq!(err.code, "semantic_expr");
    assert!(err.message.contains("unsupported semantic expression op"), "{err}");
    assert_clean(&dir);

    // Bad arity.
    let dir = temp_dir("expr_arity");
    write_single_entity_model(
        &dir,
        r#"  - { id: id, type: integer, nullable: false, writable: false }
  - id: x
    type: integer
    writable: false
    derived:
      op: add
      args: [{ op: field, ref: "entity:t#id" }]"#,
    );
    let err = compile_directory(&dir, "default").expect_err("arity must fail");
    assert_eq!(err.code, "semantic_expr");
    assert!(err.message.contains("expects 2"), "{err}");
    assert_clean(&dir);

    // Unknown field reference.
    let dir = temp_dir("expr_ref");
    write_single_entity_model(
        &dir,
        r#"  - { id: id, type: integer, nullable: false, writable: false }
  - id: x
    type: integer
    writable: false
    derived:
      op: add
      args:
        - { op: field, ref: "entity:t#missing" }
        - { op: literal, value: 1 }"#,
    );
    let err = compile_directory(&dir, "default").expect_err("unknown ref must fail");
    assert_eq!(err.code, "semantic_expr");
    assert!(err.message.contains("does not resolve"), "{err}");
    assert_clean(&dir);

    // Coarse type mismatch: logical op over a numeric field.
    let dir = temp_dir("expr_type");
    write_single_entity_model(
        &dir,
        r#"  - { id: id, type: integer, nullable: false, writable: false }
  - id: x
    type: boolean
    writable: false
    derived:
      op: and
      args:
        - { op: field, ref: "entity:t#id" }
        - { op: literal, value: true }"#,
    );
    let err = compile_directory(&dir, "default").expect_err("type mismatch must fail");
    assert_eq!(err.code, "semantic_expr");
    assert!(err.message.contains("expects boolean"), "{err}");
    assert_clean(&dir);

    // Cyclic derived expressions.
    let dir = temp_dir("expr_cycle");
    write_single_entity_model(
        &dir,
        r#"  - { id: id, type: integer, nullable: false, writable: false }
  - id: a
    type: integer
    writable: false
    derived: { op: field, ref: "entity:t#b" }
  - id: b
    type: integer
    writable: false
    derived: { op: field, ref: "entity:t#a" }"#,
    );
    let err = compile_directory(&dir, "default").expect_err("derived cycle must fail");
    assert_eq!(err.code, "semantic_expr");
    assert!(err.message.contains("cyclic"), "{err}");
    assert_clean(&dir);

    // Cyclic Binding expr mappings.
    let dir = temp_dir("binding_cycle");
    write(
        &dir,
        "model.yaml",
        r#"
apiVersion: dendro.semantic/v1
kind: Entity
id: t
versioning: latest
keys: [{ fields: [id], primary: true }]
fields:
  - { id: id, type: integer, nullable: false, writable: false }
  - { id: a, type: integer, nullable: false, writable: false }
  - { id: b, type: integer, nullable: false, writable: false }
---
apiVersion: dendro.semantic/v1
kind: Binding
id: b
target: entity:t
relation: t_phys
fields:
  id: id
  a:
    expr: { op: field, ref: "entity:t#b" }
  b:
    expr: { op: field, ref: "entity:t#a" }
"#,
    );
    let err = compile_directory(&dir, "default").expect_err("binding cycle must fail");
    assert_eq!(err.code, "semantic_expr");
    assert!(err.message.contains("cyclic"), "{err}");
    assert_clean(&dir);

    // Collection expressions are only allowed on aggregate-targeted views.
    let dir = temp_dir("expr_collection");
    write_single_entity_model(
        &dir,
        r#"  - { id: id, type: integer, nullable: false, writable: false }
  - id: count_lines
    type: integer
    writable: false
    derived:
      op: count
      input: { op: collection, ref: lines }"#,
    );
    let err = compile_directory(&dir, "default").expect_err("collection outside view must fail");
    assert_eq!(err.code, "semantic_expr");
    assert!(err.message.contains("collection"), "{err}");
    assert_clean(&dir);

    // Valid derived boolean + Binding expr compile and resolve metadata.
    let dir = temp_dir("expr_valid");
    write(
        &dir,
        "model.yaml",
        r#"
apiVersion: dendro.semantic/v1
kind: Entity
id: t
versioning: latest
keys: [{ fields: [id], primary: true }]
fields:
  - { id: id, type: integer, nullable: false, writable: false }
  - { id: amount, type: integer, nullable: false, writable: false }
  - { id: doubled, type: integer, nullable: false, writable: false }
  - id: big
    type: boolean
    writable: false
    derived:
      op: gt
      args:
        - { op: field, ref: "entity:t#amount" }
        - { op: literal, value: 10 }
---
apiVersion: dendro.semantic/v1
kind: Binding
id: b
target: entity:t
relation: t_phys
fields:
  id: id
  amount: amount
  doubled:
    expr:
      op: add
      args:
        - { op: field, ref: "entity:t#amount" }
        - { op: field, ref: "entity:t#amount" }
"#,
    );
    let snapshot = compile_directory(&dir, "default").expect("valid expr model compiles");
    let resolved = snapshot
        .resolve_relation("t", Dialect::Pg)
        .expect("resolve")
        .expect("entity resolves");
    assert!(resolved.column("doubled").expect("doubled").expr.is_some());
    assert_eq!(resolved.column("doubled").expect("doubled").type_name, "integer");
    assert!(resolved.column("big").expect("big").expr.is_some());
    assert_eq!(resolved.column("big").expect("big").type_name, "boolean");
    assert_clean(&dir);
}

fn write_extension_policy_model(dir: &Path, field_policies: bool, policy: &str) {
    write(
        dir,
        "model.yaml",
        &format!(
            r#"
apiVersion: dendro.semantic/v1
kind: Entity
id: t
versioning: latest
keys: [{{ fields: [id], primary: true }}]
extensible:
  fields: true
  fieldPolicies: {field_policies}
fields:
  - {{ id: id, type: integer, nullable: false, writable: false }}
---
apiVersion: dendro.semantic/v1
kind: Extension
id: acme.x
target: entity:t
fields:
  - {{ id: eco, type: string(1), nullable: true, writable: false }}
{policy}
---
apiVersion: dendro.semantic/v1
kind: Binding
id: b
target: entity:t
relation: t_phys
fields: {{ id: id, eco: extmap }}
"#
        ),
    );
}

#[test]
fn extension_field_policies_require_capability_and_restrict_scope() {
    let policy = r#"policies:
  - id: acme.x.eco_deny_read
    fields: [extension:acme.x#eco]
    actions: [read]
    effect: deny
    roles: [analyst]
    condition:
      op: gt
      args:
        - { op: field, ref: "entity:t#id" }
        - { op: literal, value: 0 }"#;

    // Capability disabled: extension may not declare policies.
    let dir = temp_dir("ext_policy_cap");
    write_extension_policy_model(&dir, false, policy);
    let err = compile_directory(&dir, "default").expect_err("fieldPolicies required");
    assert_eq!(err.code, "semantic_extension");
    assert!(err.message.contains("does not allow extension field policies"), "{err}");
    assert_clean(&dir);

    // Extensions cannot relax policies: allow effect rejected.
    let dir = temp_dir("ext_policy_allow");
    write_extension_policy_model(
        &dir,
        true,
        r#"policies:
  - id: acme.x.eco_allow
    fields: [eco]
    actions: [read]
    effect: allow"#,
    );
    let err = compile_directory(&dir, "default").expect_err("allow effect rejected");
    assert_eq!(err.code, "semantic_extension");
    assert!(err.message.contains("must use effect deny"), "{err}");
    assert_clean(&dir);

    // Extension policies may only reference the extension's own fields.
    let dir = temp_dir("ext_policy_base_field");
    write_extension_policy_model(
        &dir,
        true,
        r#"policies:
  - id: acme.x.base_deny
    fields: [entity:t#id]
    actions: [read]
    effect: deny"#,
    );
    let err = compile_directory(&dir, "default").expect_err("base field rejected");
    assert_eq!(err.code, "semantic_extension");
    assert!(err.message.contains("may only reference its own fields"), "{err}");
    assert_clean(&dir);

    // Valid extension policy compiles with origin and canonical field refs.
    let dir = temp_dir("ext_policy_valid");
    write_extension_policy_model(&dir, true, policy);
    let snapshot = compile_directory(&dir, "default").expect("extension policy compiles");
    let stored = snapshot
        .policies
        .get("acme.x.eco_deny_read")
        .expect("policy exists");
    assert_eq!(stored.extension_id.as_deref(), Some("acme.x"));
    assert_eq!(stored.resource, "entity:t");
    assert_eq!(stored.fields, vec!["extension:acme.x#eco".to_string()]);
    assert!(matches!(stored.effect, dendro_aef::semantic::PolicyEffect::Deny));
    assert_clean(&dir);
}

fn write_compat_model(dir: &Path, versioning: &str, fields: &str, binding_fields: &str) {
    write(
        dir,
        "model.yaml",
        &format!(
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
{binding_fields}
"#
        ),
    );
}

const COMPAT_BASE_FIELDS: &str = r#"  - { id: id, type: integer, nullable: false, writable: false }
  - { id: name, type: string(32), nullable: true, writable: false }"#;
const COMPAT_BASE_BINDING: &str = r#"  id: id
  name: name"#;

#[test]
fn compatibility_report_classifies_additive_and_breaking_changes() {
    let old_dir = temp_dir("compat_old");
    write_compat_model(&old_dir, "latest", COMPAT_BASE_FIELDS, COMPAT_BASE_BINDING);
    let old = compile_directory(&old_dir, "default").expect("old snapshot");

    let ok_dir = temp_dir("compat_ok");
    write_compat_model(
        &ok_dir,
        "latest",
        &format!(
            "{COMPAT_BASE_FIELDS}\n  - {{ id: extra, type: string(8), nullable: true, writable: false }}"
        ),
        &format!("{COMPAT_BASE_BINDING}\n  extra: extra"),
    );
    let ok = compile_directory(&ok_dir, "default").expect("compatible snapshot");
    let report = check_snapshot_compatibility(&old, &ok);
    assert!(report.compatible(), "additive nullable field is compatible");
    assert!(report.breaking_changes().is_empty());
    assert!(report
        .changes
        .iter()
        .any(|change| change.code == "field_added"
            && change.severity == ChangeSeverity::Compatible));
    assert_eq!(report.previous_snapshot_id, old.snapshot_id);
    assert_eq!(report.next_snapshot_id, ok.snapshot_id);

    let breaking_dir = temp_dir("compat_breaking");
    write_compat_model(
        &breaking_dir,
        "latest",
        r#"  - { id: id, type: integer, nullable: false, writable: false }
  - { id: name, type: integer, nullable: true, writable: false }
  - { id: required, type: integer, nullable: false, writable: false }"#,
        r#"  id: id
  name: name
  required: required"#,
    );
    let breaking = compile_directory(&breaking_dir, "default").expect("breaking snapshot");
    let report = check_snapshot_compatibility(&old, &breaking);
    assert!(!report.compatible());
    let codes: Vec<&str> = report
        .changes
        .iter()
        .map(|change| change.code.as_str())
        .collect();
    assert!(codes.contains(&"field_type_changed"), "codes: {codes:?}");
    assert!(codes.contains(&"required_field_added"), "codes: {codes:?}");
    assert!(report.summary().contains("breaking change"));
    let plan = build_migration_plan(&old, &breaking);
    assert!(!plan.compatible);
    assert!(plan.requires_migration());
    assert!(plan.requires_upcast());
    assert!(plan
        .steps
        .iter()
        .any(|step| step.kind == "upcast_field"
            && step.code == "field_type_changed"
            && step.requires_upcast));
    assert!(plan
        .steps
        .iter()
        .any(|step| step.kind == "backfill_field"
            && step.code == "required_field_added"));
    let compatible_plan = build_migration_plan(&old, &ok);
    assert!(compatible_plan.compatible);
    assert!(!compatible_plan.requires_migration());
    assert!(!compatible_plan.requires_upcast());
    assert!(compatible_plan.steps.is_empty());

    let pinned_dir = temp_dir("compat_pinned");
    write_compat_model(&pinned_dir, "pinned", COMPAT_BASE_FIELDS, COMPAT_BASE_BINDING);
    let pinned = compile_directory(&pinned_dir, "default").expect("pinned snapshot");
    let report = check_snapshot_compatibility(&old, &pinned);
    assert!(!report.compatible());
    assert!(report
        .changes
        .iter()
        .any(|change| change.code == "entity_versioning_changed"));

    assert_clean(&old_dir);
    assert_clean(&ok_dir);
    assert_clean(&breaking_dir);
    assert_clean(&pinned_dir);
}

#[test]
fn sync_activation_rejects_breaking_changes_until_migration() {
    let old_dir = temp_dir("sync_compat_old");
    write_compat_model(&old_dir, "latest", COMPAT_BASE_FIELDS, COMPAT_BASE_BINDING);
    let mut db = MockMetaDb::default();
    let store = SqlMetaStore::new(Dialect::Pg);
    let (old_snapshot, _) = store
        .sync_directory(&mut db, &old_dir, "default", true, "t0")
        .expect("initial sync");

    let breaking_dir = temp_dir("sync_compat_breaking");
    write_compat_model(
        &breaking_dir,
        "pinned",
        COMPAT_BASE_FIELDS,
        COMPAT_BASE_BINDING,
    );
    let err = store
        .sync_directory(&mut db, &breaking_dir, "default", true, "t1")
        .expect_err("breaking activation must fail");
    assert_eq!(err.code, "semantic_compat");
    assert!(err.message.contains("breaking semantic changes"), "{err}");
    let active = store
        .load_active_snapshot(&mut db, "default")
        .expect("load active")
        .expect("active exists");
    assert_eq!(active.snapshot_id, old_snapshot.snapshot_id);

    // Compile the candidate in an isolated scope, run the explicit
    // migration/upcast action and authorize activation only with the resulting
    // execution receipt.
    let migrated_old = compile_directory(&old_dir, "migrated").expect("compile migrated old");
    store
        .sync_snapshot(&mut db, &migrated_old, true, "tm0")
        .expect("activate migrated old");
    let breaking_snapshot =
        compile_directory(&breaking_dir, "migrated").expect("compile migrated breaking");
    let migration_actions = vec![MigrationAction {
        kind: MigrationActionKind::EstablishVersionBaseline,
        object: "entity:t".to_string(),
        code: "entity_versioning_changed".to_string(),
        target_field: None,
        expression: None,
        snapshot_id: None,
        note: None,
    }];
    let mut fields = std::collections::BTreeMap::new();
    fields.insert("id".to_string(), serde_json::json!(1));
    fields.insert("name".to_string(), serde_json::json!("row"));
    let records = vec![MigrationRecord {
        entity: "entity:t".to_string(),
        record_key: "r1".to_string(),
        snapshot_id: None,
        fields,
    }];
    let outcome = execute_migration(
        &migrated_old,
        &breaking_snapshot,
        &migration_actions,
        &records,
    )
    .expect("execute migration");
    let mut bad_receipt = outcome.receipt.clone();
    bad_receipt.previous_snapshot_id = "snap_wrong".to_string();
    let err = store
        .sync_snapshot_with_migration(
            &mut db,
            &breaking_snapshot,
            &bad_receipt,
            true,
            "tm-invalid",
        )
        .expect_err("invalid receipt must fail closed");
    assert_eq!(err.code, "semantic_migration");
    store
        .sync_snapshot_with_migration(
            &mut db,
            &breaking_snapshot,
            &outcome.receipt,
            true,
            "tm-migrated",
        )
        .expect("migrated activation");
    let active = store
        .load_active_snapshot(&mut db, "migrated")
        .expect("load migrated active")
        .expect("migrated active exists");
    assert_eq!(active.snapshot_id, breaking_snapshot.snapshot_id);

    let ok_dir = temp_dir("sync_compat_ok");
    write_compat_model(
        &ok_dir,
        "latest",
        &format!(
            "{COMPAT_BASE_FIELDS}\n  - {{ id: extra, type: string(8), nullable: true, writable: false }}"
        ),
        &format!("{COMPAT_BASE_BINDING}\n  extra: extra"),
    );
    let (new_snapshot, inserted) = store
        .sync_directory(&mut db, &ok_dir, "default", true, "t2")
        .expect("compatible activation");
    assert!(inserted);
    let active = store
        .load_active_snapshot(&mut db, "default")
        .expect("load active")
        .expect("active exists");
    assert_eq!(active.snapshot_id, new_snapshot.snapshot_id);

    assert_clean(&old_dir);
    assert_clean(&breaking_dir);
    assert_clean(&ok_dir);
}

#[test]
fn binding_json_path_and_json_get_expressions_validate_and_resolve() {
    let dir = temp_dir("json_path");
    write(
        &dir,
        "model.yaml",
        r#"
apiVersion: dendro.semantic/v1
kind: Entity
id: json.item
versioning: latest
keys: [{ fields: [id], primary: true }]
fields:
  - { id: id, type: integer, nullable: false, writable: false }
  - { id: tier, type: string(16), nullable: true, writable: false }
  - { id: raw, type: string(64), nullable: true, writable: false }
  - id: nested_code
    type: string(16)
    nullable: true
    writable: false
    derived:
      op: json_get
      args:
        - { op: field, ref: "entity:json.item#raw" }
        - { op: literal, value: "meta.code" }
---
apiVersion: dendro.semantic/v1
kind: Binding
id: b
target: entity:json.item
relation: items
fields:
  id: id
  tier:
    column: payload
    jsonPath: account.tier
  raw: raw
"#,
    );
    let snapshot = compile_directory(&dir, "default").expect("json path model compiles");
    let resolved = snapshot
        .resolve_relation("json_item", Dialect::Pg)
        .expect("resolve")
        .expect("entity resolves");
    let tier = resolved.column("tier").expect("tier column");
    assert_eq!(tier.physical_column.as_deref(), Some("payload"));
    assert_eq!(tier.json_path.as_deref(), Some("account.tier"));
    let nested = resolved.column("nested_code").expect("derived json_get column");
    assert!(nested.expr.is_some());
    assert_clean(&dir);

    // jsonPath requires a physical column.
    let dir = temp_dir("json_path_no_column");
    write(
        &dir,
        "model.yaml",
        r#"
apiVersion: dendro.semantic/v1
kind: Entity
id: t
versioning: latest
keys: [{ fields: [id], primary: true }]
fields:
  - { id: id, type: integer, nullable: false, writable: false }
  - { id: tier, type: string(16), nullable: true, writable: false }
---
apiVersion: dendro.semantic/v1
kind: Binding
id: b
target: entity:t
relation: t_phys
fields:
  id: id
  tier: { jsonPath: account.tier }
"#,
    );
    let err = compile_directory(&dir, "default").expect_err("jsonPath without column must fail");
    assert_eq!(err.code, "semantic_binding");
    assert!(err.message.contains("requires a physical column"), "{err}");
    assert_clean(&dir);

    // Malformed JSON path in json_get is rejected.
    let dir = temp_dir("json_path_bad_expr");
    write_single_entity_model(
        &dir,
        r#"  - { id: id, type: integer, nullable: false, writable: false }
  - id: x
    type: string(16)
    writable: false
    derived:
      op: json_get
      args:
        - { op: field, ref: "entity:t#id" }
        - { op: literal, value: "bad..path" }"#,
    );
    let err = compile_directory(&dir, "default").expect_err("bad JSON path must fail");
    assert_eq!(err.code, "semantic_expr");
    assert!(err.message.contains("empty segment"), "{err}");
    assert_clean(&dir);
}

fn index_metadata_fixture() -> dendro_ir::meta::MetadataSnapshot {
    use dendro_ir::meta::{
        ColumnMetadata, IndexColumnMetadata, IndexMetadata, IndexMethod, MetadataSnapshot,
        Nullable, NullsOrder, ObjectName, RelationMeta, RelationMetadata, SortOrder, SqlType,
    };
    let relation = ObjectName::qualified("public", "t_phys");
    let column = |name: &str, ordinal: u32| ColumnMetadata {
        name: name.into(),
        ordinal,
        data_type: SqlType::Text {
            max: None,
            padded: false,
        },
        raw_type: "text".into(),
        nullable: Nullable::Yes,
        default: None,
        generated: false,
        generation_expression: None,
        identity: None,
        auto_increment: false,
        collation: None,
        charset: None,
        comment: None,
        hidden: false,
        primary_key: false,
        dialect: None,
        extra: std::collections::BTreeMap::new(),
    };
    let index = |name: &str, columns: Vec<&str>, unique: bool| IndexMetadata {
        name: name.into(),
        relation: relation.clone(),
        method: IndexMethod::BTree,
        unique,
        primary: false,
        columns: columns
            .into_iter()
            .enumerate()
            .map(|(ordinal, column)| IndexColumnMetadata {
                ordinal: ordinal as u32,
                column: Some(column.into()),
                expression: None,
                order: SortOrder::Asc,
                nulls: NullsOrder::Last,
                collation: None,
                opclass: None,
                prefix_length: None,
                included: false,
                extra: std::collections::BTreeMap::new(),
            })
            .collect(),
        include_columns: Vec::new(),
        predicate: None,
        tablespace: None,
        comment: None,
        valid: true,
        ready: true,
        origin: Some("pg_index".into()),
        definition: Some(format!("CREATE INDEX {name} ...")),
        dialect: None,
        options: std::collections::BTreeMap::new(),
    };
    let mut snapshot = MetadataSnapshot::new(Dialect::Pg);
    snapshot.relations.push(RelationMetadata {
        relation: RelationMeta {
            name: relation.clone(),
            ..Default::default()
        },
        columns: vec![column("id", 0), column("code_col", 1)],
        constraints: Vec::new(),
        indexes: vec![
            index("ix_code", vec!["code_col"], false),
            index("ix_code_id_u", vec!["code_col", "id"], true),
        ],
        triggers: Vec::new(),
        statistics: None,
        sources: vec!["introspect:pg".into()],
        options: std::collections::BTreeMap::new(),
    });
    snapshot
}

#[test]
fn index_hint_resolution_reports_physical_provenance_and_uniqueness() {
    let dir = temp_dir("index_provenance");
    write(
        &dir,
        "model.yaml",
        r#"
apiVersion: dendro.semantic/v1
kind: Entity
id: t
versioning: latest
keys: [{ fields: [id], primary: true }]
fields:
  - { id: id, type: integer, nullable: false, writable: false }
  - id: code
    type: string(16)
    nullable: false
    writable: false
    indexHints:
      - { id: ix_code, fields: [entity:t#code], unique: false }
      - { id: ix_code_u, fields: [code], unique: true }
---
apiVersion: dendro.semantic/v1
kind: Binding
id: b
target: entity:t
scope: { dialect: pg }
relation: public.t_phys
fields:
  id: id
  code: code_col
"#,
    );
    let snapshot = compile_directory(&dir, "default").expect("compile index fixture");
    let mut metadata = index_metadata_fixture();
    let hints = dendro_semantic::resolve_index_hints(&snapshot, Dialect::Pg, &metadata)
        .expect("resolve hints");
    assert_eq!(hints.len(), 2);
    assert_eq!(hints[0].hint_id, "ix_code");
    assert_eq!(hints[0].binding_id.as_deref(), Some("b"));
    assert_eq!(hints[0].physical_relation.as_deref(), Some("public.t_phys"));
    assert_eq!(hints[0].mapped_columns, vec!["code_col".to_string()]);
    assert_eq!(hints[0].matched_indexes.len(), 2);
    assert_eq!(hints[0].matched_indexes[0].origin.as_deref(), Some("pg_index"));
    assert_eq!(
        hints[0].matched_indexes[0].relation_sources,
        vec!["introspect:pg".to_string()]
    );
    assert!(!hints[0].physical_unique_enforced);
    assert!(hints[0].issues.is_empty());

    assert_eq!(hints[1].hint_id, "ix_code_u");
    assert!(hints[1].declared_unique);
    assert!(!hints[1].physical_unique_enforced);
    assert!(hints[1]
        .issues
        .iter()
        .any(|issue| issue.contains("not backed by")));

    // Add a single-column physical unique index: uniqueness becomes enforced.
    use dendro_ir::meta::{IndexColumnMetadata, IndexMetadata, IndexMethod, NullsOrder, SortOrder};
    let relation_name = metadata.relations[0].relation.name.clone();
    metadata.relations[0].indexes.push(IndexMetadata {
        name: "ix_code_unique".into(),
        relation: relation_name,
        method: IndexMethod::BTree,
        unique: true,
        primary: false,
        columns: vec![IndexColumnMetadata {
            ordinal: 0,
            column: Some("code_col".into()),
            expression: None,
            order: SortOrder::Asc,
            nulls: NullsOrder::Last,
            collation: None,
            opclass: None,
            prefix_length: None,
            included: false,
            extra: std::collections::BTreeMap::new(),
        }],
        include_columns: Vec::new(),
        predicate: None,
        tablespace: None,
        comment: None,
        valid: true,
        ready: true,
        origin: Some("pg_index".into()),
        definition: Some("CREATE UNIQUE INDEX ix_code_unique ...".into()),
        dialect: None,
        options: std::collections::BTreeMap::new(),
    });
    let hints = dendro_semantic::resolve_index_hints(&snapshot, Dialect::Pg, &metadata)
        .expect("resolve hints after unique index");
    assert!(hints[1].physical_unique_enforced);
    assert!(hints[1].issues.is_empty());

    // File/logical metadata never promotes declared uniqueness to physically
    // enforced, even when its index record claims unique+valid+ready.
    let mut logical = metadata.clone();
    for relation in &mut logical.relations {
        relation.sources = vec!["file:model.yaml".to_string()];
    }
    let logical_hints = dendro_semantic::resolve_index_hints(&snapshot, Dialect::Pg, &logical)
        .expect("resolve logical hints");
    assert!(!logical_hints[1].physical_unique_enforced);
    assert!(logical_hints[1]
        .issues
        .iter()
        .any(|issue| issue.contains("not backed by")));
    assert_clean(&dir);
}

#[test]
fn composite_types_validate_and_member_expressions_resolve() {
    let dir = temp_dir("composite_types");
    write(
        &dir,
        "model.yaml",
        r#"
apiVersion: dendro.semantic/v1
kind: Type
id: common.Money
form: struct
fields:
  - { id: amount, type: "decimal(18,2)", nullable: false }
  - { id: currency, type: string(3), nullable: false }
---
apiVersion: dendro.semantic/v1
kind: Entity
id: invoice
versioning: latest
keys: [{ fields: [id], primary: true }]
fields:
  - { id: id, type: integer, nullable: false, writable: false }
  - { id: price, type: "type:common.Money", nullable: true, writable: false }
  - id: amount
    type: "decimal(18,2)"
    nullable: true
    writable: false
    derived:
      op: member
      args:
        - { op: field, ref: "entity:invoice#price" }
      member: amount
  - id: currency
    type: string(3)
    nullable: true
    writable: false
    derived:
      op: member
      args:
        - { op: field, ref: "entity:invoice#price" }
      member: currency
---
apiVersion: dendro.semantic/v1
kind: Binding
id: b
target: entity:invoice
relation: invoices
fields:
  id: id
  price: payload
"#,
    );
    let snapshot = compile_directory(&dir, "default").expect("composite model compiles");
    let resolved = snapshot
        .resolve_relation("invoice", Dialect::Pg)
        .expect("resolve")
        .expect("entity resolves");
    let price = resolved.column("price").expect("price column");
    assert_eq!(price.type_name, "type:common.Money");
    assert!(resolved.column("amount").expect("amount").expr.is_some());
    assert_clean(&dir);

    // Unknown logical type fails closed.
    let dir = temp_dir("composite_unknown_type");
    write_single_entity_model(
        &dir,
        r#"  - { id: id, type: integer, nullable: false, writable: false }
  - id: x
    type: money
    nullable: true
    writable: false
    derived: { op: literal, value: 1 }"#,
    );
    let err = compile_directory(&dir, "default").expect_err("unknown type must fail");
    assert_eq!(err.code, "semantic_type");
    assert!(err.message.contains("unsupported logical type"), "{err}");
    assert_clean(&dir);

    // Member missing from composite Type fails in expression validation.
    let dir = temp_dir("composite_bad_member");
    write(
        &dir,
        "model.yaml",
        r#"
apiVersion: dendro.semantic/v1
kind: Type
id: common.Money
form: struct
fields:
  - { id: amount, type: "decimal(18,2)", nullable: false }
---
apiVersion: dendro.semantic/v1
kind: Entity
id: t
versioning: latest
keys: [{ fields: [id], primary: true }]
fields:
  - { id: id, type: integer, nullable: false, writable: false }
  - { id: price, type: "type:common.Money", nullable: true, writable: false }
  - id: bad
    type: "decimal(18,2)"
    nullable: true
    writable: false
    derived:
      op: member
      args:
        - { op: field, ref: "entity:t#price" }
      member: bogus
---
apiVersion: dendro.semantic/v1
kind: Binding
id: b
target: entity:t
relation: t_phys
fields:
  id: id
  price: payload
"#,
    );
    let err = compile_directory(&dir, "default").expect_err("unknown member must fail");
    assert_eq!(err.code, "semantic_expr");
    assert!(err.message.contains("has no member"), "{err}");
    assert_clean(&dir);

    // Cyclic composite Type references fail closed.
    let dir = temp_dir("composite_cycle");
    write(
        &dir,
        "model.yaml",
        r#"
apiVersion: dendro.semantic/v1
kind: Type
id: a
form: struct
fields:
  - { id: b, type: "type:b", nullable: true }
---
apiVersion: dendro.semantic/v1
kind: Type
id: b
form: struct
fields:
  - { id: a, type: "type:a", nullable: true }
---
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
    );
    let err = compile_directory(&dir, "default").expect_err("type cycle must fail");
    assert_eq!(err.code, "semantic_type");
    assert!(err.message.contains("cyclic Type reference"), "{err}");
    assert_clean(&dir);
}

#[test]
fn view_collection_count_validation_fails_closed() {
    // Collection aggregation requires an aggregate target.
    let dir = temp_dir("view_collection_entity_target");
    write(
        &dir,
        "model.yaml",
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
kind: View
id: v
target: entity:t
select: ["*"]
fields:
  - id: line_count
    type: integer
    nullable: false
    writable: false
    derived:
      op: count
      input: { op: collection, ref: lines }
---
apiVersion: dendro.semantic/v1
kind: Binding
id: b
target: entity:t
relation: t_phys
fields: { id: id }
"#,
    );
    let err = compile_directory(&dir, "default").expect_err("entity target collection must fail");
    assert_eq!(err.code, "semantic_expr");
    assert!(err.message.contains("requires an aggregate target"), "{err}");
    assert_clean(&dir);

    // Unknown collection on an aggregate target fails during validation.
    let dir = temp_dir("view_collection_unknown");
    write(
        &dir,
        "model.yaml",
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
kind: Aggregate
id: a
root: entity:t
---
apiVersion: dendro.semantic/v1
kind: View
id: v
target: aggregate:a
select: ["*"]
fields:
  - id: line_count
    type: integer
    nullable: false
    writable: false
    derived:
      op: count
      input: { op: collection, ref: missing }
---
apiVersion: dendro.semantic/v1
kind: Binding
id: b
target: entity:t
relation: t_phys
fields: { id: id }
"#,
    );
    let err = compile_directory(&dir, "default").expect_err("unknown collection must fail");
    assert_eq!(err.code, "semantic_expr");
    assert!(err.message.contains("not a member of aggregate"), "{err}");
    assert_clean(&dir);
}

#[test]
fn binding_join_plans_validate_and_resolve_metadata() {
    let write_model = |dir: &Path, joins: &str, mapping: &str| {
        write(
            dir,
            "model.yaml",
            &format!(
                r#"
apiVersion: dendro.semantic/v1
kind: Entity
id: t
versioning: latest
keys: [{{ fields: [id], primary: true }}]
fields:
  - {{ id: id, type: integer, nullable: false, writable: false }}
  - {{ id: ext, type: string(16), nullable: true, writable: false }}
---
apiVersion: dendro.semantic/v1
kind: Binding
id: b
target: entity:t
relation: t_phys
{joins}fields:
  id: id
  ext: {mapping}
"#
            ),
        );
    };
    let valid_joins = r#"joins:
  - id: ext
    relation: public.t_ext
    kind: inner
    on:
      - { left: id, right: t_id }
"#;
    let valid_mapping = r#"
    join: ext
    column: ext_value"#;

    let dir = temp_dir("binding_join_valid");
    write_model(&dir, valid_joins, valid_mapping);
    let snapshot = compile_directory(&dir, "default").expect("join binding compiles");
    let resolved = snapshot
        .resolve_relation("t", Dialect::Pg)
        .expect("resolve")
        .expect("entity resolves");
    let ext = resolved.column("ext").expect("joined column");
    assert_eq!(ext.physical_column.as_deref(), Some("ext_value"));
    let join = ext.join.as_ref().expect("resolved join");
    assert_eq!(join.join_id, "ext");
    assert_eq!(join.relation.schema.as_deref(), Some("public"));
    assert_eq!(join.relation.name, "t_ext");
    assert_eq!(join.kind, dendro_aef::semantic::BindingJoinKind::Inner);
    assert_eq!(
        join.on,
        vec![dendro_aef::semantic::BindingJoinColumnPair {
            left: "id".into(),
            right: "t_id".into()
        }]
    );

    let mut changed = snapshot.clone();
    changed
        .bindings
        .get_mut("b")
        .unwrap()
        .joins
        .get_mut("ext")
        .unwrap()
        .on[0]
        .left = "other".into();
    let report = check_snapshot_compatibility(&snapshot, &changed);
    assert!(!report.compatible());
    assert!(report
        .changes
        .iter()
        .any(|change| change.code == "binding_join_changed"
            && change.severity == ChangeSeverity::Breaking));
    assert_clean(&dir);

    let cases = [
        (
            "unknown_join",
            valid_joins,
            r#"
    join: missing
    column: ext_value"#,
            "unknown join",
        ),
        (
            "join_no_column",
            valid_joins,
            "\n    join: ext",
            "join mapping requires a column",
        ),
        (
            "join_with_expr",
            valid_joins,
            r#"
    join: ext
    column: ext_value
    expr: { op: literal, value: 1 }"#,
            "cannot combine join with expr",
        ),
        (
            "join_empty_on",
            "joins:\n  - id: ext\n    relation: t_ext\n    on: []\n",
            valid_mapping,
            "needs non-empty on pairs",
        ),
        (
            "join_duplicate_id",
            "joins:\n  - id: ext\n    relation: t_ext\n    on: [{ left: id, right: t_id }]\n  - id: ext\n    relation: t_ext2\n    on: [{ left: id, right: t_id }]\n",
            valid_mapping,
            "duplicate join id",
        ),
        (
            "join_unknown_kind",
            "joins:\n  - id: ext\n    relation: t_ext\n    kind: right\n    on: [{ left: id, right: t_id }]\n",
            valid_mapping,
            "unknown kind",
        ),
        (
            "join_duplicate_pair",
            "joins:\n  - id: ext\n    relation: t_ext\n    on: [{ left: id, right: t_id }, { left: id, right: t_id }]\n",
            valid_mapping,
            "repeats on pair",
        ),
    ];
    for (name, joins, mapping, needle) in cases {
        let dir = temp_dir(&format!("binding_join_{name}"));
        write_model(&dir, joins, mapping);
        let err = compile_directory(&dir, "default").expect_err(name);
        assert_eq!(err.code, "semantic_binding", "{name}: {err}");
        assert!(err.message.contains(needle), "{name}: {err}");
        assert_clean(&dir);
    }
}
