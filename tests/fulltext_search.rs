//! Full-text search declaration, native PG/MySQL lowering, external provider
//! contract and policy/tenant integration regression tests.

use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use dendro_ir::channel::Dialect as IrDialect;
use dendro_ir::meta::{MetaResult, InMemoryCatalog};
use dendro_ir::observe::RewriteContext;
use dendro_ir::search::{
    SearchHit, SearchProvider, SearchProviderCapabilities, SearchRequest, SearchResponse,
};
use dendro_ir::semantic::{
    SemanticAccessContext, SemanticProvider, SemanticScopeContext,
};
use dendro_ir::Operation;
use dendro_parse::{parse_odata_to_ssa, parse_oql_to_ssa};
use dendro_semantic::{compile_directory, InMemorySemanticProvider, MemorySearchDocument, MemorySearchProvider};

fn temp_dir(name: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "dendro_fulltext_{name}_{}_{nanos}",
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
  - {{ id: order_no, type: "string(32)", nullable: false, writable: false }}
  - {{ id: note, type: text, nullable: true, writable: false }}
  - {{ id: state, type: "string(16)", nullable: false, writable: false }}
  - {{ id: secret, type: "string(64)", nullable: true, writable: false, sensitive: true }}
  - {{ id: tenant_id, type: integer, nullable: false, writable: false }}
  - {{ id: amount, type: "decimal(18,2)", nullable: true, writable: false }}
---
apiVersion: dendro.semantic/v1
kind: View
id: sales.order.form
target: entity:sales.order
select: ["*"]
---
apiVersion: dendro.semantic/v1
kind: Binding
id: b.order
target: entity:sales.order
relation: orders
fields: {{ id: id, order_no: order_number, note: note_text, state: state, secret: secret_col, tenant_id: tenant_id, amount: amount }}
---
apiVersion: dendro.semantic/v1
kind: Binding
id: b.order.tenant
target: entity:sales.order
scope: {{ tenant: tenant-a }}
relation: orders_a
fields: {{ id: id, order_no: order_number, note: note_text, state: state, secret: secret_col, tenant_id: tenant_id, amount: amount }}
---
apiVersion: dendro.semantic/v1
kind: Policy
id: row.tenant
resource: entity:sales.order
actions: [read]
effect: allow
roles: [clerk]
condition:
  op: eq
  args:
    - {{ op: field, ref: "entity:sales.order#tenant_id" }}
    - {{ op: literal, value: 42 }}
---
apiVersion: dendro.semantic/v1
kind: Policy
id: mask.note
resource: entity:sales.order
fields: [entity:sales.order#note]
actions: [read]
effect: allow
roles: [clerk]
mask:
  kind: redact
  replacement: "***"
---
apiVersion: dendro.semantic/v1
kind: Policy
id: deny.state
resource: entity:sales.order
fields: [entity:sales.order#state]
actions: [read]
effect: deny
roles: [restricted]
---
{search_decl}
"#
    )
}

fn compile_fixture(name: &str, search_decl: &str) -> (PathBuf, InMemorySemanticProvider) {
    let dir = temp_dir(name);
    fs::write(dir.join("model.yaml"), base_model(search_decl)).expect("write model");
    let snapshot = compile_directory(&dir, "default").expect("compile fixture");
    (dir, InMemorySemanticProvider::new(snapshot))
}

fn attr_str<'a>(op: &'a Operation, key: &str) -> Option<&'a str> {
    match op.attrs.get(key) {
        Some(dendro_ir::Attr::Str(value)) => Some(value.as_str()),
        _ => None,
    }
}

fn parse_odata(
    target: &str,
    query: &str,
    provider: &InMemorySemanticProvider,
    output: IrDialect,
    roles: &[&str],
    scope: Option<&SemanticScopeContext>,
    search_provider: Option<&dyn SearchProvider>,
) -> Result<dendro_parse::ParsedOdata, String> {
    let meta = InMemoryCatalog::new(true);
    let access = SemanticAccessContext::with_roles(roles.iter().copied());
    let mut ctx = RewriteContext::with_semantic(&meta, provider).with_access_context(&access);
    if let Some(scope) = scope {
        ctx = ctx.with_scope(scope);
    }
    if let Some(search_provider) = search_provider {
        ctx = ctx.with_search_provider(search_provider);
    }
    let parsed = parse_odata_to_ssa(target, query, output, Some(&ctx))?;
    dendro_ir::verify(&parsed.module).map_err(|errors| format!("{errors:?}"))?;
    if let Some(count) = &parsed.count {
        dendro_ir::verify(&count.module).map_err(|errors| format!("count: {errors:?}"))?;
    }
    Ok(parsed)
}

struct RecordingProvider {
    name: String,
    response: SearchResponse,
    last_request: Mutex<Option<SearchRequest>>,
    capabilities: SearchProviderCapabilities,
}

impl RecordingProvider {
    fn new(name: &str, hits: Vec<(&str, f64)>) -> Self {
        let capabilities = SearchProviderCapabilities {
            name: name.to_string(),
            supports_tenant_isolation: true,
            supports_deployment_isolation: true,
            supports_ranking: true,
            supports_limit_offset: true,
        };
        Self {
            name: name.to_string(),
            response: SearchResponse {
                hits: hits
                    .into_iter()
                    .map(|(key, score)| SearchHit {
                        record_key: key.to_string(),
                        score,
                    })
                    .collect(),
                total: None,
                provider: name.to_string(),
            },
            last_request: Mutex::new(None),
            capabilities,
        }
    }

    fn last_request(&self) -> SearchRequest {
        self.last_request
            .lock()
            .expect("lock")
            .clone()
            .expect("provider called")
    }
}

impl SearchProvider for RecordingProvider {
    fn provider_name(&self) -> &str {
        &self.name
    }

    fn capabilities(&self) -> SearchProviderCapabilities {
        self.capabilities.clone()
    }

    fn search(&self, request: &SearchRequest) -> MetaResult<SearchResponse> {
        *self.last_request.lock().expect("lock") = Some(request.clone());
        Ok(self.response.clone())
    }
}

const NATIVE_INDEX: &str = r#"apiVersion: dendro.semantic/v1
kind: SearchIndex
id: orders_native
target: entity:sales.order
fields: [order_no, note]
language: simple
"#;

const EXTERNAL_INDEX: &str = r#"apiVersion: dendro.semantic/v1
kind: SearchIndex
id: orders_external
target: entity:sales.order
fields: [order_no, note]
lane: external
provider: memory
"#;

const VIEW_EXTERNAL_INDEX: &str = r#"apiVersion: dendro.semantic/v1
kind: SearchIndex
id: orders_view_search
target: view:sales.order.form
fields: [order_no, note]
lane: external
provider: memory
"#;

#[test]
fn native_search_lowers_pg_mysql_with_policies_masks_and_count() {
    let (dir, provider) = compile_fixture("native", NATIVE_INDEX);
    assert_eq!(
        provider
            .active_snapshot()
            .unwrap()
            .unwrap()
            .search_index("orders_native")
            .unwrap()
            .fields,
        vec!["order_no", "note"]
    );

    let query =
        "$search=urgent%20delivery&$select=order_no,note&$filter=amount%20ge%2010&$count=true";
    let parsed = parse_odata(
        "entity:sales.order",
        query,
        &provider,
        IrDialect::Pg,
        &["clerk"],
        None,
        None,
    )
    .expect("PG native search lowers");
    let sql = parsed.emit_sql().expect("emit PG search");
    assert!(sql.contains("to_tsvector('simple'"), "{sql}");
    assert!(sql.contains("plainto_tsquery('simple', 'urgent delivery')"), "{sql}");
    assert!(sql.contains("order_number"), "{sql}");
    assert!(sql.contains("note_text"), "{sql}");
    assert!(sql.contains("amount >= 10"), "{sql}");
    assert!(sql.contains("tenant_id = 42"), "row policy: {sql}");
    assert!(sql.contains("'***' AS note"), "mask projection: {sql}");
    let count_sql = parsed
        .emit_count_sql()
        .expect("emit count")
        .expect("count query");
    assert!(count_sql.contains("COUNT(*)"), "{count_sql}");
    assert!(count_sql.contains("plainto_tsquery('simple', 'urgent delivery')"), "{count_sql}");
    assert!(count_sql.contains("tenant_id = 42"), "{count_sql}");
    assert!(!count_sql.contains("'***' AS"), "{count_sql}");

    let mysql = parse_odata(
        "entity:sales.order",
        "$search=urgent%20delivery&$select=order_no,note",
        &provider,
        IrDialect::Mysql,
        &["clerk"],
        None,
        None,
    )
    .expect("MySQL native search lowers");
    let sql = mysql.emit_sql().expect("emit MySQL search");
    assert!(sql.contains("MATCH("), "{sql}");
    assert!(sql.contains("order_number"), "{sql}");
    assert!(sql.contains("note_text"), "{sql}");
    assert!(
        sql.contains("AGAINST ('urgent delivery' IN NATURAL LANGUAGE MODE)"),
        "{sql}"
    );
    assert!(sql.contains("tenant_id = 42"), "{sql}");

    let sqlite = parse_odata(
        "entity:sales.order",
        "$search=urgent&$select=order_no",
        &provider,
        IrDialect::Sqlite,
        &["clerk"],
        None,
        None,
    )
    .expect_err("SQLite native search fails closed");
    assert!(
        sqlite.contains("native full-text search is not supported for dialect sqlite"),
        "{sqlite}"
    );
    let duckdb = parse_odata(
        "entity:sales.order",
        "$search=urgent&$select=order_no",
        &provider,
        IrDialect::Duckdb,
        &["clerk"],
        None,
        None,
    )
    .expect_err("DuckDB native search fails closed");
    assert!(
        duckdb.contains("native full-text search is not supported for dialect duckdb"),
        "{duckdb}"
    );
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn paging_language_and_parse_errors_fail_closed() {
    let english = r#"apiVersion: dendro.semantic/v1
kind: SearchIndex
id: orders_native
target: entity:sales.order
fields: [note]
language: english
"#;
    let (dir, provider) = compile_fixture("language", english);
    let parsed = parse_odata(
        "entity:sales.order",
        "$search=urgent&$select=order_no",
        &provider,
        IrDialect::Mysql,
        &["clerk"],
        None,
        None,
    )
    .expect("MySQL parse succeeds before emit");
    let error = parsed.emit_sql().expect_err("MySQL language fails closed");
    assert!(
        error.contains("does not support language `english`"),
        "{error}"
    );
    let pg = parse_odata(
        "entity:sales.order",
        "$search=urgent&$select=order_no",
        &provider,
        IrDialect::Pg,
        &["clerk"],
        None,
        None,
    )
    .expect("PG language lowers");
    assert!(pg.emit_sql().unwrap().contains("to_tsvector('english'"));
    let error = parse_odata(
        "entity:sales.order",
        "$search=&$select=order_no",
        &provider,
        IrDialect::Pg,
        &["clerk"],
        None,
        None,
    )
    .expect_err("empty search fails");
    assert!(error.contains("`$search` must not be empty"), "{error}");
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn external_provider_returns_keys_and_local_query_enforces_scope_and_policies() {
    let (dir, provider) = compile_fixture("external", EXTERNAL_INDEX);
    let recorder = RecordingProvider::new("memory", vec![("3", 2.0), ("1", 1.0)]);
    let scope = SemanticScopeContext::new(IrDialect::Pg)
        .with_deployment("prod")
        .with_tenant("tenant-a");
    let parsed = parse_odata(
        "entity:sales.order",
        "$search=urgent%20delivery&$select=order_no,note&$count=true",
        &provider,
        IrDialect::Pg,
        &["clerk"],
        Some(&scope),
        Some(&recorder),
    )
    .expect("external search lowers");
    let request = recorder.last_request();
    assert_eq!(request.index_id, "orders_external");
    assert_eq!(request.target, "entity:sales.order");
    assert_eq!(request.query, "urgent delivery");
    assert_eq!(request.fields, vec!["order_no", "note"]);
    assert_eq!(request.language, "simple");
    assert_eq!(request.limit, None);
    assert_eq!(request.offset, 0);
    assert_eq!(request.roles, vec!["clerk"]);
    assert_eq!(request.tenant.as_deref(), Some("tenant-a"));
    assert_eq!(request.deployment.as_deref(), Some("prod"));
    assert_eq!(request.provider.as_deref(), Some("memory"));

    let sql = parsed.emit_sql().expect("emit external search");
    assert!(sql.contains("FROM orders_a"), "tenant binding: {sql}");
    assert!(sql.contains("id IN (3, 1)"), "key filter: {sql}");
    assert!(sql.contains("tenant_id = 42"), "row policy: {sql}");
    assert!(sql.contains("'***' AS note"), "mask projection: {sql}");
    let count_sql = parsed
        .emit_count_sql()
        .expect("emit count")
        .expect("count query");
    assert!(count_sql.contains("COUNT(*)"), "{count_sql}");
    assert!(count_sql.contains("id IN (3, 1)"), "{count_sql}");
    assert!(count_sql.contains("tenant_id = 42"), "{count_sql}");
    assert!(!count_sql.contains("'***' AS"), "{count_sql}");

    // External lane works on SQLite/DuckDB because no native SQL extension is used.
    let sqlite = parse_odata(
        "entity:sales.order",
        "$search=urgent&$select=order_no",
        &provider,
        IrDialect::Sqlite,
        &["clerk"],
        None,
        Some(&RecordingProvider::new("memory", vec![("1", 1.0)])),
    )
    .expect("SQLite external search lowers");
    assert!(sqlite.emit_sql().unwrap().contains("id IN (1)"));
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn external_provider_fails_closed_without_provider_or_on_bad_results() {
    let (dir, provider) = compile_fixture("external_errors", EXTERNAL_INDEX);
    let error = parse_odata(
        "entity:sales.order",
        "$search=urgent&$select=order_no",
        &provider,
        IrDialect::Pg,
        &["clerk"],
        None,
        None,
    )
    .expect_err("missing provider fails");
    assert!(
        error.contains("requires an injected SearchProvider `memory`"),
        "{error}"
    );

    let wrong = RecordingProvider::new("other", vec![("1", 1.0)]);
    let error = parse_odata(
        "entity:sales.order",
        "$search=urgent&$select=order_no",
        &provider,
        IrDialect::Pg,
        &["clerk"],
        None,
        Some(&wrong),
    )
    .expect_err("provider mismatch fails");
    assert!(error.contains("search provider mismatch"), "{error}");
    assert!(error.contains("expected `memory`"), "{error}");

    let bad_key = RecordingProvider::new("memory", vec![("abc", 1.0)]);
    let error = parse_odata(
        "entity:sales.order",
        "$search=urgent&$select=order_no",
        &provider,
        IrDialect::Pg,
        &["clerk"],
        None,
        Some(&bad_key),
    )
    .expect_err("non-integer key fails");
    assert!(error.contains("non-integer record key `abc`"), "{error}");

    let duplicate = RecordingProvider::new("memory", vec![("1", 1.0), ("1", 0.5)]);
    let error = parse_odata(
        "entity:sales.order",
        "$search=urgent&$select=order_no",
        &provider,
        IrDialect::Pg,
        &["clerk"],
        None,
        Some(&duplicate),
    )
    .expect_err("duplicate keys fail");
    assert!(error.contains("duplicate record key `1`"), "{error}");

    let negative = RecordingProvider::new("memory", vec![("1", -1.0)]);
    let error = parse_odata(
        "entity:sales.order",
        "$search=urgent&$select=order_no",
        &provider,
        IrDialect::Pg,
        &["clerk"],
        None,
        Some(&negative),
    )
    .expect_err("negative score fails");
    assert!(error.contains("invalid score"), "{error}");

    let no_hits = RecordingProvider::new("memory", vec![]);
    let parsed = parse_odata(
        "entity:sales.order",
        "$search=urgent&$select=order_no&$count=true",
        &provider,
        IrDialect::Pg,
        &["clerk"],
        None,
        Some(&no_hits),
    )
    .expect("empty result still lowers");
    let sql = parsed.emit_sql().unwrap();
    assert!(sql.contains("FALSE"), "no-hit filter: {sql}");
    assert!(sql.contains("tenant_id = 42"), "{sql}");
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn search_field_policy_and_index_resolution_fail_closed() {
    let denied_index = r#"apiVersion: dendro.semantic/v1
kind: SearchIndex
id: state_search
target: entity:sales.order
fields: [state]
lane: external
provider: memory
"#;
    let (dir, provider) = compile_fixture("denied", denied_index);
    let recorder = RecordingProvider::new("memory", vec![("1", 1.0)]);
    let error = parse_odata(
        "entity:sales.order",
        "$search=open&$select=order_no",
        &provider,
        IrDialect::Pg,
        &["restricted"],
        None,
        Some(&recorder),
    )
    .expect_err("denied field fails before provider");
    assert!(error.contains("semantic policy denied search field `state`"), "{error}");
    let _ = fs::remove_dir_all(dir);

    let sensitive_index = r#"apiVersion: dendro.semantic/v1
kind: SearchIndex
id: secret_search
target: entity:sales.order
fields: [secret]
lane: external
provider: memory
"#;
    let (dir, provider) = compile_fixture("sensitive", sensitive_index);
    let error = parse_odata(
        "entity:sales.order",
        "$search=topsecret&$select=order_no",
        &provider,
        IrDialect::Pg,
        &["clerk"],
        None,
        Some(&RecordingProvider::new("memory", vec![("1", 1.0)])),
    )
    .expect_err("sensitive field without allow fails");
    assert!(error.contains("semantic policy denied sensitive search field `secret`"), "{error}");
    let _ = fs::remove_dir_all(dir);

    let (dir, provider) = compile_fixture("missing", RAW_INDEX_EMPTY_PLACEHOLDER);
    let error = parse_odata(
        "entity:sales.order",
        "$search=urgent&$select=order_no",
        &provider,
        IrDialect::Pg,
        &["clerk"],
        None,
        None,
    )
    .expect_err("no index fails");
    assert!(error.contains("no search index is declared"), "{error}");
    let _ = fs::remove_dir_all(dir);

    let duplicate_indexes = format!(
        "{NATIVE_INDEX}---\napiVersion: dendro.semantic/v1\nkind: SearchIndex\nid: orders_native2\ntarget: entity:sales.order\nfields: [note]\n"
    );
    let (dir, provider) = compile_fixture("ambiguous", &duplicate_indexes);
    let error = parse_odata(
        "entity:sales.order",
        "$search=urgent&$select=order_no",
        &provider,
        IrDialect::Pg,
        &["clerk"],
        None,
        None,
    )
    .expect_err("multiple indexes fail");
    assert!(error.contains("multiple search indexes are declared"), "{error}");
    let _ = fs::remove_dir_all(dir);
}

const RAW_INDEX_EMPTY_PLACEHOLDER: &str = "";

#[test]
fn view_target_external_search_and_reference_provider() {
    let (dir, provider) = compile_fixture("view", VIEW_EXTERNAL_INDEX);
    let search_provider = MemorySearchProvider::new("memory")
        .with_document(
            MemorySearchDocument::new("orders_view_search", "1")
                .with_field("order_no", "SO-1")
                .with_field("note", "urgent delivery"),
        )
        .expect("doc 1")
        .with_document(
            MemorySearchDocument::new("orders_view_search", "2")
                .with_field("order_no", "SO-2")
                .with_field("note", "urgent"),
        )
        .expect("doc 2");
    let parsed = parse_odata(
        "view:sales.order.form",
        "$search=urgent%20delivery&$select=order_no&$count=true",
        &provider,
        IrDialect::Sqlite,
        &["clerk"],
        None,
        Some(&search_provider),
    )
    .expect("view external search lowers");
    let sql = parsed.emit_sql().expect("emit view search");
    assert!(sql.contains("FROM orders"), "{sql}");
    assert!(sql.contains("id IN (1)"), "{sql}");
    assert!(sql.contains("tenant_id = 42"), "{sql}");
    let count = parsed.emit_count_sql().unwrap().unwrap();
    assert!(count.contains("id IN (1)"), "{count}");
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn oql_search_function_lowers_through_std_search() {
    let (dir, provider) = compile_fixture("oql", NATIVE_INDEX);
    let meta = InMemoryCatalog::new(true);
    let access = SemanticAccessContext::with_roles(["clerk"]);
    let ctx = RewriteContext::with_semantic(&meta, &provider).with_access_context(&access);
    let parsed = parse_oql_to_ssa(
        "SELECT order_no FROM sales.order WHERE SEARCH(note, 'urgent delivery')",
        IrDialect::Pg,
        Some(&ctx),
    )
    .expect("OQL SEARCH lowers");
    let sql = parsed.emit_sql().expect("emit OQL search");
    assert!(sql.contains("to_tsvector('simple'"), "{sql}");
    assert!(sql.contains("note_text"), "{sql}");
    assert!(sql.contains("plainto_tsquery('simple', 'urgent delivery')"), "{sql}");
    let search_op = parsed
        .module
        .ops
        .iter()
        .find(|op| op.name == "std.search")
        .expect("std.search op");
    assert_eq!(attr_str(search_op, "query"), Some("urgent delivery"));
    assert_eq!(search_op.operands.len(), 1);

    let error = parse_oql_to_ssa(
        "SELECT order_no FROM sales.order WHERE SEARCH(note)",
        IrDialect::Pg,
        Some(&ctx),
    )
    .expect_err("SEARCH without query fails");
    assert!(error.contains("SEARCH query must be a string literal"), "{error}");

    let sqlite_parsed = parse_oql_to_ssa(
        "SELECT order_no FROM sales.order WHERE SEARCH(note, 'urgent')",
        IrDialect::Sqlite,
        Some(&ctx),
    )
    .expect("OQL parse succeeds; native emit fails closed");
    let error = sqlite_parsed
        .emit_sql()
        .expect_err("SQLite native OQL search fails at emit");
    assert!(
        error.contains("native full-text lowering is unsupported for sqlite"),
        "{error}"
    );
    let _ = fs::remove_dir_all(dir);
}
