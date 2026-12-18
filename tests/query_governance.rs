//! Keyset/cursor pagination and query safety-governance integration tests.

use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use dendro_ir::channel::Dialect as IrDialect;
use dendro_ir::meta::InMemoryCatalog;
use dendro_ir::observe::RewriteContext;
use dendro_ir::query_governance::{
    KeysetCursorPayload, KeysetCursorValue, QueryCancelToken, QueryGovernor, QueryLimitKind,
    QueryLimits, QueryStreamPage,
};
use dendro_ir::semantic::{
    SemanticAccessContext, SemanticScopeContext,
};
use dendro_parse::{parse_odata_to_ssa, parse_oql_to_ssa, ParsedOdata, ParsedOql};
use dendro_semantic::{compile_directory, InMemorySemanticProvider};

fn temp_dir(name: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "dendro_query_gov_{name}_{}_{nanos}",
        std::process::id()
    ));
    fs::create_dir_all(&dir).expect("temp dir");
    dir
}

fn fixture() -> (PathBuf, InMemorySemanticProvider) {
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
  - { id: order_no, type: "string(32)", nullable: false, writable: false }
  - { id: state, type: "string(16)", nullable: false, writable: false }
  - { id: note, type: text, nullable: true, writable: false }
  - { id: tenant_id, type: integer, nullable: false, writable: false }
  - { id: amount, type: "decimal(18,2)", nullable: true, writable: false }
---
apiVersion: dendro.semantic/v1
kind: Binding
id: b.order
target: entity:sales.order
relation: orders
fields:
  id: id
  order_no: order_number
  state: state
  note: note_text
  tenant_id: tenant_id
  amount: amount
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
    - { op: field, ref: "entity:sales.order#tenant_id" }
    - { op: literal, value: 42 }
"#,
    )
    .expect("write fixture");
    let snapshot = compile_directory(&dir, "default").expect("compile fixture");
    (dir, InMemorySemanticProvider::new(snapshot))
}

fn parse_odata(
    target: &str,
    query: &str,
    dialect: IrDialect,
    provider: &InMemorySemanticProvider,
    limits: Option<&QueryLimits>,
    cancel: Option<&QueryCancelToken>,
    scope: Option<&SemanticScopeContext>,
) -> Result<ParsedOdata, String> {
    let meta = InMemoryCatalog::new(true);
    let access = SemanticAccessContext::with_roles(["clerk"]);
    let mut ctx = RewriteContext::with_semantic(&meta, provider).with_access_context(&access);
    if let Some(limits) = limits {
        ctx = ctx.with_query_limits(limits);
    }
    if let Some(cancel) = cancel {
        ctx = ctx.with_cancel_token(cancel);
    }
    if let Some(scope) = scope {
        ctx = ctx.with_scope(scope);
    }
    let parsed = parse_odata_to_ssa(target, query, dialect, Some(&ctx))?;
    dendro_ir::verify(&parsed.module).map_err(|errors| format!("{errors:?}"))?;
    if let Some(count) = &parsed.count {
        dendro_ir::verify(&count.module).map_err(|errors| format!("count: {errors:?}"))?;
    }
    Ok(parsed)
}

fn parse_oql(
    query: &str,
    dialect: IrDialect,
    provider: &InMemorySemanticProvider,
    limits: Option<&QueryLimits>,
    cancel: Option<&QueryCancelToken>,
) -> Result<ParsedOql, String> {
    let meta = InMemoryCatalog::new(true);
    let access = SemanticAccessContext::with_roles(["clerk"]);
    let mut ctx = RewriteContext::with_semantic(&meta, provider).with_access_context(&access);
    if let Some(limits) = limits {
        ctx = ctx.with_query_limits(limits);
    }
    if let Some(cancel) = cancel {
        ctx = ctx.with_cancel_token(cancel);
    }
    let parsed = parse_oql_to_ssa(query, dialect, Some(&ctx))?;
    dendro_ir::verify(&parsed.module).map_err(|errors| format!("{errors:?}"))?;
    Ok(parsed)
}

#[test]
fn odata_keyset_pagination_issues_and_validates_bound_cursors() {
    let (dir, provider) = fixture();
    let first_query = "$filter=tenant_id%20eq%2042&$orderby=order_no%20desc,id\
                       &$top=2&$select=id,order_no&$count=true";
    let first = parse_odata(
        "entity:sales.order",
        first_query,
        IrDialect::Pg,
        &provider,
        None,
        None,
        None,
    )
    .expect("first keyset page lowers");
    assert_eq!(first.effective_limit, Some(2));
    let keyset = first.keyset.as_ref().expect("stable order exposes keyset");
    assert_eq!(keyset.object_id, "entity:sales.order");
    assert_eq!(keyset.order.len(), 2);
    assert_eq!(keyset.order[0].field, "order_no");
    assert_eq!(keyset.order[0].direction.as_str(), "desc");
    assert_eq!(keyset.order[1].field, "id");
    assert_eq!(keyset.order[1].direction.as_str(), "asc");
    assert_eq!(keyset.current_values, None);
    let first_sql = first.emit_sql().expect("emit first page");
    assert!(first_sql.contains("ORDER BY"), "{first_sql}");
    assert!(first_sql.contains("LIMIT 2"), "{first_sql}");
    assert!(first_sql.contains("tenant_id = 42"), "row policy: {first_sql}");

    let token = keyset
        .encode_next_cursor(vec![
            KeysetCursorValue::Text("SO-3".to_string()),
            KeysetCursorValue::Int(42),
        ])
        .expect("encode next cursor");
    assert!(token.starts_with("dck1."));
    let next_query = format!(
        "$filter=tenant_id%20eq%2042&$orderby=order_no%20desc,id&$top=2&$select=id,order_no&$count=true&$skiptoken={token}"
    );
    let next = parse_odata(
        "entity:sales.order",
        &next_query,
        IrDialect::Pg,
        &provider,
        None,
        None,
        None,
    )
    .expect("next keyset page lowers");
    let next_keyset = next.keyset.as_ref().expect("continuation keyset metadata");
    assert_eq!(
        next_keyset.current_values,
        Some(vec![
            KeysetCursorValue::Text("SO-3".to_string()),
            KeysetCursorValue::Int(42)
        ])
    );
    let next_sql = next.emit_sql().expect("emit next page");
    assert!(next_sql.contains("order_number < 'SO-3'"), "{next_sql}");
    assert!(next_sql.contains("order_number = 'SO-3'"), "{next_sql}");
    assert!(next_sql.contains("id > 42"), "{next_sql}");
    assert!(next_sql.contains("tenant_id = 42"), "row policy: {next_sql}");
    assert!(next_sql.contains("LIMIT 2"), "{next_sql}");
    let count_sql = next
        .emit_count_sql()
        .expect("emit count")
        .expect("count query");
    assert!(count_sql.contains("COUNT(*)"), "{count_sql}");
    assert!(count_sql.contains("tenant_id = 42"), "{count_sql}");
    assert!(
        !count_sql.contains("order_number <"),
        "count ignores keyset cursor: {count_sql}"
    );

    // Cursor is bound to filter/search/order/snapshot/scope.
    let wrong_filter = format!(
        "$filter=tenant_id%20eq%2043&$orderby=order_no%20desc,id&$top=2&$select=id&$skiptoken={token}"
    );
    let error = parse_odata(
        "entity:sales.order",
        &wrong_filter,
        IrDialect::Pg,
        &provider,
        None,
        None,
        None,
    )
    .expect_err("filter mismatch fails");
    assert!(error.contains("filter/search fingerprint"), "{error}");
    let wrong_order = format!(
        "$filter=tenant_id%20eq%2042&$orderby=order_no%20asc,id&$top=2&$select=id&$skiptoken={token}"
    );
    let error = parse_odata(
        "entity:sales.order",
        &wrong_order,
        IrDialect::Pg,
        &provider,
        None,
        None,
        None,
    )
    .expect_err("order direction mismatch fails");
    assert!(error.contains("order keys/directions"), "{error}");
    let scope_a = SemanticScopeContext::new(IrDialect::Pg).with_tenant("tenant-a");
    let scope_b = SemanticScopeContext::new(IrDialect::Pg).with_tenant("tenant-b");
    let scoped_query = "$filter=tenant_id%20eq%2042&$orderby=order_no%20desc,id&$top=2&$select=id";
    let scoped_first = parse_odata(
        "entity:sales.order",
        scoped_query,
        IrDialect::Pg,
        &provider,
        None,
        None,
        Some(&scope_a),
    )
    .expect("scoped first page");
    let scoped_token = scoped_first
        .keyset
        .as_ref()
        .unwrap()
        .encode_next_cursor(vec![
            KeysetCursorValue::Text("SO-3".to_string()),
            KeysetCursorValue::Int(42),
        ])
        .unwrap();
    let scoped_next = format!("{scoped_query}&$skiptoken={scoped_token}");
    let error = parse_odata(
        "entity:sales.order",
        &scoped_next,
        IrDialect::Pg,
        &provider,
        None,
        None,
        Some(&scope_b),
    )
    .expect_err("scope mismatch fails");
    assert!(error.contains("scope"), "{error}");

    let tampered = format!("{token}x");
    let tampered_query = format!(
        "$filter=tenant_id%20eq%2042&$orderby=order_no%20desc,id&$top=2&$select=id&$skiptoken={tampered}"
    );
    let error = parse_odata(
        "entity:sales.order",
        &tampered_query,
        IrDialect::Pg,
        &provider,
        None,
        None,
        None,
    )
    .expect_err("tampered token fails");
    assert!(
        error.contains("checksum mismatch") || error.contains("base64url"),
        "{error}"
    );

    // Wrong typed value for the second order key.
    let wrong_type = first
        .keyset
        .as_ref()
        .unwrap()
        .encode_next_cursor(vec![
            KeysetCursorValue::Text("SO-3".to_string()),
            KeysetCursorValue::Text("42".to_string()),
        ])
        .unwrap();
    let wrong_type_query = format!(
        "$filter=tenant_id%20eq%2042&$orderby=order_no%20desc,id&$top=2&$select=id&$skiptoken={wrong_type}"
    );
    let error = parse_odata(
        "entity:sales.order",
        &wrong_type_query,
        IrDialect::Pg,
        &provider,
        None,
        None,
        None,
    )
    .expect_err("cursor type mismatch fails");
    assert!(error.contains("does not match order field `id`"), "{error}");

    // SQLite and DuckDB use the same IR predicate / keyset contract; tokens
    // are bound to the lowering scope (including dialect), so issue a fresh
    // first page for SQLite.
    let sqlite_first = parse_odata(
        "entity:sales.order",
        first_query,
        IrDialect::Sqlite,
        &provider,
        None,
        None,
        None,
    )
    .expect("SQLite first keyset page");
    let sqlite_token = sqlite_first
        .keyset
        .as_ref()
        .unwrap()
        .encode_next_cursor(vec![
            KeysetCursorValue::Text("SO-3".to_string()),
            KeysetCursorValue::Int(42),
        ])
        .unwrap();
    let sqlite_next = format!(
        "$filter=tenant_id%20eq%2042&$orderby=order_no%20desc,id&$top=2&$select=id,order_no&$count=true&$skiptoken={sqlite_token}"
    );
    let sqlite = parse_odata(
        "entity:sales.order",
        &sqlite_next,
        IrDialect::Sqlite,
        &provider,
        None,
        None,
        None,
    )
    .expect("SQLite keyset lowers");
    let sqlite_sql = sqlite.emit_sql().unwrap();
    assert!(sqlite_sql.contains("order_number < 'SO-3'"), "{sqlite_sql}");
    assert!(sqlite_sql.contains("id > 42"), "{sqlite_sql}");

    let _ = fs::remove_dir_all(dir);
}

#[test]
fn keyset_stable_order_requirements_fail_closed() {
    let (dir, provider) = fixture();
    let error = parse_odata(
        "entity:sales.order",
        "$top=2&$skiptoken=dck1.bad.bad",
        IrDialect::Pg,
        &provider,
        None,
        None,
        None,
    )
    .expect_err("skiptoken without orderby");
    assert!(error.contains("requires deterministic `$orderby`"), "{error}");

    let error = parse_odata(
        "entity:sales.order",
        "$orderby=order_no%20desc&$top=2&$skiptoken=dck1.bad.bad",
        IrDialect::Pg,
        &provider,
        None,
        None,
        None,
    )
    .expect_err("order missing primary key");
    assert!(error.contains("including primary key field `id`"), "{error}");

    let error = parse_odata(
        "entity:sales.order",
        "$top=2&$orderby=order_no%20desc,id&$skip=1&$skiptoken=dck1.bad.bad",
        IrDialect::Pg,
        &provider,
        None,
        None,
        None,
    )
    .expect_err("skiptoken with skip");
    assert!(error.contains("cannot be combined with `$skip`"), "{error}");

    let error = parse_odata(
        "entity:sales.order",
        "$top=2&$skiptoken=",
        IrDialect::Pg,
        &provider,
        None,
        None,
        None,
    )
    .expect_err("empty skiptoken");
    assert!(error.contains("`$skiptoken` must not be empty"), "{error}");

    let error = parse_odata(
        "entity:sales.order",
        "$top=2&$orderby=note,id&$skiptoken=dck1.bad.bad",
        IrDialect::Pg,
        &provider,
        None,
        None,
        None,
    )
    .expect_err("nullable keyset field rejected");
    assert!(error.contains("nullable"), "{error}");

    // First page without skiptoken still works with a non-keyset order but
    // exposes no keyset metadata.
    let unstable = parse_odata(
        "entity:sales.order",
        "$orderby=order_no%20desc&$top=2&$select=id",
        IrDialect::Pg,
        &provider,
        None,
        None,
        None,
    )
    .expect("offset page with unstable order still lowers");
    assert!(unstable.keyset.is_none());

    // Direct malformed payload binding is rejected before SQL lowering.
    let first = parse_odata(
        "entity:sales.order",
        "$orderby=order_no%20desc,id&$top=2&$select=id",
        IrDialect::Pg,
        &provider,
        None,
        None,
        None,
    )
    .expect("first page");
    let keyset = first.keyset.as_ref().unwrap();
    let bad_payload = KeysetCursorPayload::new(
        keyset.snapshot_id.clone(),
        keyset.content_hash.clone(),
        keyset.object_id.clone(),
        keyset.order.clone(),
        keyset.filter_fingerprint.clone(),
        keyset.scope.clone(),
        vec![KeysetCursorValue::Text("SO-3".to_string())],
    );
    let error = dendro_ir::query_governance::encode_keyset_cursor(&bad_payload)
        .expect_err("missing second cursor value");
    assert!(error.contains("order keys but"), "{error}");

    let _ = fs::remove_dir_all(dir);
}

#[test]
fn query_limits_apply_to_odata_and_oql_and_fail_closed() {
    let (dir, provider) = fixture();
    let limits = QueryLimits::default()
        .with_timeout_ms(1000)
        .with_max_rows(2)
        .with_max_bytes(256)
        .with_max_page_size(2);

    let page = parse_odata(
        "entity:sales.order",
        "$top=2&$select=id,order_no&$orderby=id",
        IrDialect::Pg,
        &provider,
        Some(&limits),
        None,
        None,
    )
    .expect("page within limits");
    assert_eq!(page.effective_limit, Some(2));
    assert_eq!(page.limits, limits);
    let page_sql = page.emit_sql().unwrap();
    assert!(page_sql.contains("LIMIT 2"), "{page_sql}");

    let error = parse_odata(
        "entity:sales.order",
        "$top=3&$select=id",
        IrDialect::Pg,
        &provider,
        Some(&limits),
        None,
        None,
    )
    .expect_err("page size above max_page_size");
    assert!(error.contains("query_max_page_size"), "{error}");
    assert!(error.contains("max_page_size 2"), "{error}");

    let no_top = parse_odata(
        "entity:sales.order",
        "$select=id",
        IrDialect::Pg,
        &provider,
        Some(&limits),
        None,
        None,
    )
    .expect("default cap injected");
    assert_eq!(no_top.effective_limit, Some(2));
    assert!(no_top.emit_sql().unwrap().contains("LIMIT 2"));

    let only_rows = QueryLimits::default().with_max_rows(2);
    let error = parse_odata(
        "entity:sales.order",
        "$top=3&$select=id",
        IrDialect::Pg,
        &provider,
        Some(&only_rows),
        None,
        None,
    )
    .expect_err("max_rows request exceeded");
    assert!(error.contains("query_max_rows"), "{error}");
    assert!(error.contains("max_rows 2"), "{error}");

    let oql = parse_oql(
        "SELECT id, order_no FROM sales.order",
        IrDialect::Pg,
        &provider,
        Some(&limits),
        None,
    )
    .expect("OQL default cap injected");
    assert_eq!(oql.effective_limit, Some(2));
    assert_eq!(oql.limits, limits);
    let oql_sql = oql.emit_sql().unwrap();
    assert!(oql_sql.contains("LIMIT 2"), "{oql_sql}");
    assert!(oql_sql.contains("tenant_id = 42"), "{oql_sql}");

    let error = parse_oql(
        "SELECT id FROM sales.order LIMIT 3",
        IrDialect::Pg,
        &provider,
        Some(&limits),
        None,
    )
    .expect_err("OQL limit exceeds max_rows");
    assert!(error.contains("query_max_rows"), "{error}");

    let explicit = parse_oql(
        "SELECT id FROM sales.order LIMIT 2 OFFSET 1",
        IrDialect::Pg,
        &provider,
        Some(&limits),
        None,
    )
    .expect("OQL limit within cap");
    assert_eq!(explicit.effective_limit, Some(2));
    let explicit_sql = explicit.emit_sql().unwrap();
    assert!(explicit_sql.contains("LIMIT 2"), "{explicit_sql}");
    assert!(explicit_sql.contains("OFFSET 1"), "{explicit_sql}");

    let zero_limits = QueryLimits::default().with_max_rows(0);
    let error = parse_odata(
        "entity:sales.order",
        "$select=id",
        IrDialect::Pg,
        &provider,
        Some(&zero_limits),
        None,
        None,
    )
    .expect_err("invalid limit config");
    assert!(error.contains("query_max_rows"), "{error}");

    let cancel = QueryCancelToken::new();
    cancel.cancel();
    let error = parse_odata(
        "entity:sales.order",
        "$select=id",
        IrDialect::Pg,
        &provider,
        None,
        Some(&cancel),
        None,
    )
    .expect_err("cancelled OData");
    assert!(error.contains("query_cancelled"), "{error}");
    let error = parse_oql(
        "SELECT id FROM sales.order",
        IrDialect::Pg,
        &provider,
        None,
        Some(&cancel),
    )
    .expect_err("cancelled OQL");
    assert!(error.contains("query_cancelled"), "{error}");

    let _ = fs::remove_dir_all(dir);
}

#[test]
fn streaming_governor_consumes_keyset_pages_under_limits_and_cancellation() {
    let (dir, provider) = fixture();
    let limits = QueryLimits::default()
        .with_timeout_ms(1000)
        .with_max_rows(4)
        .with_max_bytes(500)
        .with_max_page_size(2);
    let first = parse_odata(
        "entity:sales.order",
        "$orderby=id&$top=2&$select=id",
        IrDialect::Pg,
        &provider,
        Some(&limits),
        None,
        None,
    )
    .expect("page 1");
    let keyset = first.keyset.as_ref().expect("keyset meta");
    let cursor = keyset
        .encode_next_cursor(vec![KeysetCursorValue::Int(2)])
        .expect("cursor 1");
    let next = parse_odata(
        "entity:sales.order",
        &format!("$orderby=id&$top=2&$select=id&$skiptoken={cursor}"),
        IrDialect::Pg,
        &provider,
        Some(&limits),
        None,
        None,
    )
    .expect("page 2");
    let next_keyset = next.keyset.as_ref().unwrap();
    assert_eq!(
        next_keyset.current_values,
        Some(vec![KeysetCursorValue::Int(2)])
    );
    let cursor2 = next_keyset
        .encode_next_cursor(vec![KeysetCursorValue::Int(4)])
        .expect("cursor 2");

    let cancel = QueryCancelToken::new();
    let mut governor =
        QueryGovernor::new(first.limits.clone(), cancel.clone(), 5_000).expect("governor");
    let page1 = QueryStreamPage {
        rows: 2,
        bytes: 200,
        has_more: true,
        next_cursor: Some(cursor),
    };
    governor.observe_page(&page1, 5_100).expect("page 1 governed");
    let page2 = QueryStreamPage {
        rows: 2,
        bytes: 200,
        has_more: true,
        next_cursor: Some(cursor2),
    };
    governor.observe_page(&page2, 5_200).expect("page 2 governed");
    assert_eq!(governor.pages(), 2);
    assert_eq!(governor.rows(), 4);
    assert_eq!(governor.bytes(), 400);
    let page3 = QueryStreamPage {
        rows: 1,
        bytes: 150,
        has_more: true,
        next_cursor: Some("dck1.next".to_string()),
    };
    let error = governor.observe_page(&page3, 5_300).expect_err("page 3 exceeds rows");
    assert_eq!(error.kind, QueryLimitKind::MaxRows);
    assert_eq!(error.code(), "query_max_rows");
    assert_eq!(error.observed, 5);

    let mut bytes_governor = QueryGovernor::new(
        QueryLimits::default().with_max_bytes(300),
        cancel.clone(),
        0,
    )
    .expect("governor");
    let page = QueryStreamPage {
        rows: 1,
        bytes: 301,
        has_more: false,
        next_cursor: None,
    };
    let error = bytes_governor
        .observe_page(&page, 1)
        .expect_err("bytes limit");
    assert_eq!(error.kind, QueryLimitKind::MaxBytes);

    let mut timeout_governor =
        QueryGovernor::new(QueryLimits::default().with_timeout_ms(100), cancel.clone(), 1_000)
            .expect("governor");
    let error = timeout_governor
        .observe_rows(1, 1_100)
        .expect_err("timeout boundary");
    assert_eq!(error.kind, QueryLimitKind::Timeout);

    cancel.cancel();
    let mut cancelled_governor = QueryGovernor::new(QueryLimits::default(), cancel.clone(), 0)
        .expect("governor");
    let page = QueryStreamPage {
        rows: 1,
        bytes: 1,
        has_more: false,
        next_cursor: None,
    };
    let error = cancelled_governor
        .observe_page(&page, 1)
        .expect_err("cancelled stream");
    assert_eq!(error.kind, QueryLimitKind::Cancelled);

    let _ = fs::remove_dir_all(dir);
}
