//! Reference external full-text search provider.
//!
//! [`MemorySearchProvider`] implements the `dendro-ir` [`SearchProvider`]
//! contract over in-memory documents.  It is deterministic, has no external
//! services or I/O, enforces tenant/deployment document isolation when the
//! request carries scope, and returns only record keys, scores and totals.
//! The caller's semantic query still applies current field/row policies,
//! masking and binding scope to the returned keys.

use std::collections::{BTreeMap, BTreeSet};

use dendro_ir::meta::{MetaError, MetaResult};
use dendro_aef::search::{
    SearchHit, SearchProvider, SearchProviderCapabilities, SearchRequest, SearchResponse,
};

/// One indexed document in [`MemorySearchProvider`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MemorySearchDocument {
    pub index_id: String,
    pub record_key: String,
    pub fields: BTreeMap<String, String>,
    pub tenant: Option<String>,
    pub deployment: Option<String>,
}

impl MemorySearchDocument {
    pub fn new(index_id: impl Into<String>, record_key: impl Into<String>) -> Self {
        Self {
            index_id: index_id.into(),
            record_key: record_key.into(),
            fields: BTreeMap::new(),
            tenant: None,
            deployment: None,
        }
    }

    pub fn with_field(mut self, field: impl Into<String>, value: impl Into<String>) -> Self {
        self.fields.insert(field.into(), value.into());
        self
    }

    pub fn with_tenant(mut self, tenant: impl Into<String>) -> Self {
        self.tenant = Some(tenant.into());
        self
    }

    pub fn with_deployment(mut self, deployment: impl Into<String>) -> Self {
        self.deployment = Some(deployment.into());
        self
    }
}

/// Deterministic in-memory search provider used as the external lane
/// reference implementation and in tests.
#[derive(Debug, Clone)]
pub struct MemorySearchProvider {
    name: String,
    documents: Vec<MemorySearchDocument>,
}

impl MemorySearchProvider {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            documents: Vec::new(),
        }
    }

    /// Insert one document.  Duplicate `(index_id, record_key, tenant,
    /// deployment)` keys fail closed instead of shadowing earlier documents.
    pub fn add_document(&mut self, document: MemorySearchDocument) -> MetaResult<()> {
        if document.index_id.trim().is_empty() {
            return Err(MetaError::new("search document index_id must be non-empty"));
        }
        if document.record_key.trim().is_empty() {
            return Err(MetaError::new("search document record_key must be non-empty"));
        }
        if self.documents.iter().any(|existing| {
            existing.index_id == document.index_id
                && existing.record_key == document.record_key
                && existing.tenant == document.tenant
                && existing.deployment == document.deployment
        }) {
            return Err(MetaError::new(format!(
                "duplicate search document `{}`/`{}` in scope tenant={:?} deployment={:?}",
                document.index_id, document.record_key, document.tenant, document.deployment
            )));
        }
        self.documents.push(document);
        Ok(())
    }

    pub fn with_document(mut self, document: MemorySearchDocument) -> MetaResult<Self> {
        self.add_document(document)?;
        Ok(self)
    }

    pub fn documents(&self) -> &[MemorySearchDocument] {
        &self.documents
    }

    fn field_text<'a>(document: &'a MemorySearchDocument, field: &str) -> Option<&'a str> {
        document
            .fields
            .iter()
            .find(|(key, _)| key.eq_ignore_ascii_case(field))
            .map(|(_, value)| value.as_str())
    }
}

fn tokenize(text: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    for ch in text.chars() {
        if ch.is_alphanumeric() {
            current.extend(ch.to_lowercase());
        } else if !current.is_empty() {
            tokens.push(std::mem::take(&mut current));
        }
    }
    if !current.is_empty() {
        tokens.push(current);
    }
    tokens
}

impl SearchProvider for MemorySearchProvider {
    fn provider_name(&self) -> &str {
        &self.name
    }

    fn capabilities(&self) -> SearchProviderCapabilities {
        SearchProviderCapabilities {
            name: self.name.clone(),
            supports_tenant_isolation: true,
            supports_deployment_isolation: true,
            supports_ranking: true,
            supports_limit_offset: true,
        }
    }

    fn search(&self, request: &SearchRequest) -> MetaResult<SearchResponse> {
        if self.name.trim().is_empty() {
            return Err(MetaError::new("search provider name must be non-empty"));
        }
        if request.query.trim().is_empty() {
            return Err(MetaError::new("search query must be non-empty"));
        }
        if request.index_id.trim().is_empty() {
            return Err(MetaError::new("search request index_id must be non-empty"));
        }
        if request.target.trim().is_empty() {
            return Err(MetaError::new("search request target must be non-empty"));
        }
        if request.fields.is_empty() {
            return Err(MetaError::new("search request requires at least one field"));
        }
        if request.limit == Some(0) {
            return Err(MetaError::new("search request limit must be positive"));
        }
        if let Some(provider) = &request.provider {
            if !provider.eq_ignore_ascii_case(&self.name) {
                return Err(MetaError::new(format!(
                    "search provider mismatch: request expects `{provider}`, provider is `{}`",
                    self.name
                )));
            }
        }
        let query_tokens: BTreeSet<String> = tokenize(&request.query).into_iter().collect();
        if query_tokens.is_empty() {
            return Err(MetaError::new(
                "search query contains no searchable alphanumeric tokens",
            ));
        }
        let mut matches: Vec<SearchHit> = Vec::new();
        for document in &self.documents {
            if !document.index_id.eq_ignore_ascii_case(&request.index_id) {
                continue;
            }
            let tenant_ok = match (&request.tenant, &document.tenant) {
                (Some(requested), Some(doc)) => requested == doc,
                (None, None) => true,
                _ => false,
            };
            if !tenant_ok {
                continue;
            }
            let deployment_ok = match (&request.deployment, &document.deployment) {
                (Some(requested), Some(doc)) => requested == doc,
                (None, None) => true,
                _ => false,
            };
            if !deployment_ok {
                continue;
            }
            let mut document_tokens = Vec::new();
            for field in &request.fields {
                if let Some(text) = Self::field_text(document, field) {
                    document_tokens.extend(tokenize(text));
                }
            }
            if document_tokens.is_empty() {
                continue;
            }
            let mut score = 0usize;
            let mut all_matched = true;
            for token in &query_tokens {
                let occurrences = document_tokens
                    .iter()
                    .filter(|candidate| *candidate == token)
                    .count();
                if occurrences == 0 {
                    all_matched = false;
                    break;
                }
                score += occurrences;
            }
            if all_matched && score > 0 {
                matches.push(SearchHit {
                    record_key: document.record_key.clone(),
                    score: score as f64,
                });
            }
        }
        matches.sort_by(|left, right| {
            right
                .score
                .partial_cmp(&left.score)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| left.record_key.cmp(&right.record_key))
        });
        let total = matches.len() as u64;
        let offset = request.offset.min(total) as usize;
        let mut hits: Vec<SearchHit> = matches.into_iter().skip(offset).collect();
        if let Some(limit) = request.limit {
            hits.truncate(limit as usize);
        }
        Ok(SearchResponse {
            hits,
            total: Some(total),
            provider: self.name.clone(),
        })
    }
}
