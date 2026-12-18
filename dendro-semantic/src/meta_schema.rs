//! Versioned database meta-schema upgrade planning and explicit executor.
//!
//! `META_SCHEMA_VERSION` describes the semantic meta schema installed by
//! [`crate::meta_store::ensure_schema_statements`].  Upgrading an existing
//! database is an explicit operation: this module produces a deterministic
//! upgrade plan, validates compatibility before and after migration, executes
//! it in an explicit `SemanticTransaction`, and makes repeated application
//! idempotent.  Snapshot sync/activation never upgrades the meta schema
//! implicitly.

use dendro_ir::channel::Dialect;
use dendro_aef::semantic::SemanticCatalogSnapshot;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::error::{SemanticError, SemanticResult};
use crate::meta_store::{
    is_missing_table_error, meta_schema_table_statement, meta_schema_version_statement,
    MetaSqlStatement, SemanticSqlExecutor, SqlMetaStore, SqlParam, META_SCHEMA_VERSION,
    TABLE_ACTIVE, TABLE_META_SCHEMA, TABLE_SNAPSHOT,
};
use crate::transaction::SemanticTransaction;

fn meta_err(message: impl Into<String>) -> SemanticError {
    SemanticError::new("semantic_meta_schema", message)
}

/// Pure compatibility check for a meta-schema version transition.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MetaSchemaCompatibilityReport {
    pub from_version: u32,
    pub to_version: u32,
    pub compatible: bool,
    pub checks: Vec<String>,
    pub issues: Vec<String>,
}

impl MetaSchemaCompatibilityReport {
    pub fn summary(&self) -> String {
        if self.compatible {
            self.checks.join("; ")
        } else {
            self.issues.join("; ")
        }
    }
}

/// Check whether a meta-schema version transition is supported.
pub fn check_meta_schema_compatibility(
    from_version: u32,
    to_version: u32,
) -> MetaSchemaCompatibilityReport {
    let mut checks = Vec::new();
    let mut issues = Vec::new();
    if from_version == 0 {
        issues.push("source meta-schema version must be >= 1".to_string());
    } else {
        checks.push(format!(
            "source meta-schema version {from_version} is recognized"
        ));
    }
    if to_version == 0 {
        issues.push("target meta-schema version must be >= 1".to_string());
    } else if to_version > META_SCHEMA_VERSION {
        issues.push(format!(
            "target meta-schema version {to_version} is newer than supported version {META_SCHEMA_VERSION}"
        ));
    } else {
        checks.push(format!(
            "target meta-schema version {to_version} is supported (max {META_SCHEMA_VERSION})"
        ));
    }
    if from_version > to_version {
        issues.push(format!(
            "meta-schema downgrade from version {from_version} to {to_version} is not supported"
        ));
    } else if from_version == to_version {
        checks.push("meta-schema is already at the target version (no-op)".to_string());
    } else if from_version == 1 && to_version == 2 {
        checks.push(
            "upgrade path 1 -> 2 adds dendro_semantic_meta_schema version registry".to_string(),
        );
    } else if from_version > 0 && to_version > from_version {
        issues.push(format!(
            "no supported meta-schema upgrade step from version {from_version} to {to_version}"
        ));
    }
    MetaSchemaCompatibilityReport {
        from_version,
        to_version,
        compatible: issues.is_empty(),
        checks,
        issues,
    }
}

/// One version step in a meta-schema upgrade plan.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MetaSchemaUpgradeStep {
    pub from_version: u32,
    pub to_version: u32,
    pub description: String,
    pub statements: Vec<MetaSqlStatement>,
}

/// Deterministic explicit meta-schema upgrade plan.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MetaSchemaUpgradePlan {
    pub dialect: Dialect,
    pub from_version: u32,
    pub to_version: u32,
    pub steps: Vec<MetaSchemaUpgradeStep>,
    pub statements: Vec<MetaSqlStatement>,
    pub plan_hash: String,
}

/// Data compatibility summary gathered before/after explicit upgrade.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct MetaSchemaDataReport {
    pub snapshot_count: usize,
    pub active_scope_count: usize,
}

/// Receipt returned by explicit meta-schema upgrade execution.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MetaSchemaUpgradeReceipt {
    pub dialect: Dialect,
    pub from_version: u32,
    pub to_version: u32,
    pub applied: bool,
    pub replayed: bool,
    pub statements_executed: usize,
    pub plan_hash: String,
    pub applied_at: String,
    pub preflight_snapshots: usize,
    pub postflight_snapshots: usize,
    pub preflight_active_scopes: usize,
    pub postflight_active_scopes: usize,
    pub compatibility: MetaSchemaCompatibilityReport,
}

fn meta_schema_plan_hash(
    dialect: Dialect,
    from_version: u32,
    to_version: u32,
    steps: &[MetaSchemaUpgradeStep],
) -> String {
    let canonical = serde_json::json!({
        "dialect": dialect.name(),
        "from_version": from_version,
        "to_version": to_version,
        "steps": steps,
    });
    let json = serde_json::to_vec(&canonical).unwrap_or_default();
    let digest = Sha256::digest(&json);
    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// Build a deterministic explicit meta-schema upgrade plan.
pub fn plan_meta_schema_upgrade(
    dialect: Dialect,
    from_version: u32,
    to_version: u32,
    applied_at: &str,
) -> SemanticResult<MetaSchemaUpgradePlan> {
    if applied_at.trim().is_empty() {
        return Err(meta_err(
            "meta-schema upgrade requires non-empty applied_at",
        ));
    }
    let compatibility = check_meta_schema_compatibility(from_version, to_version);
    if !compatibility.compatible {
        return Err(meta_err(format!(
            "incompatible meta-schema upgrade {from_version} -> {to_version}: {}",
            compatibility.summary()
        )));
    }
    let mut steps = Vec::new();
    if from_version == 1 && to_version == 2 {
        let mut statements = vec![meta_schema_table_statement()];
        statements.push(meta_schema_version_statement(
            dialect, to_version, applied_at,
        ));
        steps.push(MetaSchemaUpgradeStep {
            from_version,
            to_version,
            description: "add dendro_semantic_meta_schema version registry".to_string(),
            statements,
        });
    }
    let statements: Vec<MetaSqlStatement> = steps
        .iter()
        .flat_map(|step| step.statements.iter().cloned())
        .collect();
    let plan_hash = meta_schema_plan_hash(dialect, from_version, to_version, &steps);
    Ok(MetaSchemaUpgradePlan {
        dialect,
        from_version,
        to_version,
        steps,
        statements,
        plan_hash,
    })
}

/// Validate that stored snapshots/active pointers are readable and internally
/// consistent.  Used as the pre/post migration compatibility gate.
pub fn validate_meta_schema_data<E: SemanticSqlExecutor>(
    executor: &mut E,
) -> SemanticResult<MetaSchemaDataReport> {
    let snapshot_sql =
        format!("SELECT snapshot_id, scope, content_hash, document FROM {TABLE_SNAPSHOT}");
    let rows = executor
        .query(&snapshot_sql, &[])
        .map_err(|error| meta_err(format!("read meta snapshots: {}", error.message)))?;
    let mut snapshot_scopes = std::collections::BTreeMap::new();
    let mut snapshot_count = 0usize;
    for row in 0..rows.rows.len() {
        let snapshot_id = rows
            .cell(row, "snapshot_id")
            .ok_or_else(|| meta_err("snapshot row missing snapshot_id"))?;
        let scope = rows
            .cell(row, "scope")
            .ok_or_else(|| meta_err("snapshot row missing scope"))?;
        let content_hash = rows
            .cell(row, "content_hash")
            .ok_or_else(|| meta_err("snapshot row missing content_hash"))?;
        let document = rows
            .cell(row, "document")
            .ok_or_else(|| meta_err("snapshot row missing document"))?;
        let snapshot: SemanticCatalogSnapshot = serde_json::from_str(document).map_err(|error| {
            meta_err(format!(
                "snapshot `{snapshot_id}` document is not compatible with current snapshot format: {error}"
            ))
        })?;
        if snapshot.snapshot_id != snapshot_id {
            return Err(meta_err(format!(
                "snapshot row id `{snapshot_id}` does not match document id `{}`",
                snapshot.snapshot_id
            )));
        }
        if snapshot.scope != scope {
            return Err(meta_err(format!(
                "snapshot `{snapshot_id}` row scope `{scope}` does not match document scope `{}`",
                snapshot.scope
            )));
        }
        if snapshot.content_hash != content_hash {
            return Err(meta_err(format!(
                "snapshot `{snapshot_id}` row content hash `{content_hash}` does not match document hash `{}`",
                snapshot.content_hash
            )));
        }
        let computed = crate::compile::snapshot_content_hash(&snapshot);
        if computed != content_hash {
            return Err(meta_err(format!(
                "snapshot `{snapshot_id}` content hash `{content_hash}` does not match recomputed hash `{computed}`"
            )));
        }
        snapshot_scopes.insert(snapshot_id.to_string(), scope.to_string());
        snapshot_count += 1;
    }
    let active_sql = format!("SELECT scope, snapshot_id, epoch FROM {TABLE_ACTIVE}");
    let active_rows = executor
        .query(&active_sql, &[])
        .map_err(|error| meta_err(format!("read active meta pointers: {}", error.message)))?;
    let mut active_scope_count = 0usize;
    for row in 0..active_rows.rows.len() {
        let scope = active_rows
            .cell(row, "scope")
            .ok_or_else(|| meta_err("active row missing scope"))?;
        let snapshot_id = active_rows
            .cell(row, "snapshot_id")
            .ok_or_else(|| meta_err("active row missing snapshot_id"))?;
        let epoch = active_rows
            .cell(row, "epoch")
            .ok_or_else(|| meta_err("active row missing epoch"))?
            .parse::<i64>()
            .map_err(|_| meta_err(format!("active scope `{scope}` has invalid epoch")))?;
        if epoch < 1 {
            return Err(meta_err(format!(
                "active scope `{scope}` has invalid epoch {epoch}"
            )));
        }
        let Some(snapshot_scope) = snapshot_scopes.get(snapshot_id) else {
            return Err(meta_err(format!(
                "active scope `{scope}` points at missing snapshot `{snapshot_id}`"
            )));
        };
        if snapshot_scope != scope {
            return Err(meta_err(format!(
                "active scope `{scope}` points at snapshot `{snapshot_id}` belonging to scope `{snapshot_scope}`"
            )));
        }
        active_scope_count += 1;
    }
    Ok(MetaSchemaDataReport {
        snapshot_count,
        active_scope_count,
    })
}

impl SqlMetaStore {
    /// Read the stored meta-schema version; `None` represents a legacy v1
    /// schema without the version registry (or a fresh unregistered schema).
    pub fn meta_schema_version<E: SemanticSqlExecutor>(
        &self,
        executor: &mut E,
    ) -> SemanticResult<Option<u32>> {
        let placeholder = match self.dialect {
            Dialect::Pg => "$1",
            _ => "?",
        };
        let sql =
            format!("SELECT schema_version FROM {TABLE_META_SCHEMA} WHERE id = {placeholder}");
        let rows = match executor.query(&sql, &[SqlParam::Int(1)]) {
            Ok(rows) => rows,
            Err(error) if is_missing_table_error(&error.message) => return Ok(None),
            Err(error) => return Err(error),
        };
        let Some(text) = rows.first_cell("schema_version") else {
            return Ok(None);
        };
        let version = text.parse::<u32>().map_err(|_| {
            meta_err(format!(
                "stored meta-schema version `{text}` is not a valid version"
            ))
        })?;
        Ok(Some(version))
    }

    /// Execute an explicit meta-schema upgrade to `target_version` in one
    /// transaction with pre/post data compatibility checks.  Re-running an
    /// already-applied target version replays idempotently (`replayed=true`).
    pub fn upgrade_meta_schema<E: SemanticSqlExecutor>(
        &self,
        executor: &mut E,
        target_version: u32,
        applied_at: &str,
    ) -> SemanticResult<MetaSchemaUpgradeReceipt> {
        let mut transaction = SemanticTransaction::begin(executor).map_err(|error| {
            meta_err(format!(
                "begin meta-schema upgrade transaction: {}",
                error.message
            ))
        })?;
        let result =
            self.upgrade_meta_schema_in_transaction(&mut transaction, target_version, applied_at);
        match result {
            Ok(receipt) => {
                transaction.commit().map_err(|error| {
                    meta_err(format!(
                        "commit meta-schema upgrade transaction: {}",
                        error.message
                    ))
                })?;
                Ok(receipt)
            }
            Err(error) => {
                let _ = transaction.rollback();
                Err(error)
            }
        }
    }

    /// Upgrade to the current [`META_SCHEMA_VERSION`].
    pub fn upgrade_meta_schema_to_current<E: SemanticSqlExecutor>(
        &self,
        executor: &mut E,
        applied_at: &str,
    ) -> SemanticResult<MetaSchemaUpgradeReceipt> {
        self.upgrade_meta_schema(executor, META_SCHEMA_VERSION, applied_at)
    }

    fn upgrade_meta_schema_in_transaction<T: SemanticSqlExecutor>(
        &self,
        executor: &mut T,
        target_version: u32,
        applied_at: &str,
    ) -> SemanticResult<MetaSchemaUpgradeReceipt> {
        let detected = self.meta_schema_version(executor)?;
        let from_version = detected.unwrap_or(1);
        let compatibility = check_meta_schema_compatibility(from_version, target_version);
        if !compatibility.compatible {
            return Err(meta_err(format!(
                "incompatible meta-schema upgrade {from_version} -> {target_version}: {}",
                compatibility.summary()
            )));
        }
        let preflight = validate_meta_schema_data(executor)?;
        let plan =
            plan_meta_schema_upgrade(self.dialect, from_version, target_version, applied_at)?;
        if from_version == target_version {
            return Ok(MetaSchemaUpgradeReceipt {
                dialect: self.dialect,
                from_version,
                to_version: target_version,
                applied: false,
                replayed: true,
                statements_executed: 0,
                plan_hash: plan.plan_hash,
                applied_at: applied_at.to_string(),
                preflight_snapshots: preflight.snapshot_count,
                postflight_snapshots: preflight.snapshot_count,
                preflight_active_scopes: preflight.active_scope_count,
                postflight_active_scopes: preflight.active_scope_count,
                compatibility,
            });
        }
        for statement in &plan.statements {
            executor.execute(&statement.sql, &statement.params)?;
        }
        let stored_version = self.meta_schema_version(executor)?;
        if stored_version != Some(target_version) {
            return Err(meta_err(format!(
                "meta-schema post-upgrade version is {stored_version:?}, expected {target_version}"
            )));
        }
        let postflight = validate_meta_schema_data(executor)?;
        if postflight.snapshot_count != preflight.snapshot_count
            || postflight.active_scope_count != preflight.active_scope_count
        {
            return Err(meta_err(format!(
                "meta-schema upgrade changed stored semantic data counts: snapshots {}->{}, active scopes {}->{}",
                preflight.snapshot_count,
                postflight.snapshot_count,
                preflight.active_scope_count,
                postflight.active_scope_count
            )));
        }
        Ok(MetaSchemaUpgradeReceipt {
            dialect: self.dialect,
            from_version,
            to_version: target_version,
            applied: true,
            replayed: false,
            statements_executed: plan.statements.len(),
            plan_hash: plan.plan_hash,
            applied_at: applied_at.to_string(),
            preflight_snapshots: preflight.snapshot_count,
            postflight_snapshots: postflight.snapshot_count,
            preflight_active_scopes: preflight.active_scope_count,
            postflight_active_scopes: postflight.active_scope_count,
            compatibility,
        })
    }
}
