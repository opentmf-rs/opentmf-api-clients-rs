use std::collections::HashMap;
use std::time::{Duration, Instant};
use tokio::sync::Mutex;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct TokenCacheKey {
    token_url: String,
    scope: String,
    username: String,
}

#[derive(Debug, Clone)]
pub struct CachedToken {
    pub access_token: String,
    expires_at: Instant,
}

#[derive(Debug, Default)]
pub struct TokenCache {
    tokens: Mutex<HashMap<TokenCacheKey, CachedToken>>,
}

impl TokenCacheKey {
    pub fn new(token_url: impl Into<String>, scope: Option<&str>, username: Option<&str>) -> Self {
        Self {
            token_url: token_url.into(),
            scope: normalize_scope(scope),
            username: username.unwrap_or_default().to_string(),
        }
    }
}

impl TokenCache {
    pub async fn get(&self, key: &TokenCacheKey) -> Option<String> {
        let mut tokens = self.tokens.lock().await;
        match tokens.get(key) {
            Some(token) if token.expires_at > Instant::now() => Some(token.access_token.clone()),
            Some(_) => {
                tokens.remove(key);
                None
            }
            None => None,
        }
    }

    pub async fn insert(&self, key: TokenCacheKey, access_token: String, ttl: Duration) {
        let expires_at = Instant::now() + ttl;
        let token = CachedToken {
            access_token,
            expires_at,
        };
        self.tokens.lock().await.insert(key, token);
    }
}

pub fn normalize_scope(scope: Option<&str>) -> String {
    let mut scopes = scope
        .unwrap_or_default()
        .split_whitespace()
        .filter(|scope| !scope.is_empty())
        .map(ToOwned::to_owned)
        .collect::<Vec<_>>();
    scopes.sort();
    scopes.dedup();
    scopes.join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_scope_order_and_duplicates() {
        assert_eq!(
            normalize_scope(Some("catalog:write catalog:read catalog:read")),
            "catalog:read catalog:write"
        );
    }

    #[tokio::test]
    async fn cache_returns_token_until_ttl_expires() {
        let cache = TokenCache::default();
        let key = TokenCacheKey::new("https://issuer/token", Some("a b"), Some("client"));

        cache
            .insert(key.clone(), "token".to_string(), Duration::from_secs(60))
            .await;

        assert_eq!(cache.get(&key).await, Some("token".to_string()));
    }

    #[tokio::test]
    async fn cache_drops_expired_token() {
        let cache = TokenCache::default();
        let key = TokenCacheKey::new("https://issuer/token", None, None);

        cache
            .insert(key.clone(), "token".to_string(), Duration::from_millis(0))
            .await;

        assert_eq!(cache.get(&key).await, None);
    }
}
