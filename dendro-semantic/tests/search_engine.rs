//! Real HTTP/JSON external search engine adapter and explicit index sync tests
//! against a local mock HTTP server.

use std::collections::BTreeMap;
use std::fs;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use dendro_aef::search::{
    search_sync_batch_hash, SearchLane, SearchProvider, SearchRequest, SearchSyncBatch,
    SearchSyncDocument,
};
use dendro_semantic::{
    ElasticsearchSearchConfig, ElasticsearchSearchProvider, FileSearchSyncStore,
    SearchIndexSyncExecutor,
};

fn temp_dir(name: &str) -> std::path::PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "dendro_search_engine_{name}_{}_{nanos}",
        std::process::id()
    ));
    fs::create_dir_all(&dir).expect("temp dir");
    dir
}

#[derive(Debug, Clone)]
struct RecordedRequest {
    method: String,
    path: String,
    headers: BTreeMap<String, String>,
    body: String,
}

struct MockServer {
    base_url: String,
    requests: Arc<Mutex<Vec<RecordedRequest>>>,
    handle: Option<JoinHandle<()>>,
}

impl MockServer {
    fn start(responses: Vec<(u16, String)>) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind mock server");
        let address = listener.local_addr().expect("local addr");
        let requests = Arc::new(Mutex::new(Vec::new()));
        let recorder = requests.clone();
        let handle = std::thread::spawn(move || {
            for (status, response_body) in responses {
                let (mut stream, _) = listener.accept().expect("accept");
                stream
                    .set_read_timeout(Some(Duration::from_secs(2)))
                    .expect("timeout");
                let mut raw = Vec::new();
                let mut buffer = [0u8; 4096];
                let header_end = loop {
                    let read = stream.read(&mut buffer).expect("read request");
                    if read == 0 {
                        panic!("request closed before headers");
                    }
                    raw.extend_from_slice(&buffer[..read]);
                    if let Some(position) =
                        raw.windows(4).position(|window| window == b"\r\n\r\n")
                    {
                        break position;
                    }
                };
                let header_text =
                    String::from_utf8_lossy(&raw[..header_end]).into_owned();
                let mut lines = header_text.split("\r\n");
                let request_line = lines.next().expect("request line");
                let mut parts = request_line.split_whitespace();
                let method = parts.next().unwrap_or("").to_string();
                let path = parts.next().unwrap_or("").to_string();
                let mut headers = BTreeMap::new();
                for line in lines {
                    if let Some((name, value)) = line.split_once(':') {
                        headers.insert(name.trim().to_ascii_lowercase(), value.trim().to_string());
                    }
                }
                let length = headers
                    .get("content-length")
                    .and_then(|value| value.parse::<usize>().ok())
                    .unwrap_or(0);
                let body_start = header_end + 4;
                while raw.len() < body_start + length {
                    let read = stream.read(&mut buffer).expect("read body");
                    if read == 0 {
                        break;
                    }
                    raw.extend_from_slice(&buffer[..read]);
                }
                let request_body = String::from_utf8_lossy(
                    &raw[body_start..(body_start + length).min(raw.len())],
                )
                .into_owned();
                recorder.lock().expect("lock").push(RecordedRequest {
                    method,
                    path,
                    headers,
                    body: request_body,
                });
                let response = format!(
                    "HTTP/1.1 {status} OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{response_body}",
                    response_body.len()
                );
                let _ = stream.write_all(response.as_bytes());
                let _ = stream.flush();
            }
        });
        Self {
            base_url: format!("http://{}", address),
            requests,
            handle: Some(handle),
        }
    }

    fn requests(&self) -> Vec<RecordedRequest> {
        self.requests.lock().expect("lock").clone()
    }

    fn finish(mut self) -> Vec<RecordedRequest> {
        if let Some(handle) = self.handle.take() {
            handle.join().expect("mock server join");
        }
        self.requests()
    }
}

fn hit_response() -> String {
    r#"{"hits":{"total":{"value":2,"relation":"eq"},"hits":[
        {"_id":"1","_score":4.5,"_source":{"record_key":"1"}},
        {"_id":"2","_score":1.25,"_source":{"record_key":"2","note":"ignored"}}
      ]}}"#
        .to_string()
}

fn search_request() -> SearchRequest {
    SearchRequest {
        index_id: "orders_search".to_string(),
        target: "entity:sales.order".to_string(),
        query: "urgent delivery".to_string(),
        fields: vec!["order_no".to_string(), "note".to_string()],
        language: "simple".to_string(),
        limit: Some(2),
        offset: 1,
        roles: vec!["clerk".to_string()],
        tenant: Some("tenant-a".to_string()),
        deployment: Some("prod".to_string()),
        provider: Some("elastic".to_string()),
    }
}

#[test]
fn elasticsearch_search_builds_scoped_dsl_and_parses_hits() {
    let server = MockServer::start(vec![(200, hit_response())]);
    let config = ElasticsearchSearchConfig::new(&server.base_url)
        .with_provider_name("elastic")
        .with_auth_header("ApiKey super-secret")
        .with_default_limit(5);
    assert!(!format!("{config:?}").contains("super-secret"));
    assert!(format!("{config:?}").contains("ApiKey ***"));
    let provider = ElasticsearchSearchProvider::new(config).expect("provider");
    let response = provider.search(&search_request()).expect("search succeeds");
    assert_eq!(response.provider, "elastic");
    assert_eq!(response.total, Some(2));
    assert_eq!(response.hits.len(), 2);
    assert_eq!(response.hits[0].record_key, "1");
    assert_eq!(response.hits[0].score, 4.5);
    assert_eq!(response.hits[1].record_key, "2");
    assert_eq!(response.hits[1].score, 1.25);
    let requests = server.finish();
    assert_eq!(requests.len(), 1);
    let request = &requests[0];
    assert_eq!(request.method, "POST");
    assert_eq!(request.path, "/orders_search/_search");
    assert_eq!(
        request.headers.get("authorization").map(String::as_str),
        Some("ApiKey super-secret")
    );
    assert_eq!(
        request.headers.get("content-type").map(String::as_str),
        Some("application/json")
    );
    let body: serde_json::Value = serde_json::from_str(&request.body).expect("request json");
    assert_eq!(body["query"]["bool"]["must"][0]["multi_match"]["query"], "urgent delivery");
    assert_eq!(
        body["query"]["bool"]["must"][0]["multi_match"]["fields"],
        serde_json::json!(["order_no", "note"])
    );
    assert_eq!(
        body["query"]["bool"]["filter"],
        serde_json::json!([
            {"term": {"tenant": "tenant-a"}},
            {"term": {"deployment": "prod"}}
        ])
    );
    assert_eq!(body["size"], 2);
    assert_eq!(body["from"], 1);
    assert_eq!(body["_source"], serde_json::json!(["record_key"]));
    assert!(body["sort"].as_array().is_some());

    // Unscoped request omits tenant/deployment filters and `from`, and applies
    // configured default_limit.
    let server = MockServer::start(vec![(200, hit_response())]);
    let provider = ElasticsearchSearchProvider::new(
        ElasticsearchSearchConfig::new(&server.base_url)
            .with_provider_name("elastic")
            .with_default_limit(5),
    )
    .expect("provider");
    let mut request = search_request();
    request.tenant = None;
    request.deployment = None;
    request.limit = None;
    request.offset = 0;
    provider.search(&request).expect("unscoped search");
    let request = &server.finish()[0];
    let body: serde_json::Value = serde_json::from_str(&request.body).unwrap();
    assert!(body["query"]["bool"].get("filter").is_none());
    assert_eq!(body["size"], 5);
    assert!(body.get("from").is_none());
}

#[test]
fn elasticsearch_search_fail_closed_errors() {
    let error = ElasticsearchSearchProvider::from_url("https://example.test")
        .expect_err("https requires TLS");
    assert!(error.message.contains("TLS"), "{error}");
    assert!(ElasticsearchSearchProvider::from_url("ftp://example.test").is_err());
    assert!(ElasticsearchSearchProvider::from_url("http://").is_err());
    // Provider construction itself does no DNS/IO, so use an unroutable local
    // endpoint for pre-request validation checks.
    let provider = ElasticsearchSearchProvider::new(
        ElasticsearchSearchConfig::new("http://127.0.0.1:1").with_provider_name("elastic"),
    )
    .expect("provider constructed");
    let mut request = search_request();
    request.fields.clear();
    assert!(provider.search(&request).unwrap_err().message.contains("at least one field"));
    let mut request = search_request();
    request.query.clear();
    assert!(provider.search(&request).unwrap_err().message.contains("query must be non-empty"));
    let mut request = search_request();
    request.provider = Some("other".to_string());
    assert!(provider.search(&request).unwrap_err().message.contains("provider mismatch"));
    let mut request = search_request();
    request.limit = Some(0);
    assert!(provider.search(&request).unwrap_err().message.contains("limit must be positive"));

    for (status, body, expected) in [
        (500, "{\"error\":\"boom\"}".to_string(), "HTTP 500"),
        (200, "not-json".to_string(), "invalid JSON"),
        (200, "{\"hits\":{}}".to_string(), "missing `hits.hits`"),
        (
            200,
            "{\"hits\":{\"hits\":[{\"_id\":\"1\",\"_score\":-1}]}}".to_string(),
            "invalid score",
        ),
        (
            200,
            "{\"hits\":{\"hits\":[{\"_score\":1.0}]}}".to_string(),
            "missing non-empty",
        ),
        (
            200,
            "{\"hits\":{\"hits\":[{\"_id\":\"1\",\"_score\":1.0},{\"_id\":\"1\",\"_score\":2.0}]}}"
                .to_string(),
            "repeats record key",
        ),
    ] {
        let server = MockServer::start(vec![(status, body)]);
        let provider = ElasticsearchSearchProvider::new(
            ElasticsearchSearchConfig::new(&server.base_url).with_provider_name("elastic"),
        )
        .expect("provider");
        let error = provider.search(&search_request()).expect_err(&expected);
        assert!(error.message.contains(expected), "{error}");
        let _ = server.finish();
    }
}

#[test]
fn elasticsearch_index_lifecycle_and_health_requests() {
    let server = MockServer::start(vec![
        (200, "{\"acknowledged\":true}".to_string()),
        (
            400,
            "{\"error\":{\"type\":\"resource_already_exists_exception\"}}".to_string(),
        ),
        (200, "{}".to_string()),
        (200, "{\"count\":7}".to_string()),
        (404, "{}".to_string()),
        (200, "{\"acknowledged\":true}".to_string()),
        (404, "{}".to_string()),
    ]);
    let provider = ElasticsearchSearchProvider::new(
        ElasticsearchSearchConfig::new(&server.base_url).with_provider_name("elastic"),
    )
    .expect("provider");
    let index = dendro_aef::search::SearchIndexDef {
        id: "orders_search".to_string(),
        target: "entity:sales.order".to_string(),
        fields: vec!["order_no".to_string(), "note".to_string()],
        lane: SearchLane::External,
        provider: Some("elastic".to_string()),
        language: "simple".to_string(),
        provenance: Vec::new(),
    };
    let receipt = provider.ensure_index(&index).expect("create index");
    assert_eq!(receipt.provider, "elastic");
    assert!(receipt.created);
    assert!(!receipt.existing);
    let receipt = provider.ensure_index(&index).expect("existing index");
    assert!(!receipt.created);
    assert!(receipt.existing);
    provider.refresh("orders_search").expect("refresh");
    let health = provider.health("orders_search").expect("health");
    assert!(health.reachable);
    assert_eq!(health.status, "ok");
    assert_eq!(health.document_count, Some(7));
    let health = provider.health("orders_search").expect("missing health");
    assert_eq!(health.status, "missing");
    assert_eq!(health.document_count, None);
    assert!(provider.delete_index("orders_search").expect("delete"));
    assert!(!provider.delete_index("orders_search").expect("delete missing"));

    let requests = server.finish();
    assert_eq!(requests.len(), 7);
    assert_eq!(requests[0].method, "PUT");
    assert_eq!(requests[0].path, "/orders_search");
    let body: serde_json::Value = serde_json::from_str(&requests[0].body).unwrap();
    let properties = &body["mappings"]["properties"];
    assert_eq!(properties["record_key"]["type"], "keyword");
    assert_eq!(properties["tenant"]["type"], "keyword");
    assert_eq!(properties["deployment"]["type"], "keyword");
    assert_eq!(properties["order_no"]["type"], "text");
    assert_eq!(properties["note"]["analyzer"], "simple");
    assert_eq!(requests[2].method, "POST");
    assert_eq!(requests[2].path, "/orders_search/_refresh");
    assert_eq!(requests[3].method, "GET");
    assert_eq!(requests[3].path, "/orders_search/_count");
    assert_eq!(requests[5].method, "DELETE");
    assert_eq!(requests[5].path, "/orders_search");
}

fn make_batch(batch_id: &str, changed: bool) -> SearchSyncBatch {
    SearchSyncBatch {
        index_id: "orders_search".to_string(),
        batch_id: batch_id.to_string(),
        documents: vec![
            SearchSyncDocument {
                record_key: "1".to_string(),
                fields: BTreeMap::from([(
                    "note".to_string(),
                    if changed { "changed".to_string() } else { "urgent".to_string() },
                )]),
                tenant: Some("tenant-a".to_string()),
                deployment: Some("prod".to_string()),
            },
            SearchSyncDocument {
                record_key: "2".to_string(),
                fields: BTreeMap::from([("note".to_string(), "delivery".to_string())]),
                tenant: Some("tenant-a".to_string()),
                deployment: None,
            },
        ],
        deleted_keys: vec!["3".to_string()],
    }
}

#[test]
fn sync_executor_dry_run_bulk_idempotent_replay_persistence_and_errors() {
    let dir = temp_dir("sync");
    let state_path = dir.join("sync-state.json");
    let server = MockServer::start(vec![(
        200,
        "{\"errors\":false,\"items\":[{\"index\":{\"status\":201}},{\"index\":{\"status\":201}},{\"delete\":{\"status\":200}}]}"
            .to_string(),
    )]);
    let provider = ElasticsearchSearchProvider::new(
        ElasticsearchSearchConfig::new(&server.base_url).with_provider_name("elastic"),
    )
    .expect("provider");
    let store = FileSearchSyncStore::open(&state_path).expect("open store");
    let executor = SearchIndexSyncExecutor::with_store(&provider, &store);
    let batch = make_batch("batch-1", false);
    let plan = executor.dry_run(&batch).expect("dry run");
    assert!(plan.dry_run);
    assert!(!plan.replayed);
    assert_eq!(plan.indexed, 2);
    assert_eq!(plan.deleted, 1);
    assert_eq!(plan.plan_hash, search_sync_batch_hash(&batch));
    assert!(server.requests().is_empty(), "dry-run must not call HTTP");

    let receipt = executor.execute(&batch, true).expect("bulk sync");
    assert!(!receipt.dry_run);
    assert!(!receipt.replayed);
    assert_eq!(receipt.provider, "elastic");
    assert_eq!(receipt.index_id, "orders_search");
    assert_eq!(receipt.indexed, 2);
    assert_eq!(receipt.deleted, 1);
    assert_eq!(receipt.plan_hash, plan.plan_hash);
    let requests = server.finish();
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].method, "POST");
    assert_eq!(requests[0].path, "/_bulk?refresh=true");
    assert_eq!(
        requests[0].headers.get("content-type").map(String::as_str),
        Some("application/x-ndjson")
    );
    let lines: Vec<&str> = requests[0].body.lines().collect();
    assert_eq!(lines.len(), 5, "2 docs x 2 lines + 1 delete: {}", requests[0].body);
    let action0: serde_json::Value = serde_json::from_str(lines[0]).unwrap();
    assert_eq!(action0["index"]["_index"], "orders_search");
    assert_eq!(action0["index"]["_id"], "1");
    let doc0: serde_json::Value = serde_json::from_str(lines[1]).unwrap();
    assert_eq!(doc0["record_key"], "1");
    assert_eq!(doc0["note"], "urgent");
    assert_eq!(doc0["tenant"], "tenant-a");
    assert_eq!(doc0["deployment"], "prod");
    let delete_lines: serde_json::Value = serde_json::from_str(lines[4]).unwrap();
    assert_eq!(delete_lines["delete"]["_id"], "3");

    // Replay is served from the file-backed batch state without HTTP.
    let replay = executor.execute(&batch, false).expect("idempotent replay");
    assert!(replay.replayed);
    assert!(!replay.dry_run);
    assert_eq!(replay.plan_hash, receipt.plan_hash);
    let conflict = make_batch("batch-1", true);
    let error = executor
        .execute(&conflict, false)
        .expect_err("conflicting batch id");
    assert!(error.message.contains("conflicts") || error.message.contains("different plan hash"));
    drop(executor);
    drop(store);
    let reopened = FileSearchSyncStore::open(&state_path).expect("reopen store");
    assert_eq!(reopened.receipt("orders_search", "batch-1").unwrap().plan_hash, receipt.plan_hash);
    let executor = SearchIndexSyncExecutor::with_store(&provider, &reopened);
    assert!(executor.execute(&batch, false).unwrap().replayed);

    // Invalid batches fail before any HTTP request.
    let mut duplicate = make_batch("batch-2", false);
    duplicate.deleted_keys.push("1".to_string());
    let error = executor.execute(&duplicate, false).expect_err("duplicate keys");
    assert!(error.message.contains("repeats record key"));
    let mut reserved = make_batch("batch-3", false);
    reserved.documents[0]
        .fields
        .insert("tenant".to_string(), "spoofed".to_string());
    let error = executor.execute(&reserved, false).expect_err("reserved field");
    assert!(error.message.contains("reserved"));

    // Bulk item errors fail closed and are not checkpointed, so a retry with
    // the same batch id can succeed later.
    let failing = MockServer::start(vec![(
        200,
        "{\"errors\":true,\"items\":[{\"index\":{\"status\":400,\"error\":{\"type\":\"mapper_parsing_exception\",\"reason\":\"bad field\"}}}]}"
            .to_string(),
    )]);
    let failing_provider = ElasticsearchSearchProvider::new(
        ElasticsearchSearchConfig::new(&failing.base_url).with_provider_name("elastic"),
    )
    .expect("provider");
    let failing_executor = SearchIndexSyncExecutor::with_store(&failing_provider, &reopened);
    let error = failing_executor
        .execute(&make_batch("batch-4", false), false)
        .expect_err("bulk item error");
    assert!(error.message.contains("bad field"), "{error}");
    assert!(reopened.receipt("orders_search", "batch-4").is_none());
    let _ = failing.finish();

    let retry_server = MockServer::start(vec![(
        200,
        "{\"errors\":false,\"items\":[{\"index\":{\"status\":201}},{\"index\":{\"status\":201}},{\"delete\":{\"status\":200}}]}"
            .to_string(),
    )]);
    let retry_provider = ElasticsearchSearchProvider::new(
        ElasticsearchSearchConfig::new(&retry_server.base_url).with_provider_name("elastic"),
    )
    .expect("provider");
    let retry_executor = SearchIndexSyncExecutor::with_store(&retry_provider, &reopened);
    let receipt = retry_executor
        .execute(&make_batch("batch-4", false), false)
        .expect("retry succeeds");
    assert!(!receipt.replayed);
    assert!(reopened.receipt("orders_search", "batch-4").is_some());
    let _ = retry_server.finish();
    let _ = fs::remove_dir_all(dir);
}
