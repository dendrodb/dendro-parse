//! Real external search-engine (Elasticsearch-compatible HTTP/JSON) provider
//! adapter and explicit index sync operations.
//!
//! The adapter talks HTTP/1.1 JSON to a configured engine endpoint (for
//! example an Elasticsearch-compatible service or a local mock server in
//! tests), builds tenant/deployment scoped multi_match queries, parses
//! key/score hits, and exposes explicit index lifecycle / bulk sync / refresh /
//! health operations plus a file-backed idempotent batch sync executor.
//!
//! `https://` is rejected fail-closed because no TLS driver is linked in this
//! offline reference crate; callers needing TLS should place a TLS terminator
//! or use a TLS-capable HTTP client adapter implementing the same contracts.

use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, OpenOptions};
use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::Duration;

use dendro_ir::meta::{MetaError, MetaResult};
use dendro_aef::search::{
    search_sync_batch_hash, SearchHit, SearchIndexDef, SearchIndexEnsureReceipt, SearchIndexHealth,
    SearchProvider, SearchProviderCapabilities, SearchRequest, SearchResponse, SearchSyncBatch,
    SearchSyncReceipt,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};

const DEFAULT_TIMEOUT_MS: u64 = 2_000;
const DEFAULT_MAX_RESPONSE_BYTES: usize = 8 * 1024 * 1024;
const DEFAULT_DEFAULT_LIMIT: u64 = 1_000;

fn engine_err(message: impl Into<String>) -> MetaError {
    MetaError::new(format!("search engine adapter: {}", message.into()))
}

fn validate_header_value(name: &str, value: &str) -> MetaResult<()> {
    if value.contains('\r') || value.contains('\n') {
        return Err(engine_err(format!(
            "HTTP header `{name}` contains a newline"
        )));
    }
    Ok(())
}

fn encode_path_segment(segment: &str) -> MetaResult<String> {
    if segment.trim().is_empty() || segment.contains('/') || segment.contains('?') || segment.contains('#') {
        return Err(engine_err(format!(
            "index id `{segment}` is not a valid URL path segment"
        )));
    }
    let mut out = String::with_capacity(segment.len());
    for byte in segment.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            out.push(byte as char);
        } else {
            out.push('%');
            out.push_str(&format!("{byte:02X}"));
        }
    }
    Ok(out)
}

fn redact_header(value: &str) -> String {
    let trimmed = value.trim();
    let prefix = trimmed.split_whitespace().next().unwrap_or("");
    format!("{prefix} ***")
}

/// Configuration for [`ElasticsearchSearchProvider`].
#[derive(Clone, PartialEq, Eq)]
pub struct ElasticsearchSearchConfig {
    pub provider_name: String,
    pub base_url: String,
    pub timeout_ms: u64,
    pub max_response_bytes: usize,
    pub default_limit: u64,
    pub key_field: String,
    pub tenant_field: String,
    pub deployment_field: String,
    pub auth_header: Option<String>,
}

impl std::fmt::Debug for ElasticsearchSearchConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ElasticsearchSearchConfig")
            .field("provider_name", &self.provider_name)
            .field("base_url", &self.base_url)
            .field("timeout_ms", &self.timeout_ms)
            .field("max_response_bytes", &self.max_response_bytes)
            .field("default_limit", &self.default_limit)
            .field("key_field", &self.key_field)
            .field("tenant_field", &self.tenant_field)
            .field("deployment_field", &self.deployment_field)
            .field(
                "auth_header",
                &self.auth_header.as_deref().map(redact_header),
            )
            .finish()
    }
}

impl ElasticsearchSearchConfig {
    pub fn new(base_url: impl Into<String>) -> Self {
        Self {
            provider_name: "elasticsearch".to_string(),
            base_url: base_url.into(),
            timeout_ms: DEFAULT_TIMEOUT_MS,
            max_response_bytes: DEFAULT_MAX_RESPONSE_BYTES,
            default_limit: DEFAULT_DEFAULT_LIMIT,
            key_field: "record_key".to_string(),
            tenant_field: "tenant".to_string(),
            deployment_field: "deployment".to_string(),
            auth_header: None,
        }
    }

    pub fn with_provider_name(mut self, name: impl Into<String>) -> Self {
        self.provider_name = name.into();
        self
    }

    pub fn with_timeout_ms(mut self, timeout_ms: u64) -> Self {
        self.timeout_ms = timeout_ms;
        self
    }

    pub fn with_max_response_bytes(mut self, max_response_bytes: usize) -> Self {
        self.max_response_bytes = max_response_bytes;
        self
    }

    pub fn with_default_limit(mut self, default_limit: u64) -> Self {
        self.default_limit = default_limit;
        self
    }

    pub fn with_field_names(
        mut self,
        key_field: impl Into<String>,
        tenant_field: impl Into<String>,
        deployment_field: impl Into<String>,
    ) -> Self {
        self.key_field = key_field.into();
        self.tenant_field = tenant_field.into();
        self.deployment_field = deployment_field.into();
        self
    }

    pub fn with_auth_header(mut self, auth_header: impl Into<String>) -> Self {
        self.auth_header = Some(auth_header.into());
        self
    }

    fn validate(&self) -> MetaResult<BaseUrl> {
        if self.provider_name.trim().is_empty() {
            return Err(engine_err("provider_name must be non-empty"));
        }
        if self.timeout_ms == 0 {
            return Err(engine_err("timeout_ms must be positive"));
        }
        if self.max_response_bytes == 0 {
            return Err(engine_err("max_response_bytes must be positive"));
        }
        if self.default_limit == 0 {
            return Err(engine_err("default_limit must be positive"));
        }
        for (what, name) in [
            ("key_field", &self.key_field),
            ("tenant_field", &self.tenant_field),
            ("deployment_field", &self.deployment_field),
        ] {
            if name.trim().is_empty() || name.chars().any(char::is_whitespace) {
                return Err(engine_err(format!("{what} must be a non-empty field name")));
            }
        }
        if let Some(header) = &self.auth_header {
            validate_header_value("Authorization", header)?;
        }
        BaseUrl::parse(&self.base_url)
    }
}

#[derive(Debug, Clone)]
struct BaseUrl {
    host: String,
    port: u16,
    base_path: String,
}

impl BaseUrl {
    fn parse(url: &str) -> MetaResult<Self> {
        let trimmed = url.trim();
        if trimmed.is_empty() {
            return Err(engine_err("base_url must be non-empty"));
        }
        let rest = if let Some(rest) = trimmed.strip_prefix("http://") {
            rest
        } else if trimmed.starts_with("https://") {
            return Err(engine_err(
                "https:// endpoints require a TLS-capable transport; this adapter supports only http://",
            ));
        } else {
            return Err(engine_err(format!(
                "unsupported base_url `{url}` (expected http://host[:port][/path])"
            )));
        };
        if rest.contains('@') {
            return Err(engine_err("base_url credentials are not supported; use auth_header"));
        }
        if rest.contains('?') || rest.contains('#') {
            return Err(engine_err("base_url must not contain query or fragment"));
        }
        let (authority, path) = match rest.split_once('/') {
            Some((authority, path)) => (authority, format!("/{}", path.trim_end_matches('/'))),
            None => (rest, String::new()),
        };
        if authority.is_empty() {
            return Err(engine_err("base_url host must be non-empty"));
        }
        let (host, port) = match authority.rsplit_once(':') {
            Some((host, port)) if !port.is_empty() && port.bytes().all(|b| b.is_ascii_digit()) => {
                let port = port
                    .parse::<u16>()
                    .map_err(|_| engine_err("base_url port is out of range"))?;
                (host.to_string(), port)
            }
            Some(_) => return Err(engine_err("base_url port is malformed")),
            None => (authority.to_string(), 80),
        };
        if host.is_empty()
            || host
                .chars()
                .any(|ch| ch.is_whitespace() || matches!(ch, '/' | '\\' | '?' | '#'))
        {
            return Err(engine_err("base_url host is malformed"));
        }
        Ok(Self {
            host,
            port,
            base_path: path.trim_end_matches('/').to_string(),
        })
    }

    fn path(&self, suffix: &str) -> String {
        let suffix = if suffix.starts_with('/') {
            suffix.to_string()
        } else {
            format!("/{suffix}")
        };
        format!("{}{}", self.base_path, suffix)
    }
}

struct HttpResponse {
    status: u16,
    body: String,
}

fn decode_chunked(body: &[u8]) -> MetaResult<Vec<u8>> {
    let mut out = Vec::new();
    let mut index = 0usize;
    loop {
        let line_end = body[index..]
            .windows(2)
            .position(|window| window == b"\r\n")
            .map(|pos| index + pos)
            .ok_or_else(|| engine_err("chunked response is missing chunk size line"))?;
        let line = std::str::from_utf8(&body[index..line_end])
            .map_err(|_| engine_err("chunked response size line is not UTF-8"))?;
        let size_text = line.split(';').next().unwrap_or("").trim();
        let size = usize::from_str_radix(size_text, 16)
            .map_err(|_| engine_err(format!("invalid chunk size `{size_text}`")))?;
        index = line_end + 2;
        if size == 0 {
            return Ok(out);
        }
        if index + size + 2 > body.len() {
            return Err(engine_err("chunked response is truncated"));
        }
        out.extend_from_slice(&body[index..index + size]);
        index += size + 2;
    }
}

/// Elasticsearch-compatible HTTP/JSON search provider and index admin adapter.
#[derive(Debug, Clone)]
pub struct ElasticsearchSearchProvider {
    config: ElasticsearchSearchConfig,
    base_url: BaseUrl,
}

impl ElasticsearchSearchProvider {
    pub fn new(config: ElasticsearchSearchConfig) -> MetaResult<Self> {
        let base_url = config.validate()?;
        Ok(Self { config, base_url })
    }

    pub fn from_url(base_url: impl Into<String>) -> MetaResult<Self> {
        Self::new(ElasticsearchSearchConfig::new(base_url))
    }

    pub fn config(&self) -> &ElasticsearchSearchConfig {
        &self.config
    }

    pub fn base_url(&self) -> &str {
        &self.config.base_url
    }

    fn reserved_field_names(&self) -> [&str; 3] {
        [
            &self.config.key_field,
            &self.config.tenant_field,
            &self.config.deployment_field,
        ]
    }

    fn ensure_not_reserved_field(&self, field: &str, what: &str) -> MetaResult<()> {
        if self
            .reserved_field_names()
            .iter()
            .any(|reserved| reserved.eq_ignore_ascii_case(field))
        {
            return Err(engine_err(format!(
                "{what} field `{field}` collides with a reserved engine metadata field"
            )));
        }
        Ok(())
    }

    fn http_request(
        &self,
        method: &str,
        path: &str,
        body: Option<&[u8]>,
        content_type: Option<&str>,
    ) -> MetaResult<HttpResponse> {
        let timeout = Duration::from_millis(self.config.timeout_ms);
        let address = format!("{}:{}", self.base_url.host, self.base_url.port);
        let mut stream = TcpStream::connect_timeout(
            &address
                .to_socket_addrs()
                .map_err(|error| engine_err(format!("resolve `{address}`: {error}")))?
                .next()
                .ok_or_else(|| engine_err(format!("resolve `{address}`: no addresses")))?,
            timeout,
        )
        .map_err(|error| engine_err(format!("connect `{address}`: {error}")))?;
        stream
            .set_read_timeout(Some(timeout))
            .map_err(|error| engine_err(format!("set read timeout: {error}")))?;
        stream
            .set_write_timeout(Some(timeout))
            .map_err(|error| engine_err(format!("set write timeout: {error}")))?;
        let mut request = String::new();
        request.push_str(&format!("{method} {path} HTTP/1.1\r\n"));
        request.push_str(&format!(
            "Host: {}:{}\r\n",
            self.base_url.host, self.base_url.port
        ));
        request.push_str("User-Agent: dendro-search-adapter/1\r\n");
        request.push_str("Connection: close\r\n");
        if let Some(content_type) = content_type {
            request.push_str(&format!("Content-Type: {content_type}\r\n"));
        }
        if let Some(auth_header) = &self.config.auth_header {
            validate_header_value("Authorization", auth_header)?;
            request.push_str(&format!("Authorization: {auth_header}\r\n"));
        }
        let bytes = body.unwrap_or(&[]);
        request.push_str(&format!("Content-Length: {}\r\n\r\n", bytes.len()));
        stream
            .write_all(request.as_bytes())
            .and_then(|_| if bytes.is_empty() { Ok(()) } else { stream.write_all(bytes) })
            .and_then(|_| stream.flush())
            .map_err(|error| engine_err(format!("write request: {error}")))?;

        let mut raw = Vec::new();
        let mut buffer = [0u8; 8192];
        loop {
            let read = stream
                .read(&mut buffer)
                .map_err(|error| engine_err(format!("read response: {error}")))?;
            if read == 0 {
                break;
            }
            if raw.len() + read > self.config.max_response_bytes.saturating_add(65536) {
                return Err(engine_err(format!(
                    "response exceeds max_response_bytes {}",
                    self.config.max_response_bytes
                )));
            }
            raw.extend_from_slice(&buffer[..read]);
        }
        let header_end = raw
            .windows(4)
            .position(|window| window == b"\r\n\r\n")
            .ok_or_else(|| engine_err("malformed HTTP response (missing header terminator)"))?;
        let header_text = std::str::from_utf8(&raw[..header_end])
            .map_err(|_| engine_err("HTTP response headers are not UTF-8"))?;
        let mut lines = header_text.split("\r\n");
        let status_line = lines
            .next()
            .ok_or_else(|| engine_err("HTTP response is missing status line"))?;
        let mut status_parts = status_line.split_whitespace();
        let version = status_parts.next().unwrap_or("");
        if !version.starts_with("HTTP/1.") {
            return Err(engine_err(format!(
                "unsupported HTTP response version `{version}`"
            )));
        }
        let status = status_parts
            .next()
            .ok_or_else(|| engine_err("HTTP response is missing status code"))?
            .parse::<u16>()
            .map_err(|_| engine_err("HTTP response status code is malformed"))?;
        let mut content_length: Option<usize> = None;
        let mut chunked = false;
        for line in lines {
            let Some((name, value)) = line.split_once(':') else {
                continue;
            };
            let name = name.trim().to_ascii_lowercase();
            let value = value.trim();
            match name.as_str() {
                "content-length" => {
                    content_length = Some(
                        value
                            .parse::<usize>()
                            .map_err(|_| engine_err("invalid Content-Length header"))?,
                    );
                }
                "transfer-encoding" => {
                    if value.to_ascii_lowercase().contains("chunked") {
                        chunked = true;
                    }
                }
                _ => {}
            }
        }
        let raw_body = &raw[header_end + 4..];
        let body_bytes = if chunked {
            decode_chunked(raw_body)?
        } else if let Some(length) = content_length {
            if raw_body.len() < length {
                return Err(engine_err(format!(
                    "HTTP response body truncated: expected {length} bytes, got {}",
                    raw_body.len()
                )));
            }
            raw_body[..length].to_vec()
        } else {
            raw_body.to_vec()
        };
        if body_bytes.len() > self.config.max_response_bytes {
            return Err(engine_err(format!(
                "response body {} bytes exceeds max_response_bytes {}",
                body_bytes.len(),
                self.config.max_response_bytes
            )));
        }
        let body = String::from_utf8(body_bytes)
            .map_err(|_| engine_err("HTTP response body is not UTF-8"))?;
        Ok(HttpResponse { status, body })
    }

    fn expect_success(&self, op: &str, response: &HttpResponse) -> MetaResult<()> {
        if (200..300).contains(&response.status) {
            return Ok(());
        }
        let snippet: String = response.body.chars().take(256).collect();
        Err(engine_err(format!(
            "{op} failed with HTTP {}: {snippet}",
            response.status
        )))
    }

    fn search_body(&self, request: &SearchRequest) -> MetaResult<Value> {
        if request.query.trim().is_empty() {
            return Err(engine_err("search query must be non-empty"));
        }
        if request.fields.is_empty() {
            return Err(engine_err("search request requires at least one field"));
        }
        if request.limit == Some(0) {
            return Err(engine_err("search request limit must be positive"));
        }
        for field in &request.fields {
            self.ensure_not_reserved_field(field, "search")?;
        }
        let mut filters = Vec::new();
        if let Some(tenant) = &request.tenant {
            if tenant.trim().is_empty() {
                return Err(engine_err("search request tenant must be non-empty"));
            }
            filters.push(json!({ "term": { self.config.tenant_field.clone(): tenant } }));
        }
        if let Some(deployment) = &request.deployment {
            if deployment.trim().is_empty() {
                return Err(engine_err("search request deployment must be non-empty"));
            }
            filters.push(json!({ "term": { self.config.deployment_field.clone(): deployment } }));
        }
        let mut bool_query = Map::new();
        bool_query.insert(
            "must".to_string(),
            json!([
                {
                    "multi_match": {
                        "query": request.query,
                        "fields": request.fields,
                    }
                }
            ]),
        );
        if !filters.is_empty() {
            bool_query.insert("filter".to_string(), Value::Array(filters));
        }
        let size = request.limit.unwrap_or(self.config.default_limit);
        if size == 0 || size > 10_000 {
            return Err(engine_err(format!(
                "search size {size} is outside supported range 1..=10000"
            )));
        }
        let mut body = Map::new();
        body.insert(
            "query".to_string(),
            json!({ "bool": Value::Object(bool_query) }),
        );
        body.insert("size".to_string(), json!(size));
        if request.offset > 0 {
            body.insert("from".to_string(), json!(request.offset));
        }
        body.insert(
            "sort".to_string(),
            json!([
                { "_score": { "order": "desc" } },
                { self.config.key_field.clone(): { "order": "asc" } }
            ]),
        );
        body.insert(
            "_source".to_string(),
            json!([self.config.key_field.clone()]),
        );
        Ok(Value::Object(body))
    }

    pub fn ensure_index(&self, index: &SearchIndexDef) -> MetaResult<SearchIndexEnsureReceipt> {
        if index.id.trim().is_empty() {
            return Err(engine_err("search index id must be non-empty"));
        }
        if index.fields.is_empty() {
            return Err(engine_err("search index requires at least one field"));
        }
        let mut properties = Map::new();
        properties.insert(
            self.config.key_field.clone(),
            json!({ "type": "keyword" }),
        );
        properties.insert(
            self.config.tenant_field.clone(),
            json!({ "type": "keyword" }),
        );
        properties.insert(
            self.config.deployment_field.clone(),
            json!({ "type": "keyword" }),
        );
        for field in &index.fields {
            self.ensure_not_reserved_field(field, "index")?;
            properties.insert(
                field.clone(),
                json!({
                    "type": "text",
                    "analyzer": index.language,
                }),
            );
        }
        let body = json!({
            "settings": { "number_of_shards": 1, "number_of_replicas": 0 },
            "mappings": { "properties": properties }
        });
        let path = self.base_url.path(&format!("/{}", encode_path_segment(&index.id)?));
        let body_bytes = serde_json::to_vec(&body)
            .map_err(|error| engine_err(format!("serialize index mapping: {error}")))?;
        let response = self.http_request(
            "PUT",
            &path,
            Some(&body_bytes),
            Some("application/json"),
        )?;
        if (200..300).contains(&response.status) {
            return Ok(SearchIndexEnsureReceipt {
                index_id: index.id.clone(),
                provider: self.config.provider_name.clone(),
                created: true,
                existing: false,
            });
        }
        if response.status == 400
            && (response.body.contains("resource_already_exists_exception")
                || response.body.contains("already exists"))
        {
            return Ok(SearchIndexEnsureReceipt {
                index_id: index.id.clone(),
                provider: self.config.provider_name.clone(),
                created: false,
                existing: true,
            });
        }
        self.expect_success("ensure_index", &response)?;
        unreachable!()
    }

    pub fn delete_index(&self, index_id: &str) -> MetaResult<bool> {
        let path = self.base_url.path(&format!("/{}", encode_path_segment(index_id)?));
        let response = self.http_request("DELETE", &path, None, None)?;
        if (200..300).contains(&response.status) {
            return Ok(true);
        }
        if response.status == 404 {
            return Ok(false);
        }
        self.expect_success("delete_index", &response)?;
        unreachable!()
    }

    pub fn refresh(&self, index_id: &str) -> MetaResult<()> {
        let path = self
            .base_url
            .path(&format!("/{}/_refresh", encode_path_segment(index_id)?));
        let response = self.http_request("POST", &path, Some(b"{}"), Some("application/json"))?;
        self.expect_success("refresh", &response)
    }

    pub fn health(&self, index_id: &str) -> MetaResult<SearchIndexHealth> {
        let path = self
            .base_url
            .path(&format!("/{}/_count", encode_path_segment(index_id)?));
        let response = self.http_request("GET", &path, None, None)?;
        if response.status == 404 {
            return Ok(SearchIndexHealth {
                index_id: index_id.to_string(),
                provider: self.config.provider_name.clone(),
                reachable: true,
                status: "missing".to_string(),
                document_count: None,
            });
        }
        self.expect_success("health", &response)?;
        let value: Value = serde_json::from_str(&response.body)
            .map_err(|error| engine_err(format!("health response is invalid JSON: {error}")))?;
        let count = value
            .get("count")
            .and_then(Value::as_u64)
            .ok_or_else(|| engine_err("health response missing integer `count`"))?;
        Ok(SearchIndexHealth {
            index_id: index_id.to_string(),
            provider: self.config.provider_name.clone(),
            reachable: true,
            status: "ok".to_string(),
            document_count: Some(count),
        })
    }

    pub fn bulk_sync(
        &self,
        batch: &SearchSyncBatch,
        refresh: bool,
    ) -> MetaResult<SearchSyncReceipt> {
        batch.validate()?;
        for document in &batch.documents {
            for field in document.fields.keys() {
                self.ensure_not_reserved_field(field, "document")?;
            }
        }
        encode_path_segment(&batch.index_id)?;
        let mut body = String::new();
        for document in &batch.documents {
            let action = json!({
                "index": {
                    "_index": batch.index_id,
                    "_id": document.record_key,
                }
            });
            body.push_str(&serde_json::to_string(&action).unwrap_or_default());
            body.push('\n');
            let mut source = document.fields.clone();
            source.insert(self.config.key_field.clone(), document.record_key.clone());
            if let Some(tenant) = &document.tenant {
                source.insert(self.config.tenant_field.clone(), tenant.clone());
            }
            if let Some(deployment) = &document.deployment {
                source.insert(
                    self.config.deployment_field.clone(),
                    deployment.clone(),
                );
            }
            body.push_str(&serde_json::to_string(&source).unwrap_or_default());
            body.push('\n');
        }
        for key in &batch.deleted_keys {
            let action = json!({
                "delete": {
                    "_index": batch.index_id,
                    "_id": key,
                }
            });
            body.push_str(&serde_json::to_string(&action).unwrap_or_default());
            body.push('\n');
        }
        let path = self.base_url.path(if refresh {
            "/_bulk?refresh=true"
        } else {
            "/_bulk"
        });
        let response = self.http_request(
            "POST",
            &path,
            Some(body.as_bytes()),
            Some("application/x-ndjson"),
        )?;
        if !(200..300).contains(&response.status) {
            let snippet: String = response.body.chars().take(256).collect();
            return Err(engine_err(format!(
                "bulk sync failed with HTTP {}: {snippet}",
                response.status
            )));
        }
        let value: Value = serde_json::from_str(&response.body)
            .map_err(|error| engine_err(format!("bulk response is invalid JSON: {error}")))?;
        if value.get("errors").and_then(Value::as_bool) == Some(true) {
            let detail = value
                .get("items")
                .and_then(Value::as_array)
                .and_then(|items| {
                    items.iter().find_map(|item| {
                        item.as_object().and_then(|object| {
                            object.values().next().and_then(|item| {
                                item.get("error").and_then(Value::as_object).map(|error| {
                                    let kind = error
                                        .get("type")
                                        .and_then(Value::as_str)
                                        .unwrap_or("error");
                                    let reason = error
                                        .get("reason")
                                        .and_then(Value::as_str)
                                        .unwrap_or("");
                                    format!("{kind}: {reason}")
                                })
                            })
                        })
                    })
                })
                .unwrap_or_else(|| "unspecified bulk item error".to_string());
            return Err(engine_err(format!("bulk sync reported item errors: {detail}")));
        }
        Ok(SearchSyncReceipt {
            index_id: batch.index_id.clone(),
            provider: self.config.provider_name.clone(),
            batch_id: batch.batch_id.clone(),
            plan_hash: search_sync_batch_hash(batch),
            indexed: batch.documents.len() as u64,
            deleted: batch.deleted_keys.len() as u64,
            dry_run: false,
            replayed: false,
        })
    }
}

impl SearchProvider for ElasticsearchSearchProvider {
    fn provider_name(&self) -> &str {
        &self.config.provider_name
    }

    fn capabilities(&self) -> SearchProviderCapabilities {
        SearchProviderCapabilities {
            name: self.config.provider_name.clone(),
            supports_tenant_isolation: true,
            supports_deployment_isolation: true,
            supports_ranking: true,
            supports_limit_offset: true,
        }
    }

    fn search(&self, request: &SearchRequest) -> MetaResult<SearchResponse> {
        if request.index_id.trim().is_empty() {
            return Err(engine_err("search request index_id must be non-empty"));
        }
        if let Some(provider) = &request.provider {
            if !provider.eq_ignore_ascii_case(&self.config.provider_name) {
                return Err(engine_err(format!(
                    "provider mismatch: request expects `{provider}`, adapter is `{}`",
                    self.config.provider_name
                )));
            }
        }
        let body = self.search_body(request)?;
        let body_bytes = serde_json::to_vec(&body)
            .map_err(|error| engine_err(format!("serialize search request: {error}")))?;
        let path = self
            .base_url
            .path(&format!("/{}/_search", encode_path_segment(&request.index_id)?));
        let response =
            self.http_request("POST", &path, Some(&body_bytes), Some("application/json"))?;
        if !(200..300).contains(&response.status) {
            let snippet: String = response.body.chars().take(256).collect();
            return Err(engine_err(format!(
                "search failed with HTTP {}: {snippet}",
                response.status
            )));
        }
        let value: Value = serde_json::from_str(&response.body)
            .map_err(|error| engine_err(format!("search response is invalid JSON: {error}")))?;
        let total = value
            .get("hits")
            .and_then(|hits| hits.get("total"))
            .and_then(|total| match total {
                Value::Number(number) => number.as_u64(),
                Value::Object(object) => object.get("value").and_then(Value::as_u64),
                _ => None,
            });
        let raw_hits = value
            .get("hits")
            .and_then(|hits| hits.get("hits"))
            .and_then(Value::as_array)
            .ok_or_else(|| engine_err("search response missing `hits.hits` array"))?;
        let mut hits = Vec::with_capacity(raw_hits.len());
        let mut seen = BTreeSet::new();
        for raw_hit in raw_hits {
            let score = raw_hit
                .get("_score")
                .and_then(Value::as_f64)
                .ok_or_else(|| engine_err("search hit missing numeric `_score`"))?;
            if !score.is_finite() || score < 0.0 {
                return Err(engine_err(format!("search hit has invalid score {score}")));
            }
            let key = raw_hit
                .get("_source")
                .and_then(|source| source.get(&self.config.key_field))
                .and_then(Value::as_str)
                .or_else(|| raw_hit.get("_id").and_then(Value::as_str))
                .map(str::trim)
                .filter(|key| !key.is_empty())
                .ok_or_else(|| {
                    engine_err(format!(
                        "search hit is missing non-empty `{}`/`_id`",
                        self.config.key_field
                    ))
                })?;
            if !seen.insert(key.to_string()) {
                return Err(engine_err(format!(
                    "search response repeats record key `{key}`"
                )));
            }
            hits.push(SearchHit {
                record_key: key.to_string(),
                score,
            });
        }
        Ok(SearchResponse {
            hits,
            total,
            provider: self.config.provider_name.clone(),
        })
    }
}

// ---------------------------------------------------------------------------
// Explicit idempotent index synchronization with file-backed checkpoints
// ---------------------------------------------------------------------------

static SYNC_TMP_COUNTER: AtomicU64 = AtomicU64::new(0);
const SYNC_STATE_VERSION: u32 = 1;

#[derive(Debug, Clone, Serialize, Deserialize)]
struct SyncStateDocument {
    version: u32,
    #[serde(default)]
    batches: BTreeMap<String, BTreeMap<String, SearchSyncReceipt>>,
}

impl Default for SyncStateDocument {
    fn default() -> Self {
        Self {
            version: SYNC_STATE_VERSION,
            batches: BTreeMap::new(),
        }
    }
}

/// Atomic file-backed batch idempotency store for explicit search index sync.
pub struct FileSearchSyncStore {
    path: PathBuf,
    state: Mutex<SyncStateDocument>,
}

impl std::fmt::Debug for FileSearchSyncStore {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FileSearchSyncStore")
            .field("path", &self.path)
            .finish()
    }
}

impl FileSearchSyncStore {
    pub fn open(path: impl AsRef<Path>) -> MetaResult<Self> {
        let path = path.as_ref().to_path_buf();
        let state = if path.exists() {
            let text = fs::read_to_string(&path)
                .map_err(|error| engine_err(format!("read {}: {error}", path.display())))?;
            let document: SyncStateDocument = serde_json::from_str(&text)
                .map_err(|error| engine_err(format!("decode {}: {error}", path.display())))?;
            if document.version != SYNC_STATE_VERSION {
                return Err(engine_err(format!(
                    "unsupported sync state version {} (expected {SYNC_STATE_VERSION})",
                    document.version
                )));
            }
            document
        } else {
            SyncStateDocument::default()
        };
        Ok(Self {
            path,
            state: Mutex::new(state),
        })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    fn persist(&self, state: &SyncStateDocument) -> MetaResult<()> {
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent)
                .map_err(|error| engine_err(format!("create {}: {error}", parent.display())))?;
        }
        let bytes = serde_json::to_vec(state)
            .map_err(|error| engine_err(format!("encode sync state: {error}")))?;
        let file_name = self
            .path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("search-sync-state.json");
        let temp = self.path.with_file_name(format!(
            ".{file_name}.tmp-{}-{}",
            std::process::id(),
            SYNC_TMP_COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temp)
            .map_err(|error| engine_err(format!("create {}: {error}", temp.display())))?;
        if let Err(error) = file
            .write_all(&bytes)
            .and_then(|_| file.sync_all())
            .map_err(|error| engine_err(format!("write {}: {error}", temp.display())))
        {
            let _ = fs::remove_file(&temp);
            return Err(error);
        }
        drop(file);
        if let Err(error) = fs::rename(&temp, &self.path) {
            let _ = fs::remove_file(&temp);
            return Err(engine_err(format!(
                "commit {}: {error}",
                self.path.display()
            )));
        }
        Ok(())
    }

    pub fn receipt(&self, index_id: &str, batch_id: &str) -> Option<SearchSyncReceipt> {
        let guard = self
            .state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        guard
            .batches
            .get(index_id)
            .and_then(|batches| batches.get(batch_id))
            .cloned()
    }

    pub fn record(&self, receipt: &SearchSyncReceipt) -> MetaResult<()> {
        let mut guard = self
            .state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let index = guard
            .batches
            .entry(receipt.index_id.clone())
            .or_default();
        if let Some(existing) = index.get(&receipt.batch_id) {
            if existing.plan_hash != receipt.plan_hash {
                return Err(engine_err(format!(
                    "search sync batch id `{}` for index `{}` is already stored with a different plan hash",
                    receipt.batch_id, receipt.index_id
                )));
            }
            return Ok(());
        }
        index.insert(receipt.batch_id.clone(), receipt.clone());
        self.persist(&guard)?;
        Ok(())
    }

    pub fn batches(&self) -> Vec<SearchSyncReceipt> {
        let guard = self
            .state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        guard
            .batches
            .values()
            .flat_map(|batches| batches.values().cloned())
            .collect()
    }
}

/// Explicit search-index sync executor: dry-run plans, idempotent replay via
/// [`FileSearchSyncStore`], and bulk execution through
/// [`ElasticsearchSearchProvider`].
pub struct SearchIndexSyncExecutor<'a> {
    provider: &'a ElasticsearchSearchProvider,
    store: Option<&'a FileSearchSyncStore>,
}

impl<'a> SearchIndexSyncExecutor<'a> {
    pub fn new(provider: &'a ElasticsearchSearchProvider) -> Self {
        Self {
            provider,
            store: None,
        }
    }

    pub fn with_store(
        provider: &'a ElasticsearchSearchProvider,
        store: &'a FileSearchSyncStore,
    ) -> Self {
        Self {
            provider,
            store: Some(store),
        }
    }

    pub fn dry_run(&self, batch: &SearchSyncBatch) -> MetaResult<SearchSyncReceipt> {
        batch.validate()?;
        let plan_hash = search_sync_batch_hash(batch);
        if let Some(store) = self.store {
            if let Some(existing) = store.receipt(&batch.index_id, &batch.batch_id) {
                if existing.plan_hash != plan_hash {
                    return Err(engine_err(format!(
                        "search sync batch id `{}` conflicts with a different stored plan",
                        batch.batch_id
                    )));
                }
            }
        }
        Ok(SearchSyncReceipt {
            index_id: batch.index_id.clone(),
            provider: self.provider.provider_name().to_string(),
            batch_id: batch.batch_id.clone(),
            plan_hash,
            indexed: batch.documents.len() as u64,
            deleted: batch.deleted_keys.len() as u64,
            dry_run: true,
            replayed: false,
        })
    }

    pub fn execute(
        &self,
        batch: &SearchSyncBatch,
        refresh: bool,
    ) -> MetaResult<SearchSyncReceipt> {
        batch.validate()?;
        let plan_hash = search_sync_batch_hash(batch);
        if let Some(store) = self.store {
            if let Some(existing) = store.receipt(&batch.index_id, &batch.batch_id) {
                if existing.plan_hash != plan_hash {
                    return Err(engine_err(format!(
                        "search sync batch id `{}` conflicts with a different stored plan",
                        batch.batch_id
                    )));
                }
                let mut replay = existing;
                replay.replayed = true;
                return Ok(replay);
            }
        }
        let receipt = self.provider.bulk_sync(batch, refresh)?;
        if let Some(store) = self.store {
            store.record(&receipt)?;
        }
        Ok(receipt)
    }
}
