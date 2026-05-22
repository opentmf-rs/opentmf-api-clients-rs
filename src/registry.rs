use crate::auth::basic::BasicAuthProvider;
use crate::auth::cache::TokenCache;
use crate::auth::openid::OpenIdTokenProvider;
use crate::client::ApiClient;
use crate::config::{ApiClientsConfig, ClientRuntimeConfig, ProxyConfig};
use crate::error::{ApiClientError, Result};
use std::collections::HashMap;
use std::sync::Arc;

#[derive(Clone, Default)]
pub struct ApiClientRegistry {
    basic: HashMap<String, ApiClient>,
    openid: HashMap<String, ApiClient>,
}

impl ApiClientRegistry {
    pub async fn from_yaml_str(yaml: &str) -> Result<Self> {
        let config = ApiClientsConfig::from_yaml_str(yaml)?;
        Self::from_config(config).await
    }

    pub async fn from_config(config: ApiClientsConfig) -> Result<Self> {
        let token_cache = Arc::new(TokenCache::default());
        let mut basic = HashMap::new();
        let mut openid = HashMap::new();

        for (name, config) in config.opentmf.webclient.basic {
            let common = config.common();
            let http = http_client(&common)?;
            let auth = Arc::new(BasicAuthProvider::new(config.token_config)?);
            basic.insert(name.clone(), ApiClient::new(name, http, common, auth)?);
        }

        for (name, config) in config.opentmf.webclient.openid {
            let common = config.common();
            let http = http_client(&common)?;
            let auth = Arc::new(OpenIdTokenProvider::new(
                http.clone(),
                config.token_config,
                token_cache.clone(),
            ));
            openid.insert(name.clone(), ApiClient::new(name, http, common, auth)?);
        }

        Ok(Self { basic, openid })
    }

    pub fn basic(&self, name: &str) -> Result<&ApiClient> {
        self.basic
            .get(name)
            .ok_or_else(|| ApiClientError::ClientNotFound(name.to_string()))
    }

    pub fn openid(&self, name: &str) -> Result<&ApiClient> {
        self.openid
            .get(name)
            .ok_or_else(|| ApiClientError::ClientNotFound(name.to_string()))
    }
}

fn http_client(config: &ClientRuntimeConfig) -> Result<reqwest::Client> {
    let mut builder = reqwest::Client::builder()
        .timeout(config.request_timeout)
        .read_timeout(config.response_timeout);

    if let Some(max_connections) = config.max_connections {
        builder = builder.pool_max_idle_per_host(max_connections);
    }

    if let Some(proxy) = &config.proxy_config {
        builder = builder.proxy(proxy_from_config(proxy)?);
    }

    Ok(builder.build()?)
}

fn proxy_from_config(config: &ProxyConfig) -> Result<reqwest::Proxy> {
    let proxy = reqwest::Proxy::all(&config.proxy_url).map_err(ApiClientError::Http)?;
    if config.no_proxy.is_empty() {
        Ok(proxy)
    } else {
        Ok(proxy.no_proxy(reqwest::NoProxy::from_string(&config.no_proxy.join(","))))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn loads_registry_from_yaml() {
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

        let registry = ApiClientRegistry::from_yaml_str(yaml).await.unwrap();
        assert!(registry.basic("legacy").is_ok());
        assert!(registry.openid("legacy").is_err());
    }

    #[tokio::test]
    async fn rejects_missing_client() {
        let registry = ApiClientRegistry::default();
        let err = match registry.basic("missing") {
            Ok(_) => panic!("expected missing client error"),
            Err(err) => err,
        };
        assert!(err.to_string().contains("was not found"));
    }
}
