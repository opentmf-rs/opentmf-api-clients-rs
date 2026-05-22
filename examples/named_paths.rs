use opentmf_api_clients_rs::ApiClientRegistry;

#[tokio::main]
async fn main() -> opentmf_api_clients_rs::Result<()> {
    let yaml = r#"
opentmf:
  webclient:
    basic:
      catalog:
        base-url: https://catalog.example.com
        paths:
          getCatalog:
            path: /catalog
        token-config:
          username: user
          password: pass
"#;

    let clients = ApiClientRegistry::from_yaml_str(yaml).await?;
    let _request = clients.basic("catalog")?.named("getCatalog")?;
    Ok(())
}
