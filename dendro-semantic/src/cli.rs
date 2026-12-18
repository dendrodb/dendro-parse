//! Shared CLI for `dendro-semantic` / `dendro-cli`.
//!
//! Deliberately has no database driver dependency: `plan` emits SQL statements
//! for a caller/adapter to execute; `sync`/`active`/`load` use the
//! driver-free transactional file storage adapter; `dendro-gateway` is never
//! involved.

use std::fs;
use std::path::PathBuf;

use dendro_aef::api_projection::ApiProjectionOptions;
use dendro_ir::channel::Dialect;
use crate::{
    build_api_projection, build_migration_plan, build_policy_audit_matrix, build_publish_plan,
    check_snapshot_compatibility, compile_directory, declaration_json_schema,
    ensure_schema_statements, execute_migration, parse_materialization_target,
    plan_materialization, render_openapi_json, render_ui_metadata_json, snapshot_json_schema,
    ChangeSeverity, MaterializationFormat,
    MaterializationRefreshPolicy, MaterializationRequest, MigrationAction, MigrationRecord,
    NativeRlsAttestation, SemanticError, SemanticStorageAdapter,
};

fn usage(program: &str) -> String {
    format!(
        "usage:
  {program} check <dir> [--scope S] [--json]
  {program} show <dir> [--scope S] [--entity ID] [--json]
  {program} plan <dir> [--scope S] [--dialect pg|mysql|sqlite|duckdb]
                 [--activate] [--epoch N] [--activated-at TS] [--with-schema]
  {program} diff <previous-dir> <next-dir> [--scope S] [--json]
  {program} migrate-plan <previous-dir> <next-dir> [--scope S] [--json]
  {program} migrate-execute <previous-dir> <next-dir> <actions.json> <records.json>
                 [--scope S] [--json]
  {program} policy-audit <dir> [--scope S] [--dialect pg|mysql|sqlite|duckdb]
                 [--attest-policy ID]... [--attest-relation R]... [--json]
  {program} materialize-plan <dir> <target> --relation <name>
                 [--fields a,b] [--roles a,b] [--refresh manual|snapshot]
                 [--scope S] [--dialect pg|mysql|sqlite|duckdb] [--json]
  {program} export-plan <dir> <target> [--format json|csv]
                 [--fields a,b] [--roles a,b] [--refresh manual|snapshot]
                 [--scope S] [--dialect pg|mysql|sqlite|duckdb] [--json]
  {program} api-projection <dir> [--scope S] [--locale L] [--route-prefix P]
                 [--openapi | --ui | --json]
  {program} sync <dir> --store <dir> [--scope S] [--activate]
                 [--activated-at TS] [--json]
  {program} active --store <dir> [--scope S] [--json]
  {program} load --store <dir> [--scope S] [--json]
  {program} activate <snapshot-id> --store <dir> [--scope S]
                 [--activated-at TS] [--json]
  {program} scopes --store <dir> [--json]
  {program} snapshots --store <dir> [--scope S] [--json]
  {program} audit --store <dir> [--scope S] [--json]
  {program} schema [--json] [--json-schema] [--snapshot]
  {program} help"
    )
}

#[derive(Debug)]
struct Options {
    positional: Vec<String>,
    scope: String,
    scope_set: bool,
    entity: Option<String>,
    dialect: Dialect,
    activate: bool,
    epoch: i64,
    activated_at: String,
    json: bool,
    json_schema: bool,
    snapshot_schema: bool,
    with_schema: bool,
    store: Option<PathBuf>,
    attest_policies: Vec<String>,
    attest_relations: Vec<String>,
    materialization_fields: Vec<String>,
    materialization_roles: Vec<String>,
    materialization_format: Option<String>,
    materialization_refresh: Option<String>,
    materialization_relation: Option<String>,
    locale: Option<String>,
    route_prefix: Option<String>,
    api_openapi: bool,
    api_ui: bool,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            positional: Vec::new(),
            scope: "default".to_string(),
            scope_set: false,
            entity: None,
            dialect: Dialect::Pg,
            activate: false,
            epoch: 1,
            activated_at: "cli".to_string(),
            json: false,
            json_schema: false,
            snapshot_schema: false,
            with_schema: false,
            store: None,
            attest_policies: Vec::new(),
            attest_relations: Vec::new(),
            materialization_fields: Vec::new(),
            materialization_roles: Vec::new(),
            materialization_format: None,
            materialization_refresh: None,
            materialization_relation: None,
            locale: None,
            route_prefix: None,
            api_openapi: false,
            api_ui: false,
        }
    }
}

fn parse_options(program: &str, args: &[String]) -> Result<Options, String> {
    let mut options = Options::default();
    let mut index = 0;
    while index < args.len() {
        let arg = &args[index];
        match arg.as_str() {
            "--scope" => {
                index += 1;
                options.scope = args
                    .get(index)
                    .ok_or_else(|| "--scope needs a value".to_string())?
                    .clone();
                options.scope_set = true;
            }
            "--entity" => {
                index += 1;
                options.entity = Some(
                    args.get(index)
                        .ok_or_else(|| "--entity needs a value".to_string())?
                        .clone(),
                );
            }
            "--dialect" => {
                index += 1;
                let raw = args
                    .get(index)
                    .ok_or_else(|| "--dialect needs a value".to_string())?;
                options.dialect = match raw.to_ascii_lowercase().as_str() {
                    "pg" | "postgres" | "postgresql" => Dialect::Pg,
                    "mysql" => Dialect::Mysql,
                    "sqlite" => Dialect::Sqlite,
                    "duckdb" => Dialect::Duckdb,
                    other => {
                        return Err(format!(
                            "unknown dialect `{other}` (expected pg|mysql|sqlite|duckdb)"
                        ))
                    }
                };
            }
            "--store" => {
                index += 1;
                options.store = Some(PathBuf::from(
                    args.get(index)
                        .ok_or_else(|| "--store needs a value".to_string())?
                        .clone(),
                ));
            }
            "--activate" => options.activate = true,
            "--json" => options.json = true,
            "--json-schema" => {
                options.json_schema = true;
                options.json = true;
            }
            "--snapshot" => options.snapshot_schema = true,
            "--with-schema" => options.with_schema = true,
            "--epoch" => {
                index += 1;
                let raw = args
                    .get(index)
                    .ok_or_else(|| "--epoch needs a value".to_string())?;
                options.epoch = raw
                    .parse::<i64>()
                    .map_err(|_| format!("invalid --epoch `{raw}`"))?;
            }
            "--activated-at" => {
                index += 1;
                options.activated_at = args
                    .get(index)
                    .ok_or_else(|| "--activated-at needs a value".to_string())?
                    .clone();
            }
            "--attest-policy" => {
                index += 1;
                options.attest_policies.push(
                    args.get(index)
                        .ok_or_else(|| "--attest-policy needs a value".to_string())?
                        .clone(),
                );
            }
            "--attest-relation" => {
                index += 1;
                options.attest_relations.push(
                    args.get(index)
                        .ok_or_else(|| "--attest-relation needs a value".to_string())?
                        .clone(),
                );
            }
            "--fields" => {
                index += 1;
                let raw = args
                    .get(index)
                    .ok_or_else(|| "--fields needs a value".to_string())?;
                options.materialization_fields = split_csv_list(raw, "--fields")?;
            }
            "--roles" => {
                index += 1;
                let raw = args
                    .get(index)
                    .ok_or_else(|| "--roles needs a value".to_string())?;
                options.materialization_roles = split_csv_list(raw, "--roles")?;
            }
            "--format" => {
                index += 1;
                options.materialization_format = Some(
                    args.get(index)
                        .ok_or_else(|| "--format needs a value".to_string())?
                        .clone(),
                );
            }
            "--refresh" => {
                index += 1;
                options.materialization_refresh = Some(
                    args.get(index)
                        .ok_or_else(|| "--refresh needs a value".to_string())?
                        .clone(),
                );
            }
            "--relation" => {
                index += 1;
                options.materialization_relation = Some(
                    args.get(index)
                        .ok_or_else(|| "--relation needs a value".to_string())?
                        .clone(),
                );
            }
            "--locale" => {
                index += 1;
                options.locale = Some(
                    args.get(index)
                        .ok_or_else(|| "--locale needs a value".to_string())?
                        .clone(),
                );
            }
            "--route-prefix" => {
                index += 1;
                options.route_prefix = Some(
                    args.get(index)
                        .ok_or_else(|| "--route-prefix needs a value".to_string())?
                        .clone(),
                );
            }
            "--openapi" => options.api_openapi = true,
            "--ui" => options.api_ui = true,
            "help" | "-h" | "--help" => return Err(usage(program)),
            other if other.starts_with('-') => {
                return Err(format!("unknown option `{other}`\n{}", usage(program)))
            }
            other => options.positional.push(other.to_string()),
        }
        index += 1;
    }
    Ok(options)
}

fn split_csv_list(raw: &str, option: &str) -> Result<Vec<String>, String> {
    let mut values = Vec::new();
    for part in raw.split(',') {
        let trimmed = part.trim();
        if trimmed.is_empty() {
            return Err(format!("{option} contains an empty entry"));
        }
        values.push(trimmed.to_string());
    }
    Ok(values)
}

fn parse_materialization_format(
    raw: &str,
) -> Result<MaterializationFormat, String> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "table" => Ok(MaterializationFormat::Table),
        "json" => Ok(MaterializationFormat::Json),
        "csv" => Ok(MaterializationFormat::Csv),
        other => Err(format!(
            "unknown materialization format `{other}` (expected table|json|csv)"
        )),
    }
}

fn parse_refresh_policy(
    raw: Option<&str>,
) -> Result<MaterializationRefreshPolicy, String> {
    match raw.map(|value| value.trim().to_ascii_lowercase()) {
        None => Ok(MaterializationRefreshPolicy::Manual),
        Some(value) if value == "manual" => Ok(MaterializationRefreshPolicy::Manual),
        Some(value) if value == "snapshot" => Ok(MaterializationRefreshPolicy::Snapshot),
        Some(other) => Err(format!(
            "unknown materialization refresh policy `{other}` (expected manual|snapshot)"
        )),
    }
}

fn directory(program: &str, options: &Options) -> Result<PathBuf, String> {
    let Some(path) = options.positional.first() else {
        return Err(format!("missing config directory\n{}", usage(program)));
    };
    if options.positional.len() > 1 {
        return Err(format!("unexpected extra arguments\n{}", usage(program)));
    }
    Ok(PathBuf::from(path))
}

fn require_no_positional(program: &str, options: &Options, command: &str) -> Result<(), String> {
    if !options.positional.is_empty() {
        return Err(format!(
            "unexpected positional arguments for {command}\n{}",
            usage(program)
        ));
    }
    Ok(())
}

fn compile(
    program: &str,
    options: &Options,
) -> Result<dendro_aef::semantic::SemanticCatalogSnapshot, String> {
    let dir = directory(program, options)?;
    compile_directory(dir, options.scope.clone()).map_err(|error: SemanticError| error.to_string())
}

fn open_store(options: &Options) -> Result<SemanticStorageAdapter, String> {
    let root = if let Some(store) = &options.store {
        store.clone()
    } else if let Ok(store) = std::env::var("DENDRO_SEMANTIC_STORE") {
        if store.trim().is_empty() {
            return Err("--store <dir> is required (or set DENDRO_SEMANTIC_STORE)".to_string());
        }
        PathBuf::from(store)
    } else {
        return Err("--store <dir> is required (or set DENDRO_SEMANTIC_STORE)".to_string());
    };
    SemanticStorageAdapter::open(root).map_err(|error| error.to_string())
}

fn print_json<T: serde::Serialize>(value: &T) -> Result<(), String> {
    let text = serde_json::to_string_pretty(value)
        .map_err(|error| format!("serialize output: {error}"))?;
    println!("{text}");
    Ok(())
}

/// Run one CLI invocation.  Returned errors are printed by the binary wrapper
/// with a non-zero exit code.
pub fn run(program: &str, args: &[String]) -> Result<(), String> {
    let Some(command) = args.first().map(String::as_str) else {
        print!("{}", usage(program));
        return Ok(());
    };
    if matches!(command, "help" | "-h" | "--help") {
        println!("{}", usage(program));
        return Ok(());
    }
    let options = parse_options(program, &args[1..])?;
    match command {
        "check" => {
            let snapshot = compile(program, &options)?;
            if options.json {
                print_json(&snapshot)?;
            } else {
                println!(
                    "ok snapshot={} hash={} scope={} entities={} aggregates={} views={} extensions={} bindings={} policies={} types={}",
                    snapshot.snapshot_id,
                    snapshot.content_hash,
                    snapshot.scope,
                    snapshot.entities.len(),
                    snapshot.aggregates.len(),
                    snapshot.views.len(),
                    snapshot.extensions.len(),
                    snapshot.bindings.len(),
                    snapshot.policies.len(),
                    snapshot.types.len(),
                );
            }
            Ok(())
        }
        "show" => {
            let snapshot = compile(program, &options)?;
            if let Some(entity) = &options.entity {
                let id = entity.strip_prefix("entity:").unwrap_or(entity);
                let Some(def) = snapshot.entities.get(id) else {
                    return Err(format!("entity `{entity}` not found"));
                };
                let extensions: Vec<_> = snapshot
                    .extensions
                    .values()
                    .filter(|extension| extension.target == format!("entity:{id}"))
                    .collect();
                let bindings: Vec<_> = snapshot
                    .bindings
                    .values()
                    .filter(|binding| binding.target == format!("entity:{id}"))
                    .collect();
                let views: Vec<_> = snapshot
                    .views
                    .values()
                    .filter(|view| {
                        view.target == format!("entity:{id}")
                            || snapshot
                                .aggregates
                                .values()
                                .any(|aggregate| {
                                    aggregate.id == view.target.trim_start_matches("aggregate:")
                                        && aggregate.root == format!("entity:{id}")
                                })
                    })
                    .collect();
                let payload = serde_json::json!({
                    "entity": def,
                    "extensions": extensions,
                    "bindings": bindings,
                    "views": views,
                });
                if options.json {
                    print_json(&payload)?;
                } else {
                    println!(
                        "entity:{} versioning={:?} fields={} extensions={} bindings={} views={}",
                        def.id,
                        def.versioning,
                        def.fields.len(),
                        extensions.len(),
                        bindings.len(),
                        views.len()
                    );
                }
            } else if options.json {
                print_json(&snapshot)?;
            } else {
                println!(
                    "snapshot={} hash={} scope={} entities={} aggregates={} views={} extensions={} bindings={} policies={} types={}",
                    snapshot.snapshot_id,
                    snapshot.content_hash,
                    snapshot.scope,
                    snapshot.entities.len(),
                    snapshot.aggregates.len(),
                    snapshot.views.len(),
                    snapshot.extensions.len(),
                    snapshot.bindings.len(),
                    snapshot.policies.len(),
                    snapshot.types.len(),
                );
                for entity in snapshot.entities.values() {
                    println!("entity:{} versioning={:?}", entity.id, entity.versioning);
                    for field in &entity.fields {
                        println!(
                            "  field {} type={} nullable={} writable={} derived={}",
                            field.id,
                            field.type_name,
                            field.nullable,
                            field.writable,
                            field.derived.is_some()
                        );
                    }
                }
                for aggregate in snapshot.aggregates.values() {
                    println!(
                        "aggregate:{} root={} members={}",
                        aggregate.id,
                        aggregate.root,
                        aggregate.members.len()
                    );
                }
            }
            Ok(())
        }
        "plan" => {
            let snapshot = compile(program, &options)?;
            let plan = build_publish_plan(
                &snapshot,
                options.dialect,
                options.activate,
                options.epoch,
                &options.activated_at,
            )
            .map_err(|error| error.to_string())?;
            let mut statements: Vec<crate::MetaSqlStatement> = Vec::new();
            if options.with_schema {
                statements.extend(ensure_schema_statements());
            }
            statements.extend(plan.statements);
            let payload = serde_json::json!({
                "snapshot_id": plan.snapshot_id,
                "content_hash": plan.content_hash,
                "dialect": options.dialect.name(),
                "statements": statements,
            });
            print_json(&payload)
        }
        "diff" => {
            if options.positional.len() != 2 {
                return Err(format!(
                    "diff needs <previous-dir> <next-dir>\n{}",
                    usage(program)
                ));
            }
            let previous = compile_directory(&options.positional[0], options.scope.clone())
                .map_err(|error: SemanticError| error.to_string())?;
            let next = compile_directory(&options.positional[1], options.scope.clone())
                .map_err(|error: SemanticError| error.to_string())?;
            let report = check_snapshot_compatibility(&previous, &next);
            if options.json {
                print_json(&report)?;
            } else {
                println!(
                    "previous={} next={} compatible={} breaking={} changes={}",
                    report.previous_snapshot_id,
                    report.next_snapshot_id,
                    report.compatible(),
                    report.breaking_changes().len(),
                    report.changes.len()
                );
                for change in &report.changes {
                    let severity = match change.severity {
                        ChangeSeverity::Breaking => "BREAKING",
                        ChangeSeverity::Compatible => "compatible",
                    };
                    println!(
                        "{severity} {} {}: {}",
                        change.code, change.object, change.message
                    );
                }
            }
            if !report.compatible() {
                return Err(format!("semantic compatibility: {}", report.summary()));
            }
            Ok(())
        }
        "migrate-plan" => {
            if options.positional.len() != 2 {
                return Err(format!(
                    "migrate-plan needs <previous-dir> <next-dir>\n{}",
                    usage(program)
                ));
            }
            let previous = compile_directory(&options.positional[0], options.scope.clone())
                .map_err(|error: SemanticError| error.to_string())?;
            let next = compile_directory(&options.positional[1], options.scope.clone())
                .map_err(|error: SemanticError| error.to_string())?;
            let plan = build_migration_plan(&previous, &next);
            if options.json {
                print_json(&plan)?;
            } else {
                println!(
                    "previous={} next={} compatible={} requires_migration={} requires_upcast={} steps={}",
                    plan.previous_snapshot_id,
                    plan.next_snapshot_id,
                    plan.compatible,
                    plan.requires_migration(),
                    plan.requires_upcast(),
                    plan.steps.len()
                );
                for step in &plan.steps {
                    println!(
                        "{} {} [{}] upcast={} : {}",
                        step.kind, step.object, step.code, step.requires_upcast, step.description
                    );
                }
            }
            Ok(())
        }
        "migrate-execute" => {
            if options.positional.len() != 4 {
                return Err(format!(
                    "migrate-execute needs <previous-dir> <next-dir> <actions.json> <records.json>\n{}",
                    usage(program)
                ));
            }
            let previous = compile_directory(&options.positional[0], options.scope.clone())
                .map_err(|error: SemanticError| error.to_string())?;
            let next = compile_directory(&options.positional[1], options.scope.clone())
                .map_err(|error: SemanticError| error.to_string())?;
            let actions_text = fs::read_to_string(&options.positional[2])
                .map_err(|error| format!("read actions `{}`: {error}", options.positional[2]))?;
            let actions: Vec<MigrationAction> = serde_json::from_str(&actions_text)
                .map_err(|error| format!("parse actions `{}`: {error}", options.positional[2]))?;
            let records_text = fs::read_to_string(&options.positional[3])
                .map_err(|error| format!("read records `{}`: {error}", options.positional[3]))?;
            let records: Vec<MigrationRecord> = serde_json::from_str(&records_text)
                .map_err(|error| format!("parse records `{}`: {error}", options.positional[3]))?;
            let outcome = execute_migration(&previous, &next, &actions, &records)
                .map_err(|error: SemanticError| error.to_string())?;
            if options.json {
                print_json(&outcome)?;
            } else {
                println!(
                    "previous={} next={} compatible={} records={} transformed={} steps={} digest={}",
                    outcome.receipt.previous_snapshot_id,
                    outcome.receipt.next_snapshot_id,
                    outcome.receipt.compatible,
                    outcome.receipt.record_count,
                    outcome.receipt.transformed_record_count,
                    outcome.receipt.steps.len(),
                    outcome.receipt.output_digest
                );
                for record in &outcome.records {
                    println!(
                        "{} {} snapshot={}",
                        record.entity,
                        record.record_key,
                        record.snapshot_id.as_deref().unwrap_or("-")
                    );
                }
            }
            Ok(())
        }
        "policy-audit" => {
            let snapshot = compile(program, &options)?;
            let attestation = if options.attest_policies.is_empty() {
                if !options.attest_relations.is_empty() {
                    return Err(
                        "--attest-relation requires at least one --attest-policy".to_string(),
                    );
                }
                None
            } else {
                Some(
                    NativeRlsAttestation::new(options.dialect, options.attest_policies.clone())
                        .with_relations(options.attest_relations.clone()),
                )
            };
            let matrix = build_policy_audit_matrix(
                &snapshot,
                options.dialect,
                attestation.as_ref(),
            );
            if options.json {
                print_json(&matrix)?;
            } else {
                println!(
                    "snapshot={} dialect={} policies={} semantic_filter={} native_rls={} masked={} row_conditions={} field_policies={} fail_closed={}",
                    matrix.snapshot_id,
                    matrix.dialect.name(),
                    matrix.entries.len(),
                    matrix.semantic_filter_count,
                    matrix.native_rls_count,
                    matrix.masked_count,
                    matrix.row_condition_count,
                    matrix.field_policy_count,
                    matrix.fail_closed_count,
                );
                for entry in &matrix.entries {
                    println!(
                        "{} resource={} effect={:?} lane={:?} mask={} fail_closed={}{}",
                        entry.policy_id,
                        entry.resource,
                        entry.effect,
                        entry.effective_lane,
                        entry.mask_kind.as_deref().unwrap_or("-"),
                        entry.fail_closed,
                        entry
                            .reason
                            .as_deref()
                            .map(|reason| format!(" reason={reason}"))
                            .unwrap_or_default(),
                    );
                }
            }
            if matrix.fail_closed_count > 0 {
                return Err(format!(
                    "{} policy audit entr{} fail closed",
                    matrix.fail_closed_count,
                    if matrix.fail_closed_count == 1 { "y" } else { "ies" }
                ));
            }
            Ok(())
        }
        "materialize-plan" | "export-plan" => {
            if options.positional.len() != 2 {
                return Err(format!(
                    "{command} needs <dir> <target>\n{}",
                    usage(program)
                ));
            }
            let snapshot = compile_directory(&options.positional[0], options.scope.clone())
                .map_err(|error: SemanticError| error.to_string())?;
            let target = parse_materialization_target(&options.positional[1])
                .map_err(|error: SemanticError| error.to_string())?;
            let export = command == "export-plan";
            let format = match &options.materialization_format {
                Some(raw) => parse_materialization_format(raw)?,
                None if export => MaterializationFormat::Json,
                None => MaterializationFormat::Table,
            };
            if export && format == MaterializationFormat::Table {
                return Err("export-plan requires --format json or --format csv".to_string());
            }
            if !export && format != MaterializationFormat::Table {
                return Err("materialize-plan only supports table format".to_string());
            }
            let refresh = parse_refresh_policy(options.materialization_refresh.as_deref())?;
            let relation = if export {
                if options.materialization_relation.is_some() {
                    return Err("--relation is only valid for materialize-plan".to_string());
                }
                None
            } else {
                Some(
                    options
                        .materialization_relation
                        .clone()
                        .ok_or_else(|| {
                            "materialize-plan requires --relation <name>".to_string()
                        })?,
                )
            };
            let mut request = MaterializationRequest::new(target, format, options.dialect)
                .with_fields(options.materialization_fields.clone())
                .with_roles(options.materialization_roles.clone())
                .with_refresh_policy(refresh);
            request.physical_relation = relation;
            let plan = plan_materialization(&snapshot, &request)
                .map_err(|error: SemanticError| error.to_string())?;
            if options.json {
                print_json(&plan)?;
            } else {
                println!(
                    "plan={} hash={} snapshot={} target={} format={:?} refresh={:?} columns={} row_policies={} policies={} masks={}",
                    plan.plan_id,
                    plan.plan_hash,
                    plan.snapshot_id,
                    plan.target.object_id(),
                    plan.format,
                    plan.refresh_policy,
                    plan.columns.len(),
                    plan.row_policies.len(),
                    plan.audit.policy_ids.len(),
                    plan.audit.mask_policy_ids.len()
                );
            }
            Ok(())
        }
        "api-projection" => {
            if options.api_openapi && options.api_ui {
                return Err("--openapi and --ui are mutually exclusive".to_string());
            }
            if (options.api_openapi || options.api_ui) && options.json {
                return Err("--json cannot be combined with --openapi or --ui".to_string());
            }
            let snapshot = compile(program, &options)?;
            let projection_options = ApiProjectionOptions {
                locale: options
                    .locale
                    .clone()
                    .unwrap_or_else(|| "en".to_string()),
                route_prefix: options
                    .route_prefix
                    .clone()
                    .unwrap_or_else(|| "/api".to_string()),
            };
            let projection = build_api_projection(&snapshot, &projection_options)
                .map_err(|error: SemanticError| error.to_string())?;
            if options.api_openapi {
                let text = render_openapi_json(&projection)
                    .map_err(|error: SemanticError| error.to_string())?;
                println!("{text}");
            } else if options.api_ui {
                let text = render_ui_metadata_json(&projection)
                    .map_err(|error: SemanticError| error.to_string())?;
                println!("{text}");
            } else if options.json {
                print_json(&projection)?;
            } else {
                println!(
                    "projection={} hash={} snapshot={} locale={} route_prefix={} resources={} types={} dictionaries={} state_machines={} search_indexes={}",
                    projection.projection_id,
                    projection.projection_hash,
                    projection.snapshot_id,
                    projection.locale,
                    projection.route_prefix,
                    projection.resources.len(),
                    projection.types.len(),
                    projection.dictionaries.len(),
                    projection.state_machines.len(),
                    projection.search_indexes.len()
                );
            }
            Ok(())
        }
        "sync" => {
            let dir = directory(program, &options)?;
            let store = open_store(&options)?;
            let outcome = store
                .sync_directory(dir, &options.scope, options.activate, &options.activated_at)
                .map_err(|error| error.to_string())?;
            if options.json {
                print_json(&outcome)?;
            } else {
                println!(
                    "scope={} snapshot={} hash={} inserted={} activated={} epoch={} active={}",
                    outcome.scope,
                    outcome.snapshot_id,
                    outcome.content_hash,
                    outcome.inserted,
                    outcome.activated,
                    outcome.epoch,
                    outcome.active_snapshot_id.as_deref().unwrap_or("-")
                );
            }
            Ok(())
        }
        "active" => {
            require_no_positional(program, &options, "active")?;
            let store = open_store(&options)?;
            let record = store
                .active_record(&options.scope)
                .map_err(|error| error.to_string())?
                .ok_or_else(|| format!("no active snapshot for scope `{}`", options.scope))?;
            if options.json {
                print_json(&record)?;
            } else {
                println!(
                    "scope={} snapshot={} hash={} epoch={} activated_at={}",
                    record.scope,
                    record.snapshot_id,
                    record.content_hash,
                    record.epoch,
                    record.activated_at
                );
            }
            Ok(())
        }
        "load" => {
            require_no_positional(program, &options, "load")?;
            let store = open_store(&options)?;
            let snapshot = store
                .load_active_snapshot(&options.scope)
                .map_err(|error| error.to_string())?
                .ok_or_else(|| format!("no active snapshot for scope `{}`", options.scope))?;
            print_json(&snapshot)
        }
        "activate" => {
            if options.positional.len() != 1 {
                return Err(format!(
                    "activate needs exactly <snapshot-id>\n{}",
                    usage(program)
                ));
            }
            let store = open_store(&options)?;
            let outcome = store
                .activate_snapshot(
                    &options.scope,
                    &options.positional[0],
                    &options.activated_at,
                )
                .map_err(|error| error.to_string())?;
            if options.json {
                print_json(&outcome)?;
            } else {
                println!(
                    "scope={} snapshot={} hash={} inserted={} activated={} epoch={} active={}",
                    outcome.scope,
                    outcome.snapshot_id,
                    outcome.content_hash,
                    outcome.inserted,
                    outcome.activated,
                    outcome.epoch,
                    outcome.active_snapshot_id.as_deref().unwrap_or("-")
                );
            }
            Ok(())
        }
        "scopes" => {
            require_no_positional(program, &options, "scopes")?;
            let store = open_store(&options)?;
            let mut records = store.list_scopes().map_err(|error| error.to_string())?;
            if options.scope_set {
                records.retain(|record| record.scope == options.scope);
            }
            if options.json {
                print_json(&records)?;
            } else {
                for record in records {
                    println!(
                        "scope={} snapshot={} epoch={} hash={} activated_at={}",
                        record.scope,
                        record.snapshot_id,
                        record.epoch,
                        record.content_hash,
                        record.activated_at
                    );
                }
            }
            Ok(())
        }
        "snapshots" => {
            require_no_positional(program, &options, "snapshots")?;
            let store = open_store(&options)?;
            let filter = options.scope_set.then_some(options.scope.as_str());
            let snapshots = store
                .list_snapshots(filter)
                .map_err(|error| error.to_string())?;
            if options.json {
                print_json(&snapshots)?;
            } else {
                for snapshot in snapshots {
                    println!(
                        "snapshot={} scope={} hash={} entities={} bindings={} policies={}",
                        snapshot.snapshot_id,
                        snapshot.scope,
                        snapshot.content_hash,
                        snapshot.entities,
                        snapshot.bindings,
                        snapshot.policies
                    );
                }
            }
            Ok(())
        }
        "audit" => {
            require_no_positional(program, &options, "audit")?;
            let store = open_store(&options)?;
            let filter = options.scope_set.then_some(options.scope.as_str());
            let events = store
                .audit_log(filter)
                .map_err(|error| error.to_string())?;
            if options.json {
                print_json(&events)?;
            } else {
                for event in events {
                    println!(
                        "{} {} scope={} snapshot={} epoch={} inserted={} activated={} at={}",
                        event.txid,
                        event.action,
                        event.scope,
                        event.snapshot_id,
                        event.epoch,
                        event.inserted,
                        event.activated,
                        event.timestamp
                    );
                }
            }
            Ok(())
        }
        "schema" => {
            if options.snapshot_schema && !options.json_schema {
                return Err("--snapshot requires --json-schema".to_string());
            }
            if options.json_schema {
                let schema = if options.snapshot_schema {
                    snapshot_json_schema()
                } else {
                    declaration_json_schema()
                };
                print_json(&schema)?;
                return Ok(());
            }
            let statements = ensure_schema_statements();
            if options.json {
                print_json(&statements)?;
            } else {
                for statement in statements {
                    println!("{};", statement.sql);
                }
            }
            Ok(())
        }
        other => Err(format!("unknown command `{other}`\n{}", usage(program))),
    }
}
