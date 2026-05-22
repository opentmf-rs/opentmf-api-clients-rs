use reqwest::header::{HeaderMap, CONTENT_ENCODING, CONTENT_TYPE};
use tracing::debug;

pub const TARGET: &str = "opentmf_api_clients_rs::payload";

#[derive(Debug, Clone)]
pub struct PayloadLogConfig {
    pub max_bytes: usize,
}

impl PayloadLogConfig {
    pub fn new(max_bytes: usize) -> Self {
        Self { max_bytes }
    }
}

pub fn request_json(
    config: &PayloadLogConfig,
    client: &str,
    method: &str,
    url: &str,
    body: &serde_json::Value,
) {
    if !tracing::enabled!(target: TARGET, tracing::Level::DEBUG) || config.max_bytes == 0 {
        return;
    }

    let body = serde_json::to_string(body).unwrap_or_else(|_| "<unserializable json>".to_string());
    let Some(preview) = payload_preview(body.as_bytes(), config.max_bytes) else {
        return;
    };
    debug!(
        target: TARGET,
        client = %client,
        method = %method,
        url = %url,
        payload_bytes = body.len(),
        payload_truncated = preview.truncated,
        payload = %preview.body,
        "outbound request payload"
    );
}

pub fn response(
    config: &PayloadLogConfig,
    client: &str,
    method: &str,
    url: &str,
    status: http::StatusCode,
    headers: &HeaderMap,
    body: &[u8],
) {
    if !tracing::enabled!(target: TARGET, tracing::Level::DEBUG) || config.max_bytes == 0 {
        return;
    }

    let content_type = headers
        .get(CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default();
    if let Some(encoding) = response_encoding(headers) {
        debug!(
            target: TARGET,
            client = %client,
            method = %method,
            url = %url,
            status = %status,
            content_type = %content_type,
            content_encoding = %encoding,
            payload_bytes = body.len(),
            payload_skipped_reason = "content-encoded",
            "outbound response payload skipped"
        );
        return;
    }

    if !is_loggable_content_type(content_type) {
        debug!(
            target: TARGET,
            client = %client,
            method = %method,
            url = %url,
            status = %status,
            content_type = %content_type,
            payload_bytes = body.len(),
            payload_skipped_reason = "non-text content-type",
            "outbound response payload skipped"
        );
        return;
    }

    let Some(preview) = payload_preview(body, config.max_bytes) else {
        debug!(
            target: TARGET,
            client = %client,
            method = %method,
            url = %url,
            status = %status,
            content_type = %content_type,
            payload_bytes = body.len(),
            payload_skipped_reason = "binary payload",
            "outbound response payload skipped"
        );
        return;
    };
    debug!(
        target: TARGET,
        client = %client,
        method = %method,
        url = %url,
        status = %status,
        content_type = %content_type,
        payload_bytes = body.len(),
        payload_truncated = preview.truncated,
        payload = %preview.body,
        "outbound response payload"
    );
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct PayloadPreview {
    body: String,
    truncated: bool,
}

fn response_encoding(headers: &HeaderMap) -> Option<&str> {
    headers
        .get(CONTENT_ENCODING)
        .and_then(|value| value.to_str().ok())
        .filter(|encoding| !encoding.eq_ignore_ascii_case("identity"))
}

fn is_loggable_content_type(content_type: &str) -> bool {
    let content_type = content_type
        .split(';')
        .next()
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase();

    content_type.is_empty()
        || content_type.starts_with("text/")
        || content_type == "application/json"
        || content_type.ends_with("+json")
        || content_type == "application/xml"
        || content_type.ends_with("+xml")
        || content_type == "application/x-www-form-urlencoded"
}

fn payload_preview(body: &[u8], max_bytes: usize) -> Option<PayloadPreview> {
    let truncated = body.len() > max_bytes;
    let bytes = if truncated { &body[..max_bytes] } else { body };
    let body = std::str::from_utf8(bytes).ok()?.to_string();

    Some(PayloadPreview { body, truncated })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn previews_text_with_truncation() {
        let preview = payload_preview(b"hello world", 5);
        assert_eq!(preview.unwrap().body, "hello");
    }

    #[test]
    fn marks_binary_payloads() {
        let preview = payload_preview(&[0xff, 0xfe], 10);
        assert!(preview.is_none());
    }

    #[test]
    fn identifies_safe_textual_content_types() {
        assert!(is_loggable_content_type("application/json; charset=utf-8"));
        assert!(is_loggable_content_type("text/plain"));
        assert!(is_loggable_content_type(""));
        assert!(!is_loggable_content_type("application/octet-stream"));
    }
}
