use opentmf_api_clients_rs::ApiClientRegistry;

#[tokio::main]
async fn main() -> opentmf_api_clients_rs::Result<()> {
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

    let clients = ApiClientRegistry::from_yaml_str(yaml).await?;
    let _request = clients.basic("legacy")?.get("/health");

    #[cfg(feature = "metrics")]
    opentmf_api_clients_rs::metrics::record_token_cache("legacy", "example");

    Ok(())
}
