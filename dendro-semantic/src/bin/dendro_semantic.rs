//! Minimal CLI for the semantic declaration compiler and meta-schema planner.
//!
//! Deliberately has no database driver dependency: `plan` emits SQL statements
//! and parameters for a caller/adapter to execute; `sync` belongs to a future
//! storage adapter / unified CLI.

use std::path::PathBuf;

use dendro_ir::channel::Dialect;
use dendro_semantic::{
    build_migration_plan, build_publish_plan, check_snapshot_compatibility, compile_directory,
    ensure_schema_statements, ChangeSeverity, SemanticError,
};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Err(error) = run(&args) {
        eprintln!("dendro-semantic: {error}");
        std::process::exit(2);
    }
}

fn usage() -> &'static str {
    "usage:
  dendro-semantic check <dir> [--scope S] [--json]
  dendro-semantic show <dir> [--scope S] [--entity ID] [--json]
  dendro-semantic plan <dir> [--scope S] [--dialect pg|mysql|sqlite|duckdb]
                             [--activate] [--epoch N] [--activated-at TS] [--with-schema]
  dendro-semantic diff <previous-dir> <next-dir> [--scope S] [--json]
  dendro-semantic migrate-plan <previous-dir> <next-dir> [--scope S] [--json]
  dendro-semantic schema [--json]
  dendro-semantic help"
}

#[derive(Debug)]
struct Options {
    positional: Vec<String>,
    scope: String,
    entity: Option<String>,
    dialect: Dialect,
    activate: bool,
    epoch: i64,
    activated_at: String,
    json: bool,
    with_schema: bool,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            positional: Vec::new(),
            scope: "default".to_string(),
            entity: None,
            dialect: Dialect::Pg,
            activate: false,
            epoch: 1,
            activated_at: "cli".to_string(),
            json: false,
            with_schema: false,
        }
    }
}

fn parse_options(args: &[String]) -> Result<Options, String> {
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
            "--activate" => options.activate = true,
            "--json" => options.json = true,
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
            "help" | "-h" | "--help" => return Err(usage().to_string()),
            other if other.starts_with('-') => {
                return Err(format!("unknown option `{other}`\n{}", usage()))
            }
            other => options.positional.push(other.to_string()),
        }
        index += 1;
    }
    Ok(options)
}

fn directory(options: &Options) -> Result<PathBuf, String> {
    let Some(path) = options.positional.first() else {
        return Err(format!("missing config directory\n{}", usage()));
    };
    if options.positional.len() > 1 {
        return Err(format!("unexpected extra arguments\n{}", usage()));
    }
    Ok(PathBuf::from(path))
}

fn compile(options: &Options) -> Result<dendro_ir::semantic::SemanticCatalogSnapshot, String> {
    let dir = directory(options)?;
    compile_directory(dir, options.scope.clone()).map_err(|error: SemanticError| error.to_string())
}

fn print_json<T: serde::Serialize>(value: &T) -> Result<(), String> {
    let text = serde_json::to_string_pretty(value)
        .map_err(|error| format!("serialize output: {error}"))?;
    println!("{text}");
    Ok(())
}

fn run(args: &[String]) -> Result<(), String> {
    let Some(command) = args.first().map(String::as_str) else {
        print!("{}", usage());
        return Ok(());
    };
    if matches!(command, "help" | "-h" | "--help") {
        println!("{}", usage());
        return Ok(());
    }
    let options = parse_options(&args[1..])?;
    match command {
        "check" => {
            let snapshot = compile(&options)?;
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
            let snapshot = compile(&options)?;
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
            let snapshot = compile(&options)?;
            let plan = build_publish_plan(
                &snapshot,
                options.dialect,
                options.activate,
                options.epoch,
                &options.activated_at,
            )
            .map_err(|error| error.to_string())?;
            let mut statements: Vec<dendro_semantic::MetaSqlStatement> = Vec::new();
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
                    usage()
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
                return Err(format!(
                    "semantic compatibility: {}",
                    report.summary()
                ));
            }
            Ok(())
        }
        "migrate-plan" => {
            if options.positional.len() != 2 {
                return Err(format!(
                    "migrate-plan needs <previous-dir> <next-dir>\n{}",
                    usage()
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
        "schema" => {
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
        other => Err(format!("unknown command `{other}`\n{}", usage())),
    }
}
