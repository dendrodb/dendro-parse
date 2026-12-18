//! Full-text search declaration compilation, compatibility and reference
//! in-memory provider contract tests.

use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use dendro_aef::search::{
    SearchHit, SearchLane, SearchProvider, SearchProviderCapabilities, SearchRequest,
};
use dendro_semantic::{
    build_migration_plan, check_snapshot_compatibility, compile_directory, ChangeSeverity,
    MemorySearchDocument, MemorySearchProvider,
};

fn temp_dir(name: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "dendro_search_{name}_{}_{nanos}",
        std::process::id()
    ));
    fs::create_dir_all(&dir).expect("temp dir");
    dir
}

fn base_model(search_decl: &str) -> String {
    format!(
        r#"
apiVersion: dendro.semantic/v1
kind: Entity
id: sales.order
versioning: latest
keys: [{{ fields: [id], primary: true }}]
fields:
  - {{ id: id, type: integer, nullable: false, writable: false }}
  - {{ id: code, type: "string(32)", nullable: false, writable: true }}
  - {{ id: note, type: text, nullable: true, writable: true }}
  - {{ id: active, type: boolean, nullable: false, writable: true }}
---
apiVersion: dendro.semantic/v1
kind: Binding
id: b.order
target: entity:sales.order
relation: orders
fields: {{ id: id, code: code, note: note, active: active }}
write: {{ op: update, relation: orders, keys: [id] }}
---
{search_decl}
"#
    )
}

#[test]
fn compiles_native_and_external_search_indexes_with_canonical_fields() {
    let dir = temp_dir("compile");
    fs::write(
        dir.join("model.yaml"),
        base_model(
            r#"apiVersion: dendro.semantic/v1
kind: SearchIndex
id: orders_search
target: entity:sales.order
fields: [code, "entity:sales.order#note"]
language: english
---
apiVersion: dendro.semantic/v1
kind: Search
id: orders_external
target: entity:sales.order
fields: [note]
lane: external
provider: memory
"#,
        ),
    )
    .expect("write model");
    let snapshot = compile_directory(&dir, "default").expect("compile");
    let native = snapshot.search_index("search_index:orders_search").expect("native");
    assert_eq!(native.target, "entity:sales.order");
    assert_eq!(native.fields, vec!["code", "note"]);
    assert_eq!(native.lane, SearchLane::DbNative);
    assert_eq!(native.provider, None);
    assert_eq!(native.language, "english");
    assert_eq!(
        snapshot.provenance.get("search_index:orders_search").unwrap().len(),
        1
    );
    let external = snapshot.search_index("orders_external").expect("external");
    assert_eq!(external.lane, SearchLane::External);
    assert_eq!(external.provider.as_deref(), Some("memory"));
    assert_eq!(external.language, "simple");
    assert_eq!(
        snapshot
            .search_indexes_for_target("entity:sales.order")
            .iter()
            .map(|index| index.id.as_str())
            .collect::<Vec<_>>(),
        vec!["orders_external", "orders_search"]
    );
    let _ = fs::remove_dir_all(dir);
}

fn compile_error(search_decl: &str, expected_code: &str, expected_fragment: &str) {
    let dir = temp_dir("error");
    fs::write(dir.join("model.yaml"), base_model(search_decl)).expect("write model");
    let error = compile_directory(&dir, "default").expect_err(search_decl);
    assert_eq!(error.code, expected_code, "{error}");
    assert!(
        error.message.contains(expected_fragment),
        "expected `{expected_fragment}` in `{}`",
        error.message
    );
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn search_index_declarations_fail_closed_on_invalid_contracts() {
    compile_error(
        r#"apiVersion: dendro.semantic/v1
kind: SearchIndex
id: bad
target: entity:missing
fields: [code]
"#,
        "semantic_search",
        "does not exist",
    );
    compile_error(
        r#"apiVersion: dendro.semantic/v1
kind: SearchIndex
id: bad
target: entity:sales.order
fields: []
"#,
        "semantic_search",
        "at least one field",
    );
    compile_error(
        r#"apiVersion: dendro.semantic/v1
kind: SearchIndex
id: bad
target: entity:sales.order
fields: [missing]
"#,
        "semantic_search",
        "unknown field",
    );
    compile_error(
        r#"apiVersion: dendro.semantic/v1
kind: SearchIndex
id: bad
target: entity:sales.order
fields: [code, "entity:sales.order#code"]
"#,
        "semantic_search",
        "repeats field",
    );
    compile_error(
        r#"apiVersion: dendro.semantic/v1
kind: SearchIndex
id: bad
target: entity:sales.order
fields: [active]
"#,
        "semantic_search",
        "non-searchable type",
    );
    compile_error(
        r#"apiVersion: dendro.semantic/v1
kind: SearchIndex
id: bad
target: aggregate:sales.order
fields: [code]
"#,
        "semantic_search",
        "entity:<id> or view:<id>",
    );
    compile_error(
        r#"apiVersion: dendro.semantic/v1
kind: SearchIndex
id: bad
target: entity:sales.order
fields: [code]
lane: external
"#,
        "semantic_search",
        "requires a provider",
    );
    compile_error(
        r#"apiVersion: dendro.semantic/v1
kind: SearchIndex
id: bad
target: entity:sales.order
fields: [code]
lane: db_native
provider: memory
"#,
        "semantic_search",
        "must not declare a provider",
    );
    compile_error(
        r#"apiVersion: dendro.semantic/v1
kind: SearchIndex
id: bad
target: entity:sales.order
fields: [code]
lane: other
"#,
        "semantic_search",
        "unknown lane",
    );
    compile_error(
        r#"apiVersion: dendro.semantic/v1
kind: SearchIndex
id: bad
target: entity:sales.order
fields: [code]
language: "bad language"
"#,
        "semantic_search",
        "unsupported characters",
    );
}

#[test]
fn search_index_compatibility_add_remove_and_change() {
    let base_dir = temp_dir("compat_base");
    fs::write(
        base_dir.join("model.yaml"),
        base_model(
            r#"apiVersion: dendro.semantic/v1
kind: SearchIndex
id: orders_search
target: entity:sales.order
fields: [code]
"#,
        ),
    )
    .expect("write base");
    let base = compile_directory(&base_dir, "default").expect("compile base");

    let added_dir = temp_dir("compat_added");
    fs::write(
        added_dir.join("model.yaml"),
        base_model(
            r#"apiVersion: dendro.semantic/v1
kind: SearchIndex
id: orders_search
target: entity:sales.order
fields: [code]
---
apiVersion: dendro.semantic/v1
kind: SearchIndex
id: orders_search2
target: entity:sales.order
fields: [note]
"#,
        ),
    )
    .expect("write added");
    let added = compile_directory(&added_dir, "default").expect("compile added");
    let report = check_snapshot_compatibility(&added, &base);
    assert!(!report.compatible());
    assert!(report
        .changes
        .iter()
        .any(|change| change.code == "search_index_removed"
            && change.severity == ChangeSeverity::Breaking));
    let plan = build_migration_plan(&added, &base);
    assert_eq!(plan.steps[0].kind, "retire_semantic_object");

    let changed_dir = temp_dir("compat_changed");
    fs::write(
        changed_dir.join("model.yaml"),
        base_model(
            r#"apiVersion: dendro.semantic/v1
kind: SearchIndex
id: orders_search
target: entity:sales.order
fields: [code, note]
"#,
        ),
    )
    .expect("write changed");
    let changed = compile_directory(&changed_dir, "default").expect("compile changed");
    let report = check_snapshot_compatibility(&base, &changed);
    assert!(!report.compatible());
    assert!(report
        .changes
        .iter()
        .any(|change| change.code == "search_index_changed"));
    let plan = build_migration_plan(&base, &changed);
    assert_eq!(plan.steps[0].kind, "migrate_semantic_object");

    let report = check_snapshot_compatibility(&base, &added);
    assert!(report.compatible());
    assert!(report
        .changes
        .iter()
        .any(|change| change.code == "search_index_added"));

    for dir in [base_dir, added_dir, changed_dir] {
        let _ = fs::remove_dir_all(dir);
    }
}

fn request(provider: Option<&str>, query: &str, fields: &[&str]) -> SearchRequest {
    SearchRequest {
        index_id: "orders_search".to_string(),
        target: "entity:sales.order".to_string(),
        query: query.to_string(),
        fields: fields.iter().map(|field| field.to_string()).collect(),
        language: "simple".to_string(),
        limit: None,
        offset: 0,
        roles: vec!["clerk".to_string()],
        tenant: None,
        deployment: None,
        provider: provider.map(str::to_string),
    }
}

#[test]
fn memory_provider_scores_pages_and_fails_closed() {
    let provider = MemorySearchProvider::new("memory")
        .with_document(
            MemorySearchDocument::new("orders_search", "1")
                .with_field("note", "urgent delivery urgent")
                .with_field("code", "SO-1"),
        )
        .expect("doc 1")
        .with_document(
            MemorySearchDocument::new("orders_search", "2")
                .with_field("note", "delivery scheduled")
                .with_field("code", "SO-2"),
        )
        .expect("doc 2")
        .with_document(
            MemorySearchDocument::new("orders_search", "3")
                .with_field("note", "urgent delivery")
                .with_field("code", "SO-3"),
        )
        .expect("doc 3");
    assert_eq!(provider.provider_name(), "memory");
    let capabilities: SearchProviderCapabilities = provider.capabilities();
    assert!(capabilities.supports_tenant_isolation);
    assert!(capabilities.supports_deployment_isolation);
    assert!(capabilities.supports_ranking);
    assert!(capabilities.supports_limit_offset);

    let response = provider
        .search(&request(Some("memory"), "urgent delivery", &["note"]))
        .expect("search");
    assert_eq!(response.provider, "memory");
    assert_eq!(response.total, Some(2));
    assert_eq!(
        response
            .hits
            .iter()
            .map(|hit| (hit.record_key.as_str(), hit.score))
            .collect::<Vec<_>>(),
        vec![("1", 3.0), ("3", 2.0)]
    );

    let mut paged = request(Some("memory"), "delivery", &["note"]);
    paged.limit = Some(1);
    paged.offset = 1;
    let response = provider.search(&paged).expect("paged search");
    assert_eq!(response.total, Some(3));
    assert_eq!(
        response.hits,
        vec![SearchHit {
            record_key: "2".to_string(),
            score: 1.0
        }]
    );

    let scoped = MemorySearchProvider::new("memory")
        .with_document(
            MemorySearchDocument::new("orders_search", "t1")
                .with_field("note", "urgent")
                .with_tenant("tenant-a")
                .with_deployment("prod"),
        )
        .expect("t1")
        .with_document(
            MemorySearchDocument::new("orders_search", "t2")
                .with_field("note", "urgent")
                .with_tenant("tenant-b")
                .with_deployment("prod"),
        )
        .expect("t2");
    let mut tenant_request = request(Some("memory"), "urgent", &["note"]);
    tenant_request.tenant = Some("tenant-a".to_string());
    tenant_request.deployment = Some("prod".to_string());
    let response = scoped.search(&tenant_request).expect("tenant search");
    assert_eq!(
        response
            .hits
            .iter()
            .map(|hit| hit.record_key.as_str())
            .collect::<Vec<_>>(),
        vec!["t1"]
    );
    let unscoped = request(Some("memory"), "urgent", &["note"]);
    assert_eq!(scoped.search(&unscoped).expect("unscoped").hits.len(), 0);

    let error = provider
        .search(&request(Some("other"), "urgent", &["note"]))
        .expect_err("provider mismatch");
    assert!(error.message.contains("provider mismatch"), "{error}");
    let error = provider
        .search(&request(Some("memory"), "   ", &["note"]))
        .expect_err("empty query");
    assert!(error.message.contains("non-empty"), "{error}");
    let error = provider
        .search(&request(Some("memory"), "urgent", &[]))
        .expect_err("no fields");
    assert!(error.message.contains("at least one field"), "{error}");
    let mut zero_limit = request(Some("memory"), "urgent", &["note"]);
    zero_limit.limit = Some(0);
    assert!(provider.search(&zero_limit).is_err());

    let mut duplicate = provider.clone();
    let error = duplicate
        .add_document(
            MemorySearchDocument::new("orders_search", "1").with_field("note", "x"),
        )
        .expect_err("duplicate document");
    assert!(error.message.contains("duplicate search document"), "{error}");
}
