//! OData `$batch` request parser and lowering.
//!
//! Supports a conservative, fail-closed query-only batch subset:
//! `multipart/mixed` boundaries with `application/http` GET parts; each part
//! is lowered through `parse_odata_to_ssa` with the same semantic policies,
//! limits, cancellation and lowering pipeline.  Changesets, write methods,
//! batch request bodies and unsupported headers fail closed.  No HTTP/wire
//! server or SQL parsing lives here.

use dendro_ir::channel::Dialect;
use dendro_ir::observe::RewriteContext;

use super::odata::{parse_odata_to_ssa, percent_decode, ParsedOdata};

pub const ODATA_BATCH_MAX_PARTS: usize = 64;

/// One lowered GET subrequest inside an OData batch.
#[derive(Clone, Debug)]
pub struct ParsedOdataBatchPart {
    pub content_id: Option<String>,
    pub target: String,
    pub query: String,
    pub parsed: ParsedOdata,
}

/// Result of lowering one OData batch request body.
#[derive(Clone, Debug)]
pub struct ParsedOdataBatch {
    pub boundary: String,
    pub parts: Vec<ParsedOdataBatchPart>,
}

fn batch_err(message: impl Into<String>) -> String {
    format!("OData batch {}", message.into())
}

fn parse_boundary(content_type: &str) -> Result<String, String> {
    let mut parts = content_type.split(';');
    let media_type = parts
        .next()
        .map(str::trim)
        .unwrap_or_default()
        .to_ascii_lowercase();
    if media_type != "multipart/mixed" {
        return Err(batch_err(format!(
            "requires Content-Type `multipart/mixed`, got `{content_type}`"
        )));
    }
    let mut boundary: Option<String> = None;
    for part in parts {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        let Some((key, value)) = part.split_once('=') else {
            return Err(batch_err(format!(
                "malformed Content-Type parameter `{part}`"
            )));
        };
        if key.trim().eq_ignore_ascii_case("boundary") {
            if boundary.is_some() {
                return Err(batch_err("Content-Type repeats boundary parameter"));
            }
            let mut value = value.trim().to_string();
            if value.starts_with('"') && value.ends_with('"') && value.len() >= 2 {
                value = value[1..value.len() - 1].to_string();
            }
            if value.is_empty() || value.len() > 70 {
                return Err(batch_err(
                    "batch boundary must be 1..=70 characters",
                ));
            }
            if !value
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || b"'()+_,-./:=?".contains(&byte))
            {
                return Err(batch_err(format!(
                    "batch boundary `{value}` contains unsupported characters"
                )));
            }
            boundary = Some(value);
        }
    }
    boundary.ok_or_else(|| batch_err("Content-Type is missing boundary parameter"))
}

fn split_headers<'a>(
    lines: &'a [&'a str],
    what: &str,
) -> Result<(Vec<(String, String)>, &'a [&'a str]), String> {
    let Some(blank) = lines.iter().position(|line| line.trim().is_empty()) else {
        return Err(batch_err(format!("{what} is missing a header/body separator")));
    };
    let mut headers = Vec::new();
    for line in &lines[..blank] {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            return Err(batch_err(format!("{what} contains an empty header line")));
        }
        let Some((name, value)) = trimmed.split_once(':') else {
            return Err(batch_err(format!(
                "{what} header `{trimmed}` is malformed"
            )));
        };
        let name = name.trim().to_ascii_lowercase();
        let value = value.trim().to_string();
        if name.is_empty() || value.is_empty() {
            return Err(batch_err(format!(
                "{what} header `{trimmed}` is incomplete"
            )));
        }
        headers.push((name, value));
    }
    Ok((headers, &lines[blank + 1..]))
}

fn parse_batch_part(
    lines: &[&str],
    index: usize,
    output_dialect: Dialect,
    context: Option<&RewriteContext<'_>>,
) -> Result<ParsedOdataBatchPart, String> {
    let (headers, http_lines) = split_headers(lines, &format!("part[{index}]"))?;
    let mut content_type: Option<String> = None;
    let mut content_id: Option<String> = None;
    for (name, value) in headers {
        match name.as_str() {
            "content-type" => {
                if content_type.is_some() {
                    return Err(batch_err(format!("part[{index}] repeats Content-Type")));
                }
                content_type = Some(value);
            }
            "content-transfer-encoding" => {
                if !value.eq_ignore_ascii_case("binary") {
                    return Err(batch_err(format!(
                        "part[{index}] Content-Transfer-Encoding `{value}` is unsupported (expected binary)"
                    )));
                }
            }
            "content-id" => {
                if content_id.is_some() {
                    return Err(batch_err(format!("part[{index}] repeats Content-ID")));
                }
                let id = value.trim().trim_start_matches('<').trim_end_matches('>');
                if id.is_empty() {
                    return Err(batch_err(format!("part[{index}] Content-ID is empty")));
                }
                content_id = Some(id.to_string());
            }
            other => {
                return Err(batch_err(format!(
                    "part[{index}] header `{other}` is unsupported"
                )))
            }
        }
    }
    let Some(content_type) = content_type else {
        return Err(batch_err(format!(
            "part[{index}] requires Content-Type application/http"
        )));
    };
    let media_type = content_type
        .split(';')
        .next()
        .map(str::trim)
        .unwrap_or_default()
        .to_ascii_lowercase();
    if media_type == "multipart/mixed" {
        return Err(batch_err(format!(
            "part[{index}] changesets are not supported (query-only GET batch)"
        )));
    }
    if media_type != "application/http" {
        return Err(batch_err(format!(
            "part[{index}] requires Content-Type application/http, got `{content_type}`"
        )));
    }
    let Some(request_line) = http_lines.first() else {
        return Err(batch_err(format!(
            "part[{index}] is missing the HTTP request line"
        )));
    };
    let request_tokens: Vec<&str> = request_line.split_whitespace().collect();
    if request_tokens.len() != 3 {
        return Err(batch_err(format!(
            "part[{index}] request line `{request_line}` is malformed"
        )));
    }
    let method = request_tokens[0];
    if !method.eq_ignore_ascii_case("GET") {
        return Err(batch_err(format!(
            "part[{index}] method `{method}` is unsupported (query-only GET batch)"
        )));
    }
    let protocol = request_tokens[2];
    if !protocol.eq_ignore_ascii_case("HTTP/1.1") {
        return Err(batch_err(format!(
            "part[{index}] HTTP version `{protocol}` is unsupported (expected HTTP/1.1)"
        )));
    }
    let (request_headers, body_lines) =
        split_headers(&http_lines[1..], &format!("part[{index}] request"))?;
    for (name, value) in request_headers {
        match name.as_str() {
            "odata-version" => {
                if value.trim() != "4.0" {
                    return Err(batch_err(format!(
                        "part[{index}] OData-Version `{value}` is unsupported (expected 4.0)"
                    )));
                }
            }
            "accept" => {
                let accepted = value
                    .split(',')
                    .map(str::trim)
                    .any(|item| {
                        item.eq_ignore_ascii_case("application/json")
                            || item.eq_ignore_ascii_case("*/*")
                            || item.eq_ignore_ascii_case("application/*")
                    });
                if !accepted {
                    return Err(batch_err(format!(
                        "part[{index}] Accept `{value}` is unsupported (expected application/json)"
                    )));
                }
            }
            other => {
                return Err(batch_err(format!(
                    "part[{index}] request header `{other}` is unsupported"
                )))
            }
        }
    }
    if body_lines.iter().any(|line| !line.trim().is_empty()) {
        return Err(batch_err(format!(
            "part[{index}] GET request body is not supported"
        )));
    }
    let request_target = request_tokens[1];
    if request_target.starts_with("http://")
        || request_target.starts_with("https://")
        || request_target.starts_with("//")
    {
        return Err(batch_err(format!(
            "part[{index}] absolute request target `{request_target}` is unsupported"
        )));
    }
    let request_target = request_target
        .strip_prefix('/')
        .unwrap_or(request_target);
    let (raw_path, query) = match request_target.split_once('?') {
        Some((path, query)) => (path, query),
        None => (request_target, ""),
    };
    let path = percent_decode(raw_path)?;
    let path = path.trim().trim_end_matches('/');
    if path.is_empty() {
        return Err(batch_err(format!(
            "part[{index}] request target path is empty"
        )));
    }
    let parsed = parse_odata_to_ssa(path, query, output_dialect, context)
        .map_err(|error| format!("OData batch part[{index}]: {error}"))?;
    Ok(ParsedOdataBatchPart {
        content_id,
        target: path.to_string(),
        query: query.to_string(),
        parsed,
    })
}

/// Parse and lower an OData `$batch` request body.
pub fn parse_odata_batch_to_ssa(
    batch_body: &str,
    content_type: &str,
    output_dialect: Dialect,
    context: Option<&RewriteContext<'_>>,
) -> Result<ParsedOdataBatch, String> {
    let boundary = parse_boundary(content_type)?;
    let normalized = batch_body.replace("\r\n", "\n").replace('\r', "\n");
    let open = format!("--{boundary}");
    let close = format!("--{boundary}--");
    let lines: Vec<&str> = normalized.split('\n').collect();
    let mut index = 0usize;
    while index < lines.len() && lines[index].trim().is_empty() {
        index += 1;
    }
    if index >= lines.len() {
        return Err(batch_err("body is empty"));
    }
    let mut parts = Vec::new();
    let mut closed = false;
    while index < lines.len() {
        let line = lines[index].trim_end();
        if line == close {
            closed = true;
            index += 1;
            break;
        }
        if line != open {
            if parts.is_empty() {
                return Err(batch_err(format!(
                    "expected batch boundary `{open}`, got `{line}`"
                )));
            }
            return Err(batch_err(format!(
                "expected batch boundary `{open}` or `{close}`, got `{line}`"
            )));
        }
        index += 1;
        let part_start = index;
        while index < lines.len() {
            let candidate = lines[index].trim_end();
            if candidate == open || candidate == close {
                break;
            }
            index += 1;
        }
        if index >= lines.len() {
            return Err(batch_err("batch body is missing the closing boundary"));
        }
        let mut part_lines = &lines[part_start..index];
        while part_lines.first().is_some_and(|line| line.trim().is_empty()) {
            part_lines = &part_lines[1..];
        }
        if part_lines.is_empty() {
            return Err(batch_err("batch contains an empty part"));
        }
        if parts.len() >= ODATA_BATCH_MAX_PARTS {
            return Err(batch_err(format!(
                "batch exceeds maximum of {ODATA_BATCH_MAX_PARTS} parts"
            )));
        }
        parts.push(parse_batch_part(
            part_lines,
            parts.len(),
            output_dialect,
            context,
        )?);
    }
    if !closed {
        return Err(batch_err("batch body is missing the closing boundary"));
    }
    if lines[index..].iter().any(|line| !line.trim().is_empty()) {
        return Err(batch_err("unexpected epilogue after closing batch boundary"));
    }
    if parts.is_empty() {
        return Err(batch_err("batch contains no parts"));
    }
    let mut content_ids = std::collections::BTreeSet::new();
    for part in &parts {
        if let Some(content_id) = &part.content_id {
            if !content_ids.insert(content_id.to_ascii_lowercase()) {
                return Err(batch_err(format!(
                    "duplicate Content-ID `{content_id}` in batch"
                )));
            }
        }
    }
    Ok(ParsedOdataBatch { boundary, parts })
}
