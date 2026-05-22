use crate::auth::cache::{TokenCache, TokenCacheKey};
use crate::auth::AuthProvider;
use crate::config::OpenIdTokenConfig;
use crate::error::{ApiClientError, Result};
use async_trait::async_trait;
use serde_json::Value;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;
use tracing::{debug, warn};

#[derive(Debug, Clone)]
pub struct OpenIdTokenProvider {
    client: reqwest::Client,
    config: OpenIdTokenConfig,
    cache: Arc<TokenCache>,
}

impl OpenIdTokenProvider {
    pub fn new(client: reqwest::Client, config: OpenIdTokenConfig, cache: Arc<TokenCache>) -> Self {
        Self {
            client,
            config,
            cache,
        }
    }

    async fn token(&self, scope: Option<&str>) -> Result<String> {
        let username = self.config.basic_auth_username.as_deref();
        let key = TokenCacheKey::new(&self.config.token_url, scope, username);
        if let Some(token) = self.cache.get(&key).await {
            debug!(token_url = %self.config.token_url, "OpenID token cache hit");
            record_token_cache(&self.config.token_url, "hit");
            return Ok(token);
        }

        debug!(token_url = %self.config.token_url, "OpenID token cache miss");
        record_token_cache(&self.config.token_url, "miss");
        let token = self.fetch_token(scope).await?;
        self.cache
            .insert(
                key,
                token.clone(),
                Duration::from_secs(self.config.cache_expiry_seconds),
            )
            .await;
        Ok(token)
    }

    async fn fetch_token(&self, scope: Option<&str>) -> Result<String> {
        let mut form = self.config.form_data.clone();
        if let Some(scope) = scope {
            if !scope.trim().is_empty() {
                form.insert("scope".to_string(), scope.to_string());
            }
        }

        let mut request = self.client.post(&self.config.token_url).form(&form);
        if let (Some(username), Some(password)) = (
            &self.config.basic_auth_username,
            &self.config.basic_auth_password,
        ) {
            request = request.basic_auth(username, Some(password));
        }

        let response = request.send().await?;
        let status = response.status();
        if !status.is_success() {
            let body = response.text().await.unwrap_or_default();
            warn!(%status, "OpenID token request failed");
            return Err(ApiClientError::ResponseStatus { status, body });
        }

        let body: Value = response.json().await?;
        token_from_body(&body, &self.config.token_field)
    }
}

#[cfg(feature = "metrics")]
fn record_token_cache(client: &str, outcome: &str) {
    crate::metrics::record_token_cache(client, outcome);
}

#[cfg(not(feature = "metrics"))]
fn record_token_cache(_client: &str, _outcome: &str) {}

#[async_trait]
impl AuthProvider for OpenIdTokenProvider {
    async fn authorization_header(&self, scope: Option<&str>) -> Result<Option<String>> {
        Ok(Some(format!("Bearer {}", self.token(scope).await?)))
    }
}

fn token_from_body(body: &Value, field: &str) -> Result<String> {
    body.get(field)
        .and_then(Value::as_str)
        .map(ToOwned::to_owned)
        .ok_or_else(|| ApiClientError::MissingTokenField(field.to_string()))
}

pub fn form_with_scope(
    base: &HashMap<String, String>,
    scope: Option<&str>,
) -> HashMap<String, String> {
    let mut form = base.clone();
    if let Some(scope) = scope {
        if !scope.trim().is_empty() {
            form.insert("scope".to_string(), scope.to_string());
        }
    }
    form
}

#[cfg(test)]
mod tests {
    use super::*;
    use wiremock::matchers::{basic_auth, method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    fn token_config(token_url: String) -> OpenIdTokenConfig {
        OpenIdTokenConfig {
            token_url,
            basic_auth_username: Some("client".to_string()),
            basic_auth_password: Some("secret".to_string()),
            cache_expiry_seconds: 60,
            token_field: "access_token".to_string(),
            username_field: None,
            form_data: HashMap::from([(
                "grant_type".to_string(),
                "client_credentials".to_string(),
            )]),
        }
    }

    #[test]
    fn extracts_configured_token_field() {
        let token = token_from_body(
            &serde_json::json!({
                "token": "abc"
            }),
            "token",
        )
        .unwrap();

        assert_eq!(token, "abc");
    }

    #[test]
    fn reports_missing_token_field() {
        let err = token_from_body(&serde_json::json!({}), "access_token").unwrap_err();
        assert!(err.to_string().contains("access_token"));
    }

    #[test]
    fn overlays_scope_on_form_data() {
        let form = form_with_scope(
            &HashMap::from([("grant_type".to_string(), "client_credentials".to_string())]),
            Some("catalog:read"),
        );

        assert_eq!(form.get("scope").unwrap(), "catalog:read");
    }

    #[tokio::test]
    async fn fetches_token_and_uses_cache() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/token"))
            .and(basic_auth("client", "secret"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "access_token": "token-1"
            })))
            .expect(1)
            .mount(&server)
            .await;

        let provider = OpenIdTokenProvider::new(
            reqwest::Client::new(),
            token_config(format!("{}/token", server.uri())),
            Arc::new(TokenCache::default()),
        );

        assert_eq!(
            provider
                .authorization_header(Some("catalog:read"))
                .await
                .unwrap(),
            Some("Bearer token-1".to_string())
        );
        assert_eq!(
            provider
                .authorization_header(Some("catalog:read"))
                .await
                .unwrap(),
            Some("Bearer token-1".to_string())
        );
    }
}
