//! `dendro-semantic`: text semantic declarations -> compiled semantic IR ->
//! versioned database meta schema.
//!
//! - Text configuration directories contain strict YAML/JSON declarations
//!   (`Entity`, `Aggregate`, `View`, `Extension`, `Binding`, `Policy`, `Type`).
//! - [`compile_directory`] parses, links, validates and content-addresses an
//!   immutable [`dendro_aef::semantic::SemanticCatalogSnapshot`].
//! - [`meta_store`] defines a dialect-neutral versioned meta schema and
//!   publish/load plans executed through [`meta_store::SemanticSqlExecutor`];
//!   syncing declarations never performs DDL against business tables.
//! - [`provider::InMemorySemanticProvider`] implements the IR
//!   `SemanticProvider` trait over a snapshot regardless of where the
//!   snapshot was stored.

pub mod aggregate_write;
pub mod api_projection;
pub mod cli;
pub mod compat;
pub mod cutover;
pub mod compile;
pub mod constraints;
pub mod dml;
pub mod draft;
pub mod dictionary;
pub mod draft_store;
mod declaration;
mod error;
mod expr;
pub mod import_export_job;
pub mod index_hints;
pub mod masking;
pub mod materialization;
pub mod meta_schema;
pub mod meta_store;
pub mod migration;
pub mod migration_batch;
pub mod package;
pub mod provider;
pub mod provider_composition;
pub mod rls_deployment;
pub mod schema;
pub mod search;
pub mod search_engine;
pub mod state_machine;
pub mod storage;
pub mod transaction;

pub use aggregate_write::{AggregateWriteOutcome, AggregateWriteRuntime};
pub use api_projection::{
    api_projection_hash, build_api_projection, render_openapi_document, render_openapi_json,
    render_ui_metadata_json, validate_api_projection,
};
pub use cutover::{
    CutoverOrchestrator, CutoverStage, CutoverTarget, CutoverTransition, FileCutoverTarget,
    MemoryCutoverTarget,
};
pub use compat::{
    build_migration_plan, check_snapshot_compatibility, ChangeSeverity, CompatibilityReport,
    MigrationPlan, MigrationStep, SemanticChange,
};
pub use compile::compile_directory;
pub use dml::{DmlExecutionResult, SemanticDmlExecutor};
pub use draft::{CommittedAggregateRecord, DraftManager};
pub use constraints::{ConstraintReport, ConstraintViolation, ValueConstraintValidator};
pub use dictionary::DictionaryRuntime;
pub use draft_store::{FileDraftStore, DRAFT_STORE_FORMAT_VERSION, DRAFT_STORE_LOCK_FILE, DRAFT_STORE_STATE_FILE};
pub use import_export_job::{
    FileAsyncJobStore, ImportBatchSink, ImportRecord, MemoryImportSink, AsyncJobRunOptions,
    ASYNC_JOB_AUDIT_FILE, ASYNC_JOB_CHECKPOINT_FILE, ASYNC_JOB_LOCK_FILE,
};
pub use dendro_aef::import_export_job::{
    async_job_spec_hash, validate_async_job_spec, AsyncJobAuditEvent, AsyncJobFailurePolicy,
    AsyncJobKind, AsyncJobProgress, AsyncJobReceipt, AsyncJobSpec, AsyncJobStatus,
    AsyncJobReceipt as AsyncJobOutcomeReceipt, ImportFieldMapping, ImportFormat,
    ASYNC_JOB_CHECKPOINT_FORMAT_VERSION, ASYNC_JOB_SPEC_VERSION,
};
pub use index_hints::{
    resolve_entity_index_hints_from_provider, resolve_entity_index_hints_in_scope_from_provider,
    resolve_index_hints, resolve_index_hints_from_provider, IndexHintProvenance,
    PhysicalIndexProvenance,
};
pub use masking::{apply_mask_value, apply_read_masks, mask_for_policies};
pub use materialization::{
    execute_file_export, execute_materialization_sql, materialization_plan_hash,
    parse_materialization_target, plan_materialization, rollback_file_export,
    validate_materialization_plan, MaterializationReceipt, MaterializationRequest,
    MaterializationRollbackReceipt,
};
pub use error::{SemanticError, SemanticResult};
pub use meta_schema::{
    check_meta_schema_compatibility, plan_meta_schema_upgrade, validate_meta_schema_data,
    MetaSchemaCompatibilityReport, MetaSchemaDataReport, MetaSchemaUpgradePlan,
    MetaSchemaUpgradeReceipt, MetaSchemaUpgradeStep,
};
pub use meta_store::{
    activation_cas_update_statement, activation_insert_statement, activation_statement,
    build_publish_plan, ensure_schema_statements, meta_schema_table_statement,
    meta_schema_version_statement, parse_snapshot_document, ActivationCasExpectation,
    ActivationOutcome, ActivationRetryOptions, ActiveSnapshotRecord, MetaPublishPlan,
    MetaSqlStatement, SemanticSqlExecutor, SqlMetaStore, SqlParam, SqlRows, META_SCHEMA_VERSION,
    TABLE_META_SCHEMA,
};
pub use migration::{
    execute_migration, validate_migration_receipt, MigrationAction, MigrationActionKind,
    MigrationExecutionReceipt, MigrationOutcome, MigrationReceiptStep, MigrationRecord,
};
pub use migration_batch::{
    FileMigrationBatchStore, MigrationBatchAuditEvent, MigrationBatchOptions,
    MigrationBatchOutcome, MigrationBatchProgress, MigrationBatchStatus,
    MigrationFailurePolicy, MIGRATION_AUDIT_FILE, MIGRATION_BATCH_FORMAT_VERSION,
    MIGRATION_CHECKPOINT_FILE, MIGRATION_LOCK_FILE, MIGRATION_TARGET_FILE,
};
pub use package::{
    ActionOutcome, PackageEvaluation, PackageRuntime, PackageWriteEvaluation, RuleEvaluation,
};
pub use provider::{InMemorySemanticProvider, PinnedSemanticProvider};
pub use provider_composition::{
    begin_fixed_snapshot_provider, single_semantic_layer, CompositeObservabilityProvider,
    CompositeSemanticProvider, FixedSnapshotSemanticProvider, ObservabilityProviderLayer,
    PinnedCompositeSemanticProvider, RuntimeProviderComposition, RuntimeProviderTransaction,
    SemanticProviderLayer, StorageSemanticProvider,
};
pub use rls_deployment::{execute_rls_deployment, plan_rls_deployment, RlsDeploymentOptions};
pub use schema::{
    declaration_json_schema, schema_definition_properties, snapshot_json_schema,
    validate_declaration, validate_json_schema, validate_snapshot_document,
};
pub use search::{MemorySearchDocument, MemorySearchProvider};
pub use search_engine::{
    ElasticsearchSearchConfig, ElasticsearchSearchProvider, FileSearchSyncStore,
    SearchIndexSyncExecutor,
};
pub use state_machine::{
    ApprovalRequest, ApprovalRequestStatus, StateMachineAuditEvent, StateMachineRuntime,
    TransitionOutcome, TransitionStatus,
};
pub use storage::{
    SemanticStorageAdapter, SnapshotSummary, StorageActiveRecord, StorageSyncOutcome,
    SyncAuditEvent,
};
pub use transaction::{FileRecordVersionStore, SemanticTransaction};

pub use dendro_aef::semantic::{
    AggregateDef, AggregateJoin, AggregateMemberDef, AggregateMutationKind, AggregateWriteReceipt,
    AggregateWriteRequest, BindingDef, BindingFieldDef, BindingScope,
    Cardinality, EntityDef, ExtensionDef, ExtensibleCapabilities, FieldMaskDef,
    MaterializationAudit, MaterializationColumn, MaterializationFormat,
    MaterializationQuery, MaterializationRefreshPolicy, MaterializationRowPolicy,
    MaterializationSnapshotMarker, MaterializationTarget, MemberRole, SemanticMaterializationPlan,
    MATERIALIZATION_CONTENT_HASH_COLUMN, MATERIALIZATION_EXPORT_FORMAT_VERSION,
    MATERIALIZATION_PLAN_VERSION, MATERIALIZATION_SNAPSHOT_ID_COLUMN,
    DraftStoreRecoveryPolicy, DraftStoreRecoveryReport, DraftStoreStatus, OutboxEvent,
    build_policy_audit_matrix, JsonPathSegment, NativeRlsAttestation, PolicyAuditEntry,
    PolicyAuditMatrix, PolicyDef, PolicyEffect, RecordVersioning, ResolvedCompositeMember,
    ResolvedSemanticColumn, RlsLane, RlsLaneResolution, SemanticAccessContext,
    SemanticCatalogSnapshot, SemanticExpr,
    SemanticFieldDef,
    SemanticIndexHint, SemanticKeyDef, SemanticProvider, SemanticScopeContext,
    SemanticTypeDef, SemanticTypeField, SemanticTypeForm, ViewDef, ViewPersistence,
    ViewSelectItem, SEMANTIC_API_VERSION,
};

/// Compile a directory with an explicit scope and build a pure publish plan.
pub fn plan_directory_sync(
    root: impl AsRef<std::path::Path>,
    scope: &str,
    dialect: dendro_ir::channel::Dialect,
    activate: bool,
    activation_epoch: i64,
    activated_at: &str,
) -> SemanticResult<(SemanticCatalogSnapshot, MetaPublishPlan)> {
    let snapshot = compile_directory(root, scope)?;
    let plan = build_publish_plan(
        &snapshot,
        dialect,
        activate,
        activation_epoch,
        activated_at,
    )?;
    Ok((snapshot, plan))
}
