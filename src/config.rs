use crate::error::{ApiClientError, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::time::Duration;
use url::Url;

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct ApiClientsConfig {
    #[serde(default)]
    pub opentmf: OpenTmfConfig,
}

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct OpenTmfConfig {
    #[serde(default)]
    pub webclient: WebClientConfig,
}

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct WebClientConfig {
    #[serde(default)]
    pub openid: HashMap<String, OpenIdClientConfig>,
    #[serde(default)]
    pub basic: HashMap<String, BasicClientConfig>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub struct OpenIdClientConfig {
    pub base_url: String,
    #[serde(default)]
    pub connection_provider_name: Option<String>,
    #[serde(default)]
    pub max_connections: Option<usize>,
    #[serde(default = "default_request_timeout_millis")]
    pub request_timeout_millis: u64,
    #[serde(default = "default_response_timeout_millis")]
    pub response_timeout_millis: u64,
    #[serde(default)]
    pub num_retries: usize,
    #[serde(default)]
    pub retry_wait_millis: u64,
    #[serde(default = "default_payload_log_max_bytes")]
    pub payload_log_max_bytes: usize,
    #[serde(default)]
    pub fixed_headers: HashMap<String, String>,
    #[serde(default)]
    pub proxy_config: Option<ProxyConfig>,
    #[serde(default)]
    pub paths: HashMap<String, PathConfig>,
    pub token_config: OpenIdTokenConfig,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub struct BasicClientConfig {
    pub base_url: String,
    #[serde(default)]
    pub connection_provider_name: Option<String>,
    #[serde(default)]
    pub max_connections: Option<usize>,
    #[serde(default = "default_request_timeout_millis")]
    pub request_timeout_millis: u64,
    #[serde(default = "default_response_timeout_millis")]
    pub response_timeout_millis: u64,
    #[serde(default)]
    pub num_retries: usize,
    #[serde(default)]
    pub retry_wait_millis: u64,
    #[serde(default = "default_payload_log_max_bytes")]
    pub payload_log_max_bytes: usize,
    #[serde(default)]
    pub fixed_headers: HashMap<String, String>,
    #[serde(default)]
    pub proxy_config: Option<ProxyConfig>,
    #[serde(default)]
    pub paths: HashMap<String, PathConfig>,
    pub token_config: BasicTokenConfig,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub struct ProxyConfig {
    pub proxy_url: String,
    #[serde(default)]
    pub no_proxy: Vec<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub struct PathConfig {
    pub path: String,
    #[serde(default)]
    pub scope: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub struct BasicTokenConfig {
    pub username: String,
    pub password: String,
    #[serde(default = "default_charset")]
    pub charset: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub struct OpenIdTokenConfig {
    pub token_url: String,
    #[serde(default)]
    pub basic_auth_username: Option<String>,
    #[serde(default)]
    pub basic_auth_password: Option<String>,
    #[serde(default = "default_cache_expiry_seconds")]
    pub cache_expiry_seconds: u64,
    #[serde(default = "default_token_field")]
    pub token_field: String,
    #[serde(default)]
    pub username_field: Option<String>,
    #[serde(default)]
    pub form_data: HashMap<String, String>,
}

#[derive(Debug, Clone)]
pub struct ClientRuntimeConfig {
    pub base_url: Url,
    pub max_connections: Option<usize>,
    pub request_timeout: Duration,
    pub response_timeout: Duration,
    pub num_retries: usize,
    pub retry_wait: Duration,
    pub payload_log_max_bytes: usize,
    pub fixed_headers: HashMap<String, String>,
    pub proxy_config: Option<ProxyConfig>,
    pub paths: HashMap<String, PathConfig>,
}

impl ApiClientsConfig {
    pub fn from_yaml_str(yaml: &str) -> Result<Self> {
        let config: Self = serde_yaml::from_str(yaml)?;
        config.validate()?;
        Ok(config)
    }

    pub fn validate(&self) -> Result<()> {
        for (name, config) in &self.opentmf.webclient.basic {
            validate_common(
                "basic",
                name,
                &config.base_url,
                config.request_timeout_millis,
                config.response_timeout_millis,
                &config.paths,
                config.proxy_config.as_ref(),
            )?;
            validate_basic_token(name, &config.token_config)?;
        }
        for (name, config) in &self.opentmf.webclient.openid {
            validate_common(
                "openid",
                name,
                &config.base_url,
                config.request_timeout_millis,
                config.response_timeout_millis,
                &config.paths,
                config.proxy_config.as_ref(),
            )?;
            validate_openid_token(name, &config.token_config)?;
        }
        Ok(())
    }
}

impl OpenIdClientConfig {
    pub fn common(&self) -> ClientRuntimeConfig {
        ClientRuntimeConfig {
            base_url: parse_url_lossy(&self.base_url),
            max_connections: self.max_connections,
            request_timeout: Duration::from_millis(self.request_timeout_millis),
            response_timeout: Duration::from_millis(self.response_timeout_millis),
            num_retries: self.num_retries,
            retry_wait: Duration::from_millis(self.retry_wait_millis),
            payload_log_max_bytes: self.payload_log_max_bytes,
            fixed_headers: self.fixed_headers.clone(),
            proxy_config: self.proxy_config.clone(),
            paths: self.paths.clone(),
        }
    }
}

impl BasicClientConfig {
    pub fn common(&self) -> ClientRuntimeConfig {
        ClientRuntimeConfig {
            base_url: parse_url_lossy(&self.base_url),
            max_connections: self.max_connections,
            request_timeout: Duration::from_millis(self.request_timeout_millis),
            response_timeout: Duration::from_millis(self.response_timeout_millis),
            num_retries: self.num_retries,
            retry_wait: Duration::from_millis(self.retry_wait_millis),
            payload_log_max_bytes: self.payload_log_max_bytes,
            fixed_headers: self.fixed_headers.clone(),
            proxy_config: self.proxy_config.clone(),
            paths: self.paths.clone(),
        }
    }
}

fn validate_common(
    kind: &'static str,
    name: &str,
    base_url: &str,
    request_timeout_millis: u64,
    response_timeout_millis: u64,
    paths: &HashMap<String, PathConfig>,
    proxy_config: Option<&ProxyConfig>,
) -> Result<()> {
    let base_url = parse_url("base-url", base_url)?;
    if base_url.cannot_be_a_base() {
        return Err(ApiClientError::Config(format!(
            "{kind} client `{name}` base-url must be absolute"
        )));
    }
    if request_timeout_millis == 0 || response_timeout_millis == 0 {
        return Err(ApiClientError::Config(format!(
            "{kind} client `{name}` timeouts must be greater than zero"
        )));
    }
    for (path_name, path) in paths {
        validate_path(kind, name, path_name, &path.path)?;
    }
    if let Some(proxy) = proxy_config {
        parse_url("proxy-config.proxy-url", &proxy.proxy_url)?;
    }
    Ok(())
}

fn validate_path(kind: &str, client: &str, path_name: &str, path: &str) -> Result<()> {
    if !path.starts_with('/') {
        return Err(ApiClientError::Config(format!(
            "{kind} client `{client}` path `{path_name}` must start with `/`"
        )));
    }
    Ok(())
}

fn validate_basic_token(name: &str, token: &BasicTokenConfig) -> Result<()> {
    if token.username.is_empty() || token.password.is_empty() {
        return Err(ApiClientError::Config(format!(
            "basic client `{name}` username and password must not be empty"
        )));
    }
    Ok(())
}

fn validate_openid_token(name: &str, token: &OpenIdTokenConfig) -> Result<()> {
    parse_url("token-config.token-url", &token.token_url)?;
    if token.cache_expiry_seconds == 0 {
        return Err(ApiClientError::Config(format!(
            "openid client `{name}` cache-expiry-seconds must be greater than zero"
        )));
    }
    if token.basic_auth_username.is_some() != token.basic_auth_password.is_some() {
        return Err(ApiClientError::Config(format!(
            "openid client `{name}` token basic auth username and password must be provided together"
        )));
    }
    Ok(())
}

fn parse_url(field: &'static str, value: &str) -> Result<Url> {
    Url::parse(value).map_err(|source| ApiClientError::Url {
        field,
        value: value.to_string(),
        source,
    })
}

fn parse_url_lossy(value: &str) -> Url {
    Url::parse(value).expect("validated URL")
}

fn default_request_timeout_millis() -> u64 {
    30_000
}

fn default_response_timeout_millis() -> u64 {
    45_000
}

fn default_cache_expiry_seconds() -> u64 {
    3_600
}

fn default_token_field() -> String {
    "access_token".to_string()
}

fn default_charset() -> String {
    "UTF-8".to_string()
}

fn default_payload_log_max_bytes() -> usize {
    8 * 1024
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_minimal_basic_client_with_defaults() {
        let yaml = r#"
opentmf:
  webclient:
    basic:
      legacy:
        base-url: https://legacy.example.com
        token-config:
          username: user
          password: pass
"#;

        let config = ApiClientsConfig::from_yaml_str(yaml).unwrap();
        let legacy = config.opentmf.webclient.basic.get("legacy").unwrap();

        assert_eq!(legacy.request_timeout_millis, 30_000);
        assert_eq!(legacy.response_timeout_millis, 45_000);
        assert_eq!(legacy.payload_log_max_bytes, 8 * 1024);
        assert_eq!(legacy.token_config.charset, "UTF-8");
    }

    #[test]
    fn parses_openid_client_with_paths_and_proxy() {
        let yaml = r#"
opentmf:
  webclient:
    openid:
      catalog:
        base-url: https://catalog.example.com
        proxy-config:
          proxy-url: http://localhost:1234
          no-proxy: [mockserver]
        paths:
          getCatalog:
            path: /catalog
            scope: catalog:read
        token-config:
          token-url: https://issuer.example.com/token
          cache-expiry-seconds: 30
          form-data:
            grant_type: client_credentials
"#;

        let config = ApiClientsConfig::from_yaml_str(yaml).unwrap();
        let catalog = config.opentmf.webclient.openid.get("catalog").unwrap();

        assert_eq!(catalog.token_config.token_field, "access_token");
        assert_eq!(
            catalog.paths.get("getCatalog").unwrap().scope.as_deref(),
            Some("catalog:read")
        );
    }

    #[test]
    fn rejects_relative_path() {
        let yaml = r#"
opentmf:
  webclient:
    basic:
      legacy:
        base-url: https://legacy.example.com
        paths:
          health:
            path: health
        token-config:
          username: user
          password: pass
"#;

        let err = ApiClientsConfig::from_yaml_str(yaml).unwrap_err();
        assert!(err.to_string().contains("must start with `/`"));
    }

    #[test]
    fn rejects_invalid_url() {
        let yaml = r#"
opentmf:
  webclient:
    basic:
      legacy:
        base-url: not a url
        token-config:
          username: user
          password: pass
"#;

        let err = ApiClientsConfig::from_yaml_str(yaml).unwrap_err();
        assert!(err.to_string().contains("invalid URL"));
    }

    #[test]
    fn rejects_partial_token_basic_auth() {
        let yaml = r#"
opentmf:
  webclient:
    openid:
      catalog:
        base-url: https://catalog.example.com
        token-config:
          token-url: https://issuer.example.com/token
          basic-auth-username: client
"#;

        let err = ApiClientsConfig::from_yaml_str(yaml).unwrap_err();
        assert!(err.to_string().contains("provided together"));
    }
}
