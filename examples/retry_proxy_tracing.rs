use opentmf_api_clients_rs::ApiClientRegistry;

#[tokio::main]
async fn main() -> opentmf_api_clients_rs::Result<()> {
    let yaml = r#"
opentmf:
  webclient:
    basic:
      catalog:
        base-url: https://catalog.example.com
        num-retries: 3
        retry-wait-millis: 250
        proxy-config:
          proxy-url: http://localhost:1234
          no-proxy: [localhost, 127.0.0.1]
        token-config:
          username: user
          password: pass
"#;

    let clients = ApiClientRegistry::from_yaml_str(yaml).await?;
    let _request = clients.basic("catalog")?.get("/catalog");
    Ok(())
}
