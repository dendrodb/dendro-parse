//! Versioned semantic meta schema and SQL publish/load plans.
//!
//! The meta schema is ordinary database schema managed by the semantic crate;
//! publishing a compiled snapshot writes immutable content-addressed rows plus
//! normalized entity/field/aggregate/view/extension/binding/policy/type rows
//! and updates a scope activation pointer.  Declaration loading never emits
//! DDL against business tables.

use dendro_ir::channel::Dialect;
use dendro_aef::semantic::{
    AggregateMemberDef, BindingDef, EntityDef, ExtensionDef, ExtensionTableDef, PackageDef,
    PolicyDef, SemanticActionDef, SemanticCatalogSnapshot, SemanticFieldDef, SemanticRuleDef,
    SemanticTypeDef, ViewDef,
};
use serde_json::Value;

use crate::error::{SemanticError, SemanticResult};
use crate::transaction::SemanticTransaction;

/// Current semantic meta-schema version.  Version 1 is the original baseline
/// (no meta-version table); version 2 adds `dendro_semantic_meta_schema` and
/// explicit activation CAS semantics.
pub const META_SCHEMA_VERSION: u32 = 2;

pub const TABLE_META_SCHEMA: &str = "dendro_semantic_meta_schema";
pub const TABLE_SNAPSHOT: &str = "dendro_semantic_snapshot";
pub const TABLE_ACTIVE: &str = "dendro_semantic_active";
pub const TABLE_ENTITY: &str = "dendro_semantic_entity";
pub const TABLE_FIELD: &str = "dendro_semantic_field";
pub const TABLE_AGGREGATE: &str = "dendro_semantic_aggregate";
pub const TABLE_AGGREGATE_MEMBER: &str = "dendro_semantic_aggregate_member";
pub const TABLE_VIEW: &str = "dendro_semantic_view";
pub const TABLE_EXTENSION: &str = "dendro_semantic_extension";
pub const TABLE_BINDING: &str = "dendro_semantic_binding";
pub const TABLE_POLICY: &str = "dendro_semantic_policy";
pub const TABLE_POLICY_FIELD: &str = "dendro_semantic_policy_field";
pub const TABLE_TYPE: &str = "dendro_semantic_type";
pub const TABLE_PACKAGE: &str = "dendro_semantic_package";
pub const TABLE_EXTENSION_TABLE: &str = "dendro_semantic_extension_table";
pub const TABLE_RULE: &str = "dendro_semantic_rule";
pub const TABLE_ACTION: &str = "dendro_semantic_action";

/// SQL parameter carried by [`MetaSqlStatement`].  Drivers adapt this to their
/// native bind values; SQL text never interpolates user values.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum SqlParam {
    Null,
    Text(String),
    Int(i64),
}

/// Result rows from a semantic meta-store query.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SqlRows {
    pub columns: Vec<String>,
    pub rows: Vec<Vec<Option<String>>>,
}

impl SqlRows {
    pub fn cell(&self, row: usize, column: &str) -> Option<&str> {
        let index = self
            .columns
            .iter()
            .position(|name| name.eq_ignore_ascii_case(column))?;
        self.rows.get(row)?.get(index)?.as_deref()
    }

    pub fn first_cell(&self, column: &str) -> Option<&str> {
        self.cell(0, column)
    }
}

/// Minimal SQL executor contract for meta-store operations.  It mirrors the
/// SQLite/PostgreSQL/MySQL/DuckDB drivers without making this crate depend on
/// a particular database connection.
pub trait SemanticSqlExecutor {
    fn execute(&mut self, sql: &str, params: &[SqlParam]) -> SemanticResult<u64>;
    fn query(&mut self, sql: &str, params: &[SqlParam]) -> SemanticResult<SqlRows>;

    /// Optional transaction adapter hooks.  Executors that do not implement
    /// transactions keep the default fail-closed behavior.
    fn begin_transaction(&mut self) -> SemanticResult<()> {
        Err(SemanticError::new(
            "semantic_tx_unsupported",
            "SQL executor does not support transactions",
        ))
    }

    fn commit_transaction(&mut self) -> SemanticResult<()> {
        Err(SemanticError::new(
            "semantic_tx_unsupported",
            "SQL executor does not support transactions",
        ))
    }

    fn rollback_transaction(&mut self) -> SemanticResult<()> {
        Err(SemanticError::new(
            "semantic_tx_unsupported",
            "SQL executor does not support transactions",
        ))
    }

    fn create_savepoint(&mut self, _name: &str) -> SemanticResult<()> {
        Err(SemanticError::new(
            "semantic_tx_unsupported",
            "SQL executor does not support savepoints",
        ))
    }

    fn rollback_to_savepoint(&mut self, _name: &str) -> SemanticResult<()> {
        Err(SemanticError::new(
            "semantic_tx_unsupported",
            "SQL executor does not support savepoints",
        ))
    }

    fn release_savepoint(&mut self, _name: &str) -> SemanticResult<()> {
        Err(SemanticError::new(
            "semantic_tx_unsupported",
            "SQL executor does not support savepoints",
        ))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct MetaSqlStatement {
    pub sql: String,
    pub params: Vec<SqlParam>,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct MetaPublishPlan {
    pub snapshot_id: String,
    pub content_hash: String,
    pub statements: Vec<MetaSqlStatement>,
}

fn placeholder(dialect: Dialect, index: usize) -> String {
    match dialect {
        Dialect::Pg => format!("${index}"),
        _ => "?".to_string(),
    }
}

fn stmt(sql: impl Into<String>, params: Vec<SqlParam>) -> MetaSqlStatement {
    MetaSqlStatement {
        sql: sql.into(),
        params,
    }
}

fn activation_err(message: impl Into<String>) -> SemanticError {
    SemanticError::new("semantic_activation", message)
}

fn activation_conflict_err(message: impl Into<String>) -> SemanticError {
    SemanticError::new("semantic_activation_conflict", message)
}

pub(crate) fn is_missing_table_error(message: &str) -> bool {
    let lower = message.to_ascii_lowercase();
    lower.contains("no such table")
        || lower.contains("does not exist")
        || lower.contains("doesn't exist")
        || lower.contains("unknown table")
        || lower.contains("not found")
}

fn text(value: impl Into<String>) -> SqlParam {
    SqlParam::Text(value.into())
}

fn opt_text(value: &Option<String>) -> SqlParam {
    match value {
        Some(value) => SqlParam::Text(value.clone()),
        None => SqlParam::Null,
    }
}

fn json_text<T: serde::Serialize>(value: &T, what: &str) -> SemanticResult<String> {
    serde_json::to_string(value)
        .map_err(|error| SemanticError::new("semantic_store", format!("encode {what}: {error}")))
}

fn derived_text(field: &SemanticFieldDef) -> SqlParam {
    match &field.derived {
        Some(expr) => SqlParam::Text(expr.0.to_string()),
        None => SqlParam::Null,
    }
}

fn flag(value: bool) -> SqlParam {
    SqlParam::Int(if value { 1 } else { 0 })
}

fn create_statement(name: &str, columns: &[&str]) -> String {
    format!(
        "CREATE TABLE IF NOT EXISTS {name} ({})",
        columns.join(", ")
    )
}

/// DDL statement for the meta-schema version registry table.
pub fn meta_schema_table_statement() -> MetaSqlStatement {
    stmt(
        create_statement(
            TABLE_META_SCHEMA,
            &[
                "id BIGINT NOT NULL",
                "schema_version BIGINT NOT NULL",
                "updated_at VARCHAR(64) NOT NULL",
                "PRIMARY KEY (id)",
            ],
        ),
        Vec::new(),
    )
}

/// DDL for the versioned semantic meta schema.  Statements are idempotent and
/// deliberately dialect-neutral ANSI-ish SQL (works across PG/MySQL/SQLite/
/// DuckDB without type-specific JSON/boolean constructs).
pub fn ensure_schema_statements() -> Vec<MetaSqlStatement> {
    let mut statements = vec![meta_schema_table_statement()];
    let ddl = vec![
        create_statement(
            TABLE_SNAPSHOT,
            &[
                "snapshot_id VARCHAR(128) NOT NULL",
                "scope VARCHAR(128) NOT NULL",
                "content_hash VARCHAR(128) NOT NULL",
                "api_version VARCHAR(64) NOT NULL",
                "source VARCHAR(512)",
                "document TEXT NOT NULL",
                "PRIMARY KEY (snapshot_id)",
            ],
        ),
        create_statement(
            TABLE_ACTIVE,
            &[
                "scope VARCHAR(128) NOT NULL",
                "snapshot_id VARCHAR(128) NOT NULL",
                "epoch BIGINT NOT NULL",
                "activated_at VARCHAR(64) NOT NULL",
                "PRIMARY KEY (scope)",
            ],
        ),
        create_statement(
            TABLE_ENTITY,
            &[
                "snapshot_id VARCHAR(128) NOT NULL",
                "entity_id VARCHAR(128) NOT NULL",
                "name VARCHAR(128) NOT NULL",
                "label VARCHAR(512)",
                "versioning VARCHAR(32) NOT NULL",
                "extensible TEXT NOT NULL",
                "document TEXT NOT NULL",
                "PRIMARY KEY (snapshot_id, entity_id)",
            ],
        ),
        create_statement(
            TABLE_FIELD,
            &[
                "snapshot_id VARCHAR(128) NOT NULL",
                "owner_kind VARCHAR(32) NOT NULL",
                "owner_id VARCHAR(128) NOT NULL",
                "field_id VARCHAR(128) NOT NULL",
                "name VARCHAR(128) NOT NULL",
                "type_name VARCHAR(256) NOT NULL",
                "nullable BIGINT NOT NULL",
                "writable BIGINT NOT NULL",
                "sensitive BIGINT NOT NULL",
                "unique_flag BIGINT NOT NULL",
                "derived TEXT",
                "binding_ref VARCHAR(128)",
                "document TEXT NOT NULL",
                "PRIMARY KEY (snapshot_id, owner_kind, owner_id, field_id)",
            ],
        ),
        create_statement(
            TABLE_AGGREGATE,
            &[
                "snapshot_id VARCHAR(128) NOT NULL",
                "aggregate_id VARCHAR(128) NOT NULL",
                "root_entity VARCHAR(256) NOT NULL",
                "label VARCHAR(512)",
                "extensible TEXT NOT NULL",
                "document TEXT NOT NULL",
                "PRIMARY KEY (snapshot_id, aggregate_id)",
            ],
        ),
        create_statement(
            TABLE_AGGREGATE_MEMBER,
            &[
                "snapshot_id VARCHAR(128) NOT NULL",
                "aggregate_id VARCHAR(128) NOT NULL",
                "member_entity VARCHAR(256) NOT NULL",
                "role VARCHAR(32) NOT NULL",
                "parent_entity VARCHAR(256)",
                "collection VARCHAR(128)",
                "cardinality VARCHAR(16) NOT NULL",
                "versioning VARCHAR(32) NOT NULL",
                "source_extension VARCHAR(128)",
                "document TEXT NOT NULL",
                "PRIMARY KEY (snapshot_id, aggregate_id, member_entity)",
            ],
        ),
        create_statement(
            TABLE_VIEW,
            &[
                "snapshot_id VARCHAR(128) NOT NULL",
                "view_id VARCHAR(128) NOT NULL",
                "target VARCHAR(256) NOT NULL",
                "label VARCHAR(512)",
                "persistence VARCHAR(32) NOT NULL",
                "extensible TEXT NOT NULL",
                "document TEXT NOT NULL",
                "PRIMARY KEY (snapshot_id, view_id)",
            ],
        ),
        create_statement(
            TABLE_EXTENSION,
            &[
                "snapshot_id VARCHAR(128) NOT NULL",
                "extension_id VARCHAR(128) NOT NULL",
                "version VARCHAR(64)",
                "namespace VARCHAR(128)",
                "owner VARCHAR(256)",
                "target VARCHAR(256) NOT NULL",
                "document TEXT NOT NULL",
                "PRIMARY KEY (snapshot_id, extension_id)",
            ],
        ),
        create_statement(
            TABLE_BINDING,
            &[
                "snapshot_id VARCHAR(128) NOT NULL",
                "binding_id VARCHAR(128) NOT NULL",
                "target VARCHAR(256) NOT NULL",
                "dialect VARCHAR(32)",
                "deployment VARCHAR(128)",
                "tenant VARCHAR(128)",
                "relation_name VARCHAR(256) NOT NULL",
                "document TEXT NOT NULL",
                "PRIMARY KEY (snapshot_id, binding_id)",
            ],
        ),
        create_statement(
            TABLE_POLICY,
            &[
                "snapshot_id VARCHAR(128) NOT NULL",
                "policy_id VARCHAR(128) NOT NULL",
                "resource VARCHAR(256) NOT NULL",
                "effect VARCHAR(16) NOT NULL",
                "document TEXT NOT NULL",
                "PRIMARY KEY (snapshot_id, policy_id)",
            ],
        ),
        create_statement(
            TABLE_POLICY_FIELD,
            &[
                "snapshot_id VARCHAR(128) NOT NULL",
                "policy_id VARCHAR(128) NOT NULL",
                "field_ref VARCHAR(256) NOT NULL",
                "PRIMARY KEY (snapshot_id, policy_id, field_ref)",
            ],
        ),
        create_statement(
            TABLE_TYPE,
            &[
                "snapshot_id VARCHAR(128) NOT NULL",
                "type_id VARCHAR(128) NOT NULL",
                "form VARCHAR(16) NOT NULL",
                "document TEXT NOT NULL",
                "PRIMARY KEY (snapshot_id, type_id)",
            ],
        ),
        create_statement(
            TABLE_PACKAGE,
            &[
                "snapshot_id VARCHAR(128) NOT NULL",
                "package_id VARCHAR(128) NOT NULL",
                "version VARCHAR(64)",
                "namespace VARCHAR(128)",
                "document TEXT NOT NULL",
                "PRIMARY KEY (snapshot_id, package_id)",
            ],
        ),
        create_statement(
            TABLE_EXTENSION_TABLE,
            &[
                "snapshot_id VARCHAR(128) NOT NULL",
                "table_id VARCHAR(128) NOT NULL",
                "document TEXT NOT NULL",
                "PRIMARY KEY (snapshot_id, table_id)",
            ],
        ),
        create_statement(
            TABLE_RULE,
            &[
                "snapshot_id VARCHAR(128) NOT NULL",
                "rule_id VARCHAR(128) NOT NULL",
                "target VARCHAR(256) NOT NULL",
                "severity VARCHAR(16) NOT NULL",
                "document TEXT NOT NULL",
                "PRIMARY KEY (snapshot_id, rule_id)",
            ],
        ),
        create_statement(
            TABLE_ACTION,
            &[
                "snapshot_id VARCHAR(128) NOT NULL",
                "action_id VARCHAR(128) NOT NULL",
                "target VARCHAR(256) NOT NULL",
                "effect VARCHAR(32) NOT NULL",
                "document TEXT NOT NULL",
                "PRIMARY KEY (snapshot_id, action_id)",
            ],
        ),
    ];
    statements.extend(ddl.into_iter().map(|sql| stmt(sql, Vec::new())));
    statements
}

fn dialect_name(dialect: Option<Dialect>) -> SqlParam {
    match dialect {
        Some(dialect) => SqlParam::Text(dialect.name().to_string()),
        None => SqlParam::Null,
    }
}

fn versioning_name(versioning: dendro_aef::semantic::RecordVersioning) -> &'static str {
    match versioning {
        dendro_aef::semantic::RecordVersioning::Latest => "latest",
        dendro_aef::semantic::RecordVersioning::Pinned => "pinned",
        dendro_aef::semantic::RecordVersioning::Inherit => "inherit",
    }
}

fn add_field_rows(
    statements: &mut Vec<MetaSqlStatement>,
    dialect: Dialect,
    snapshot_id: &str,
    owner_kind: &str,
    owner_id: &str,
    fields: &[SemanticFieldDef],
) -> SemanticResult<()> {
    for field in fields {
        let p = |index: usize| placeholder(dialect, index);
        let document = json_text(field, "semantic field")?;
        statements.push(stmt(
            format!(
                "INSERT INTO {TABLE_FIELD} (snapshot_id, owner_kind, owner_id, field_id, name, type_name, nullable, writable, sensitive, unique_flag, derived, binding_ref, document) VALUES ({}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {})",
                p(1), p(2), p(3), p(4), p(5), p(6), p(7), p(8), p(9), p(10), p(11), p(12), p(13)
            ),
            vec![
                text(snapshot_id),
                text(owner_kind),
                text(owner_id),
                text(field.id.clone()),
                text(field.exposed_name()),
                text(field.type_name.clone()),
                flag(field.nullable),
                flag(field.writable),
                flag(field.sensitive),
                flag(field.unique),
                derived_text(field),
                opt_text(&field.binding),
                text(document),
            ],
        ));
    }
    Ok(())
}

fn add_member_row(
    statements: &mut Vec<MetaSqlStatement>,
    dialect: Dialect,
    snapshot_id: &str,
    aggregate_id: &str,
    member: &AggregateMemberDef,
    source_extension: Option<&str>,
) -> SemanticResult<()> {
    let p = |index: usize| placeholder(dialect, index);
    let document = json_text(member, "semantic aggregate member")?;
    statements.push(stmt(
        format!(
            "INSERT INTO {TABLE_AGGREGATE_MEMBER} (snapshot_id, aggregate_id, member_entity, role, parent_entity, collection, cardinality, versioning, source_extension, document) VALUES ({}, {}, {}, {}, {}, {}, {}, {}, {}, {})",
            p(1), p(2), p(3), p(4), p(5), p(6), p(7), p(8), p(9), p(10)
        ),
        vec![
            text(snapshot_id),
            text(aggregate_id),
            text(member.entity.clone()),
            text(match member.role {
                dendro_aef::semantic::MemberRole::Child => "child",
                dendro_aef::semantic::MemberRole::Extension => "extension",
                dendro_aef::semantic::MemberRole::Detail => "detail",
            }),
            opt_text(&member.parent),
            opt_text(&member.collection),
            text(match member.cardinality {
                dendro_aef::semantic::Cardinality::One => "one",
                dendro_aef::semantic::Cardinality::Many => "many",
            }),
            text(versioning_name(member.versioning)),
            match source_extension {
                Some(value) => text(value),
                None => SqlParam::Null,
            },
            text(document),
        ],
    ));
    Ok(())
}

fn insert_entity(
    statements: &mut Vec<MetaSqlStatement>,
    dialect: Dialect,
    snapshot_id: &str,
    entity: &EntityDef,
) -> SemanticResult<()> {
    let p = |index: usize| placeholder(dialect, index);
    let document = json_text(entity, "semantic entity")?;
    let extensible = json_text(&entity.extensible, "entity extensible")?;
    statements.push(stmt(
        format!(
            "INSERT INTO {TABLE_ENTITY} (snapshot_id, entity_id, name, label, versioning, extensible, document) VALUES ({}, {}, {}, {}, {}, {}, {})",
            p(1), p(2), p(3), p(4), p(5), p(6), p(7)
        ),
        vec![
            text(snapshot_id),
            text(entity.id.clone()),
            text(entity.id.clone()),
            opt_text(&entity.label),
            text(versioning_name(entity.versioning)),
            text(extensible),
            text(document),
        ],
    ));
    add_field_rows(statements, dialect, snapshot_id, "entity", &entity.id, &entity.fields)
}

fn insert_extension(
    statements: &mut Vec<MetaSqlStatement>,
    dialect: Dialect,
    snapshot_id: &str,
    extension: &ExtensionDef,
) -> SemanticResult<()> {
    let p = |index: usize| placeholder(dialect, index);
    let document = json_text(extension, "semantic extension")?;
    statements.push(stmt(
        format!(
            "INSERT INTO {TABLE_EXTENSION} (snapshot_id, extension_id, version, namespace, owner, target, document) VALUES ({}, {}, {}, {}, {}, {}, {})",
            p(1), p(2), p(3), p(4), p(5), p(6), p(7)
        ),
        vec![
            text(snapshot_id),
            text(extension.id.clone()),
            opt_text(&extension.version),
            opt_text(&extension.namespace),
            opt_text(&extension.owner),
            text(extension.target.clone()),
            text(document),
        ],
    ));
    add_field_rows(statements, dialect, snapshot_id, "extension", &extension.id, &extension.fields)
}

fn insert_view(
    statements: &mut Vec<MetaSqlStatement>,
    dialect: Dialect,
    snapshot_id: &str,
    view: &ViewDef,
) -> SemanticResult<()> {
    let p = |index: usize| placeholder(dialect, index);
    let document = json_text(view, "semantic view")?;
    let extensible = json_text(&view.extensible, "view extensible")?;
    statements.push(stmt(
        format!(
            "INSERT INTO {TABLE_VIEW} (snapshot_id, view_id, target, label, persistence, extensible, document) VALUES ({}, {}, {}, {}, {}, {}, {})",
            p(1), p(2), p(3), p(4), p(5), p(6), p(7)
        ),
        vec![
            text(snapshot_id),
            text(view.id.clone()),
            text(view.target.clone()),
            opt_text(&view.label),
            text(match view.persistence {
                dendro_aef::semantic::ViewPersistence::Inline => "inline",
                dendro_aef::semantic::ViewPersistence::RuntimeCte => "runtime_cte",
            }),
            text(extensible),
            text(document),
        ],
    ));
    add_field_rows(statements, dialect, snapshot_id, "view", &view.id, &view.fields)
}

fn insert_binding(
    statements: &mut Vec<MetaSqlStatement>,
    dialect: Dialect,
    snapshot_id: &str,
    binding: &BindingDef,
) -> SemanticResult<()> {
    let p = |index: usize| placeholder(dialect, index);
    let document = json_text(binding, "semantic binding")?;
    statements.push(stmt(
        format!(
            "INSERT INTO {TABLE_BINDING} (snapshot_id, binding_id, target, dialect, deployment, tenant, relation_name, document) VALUES ({}, {}, {}, {}, {}, {}, {}, {})",
            p(1), p(2), p(3), p(4), p(5), p(6), p(7), p(8)
        ),
        vec![
            text(snapshot_id),
            text(binding.id.clone()),
            text(binding.target.clone()),
            dialect_name(binding.scope.dialect),
            opt_text(&binding.scope.deployment),
            opt_text(&binding.scope.tenant),
            text(binding.relation.clone()),
            text(document),
        ],
    ));
    Ok(())
}

fn insert_policy(
    statements: &mut Vec<MetaSqlStatement>,
    dialect: Dialect,
    snapshot_id: &str,
    policy: &PolicyDef,
) -> SemanticResult<()> {
    let p = |index: usize| placeholder(dialect, index);
    let document = json_text(policy, "semantic policy")?;
    statements.push(stmt(
        format!(
            "INSERT INTO {TABLE_POLICY} (snapshot_id, policy_id, resource, effect, document) VALUES ({}, {}, {}, {}, {})",
            p(1), p(2), p(3), p(4), p(5)
        ),
        vec![
            text(snapshot_id),
            text(policy.id.clone()),
            text(policy.resource.clone()),
            text(match policy.effect {
                dendro_aef::semantic::PolicyEffect::Allow => "allow",
                dendro_aef::semantic::PolicyEffect::Deny => "deny",
            }),
            text(document),
        ],
    ));
    for field in &policy.fields {
        statements.push(stmt(
            format!(
                "INSERT INTO {TABLE_POLICY_FIELD} (snapshot_id, policy_id, field_ref) VALUES ({}, {}, {})",
                p(1), p(2), p(3)
            ),
            vec![
                text(snapshot_id),
                text(policy.id.clone()),
                text(field.clone()),
            ],
        ));
    }
    Ok(())
}

fn insert_type(
    statements: &mut Vec<MetaSqlStatement>,
    dialect: Dialect,
    snapshot_id: &str,
    ty: &SemanticTypeDef,
) -> SemanticResult<()> {
    let p = |index: usize| placeholder(dialect, index);
    let document = json_text(ty, "semantic type")?;
    statements.push(stmt(
        format!(
            "INSERT INTO {TABLE_TYPE} (snapshot_id, type_id, form, document) VALUES ({}, {}, {}, {})",
            p(1), p(2), p(3), p(4)
        ),
        vec![
            text(snapshot_id),
            text(ty.id.clone()),
            text(match ty.form {
                dendro_aef::semantic::SemanticTypeForm::Scalar => "scalar",
                dendro_aef::semantic::SemanticTypeForm::Struct => "struct",
                dendro_aef::semantic::SemanticTypeForm::Enum => "enum",
            }),
            text(document),
        ],
    ));
    Ok(())
}

fn insert_package(
    statements: &mut Vec<MetaSqlStatement>,
    dialect: Dialect,
    snapshot_id: &str,
    package: &PackageDef,
) -> SemanticResult<()> {
    let p = |index: usize| placeholder(dialect, index);
    let document = json_text(package, "semantic package")?;
    statements.push(stmt(
        format!(
            "INSERT INTO {TABLE_PACKAGE} (snapshot_id, package_id, version, namespace, document) VALUES ({}, {}, {}, {}, {})",
            p(1), p(2), p(3), p(4), p(5)
        ),
        vec![
            text(snapshot_id),
            text(package.id.clone()),
            opt_text(&package.version),
            opt_text(&package.namespace),
            text(document),
        ],
    ));
    Ok(())
}

fn insert_extension_table(
    statements: &mut Vec<MetaSqlStatement>,
    dialect: Dialect,
    snapshot_id: &str,
    table: &ExtensionTableDef,
) -> SemanticResult<()> {
    let p = |index: usize| placeholder(dialect, index);
    let document = json_text(table, "semantic extension table")?;
    statements.push(stmt(
        format!(
            "INSERT INTO {TABLE_EXTENSION_TABLE} (snapshot_id, table_id, document) VALUES ({}, {}, {})",
            p(1), p(2), p(3)
        ),
        vec![text(snapshot_id), text(table.id.clone()), text(document)],
    ));
    add_field_rows(
        statements,
        dialect,
        snapshot_id,
        "extension_table",
        &table.id,
        &table.fields,
    )
}

fn insert_rule(
    statements: &mut Vec<MetaSqlStatement>,
    dialect: Dialect,
    snapshot_id: &str,
    rule: &SemanticRuleDef,
) -> SemanticResult<()> {
    let p = |index: usize| placeholder(dialect, index);
    let document = json_text(rule, "semantic rule")?;
    statements.push(stmt(
        format!(
            "INSERT INTO {TABLE_RULE} (snapshot_id, rule_id, target, severity, document) VALUES ({}, {}, {}, {}, {})",
            p(1), p(2), p(3), p(4), p(5)
        ),
        vec![
            text(snapshot_id),
            text(rule.id.clone()),
            text(rule.target.clone()),
            text(match rule.severity {
                dendro_aef::semantic::RuleSeverity::Error => "error",
                dendro_aef::semantic::RuleSeverity::Warning => "warning",
                dendro_aef::semantic::RuleSeverity::Info => "info",
            }),
            text(document),
        ],
    ));
    Ok(())
}

fn insert_action(
    statements: &mut Vec<MetaSqlStatement>,
    dialect: Dialect,
    snapshot_id: &str,
    action: &SemanticActionDef,
) -> SemanticResult<()> {
    let p = |index: usize| placeholder(dialect, index);
    let document = json_text(action, "semantic action")?;
    statements.push(stmt(
        format!(
            "INSERT INTO {TABLE_ACTION} (snapshot_id, action_id, target, effect, document) VALUES ({}, {}, {}, {}, {})",
            p(1), p(2), p(3), p(4), p(5)
        ),
        vec![
            text(snapshot_id),
            text(action.id.clone()),
            text(action.target.clone()),
            text(action.effect.kind()),
            text(document),
        ],
    ));
    Ok(())
}

/// Upsert the singleton meta-schema version row.
pub fn meta_schema_version_statement(
    dialect: Dialect,
    version: u32,
    updated_at: &str,
) -> MetaSqlStatement {
    let p1 = placeholder(dialect, 1);
    let p2 = placeholder(dialect, 2);
    let sql = match dialect {
        Dialect::Mysql => format!(
            "INSERT INTO {TABLE_META_SCHEMA} (id, schema_version, updated_at) VALUES (1, {p1}, {p2}) ON DUPLICATE KEY UPDATE schema_version = VALUES(schema_version), updated_at = VALUES(updated_at)"
        ),
        _ => format!(
            "INSERT INTO {TABLE_META_SCHEMA} (id, schema_version, updated_at) VALUES (1, {p1}, {p2}) ON CONFLICT (id) DO UPDATE SET schema_version = excluded.schema_version, updated_at = excluded.updated_at"
        ),
    };
    stmt(
        sql,
        vec![
            SqlParam::Int(i64::from(version)),
            text(updated_at),
        ],
    )
}

/// Plain insert used for first activation so concurrent activation racing on
/// an empty scope fails closed instead of silently overwriting.
pub fn activation_insert_statement(
    dialect: Dialect,
    scope: &str,
    snapshot_id: &str,
    epoch: i64,
    activated_at: &str,
) -> MetaSqlStatement {
    let p1 = placeholder(dialect, 1);
    let p2 = placeholder(dialect, 2);
    let p3 = placeholder(dialect, 3);
    let p4 = placeholder(dialect, 4);
    stmt(
        format!(
            "INSERT INTO {TABLE_ACTIVE} (scope, snapshot_id, epoch, activated_at) VALUES ({p1}, {p2}, {p3}, {p4})"
        ),
        vec![
            text(scope),
            text(snapshot_id),
            SqlParam::Int(epoch),
            text(activated_at),
        ],
    )
}

/// Conditional update implementing epoch compare-and-swap for activation.
pub fn activation_cas_update_statement(
    dialect: Dialect,
    scope: &str,
    snapshot_id: &str,
    epoch: i64,
    activated_at: &str,
    expected_epoch: i64,
) -> MetaSqlStatement {
    let p1 = placeholder(dialect, 1);
    let p2 = placeholder(dialect, 2);
    let p3 = placeholder(dialect, 3);
    let p4 = placeholder(dialect, 4);
    let p5 = placeholder(dialect, 5);
    stmt(
        format!(
            "UPDATE {TABLE_ACTIVE} SET snapshot_id = {p1}, epoch = {p2}, activated_at = {p3} WHERE scope = {p4} AND epoch = {p5}"
        ),
        vec![
            text(snapshot_id),
            SqlParam::Int(epoch),
            text(activated_at),
            text(scope),
            SqlParam::Int(expected_epoch),
        ],
    )
}

/// Canonical activation statement: upserts the scope's active snapshot pointer.
pub fn activation_statement(
    dialect: Dialect,
    scope: &str,
    snapshot_id: &str,
    epoch: i64,
    activated_at: &str,
) -> MetaSqlStatement {
    let p1 = placeholder(dialect, 1);
    let p2 = placeholder(dialect, 2);
    let p3 = placeholder(dialect, 3);
    let p4 = placeholder(dialect, 4);
    let sql = match dialect {
        Dialect::Mysql => format!(
            "INSERT INTO {TABLE_ACTIVE} (scope, snapshot_id, epoch, activated_at) VALUES ({p1}, {p2}, {p3}, {p4}) ON DUPLICATE KEY UPDATE snapshot_id = VALUES(snapshot_id), epoch = VALUES(epoch), activated_at = VALUES(activated_at)"
        ),
        _ => format!(
            "INSERT INTO {TABLE_ACTIVE} (scope, snapshot_id, epoch, activated_at) VALUES ({p1}, {p2}, {p3}, {p4}) ON CONFLICT (scope) DO UPDATE SET snapshot_id = excluded.snapshot_id, epoch = excluded.epoch, activated_at = excluded.activated_at"
        ),
    };
    stmt(
        sql,
        vec![
            text(scope),
            text(snapshot_id),
            SqlParam::Int(epoch),
            text(activated_at),
        ],
    )
}

/// Build a pure publish plan for a compiled snapshot.  Immutable snapshots
/// are inserted as a whole (snapshot document + normalized rows); activation
/// is a separate upsert pointer.
pub fn build_publish_plan(
    snapshot: &SemanticCatalogSnapshot,
    dialect: Dialect,
    activate: bool,
    activation_epoch: i64,
    activated_at: &str,
) -> SemanticResult<MetaPublishPlan> {
    if snapshot.snapshot_id.is_empty() || snapshot.content_hash.is_empty() {
        return Err(SemanticError::new(
            "semantic_store",
            "snapshot has no snapshot_id/content_hash; compile declarations first",
        ));
    }
    let mut statements = Vec::new();
    let p = |index: usize| placeholder(dialect, index);
    let document = json_text(snapshot, "semantic snapshot")?;
    statements.push(stmt(
        format!(
            "INSERT INTO {TABLE_SNAPSHOT} (snapshot_id, scope, content_hash, api_version, source, document) VALUES ({}, {}, {}, {}, {}, {})",
            p(1), p(2), p(3), p(4), p(5), p(6)
        ),
        vec![
            text(snapshot.snapshot_id.clone()),
            text(snapshot.scope.clone()),
            text(snapshot.content_hash.clone()),
            text(snapshot.api_version.clone()),
            SqlParam::Null,
            text(document),
        ],
    ));

    for entity in snapshot.entities.values() {
        insert_entity(&mut statements, dialect, &snapshot.snapshot_id, entity)?;
    }
    for aggregate in snapshot.aggregates.values() {
        let p = |index: usize| placeholder(dialect, index);
        let extensible = json_text(&aggregate.extensible, "aggregate extensible")?;
        let document = json_text(aggregate, "semantic aggregate")?;
        statements.push(stmt(
            format!(
                "INSERT INTO {TABLE_AGGREGATE} (snapshot_id, aggregate_id, root_entity, label, extensible, document) VALUES ({}, {}, {}, {}, {}, {})",
                p(1), p(2), p(3), p(4), p(5), p(6)
            ),
            vec![
                text(snapshot.snapshot_id.clone()),
                text(aggregate.id.clone()),
                text(aggregate.root.clone()),
                opt_text(&aggregate.label),
                text(extensible),
                text(document),
            ],
        ));
        for member in &aggregate.members {
            add_member_row(
                &mut statements,
                dialect,
                &snapshot.snapshot_id,
                &aggregate.id,
                member,
                None,
            )?;
        }
    }
    for extension in snapshot.extensions.values() {
        insert_extension(&mut statements, dialect, &snapshot.snapshot_id, extension)?;
        if let Some(aggregate_id) = extension.target.strip_prefix("aggregate:") {
            for member in &extension.members {
                add_member_row(
                    &mut statements,
                    dialect,
                    &snapshot.snapshot_id,
                    aggregate_id,
                    member,
                    Some(&extension.id),
                )?;
            }
        }
    }
    for view in snapshot.views.values() {
        insert_view(&mut statements, dialect, &snapshot.snapshot_id, view)?;
    }
    for binding in snapshot.bindings.values() {
        insert_binding(&mut statements, dialect, &snapshot.snapshot_id, binding)?;
    }
    for policy in snapshot.policies.values() {
        insert_policy(&mut statements, dialect, &snapshot.snapshot_id, policy)?;
    }
    for ty in snapshot.types.values() {
        insert_type(&mut statements, dialect, &snapshot.snapshot_id, ty)?;
    }
    for package in snapshot.packages.values() {
        insert_package(&mut statements, dialect, &snapshot.snapshot_id, package)?;
    }
    for table in snapshot.extension_tables.values() {
        insert_extension_table(&mut statements, dialect, &snapshot.snapshot_id, table)?;
    }
    for rule in snapshot.rules.values() {
        insert_rule(&mut statements, dialect, &snapshot.snapshot_id, rule)?;
    }
    for action in snapshot.actions.values() {
        insert_action(&mut statements, dialect, &snapshot.snapshot_id, action)?;
    }
    if activate {
        statements.push(activation_statement(
            dialect,
            &snapshot.scope,
            &snapshot.snapshot_id,
            activation_epoch,
            activated_at,
        ));
    }
    Ok(MetaPublishPlan {
        snapshot_id: snapshot.snapshot_id.clone(),
        content_hash: snapshot.content_hash.clone(),
        statements,
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActiveSnapshotRecord {
    pub scope: String,
    pub snapshot_id: String,
    pub epoch: i64,
    pub activated_at: String,
}

/// Expected active-pointer state for compare-and-swap activation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ActivationCasExpectation {
    /// CAS against the active epoch observed inside the transaction; retries
    /// can recover from a concurrent activation.
    Any,
    /// Requires an empty active pointer for the scope.
    None,
    /// Requires the current active pointer to be at exactly this epoch.
    Epoch(i64),
}

/// Bounded retry configuration for idempotent activation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ActivationRetryOptions {
    pub max_attempts: u32,
}

impl Default for ActivationRetryOptions {
    fn default() -> Self {
        Self { max_attempts: 3 }
    }
}

impl ActivationRetryOptions {
    pub fn new(max_attempts: u32) -> Self {
        Self { max_attempts }
    }
}

/// Result of an explicit compare-and-swap activation attempt.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ActivationOutcome {
    pub scope: String,
    pub snapshot_id: String,
    pub content_hash: String,
    pub activated: bool,
    pub replayed: bool,
    pub previous_epoch: Option<i64>,
    pub epoch: i64,
    pub activated_at: String,
    pub attempts: u32,
}

/// SQL meta-store helper.  In-memory/remote providers can use the same
/// compiled snapshot format without sharing a database connection.
#[derive(Debug, Clone)]
pub struct SqlMetaStore {
    pub dialect: Dialect,
}

impl SqlMetaStore {
    pub fn new(dialect: Dialect) -> Self {
        Self { dialect }
    }

    pub fn ensure_schema<E: SemanticSqlExecutor>(&self, executor: &mut E) -> SemanticResult<()> {
        let fresh = match executor.query(
            &format!("SELECT snapshot_id FROM {TABLE_SNAPSHOT} WHERE 1 = 0"),
            &[],
        ) {
            Ok(_) => false,
            Err(error) if is_missing_table_error(&error.message) => true,
            Err(error) => return Err(error),
        };
        for statement in ensure_schema_statements() {
            executor.execute(&statement.sql, &statement.params)?;
        }
        if fresh {
            let version = meta_schema_version_statement(
                self.dialect,
                META_SCHEMA_VERSION,
                "ensure_schema",
            );
            executor.execute(&version.sql, &version.params)?;
        }
        Ok(())
    }

    pub fn apply_plan<E: SemanticSqlExecutor>(
        &self,
        executor: &mut E,
        plan: &MetaPublishPlan,
    ) -> SemanticResult<()> {
        for statement in &plan.statements {
            executor.execute(&statement.sql, &statement.params)?;
        }
        Ok(())
    }

    pub fn snapshot_exists_sql(&self) -> String {
        format!(
            "SELECT content_hash FROM {TABLE_SNAPSHOT} WHERE snapshot_id = {}",
            placeholder(self.dialect, 1)
        )
    }

    pub fn active_epoch_sql(&self) -> String {
        format!(
            "SELECT snapshot_id, epoch FROM {TABLE_ACTIVE} WHERE scope = {}",
            placeholder(self.dialect, 1)
        )
    }

    pub fn active_document_sql(&self) -> String {
        format!(
            "SELECT s.snapshot_id, s.content_hash, s.document FROM {TABLE_SNAPSHOT} s JOIN {TABLE_ACTIVE} a ON a.snapshot_id = s.snapshot_id WHERE a.scope = {}",
            placeholder(self.dialect, 1)
        )
    }

    pub fn snapshot_document_sql(&self) -> String {
        format!(
            "SELECT snapshot_id, content_hash, document FROM {TABLE_SNAPSHOT} WHERE snapshot_id = {}",
            placeholder(self.dialect, 1)
        )
    }

    pub fn active_record<E: SemanticSqlExecutor>(
        &self,
        executor: &mut E,
        scope: &str,
    ) -> SemanticResult<Option<ActiveSnapshotRecord>> {
        let rows = executor.query(&self.active_epoch_sql(), &[text(scope)])?;
        let Some(row) = rows.rows.first() else {
            return Ok(None);
        };
        let snapshot_id = rows
            .cell(0, "snapshot_id")
            .ok_or_else(|| SemanticError::new("semantic_store", "active query missing snapshot_id"))?
            .to_string();
        let epoch = rows
            .cell(0, "epoch")
            .and_then(|value| value.parse::<i64>().ok())
            .unwrap_or(0);
        let activated_at = String::new();
        let _ = row;
        Ok(Some(ActiveSnapshotRecord {
            scope: scope.to_string(),
            snapshot_id,
            epoch,
            activated_at,
        }))
    }

    pub fn snapshot_hash<E: SemanticSqlExecutor>(
        &self,
        executor: &mut E,
        snapshot_id: &str,
    ) -> SemanticResult<Option<String>> {
        let rows = executor.query(&self.snapshot_exists_sql(), &[text(snapshot_id)])?;
        Ok(rows.cell(0, "content_hash").map(str::to_string))
    }

    pub fn load_active_snapshot<E: SemanticSqlExecutor>(
        &self,
        executor: &mut E,
        scope: &str,
    ) -> SemanticResult<Option<SemanticCatalogSnapshot>> {
        let rows = executor.query(&self.active_document_sql(), &[text(scope)])?;
        let Some(document) = rows.cell(0, "document") else {
            return Ok(None);
        };
        let snapshot: SemanticCatalogSnapshot = serde_json::from_str(document).map_err(|error| {
            SemanticError::new("semantic_store", format!("decode active snapshot: {error}"))
        })?;
        let Some(expected_id) = rows.cell(0, "snapshot_id") else {
            return Err(SemanticError::new("semantic_store", "active snapshot missing id"));
        };
        if snapshot.snapshot_id != expected_id {
            return Err(SemanticError::new(
                "semantic_store",
                format!(
                    "snapshot document id `{}` does not match row id `{expected_id}`",
                    snapshot.snapshot_id
                ),
            ));
        }
        Ok(Some(snapshot))
    }

    pub fn load_snapshot<E: SemanticSqlExecutor>(
        &self,
        executor: &mut E,
        snapshot_id: &str,
    ) -> SemanticResult<Option<SemanticCatalogSnapshot>> {
        let rows = executor.query(&self.snapshot_document_sql(), &[text(snapshot_id)])?;
        let Some(document) = rows.cell(0, "document") else {
            return Ok(None);
        };
        let snapshot: SemanticCatalogSnapshot = serde_json::from_str(document).map_err(|error| {
            SemanticError::new("semantic_store", format!("decode snapshot `{snapshot_id}`: {error}"))
        })?;
        Ok(Some(snapshot))
    }

    /// Sync a compiled snapshot into the DB meta schema.  If the exact
    /// content-addressed snapshot already exists it is reused (no duplicate
    /// rows); a conflicting hash for the same snapshot id is an error.
    pub fn sync_snapshot<E: SemanticSqlExecutor>(
        &self,
        executor: &mut E,
        snapshot: &SemanticCatalogSnapshot,
        activate: bool,
        activated_at: &str,
    ) -> SemanticResult<bool> {
        self.sync_snapshot_inner(executor, snapshot, activate, activated_at, None)
    }

    /// Sync a compiled snapshot and explicitly authorize breaking-change
    /// activation with an execution receipt produced by
    /// [`crate::migration::execute_migration`].
    pub fn sync_snapshot_with_migration<E: SemanticSqlExecutor>(
        &self,
        executor: &mut E,
        snapshot: &SemanticCatalogSnapshot,
        migration: &crate::migration::MigrationExecutionReceipt,
        activate: bool,
        activated_at: &str,
    ) -> SemanticResult<bool> {
        self.sync_snapshot_inner(executor, snapshot, activate, activated_at, Some(migration))
    }

    fn sync_snapshot_inner<E: SemanticSqlExecutor>(
        &self,
        executor: &mut E,
        snapshot: &SemanticCatalogSnapshot,
        activate: bool,
        activated_at: &str,
        migration: Option<&crate::migration::MigrationExecutionReceipt>,
    ) -> SemanticResult<bool> {
        let transactional = {
            match SemanticTransaction::begin(executor) {
                Ok(mut transaction) => {
                    let result = self.sync_snapshot_transaction_inner(
                        &mut transaction,
                        snapshot,
                        activate,
                        activated_at,
                        migration,
                    );
                    Some(match result {
                        Ok(inserted) => transaction.commit().map(|()| inserted),
                        Err(error) => {
                            let _ = transaction.rollback();
                            Err(error)
                        }
                    })
                }
                Err(error) if error.code == "semantic_tx_unsupported" => None,
                Err(error) => Some(Err(error)),
            }
        };
        match transactional {
            Some(result) => result,
            None => self.sync_snapshot_inner_legacy(
                executor,
                snapshot,
                activate,
                activated_at,
                migration,
            ),
        }
    }

    fn sync_snapshot_transaction_inner<T: SemanticSqlExecutor>(
        &self,
        executor: &mut T,
        snapshot: &SemanticCatalogSnapshot,
        activate: bool,
        activated_at: &str,
        migration: Option<&crate::migration::MigrationExecutionReceipt>,
    ) -> SemanticResult<bool> {
        if migration.is_some() && !activate {
            return Err(SemanticError::new(
                "semantic_migration",
                "migration execution receipt requires activate=true",
            ));
        }
        if activate {
            self.validate_activation_compatibility(executor, snapshot, migration)?;
        }
        let existing = self.snapshot_hash(executor, &snapshot.snapshot_id)?;
        let mut inserted = false;
        if let Some(hash) = existing {
            if hash != snapshot.content_hash {
                return Err(SemanticError::new(
                    "semantic_store",
                    format!(
                        "snapshot `{}` already exists with different hash `{hash}`",
                        snapshot.snapshot_id
                    ),
                ));
            }
        } else {
            let plan = build_publish_plan(snapshot, self.dialect, false, 0, activated_at)?;
            self.apply_plan(executor, &plan)?;
            inserted = true;
        }
        if activate {
            let _ = self.activate_in_transaction(
                executor,
                &snapshot.scope,
                &snapshot.snapshot_id,
                ActivationCasExpectation::Any,
                activated_at,
                migration,
            )?;
        }
        Ok(inserted)
    }

    fn validate_activation_compatibility<T: SemanticSqlExecutor>(
        &self,
        executor: &mut T,
        snapshot: &SemanticCatalogSnapshot,
        migration: Option<&crate::migration::MigrationExecutionReceipt>,
    ) -> SemanticResult<Option<SemanticCatalogSnapshot>> {
        let active = self.load_active_snapshot(executor, &snapshot.scope)?;
        match &active {
            Some(active) => {
                if active.snapshot_id != snapshot.snapshot_id
                    || active.content_hash != snapshot.content_hash
                {
                    let report = crate::compat::check_snapshot_compatibility(active, snapshot);
                    if !report.compatible() {
                        match migration {
                            Some(receipt) => {
                                crate::migration::validate_migration_receipt(
                                    active, snapshot, receipt,
                                )?;
                            }
                            None => {
                                return Err(SemanticError::new(
                                    "semantic_compat",
                                    format!(
                                        "breaking semantic changes prevent activating snapshot `{}` over `{}`: {}",
                                        snapshot.snapshot_id,
                                        active.snapshot_id,
                                        report.summary()
                                    ),
                                ));
                            }
                        }
                    } else if let Some(receipt) = migration {
                        crate::migration::validate_migration_receipt(active, snapshot, receipt)?;
                    }
                }
            }
            None => {
                if migration.is_some() {
                    return Err(SemanticError::new(
                        "semantic_migration",
                        "migration execution receipt requires an active previous snapshot",
                    ));
                }
            }
        }
        Ok(active)
    }

    fn activate_in_transaction<T: SemanticSqlExecutor>(
        &self,
        executor: &mut T,
        scope: &str,
        snapshot_id: &str,
        expectation: ActivationCasExpectation,
        activated_at: &str,
        migration: Option<&crate::migration::MigrationExecutionReceipt>,
    ) -> SemanticResult<ActivationOutcome> {
        if scope.trim().is_empty() || scope.len() > 128 {
            return Err(activation_err(
                "activation scope must be 1..=128 characters",
            ));
        }
        if snapshot_id.trim().is_empty() {
            return Err(activation_err("activation snapshot_id must be non-empty"));
        }
        let Some(snapshot_hash) = self.snapshot_hash(executor, snapshot_id)? else {
            return Err(activation_err(format!(
                "snapshot `{snapshot_id}` has not been published"
            )));
        };
        let Some(target_snapshot) = self.load_snapshot(executor, snapshot_id)? else {
            return Err(activation_err(format!(
                "snapshot `{snapshot_id}` document is unavailable"
            )));
        };
        if target_snapshot.snapshot_id != snapshot_id
            || target_snapshot.content_hash != snapshot_hash
        {
            return Err(activation_err(format!(
                "snapshot `{snapshot_id}` metadata/content hash mismatch"
            )));
        }
        if target_snapshot.scope != scope {
            return Err(activation_err(format!(
                "snapshot `{snapshot_id}` belongs to scope `{}` not `{scope}`",
                target_snapshot.scope
            )));
        }
        let active_record = self.active_record(executor, scope)?;
        let active_snapshot = match self.load_active_snapshot(executor, scope)? {
            Some(active) if active_record.is_some() => Some(active),
            None if active_record.is_none() => None,
            _ => {
                return Err(activation_err(format!(
                    "active pointer for scope `{scope}` is inconsistent"
                )))
            }
        };
        if let (Some(active), Some(record)) = (&active_snapshot, &active_record) {
            if active.snapshot_id == snapshot_id {
                if active.content_hash != snapshot_hash {
                    return Err(activation_err(format!(
                        "active snapshot `{snapshot_id}` has conflicting content hash"
                    )));
                }
                return Ok(ActivationOutcome {
                    scope: scope.to_string(),
                    snapshot_id: snapshot_id.to_string(),
                    content_hash: snapshot_hash,
                    activated: false,
                    replayed: true,
                    previous_epoch: Some(record.epoch),
                    epoch: record.epoch,
                    activated_at: activated_at.to_string(),
                    attempts: 0,
                });
            }
        }
        match expectation {
            ActivationCasExpectation::Any => {}
            ActivationCasExpectation::None => {
                if active_record.is_some() {
                    return Err(activation_conflict_err(format!(
                        "scope `{scope}` already has an active snapshot"
                    )));
                }
            }
            ActivationCasExpectation::Epoch(expected) => match &active_record {
                Some(record) if record.epoch == expected => {}
                Some(record) => {
                    return Err(activation_conflict_err(format!(
                        "scope `{scope}` active epoch is {}, expected {expected}",
                        record.epoch
                    )))
                }
                None => {
                    return Err(activation_conflict_err(format!(
                        "scope `{scope}` has no active snapshot, expected epoch {expected}"
                    )))
                }
            },
        }
        if let Some(active) = &active_snapshot {
            let report = crate::compat::check_snapshot_compatibility(active, &target_snapshot);
            if !report.compatible() {
                match migration {
                    Some(receipt) => {
                        crate::migration::validate_migration_receipt(
                            active,
                            &target_snapshot,
                            receipt,
                        )?;
                    }
                    None => {
                        return Err(SemanticError::new(
                            "semantic_compat",
                            format!(
                                "breaking semantic changes prevent activating snapshot `{}` over `{}`: {}",
                                snapshot_id,
                                active.snapshot_id,
                                report.summary()
                            ),
                        ));
                    }
                }
            } else if let Some(receipt) = migration {
                crate::migration::validate_migration_receipt(
                    active,
                    &target_snapshot,
                    receipt,
                )?;
            }
        } else if migration.is_some() {
            return Err(SemanticError::new(
                "semantic_migration",
                "migration execution receipt requires an active previous snapshot",
            ));
        }
        let previous_epoch = active_record.as_ref().map(|record| record.epoch);
        let epoch = previous_epoch.map(|epoch| epoch + 1).unwrap_or(1);
        if let Some(record) = &active_record {
            let statement = activation_cas_update_statement(
                self.dialect,
                scope,
                snapshot_id,
                epoch,
                activated_at,
                record.epoch,
            );
            let affected = executor.execute(&statement.sql, &statement.params)?;
            if affected != 1 {
                return Err(activation_conflict_err(format!(
                    "scope `{scope}` activation CAS failed: expected epoch {} was concurrently changed",
                    record.epoch
                )));
            }
        } else {
            let statement =
                activation_insert_statement(self.dialect, scope, snapshot_id, epoch, activated_at);
            let affected = executor
                .execute(&statement.sql, &statement.params)
                .map_err(|error| {
                    activation_conflict_err(format!(
                        "scope `{scope}` concurrent activation insert failed: {}",
                        error.message
                    ))
                })?;
            if affected != 1 {
                return Err(activation_conflict_err(format!(
                    "scope `{scope}` activation insert was not applied"
                )));
            }
        }
        Ok(ActivationOutcome {
            scope: scope.to_string(),
            snapshot_id: snapshot_id.to_string(),
            content_hash: snapshot_hash,
            activated: true,
            replayed: false,
            previous_epoch,
            epoch,
            activated_at: activated_at.to_string(),
            attempts: 0,
        })
    }

    /// Compare-and-swap activation of an already-published snapshot.  Runs in
    /// an explicit transaction and fails closed with
    /// `semantic_activation_conflict` when the expected epoch/no-active state
    /// changed concurrently.  Re-activating the already active snapshot is an
    /// idempotent replay (`replayed=true`, no epoch bump).
    pub fn activate_snapshot_cas<E: SemanticSqlExecutor>(
        &self,
        executor: &mut E,
        scope: &str,
        snapshot_id: &str,
        expectation: ActivationCasExpectation,
        activated_at: &str,
    ) -> SemanticResult<ActivationOutcome> {
        self.activate_snapshot_cas_inner(
            executor,
            scope,
            snapshot_id,
            expectation,
            activated_at,
            None,
        )
    }

    /// Compare-and-swap activation authorized by an explicit migration
    /// execution receipt for breaking changes.
    pub fn activate_snapshot_with_migration_cas<E: SemanticSqlExecutor>(
        &self,
        executor: &mut E,
        scope: &str,
        snapshot_id: &str,
        receipt: &crate::migration::MigrationExecutionReceipt,
        expectation: ActivationCasExpectation,
        activated_at: &str,
    ) -> SemanticResult<ActivationOutcome> {
        self.activate_snapshot_cas_inner(
            executor,
            scope,
            snapshot_id,
            expectation,
            activated_at,
            Some(receipt),
        )
    }

    fn activate_snapshot_cas_inner<E: SemanticSqlExecutor>(
        &self,
        executor: &mut E,
        scope: &str,
        snapshot_id: &str,
        expectation: ActivationCasExpectation,
        activated_at: &str,
        migration: Option<&crate::migration::MigrationExecutionReceipt>,
    ) -> SemanticResult<ActivationOutcome> {
        let mut transaction = SemanticTransaction::begin(executor)
            .map_err(|error| activation_err(format!("begin activation transaction: {}", error.message)))?;
        let mut outcome = match self.activate_in_transaction(
            &mut transaction,
            scope,
            snapshot_id,
            expectation,
            activated_at,
            migration,
        ) {
            Ok(outcome) => outcome,
            Err(error) => {
                let _ = transaction.rollback();
                return Err(error);
            }
        };
        transaction
            .commit()
            .map_err(|error| activation_err(format!("commit activation transaction: {}", error.message)))?;
        outcome.attempts = 1;
        Ok(outcome)
    }

    /// Bounded idempotent activation retry.  Conflict failures retry until
    /// `options.max_attempts`; replaying an already-active target returns
    /// `replayed=true`, and successful activation returns the attempt count.
    pub fn activate_snapshot_idempotent<E: SemanticSqlExecutor>(
        &self,
        executor: &mut E,
        scope: &str,
        snapshot_id: &str,
        expectation: ActivationCasExpectation,
        activated_at: &str,
        options: ActivationRetryOptions,
    ) -> SemanticResult<ActivationOutcome> {
        if options.max_attempts == 0 {
            return Err(activation_err("activation max_attempts must be >= 1"));
        }
        let mut last_conflict = None;
        for attempt in 1..=options.max_attempts {
            match self.activate_snapshot_cas(
                executor,
                scope,
                snapshot_id,
                expectation,
                activated_at,
            ) {
                Ok(mut outcome) => {
                    outcome.attempts = attempt;
                    return Ok(outcome);
                }
                Err(error) if error.code == "semantic_activation_conflict" => {
                    last_conflict = Some(error);
                }
                Err(error) => return Err(error),
            }
        }
        Err(last_conflict.unwrap_or_else(|| {
            activation_conflict_err("activation retry exhausted without result")
        }))
    }

    /// Explicit activation of an already-published snapshot (transactional,
    /// CAS against the active epoch observed inside the transaction).
    pub fn activate_snapshot<E: SemanticSqlExecutor>(
        &self,
        executor: &mut E,
        scope: &str,
        snapshot_id: &str,
        activated_at: &str,
    ) -> SemanticResult<ActivationOutcome> {
        self.activate_snapshot_cas(
            executor,
            scope,
            snapshot_id,
            ActivationCasExpectation::Any,
            activated_at,
        )
    }

    /// Explicit activation with a migration execution receipt.
    pub fn activate_snapshot_with_migration<E: SemanticSqlExecutor>(
        &self,
        executor: &mut E,
        scope: &str,
        snapshot_id: &str,
        activated_at: &str,
        receipt: &crate::migration::MigrationExecutionReceipt,
    ) -> SemanticResult<ActivationOutcome> {
        self.activate_snapshot_with_migration_cas(
            executor,
            scope,
            snapshot_id,
            receipt,
            ActivationCasExpectation::Any,
            activated_at,
        )
    }

    fn sync_snapshot_inner_legacy<E: SemanticSqlExecutor>(
        &self,
        executor: &mut E,
        snapshot: &SemanticCatalogSnapshot,
        activate: bool,
        activated_at: &str,
        migration: Option<&crate::migration::MigrationExecutionReceipt>,
    ) -> SemanticResult<bool> {
        if migration.is_some() && !activate {
            return Err(SemanticError::new(
                "semantic_migration",
                "migration execution receipt requires activate=true",
            ));
        }
        if activate {
            let active = self.load_active_snapshot(executor, &snapshot.scope)?;
            match &active {
                Some(active) => {
                    if active.snapshot_id != snapshot.snapshot_id
                        || active.content_hash != snapshot.content_hash
                    {
                        let report =
                            crate::compat::check_snapshot_compatibility(active, snapshot);
                        if !report.compatible() {
                            match migration {
                                Some(receipt) => {
                                    crate::migration::validate_migration_receipt(
                                        active, snapshot, receipt,
                                    )?;
                                }
                                None => {
                                    return Err(SemanticError::new(
                                        "semantic_compat",
                                        format!(
                                            "breaking semantic changes prevent activating snapshot `{}` over `{}`: {}",
                                            snapshot.snapshot_id,
                                            active.snapshot_id,
                                            report.summary()
                                        ),
                                    ));
                                }
                            }
                        } else if let Some(receipt) = migration {
                            crate::migration::validate_migration_receipt(
                                active, snapshot, receipt,
                            )?;
                        }
                    }
                }
                None => {
                    if migration.is_some() {
                        return Err(SemanticError::new(
                            "semantic_migration",
                            "migration execution receipt requires an active previous snapshot",
                        ));
                    }
                }
            }
        }
        let existing = self.snapshot_hash(executor, &snapshot.snapshot_id)?;
        let mut inserted = false;
        if let Some(hash) = existing {
            if hash != snapshot.content_hash {
                return Err(SemanticError::new(
                    "semantic_store",
                    format!(
                        "snapshot `{}` already exists with different hash `{hash}`",
                        snapshot.snapshot_id
                    ),
                ));
            }
        } else {
            let epoch = if activate {
                self.active_record(executor, &snapshot.scope)?
                    .map(|record| record.epoch + 1)
                    .unwrap_or(1)
            } else {
                0
            };
            let plan = build_publish_plan(snapshot, self.dialect, activate, epoch, activated_at)?;
            self.apply_plan(executor, &plan)?;
            inserted = true;
        }
        if activate && !inserted {
            let existing_active = self.active_record(executor, &snapshot.scope)?;
            if existing_active
                .as_ref()
                .is_some_and(|record| record.snapshot_id == snapshot.snapshot_id)
            {
                return Ok(false);
            }
            let epoch = existing_active
                .map(|record| record.epoch + 1)
                .unwrap_or(1);
            let activation = activation_statement(
                self.dialect,
                &snapshot.scope,
                &snapshot.snapshot_id,
                epoch,
                activated_at,
            );
            executor.execute(&activation.sql, &activation.params)?;
        }
        Ok(inserted)
    }

    /// Sync a directory through compile + DB meta schema write.
    pub fn sync_directory<E: SemanticSqlExecutor>(
        &self,
        executor: &mut E,
        root: impl AsRef<std::path::Path>,
        scope: &str,
        activate: bool,
        activated_at: &str,
    ) -> SemanticResult<(SemanticCatalogSnapshot, bool)> {
        let snapshot = crate::compile_directory(root, scope)?;
        self.ensure_schema(executor)?;
        let inserted = self.sync_snapshot(executor, &snapshot, activate, activated_at)?;
        Ok((snapshot, inserted))
    }

    /// Compile a directory and explicitly authorize breaking-change activation
    /// with a migration execution receipt.
    pub fn sync_directory_with_migration<E: SemanticSqlExecutor>(
        &self,
        executor: &mut E,
        root: impl AsRef<std::path::Path>,
        scope: &str,
        migration: &crate::migration::MigrationExecutionReceipt,
        activate: bool,
        activated_at: &str,
    ) -> SemanticResult<(SemanticCatalogSnapshot, bool)> {
        let snapshot = crate::compile_directory(root, scope)?;
        self.ensure_schema(executor)?;
        let inserted = self.sync_snapshot_with_migration(
            executor,
            &snapshot,
            migration,
            activate,
            activated_at,
        )?;
        Ok((snapshot, inserted))
    }
}

/// Small helper to attach snapshot provenance/source override in tests or
/// custom loaders that emit custom `Value` classes (currently JSON documents
/// are produced by `json_text`; this function validates parseability).
pub fn parse_snapshot_document(document: &str) -> SemanticResult<SemanticCatalogSnapshot> {
    serde_json::from_str(document)
        .map_err(|error| SemanticError::new("semantic_store", format!("decode snapshot: {error}")))
}

/// Convenience helper for callers building a meta schema plan from a raw JSON
/// value document (used by admin/import tooling; value is never interpreted as
/// SQL).
pub fn document_from_value(value: &Value) -> SemanticResult<String> {
    serde_json::to_string(value)
        .map_err(|error| SemanticError::new("semantic_store", format!("encode document: {error}")))
}
