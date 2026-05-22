pub mod basic;
pub mod cache;
pub mod openid;

use crate::error::Result;
use async_trait::async_trait;

#[async_trait]
pub trait AuthProvider: Send + Sync {
    async fn authorization_header(&self, scope: Option<&str>) -> Result<Option<String>>;
}
