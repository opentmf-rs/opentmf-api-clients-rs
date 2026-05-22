use opentmf_api_clients_rs::ApiClientRegistry;
#[tokio::main]
async fn main() -> opentmf_api_clients_rs::Result<()> {
    let yaml = r#"
opentmf:
  webclient:
    openid:
      catalog:
        base-url: https://catalog.example.com
        paths:
          getCatalog:
            path: /catalog
            scope: catalog:read
        token-config:
          token-url: https://issuer.example.com/oauth/token
          basic-auth-username: client-id
          basic-auth-password: client-secret
          cache-expiry-seconds: 3600
          form-data:
            grant_type: client_credentials
"#;

    let clients = ApiClientRegistry::from_yaml_str(yaml).await?;
    let _request = clients.openid("catalog")?.named("getCatalog")?;
    Ok(())
}
