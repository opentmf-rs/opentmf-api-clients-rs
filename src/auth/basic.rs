use crate::auth::AuthProvider;
use crate::config::BasicTokenConfig;
use crate::error::{ApiClientError, Result};
use async_trait::async_trait;
use base64::engine::general_purpose::STANDARD;
use base64::Engine;

#[derive(Debug, Clone)]
pub struct BasicAuthProvider {
    token: String,
}

impl BasicAuthProvider {
    pub fn new(config: BasicTokenConfig) -> Result<Self> {
        let credentials = encode_credentials(&config.username, &config.password, &config.charset)?;
        Ok(Self {
            token: format!("Basic {}", STANDARD.encode(credentials)),
        })
    }
}

#[async_trait]
impl AuthProvider for BasicAuthProvider {
    async fn authorization_header(&self, _scope: Option<&str>) -> Result<Option<String>> {
        Ok(Some(self.token.clone()))
    }
}

fn encode_credentials(username: &str, password: &str, charset: &str) -> Result<Vec<u8>> {
    let credentials = format!("{username}:{password}");
    match charset.to_ascii_uppercase().as_str() {
        "UTF-8" | "UTF8" => Ok(credentials.into_bytes()),
        "ISO-8859-1" | "ISO_8859_1" | "LATIN1" | "LATIN-1" => credentials
            .chars()
            .map(|ch| {
                if (ch as u32) <= 0xff {
                    Ok(ch as u8)
                } else {
                    Err(ApiClientError::Auth(
                        "ISO-8859-1 basic auth credentials contain unsupported characters"
                            .to_string(),
                    ))
                }
            })
            .collect(),
        other => Err(ApiClientError::Auth(format!(
            "unsupported basic auth charset `{other}`"
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn builds_utf8_basic_auth_header() {
        let provider = BasicAuthProvider::new(BasicTokenConfig {
            username: "user".to_string(),
            password: "pass".to_string(),
            charset: "UTF-8".to_string(),
        })
        .unwrap();

        assert_eq!(
            provider.authorization_header(None).await.unwrap(),
            Some("Basic dXNlcjpwYXNz".to_string())
        );
    }

    #[test]
    fn rejects_unknown_charset() {
        let err = BasicAuthProvider::new(BasicTokenConfig {
            username: "user".to_string(),
            password: "pass".to_string(),
            charset: "UTF-16".to_string(),
        })
        .unwrap_err();

        assert!(err.to_string().contains("unsupported"));
    }

    #[test]
    fn encodes_latin1_credentials() {
        let encoded = encode_credentials("usér", "päss", "ISO-8859-1").unwrap();
        assert_eq!(encoded, b"us\xe9r:p\xe4ss");
    }
}
