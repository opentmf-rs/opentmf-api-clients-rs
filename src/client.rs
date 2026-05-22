use crate::auth::AuthProvider;
use crate::config::{ClientRuntimeConfig, PathConfig};
use crate::error::{ApiClientError, Result};
use crate::payload_log::{self, PayloadLogConfig};
use crate::retry::RetryPolicy;
use bytes::Bytes;
use http::Method;
use reqwest::header::{HeaderMap, HeaderName, HeaderValue, AUTHORIZATION};
use serde::de::DeserializeOwned;
use serde::Serialize;
use std::sync::Arc;
use std::time::Instant;
use tokio::time::sleep;
use tracing::{debug, warn};
use url::Url;

#[derive(Clone)]
pub struct ApiClient {
    name: String,
    client: reqwest::Client,
    base_url: Url,
    fixed_headers: HeaderMap,
    paths: std::collections::HashMap<String, PathConfig>,
    auth_provider: Arc<dyn AuthProvider>,
    retry_policy: RetryPolicy,
    payload_log_config: PayloadLogConfig,
}

pub struct ApiRequestBuilder {
    client: ApiClient,
    method: Method,
    path: String,
    scope: Option<String>,
    body: Option<serde_json::Value>,
}

impl ApiClient {
    pub fn new(
        name: impl Into<String>,
        client: reqwest::Client,
        config: ClientRuntimeConfig,
        auth_provider: Arc<dyn AuthProvider>,
    ) -> Result<Self> {
        Ok(Self {
            name: name.into(),
            client,
            base_url: config.base_url,
            fixed_headers: fixed_headers(config.fixed_headers)?,
            paths: config.paths,
            auth_provider,
            retry_policy: RetryPolicy::new(config.num_retries, config.retry_wait),
            payload_log_config: PayloadLogConfig::new(config.payload_log_max_bytes),
        })
    }

    pub fn named(&self, name: &str) -> Result<ApiRequestBuilder> {
        let path = self
            .paths
            .get(name)
            .ok_or_else(|| ApiClientError::PathNotFound {
                client: self.name.clone(),
                path: name.to_string(),
            })?;

        Ok(ApiRequestBuilder {
            client: self.clone(),
            method: Method::GET,
            path: path.path.clone(),
            scope: path.scope.clone(),
            body: None,
        })
    }

    pub fn get(&self, path: impl Into<String>) -> ApiRequestBuilder {
        self.request(Method::GET, path)
    }

    pub fn post(&self, path: impl Into<String>) -> ApiRequestBuilder {
        self.request(Method::POST, path)
    }

    pub fn put(&self, path: impl Into<String>) -> ApiRequestBuilder {
        self.request(Method::PUT, path)
    }

    pub fn delete(&self, path: impl Into<String>) -> ApiRequestBuilder {
        self.request(Method::DELETE, path)
    }

    fn request(&self, method: Method, path: impl Into<String>) -> ApiRequestBuilder {
        ApiRequestBuilder {
            client: self.clone(),
            method,
            path: path.into(),
            scope: None,
            body: None,
        }
    }

    fn url(&self, path: &str) -> Result<Url> {
        self.base_url
            .join(path)
            .map_err(|source| ApiClientError::Url {
                field: "path",
                value: path.to_string(),
                source,
            })
    }
}

impl ApiRequestBuilder {
    pub fn scope(mut self, scope: impl Into<String>) -> Self {
        self.scope = Some(scope.into());
        self
    }

    pub fn json<T: Serialize>(mut self, body: &T) -> Result<Self> {
        self.body = Some(
            serde_json::to_value(body)
                .map_err(|err| ApiClientError::Config(format!("invalid JSON body: {err}")))?,
        );
        Ok(self)
    }

    pub async fn send_json<T: DeserializeOwned>(self) -> Result<T> {
        let response = self.send().await?;
        let status = response.status();
        let headers = response.headers().clone();
        let body = response.bytes().await?;
        self.log_response(status, &headers, &body)?;
        Ok(serde_json::from_slice(&body)?)
    }

    pub async fn send_text(self) -> Result<String> {
        let response = self.send().await?;
        let status = response.status();
        let headers = response.headers().clone();
        let body = response.bytes().await?;
        self.log_response(status, &headers, &body)?;
        Ok(String::from_utf8_lossy(&body).into_owned())
    }

    pub async fn send_bytes(self) -> Result<Bytes> {
        let response = self.send().await?;
        let status = response.status();
        let headers = response.headers().clone();
        let body = response.bytes().await?;
        self.log_response(status, &headers, &body)?;
        Ok(body)
    }

    async fn send(&self) -> Result<reqwest::Response> {
        let started = Instant::now();
        let url = self.client.url(&self.path)?;
        let mut last_status = None;

        for attempt in 1..=self.client.retry_policy.attempts() {
            debug!(
                client = %self.client.name,
                method = %self.method,
                url = %url,
                attempt,
                "sending API client request"
            );

            let mut request = self
                .client
                .client
                .request(self.method.clone(), url.clone())
                .headers(self.client.fixed_headers.clone());

            if let Some(body) = &self.body {
                payload_log::request_json(
                    &self.client.payload_log_config,
                    &self.client.name,
                    self.method.as_str(),
                    url.as_str(),
                    body,
                );
                request = request.json(body);
            }

            if let Some(header) = self
                .client
                .auth_provider
                .authorization_header(self.scope.as_deref())
                .await?
            {
                request = request.header(AUTHORIZATION, header);
            }

            match request.send().await {
                Ok(response) if response.status().is_success() => {
                    record_metrics(&self.client.name, "success", started);
                    return Ok(response);
                }
                Ok(response) if RetryPolicy::is_retryable_status(response.status()) => {
                    last_status = Some(response.status());
                    warn!(
                        client = %self.client.name,
                        status = %response.status(),
                        attempt,
                        "retryable API client response"
                    );
                }
                Ok(response) => {
                    let status = response.status();
                    let headers = response.headers().clone();
                    let body = response.text().await.unwrap_or_default();
                    payload_log::response(
                        &self.client.payload_log_config,
                        &self.client.name,
                        self.method.as_str(),
                        url.as_str(),
                        status,
                        &headers,
                        body.as_bytes(),
                    );
                    record_metrics(&self.client.name, "status_error", started);
                    return Err(ApiClientError::ResponseStatus { status, body });
                }
                Err(err) if attempt < self.client.retry_policy.attempts() => {
                    warn!(
                        client = %self.client.name,
                        attempt,
                        error = %err,
                        "retryable API client transport error"
                    );
                }
                Err(err) => {
                    record_metrics(&self.client.name, "transport_error", started);
                    return Err(ApiClientError::Http(err));
                }
            }

            if attempt < self.client.retry_policy.attempts() {
                sleep(self.client.retry_policy.wait).await;
            }
        }

        record_metrics(&self.client.name, "retry_exhausted", started);
        Err(ApiClientError::RetryExhausted {
            attempts: self.client.retry_policy.attempts(),
            status: last_status.unwrap_or(http::StatusCode::SERVICE_UNAVAILABLE),
        })
    }

    fn log_response(
        &self,
        status: http::StatusCode,
        headers: &HeaderMap,
        body: &[u8],
    ) -> Result<()> {
        let url = self.client.url(&self.path)?;
        payload_log::response(
            &self.client.payload_log_config,
            &self.client.name,
            self.method.as_str(),
            url.as_str(),
            status,
            headers,
            body,
        );
        Ok(())
    }
}

#[cfg(feature = "metrics")]
fn record_metrics(client: &str, outcome: &str, started: Instant) {
    crate::metrics::record_request(client, outcome, started.elapsed().as_secs_f64() * 1000.0);
}

#[cfg(not(feature = "metrics"))]
fn record_metrics(_client: &str, _outcome: &str, _started: Instant) {}

fn fixed_headers(headers: std::collections::HashMap<String, String>) -> Result<HeaderMap> {
    let mut map = HeaderMap::new();
    for (name, value) in headers {
        let header_name = HeaderName::from_bytes(name.as_bytes())
            .map_err(|_| ApiClientError::Header(name.clone()))?;
        let header_value =
            HeaderValue::from_str(&value).map_err(|_| ApiClientError::Header(name.clone()))?;
        map.insert(header_name, header_value);
    }
    Ok(map)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::auth::basic::BasicAuthProvider;
    use crate::config::{BasicTokenConfig, ClientRuntimeConfig};
    use std::collections::HashMap;
    use std::time::Duration;

    fn test_client() -> ApiClient {
        ApiClient::new(
            "test",
            reqwest::Client::new(),
            ClientRuntimeConfig {
                base_url: Url::parse("https://example.com").unwrap(),
                max_connections: None,
                request_timeout: Duration::from_secs(1),
                response_timeout: Duration::from_secs(1),
                num_retries: 0,
                retry_wait: Duration::from_millis(0),
                payload_log_max_bytes: 8 * 1024,
                fixed_headers: HashMap::new(),
                proxy_config: None,
                paths: HashMap::from([(
                    "health".to_string(),
                    PathConfig {
                        path: "/health".to_string(),
                        scope: Some("health:read".to_string()),
                    },
                )]),
            },
            Arc::new(
                BasicAuthProvider::new(BasicTokenConfig {
                    username: "user".to_string(),
                    password: "pass".to_string(),
                    charset: "UTF-8".to_string(),
                })
                .unwrap(),
            ),
        )
        .unwrap()
    }

    #[test]
    fn resolves_named_path() {
        let request = test_client().named("health").unwrap();
        assert_eq!(request.path, "/health");
        assert_eq!(request.scope.as_deref(), Some("health:read"));
    }

    #[test]
    fn reports_missing_named_path() {
        let err = match test_client().named("missing") {
            Ok(_) => panic!("expected missing named path error"),
            Err(err) => err,
        };
        assert!(err.to_string().contains("was not found"));
    }

    #[test]
    fn rejects_invalid_fixed_header() {
        let err = fixed_headers(HashMap::from([(
            "bad header".to_string(),
            "value".to_string(),
        )]))
        .unwrap_err();
        assert!(err.to_string().contains("invalid header"));
    }
}
