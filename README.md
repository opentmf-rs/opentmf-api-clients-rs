# OpenTMF API Clients for Rust

`opentmf-api-clients-rs` provides configured outbound HTTP clients for Axum, Tokio, and Tower-based services. It mirrors the useful runtime behavior of `opentmf-web-clients`: named clients, fixed headers, Basic/OpenID authentication, named paths with scopes, retries, proxy settings, tracing, and optional metrics.

This crate intentionally does not copy Spring autoconfiguration. Rust services explicitly load configuration and retrieve named clients from `ApiClientRegistry`.

## Configuration

```yaml
opentmf:
  webclient:
    openid:
      catalog:
        base-url: https://catalog.example.com
        request-timeout-millis: 30000
        response-timeout-millis: 45000
        num-retries: 3
        retry-wait-millis: 5000
        payload-log-max-bytes: 8192
        fixed-headers:
          Accept: application/json
        proxy-config:
          proxy-url: http://localhost:1234
          no-proxy: [mockserver, camunda7]
        paths:
          getCatalog:
            path: /catalog
            scope: catalog:read
        token-config:
          token-url: https://issuer.example.com/oauth/token
          basic-auth-username: client-id
          basic-auth-password: client-secret
          cache-expiry-seconds: 3600
          token-field: access_token
          form-data:
            grant_type: client_credentials
            scope: openid
    basic:
      legacy:
        base-url: https://legacy.example.com
        fixed-headers:
          Accept: application/json
        token-config:
          username: user
          password: pass
          charset: UTF-8
```

## Usage

```rust
use opentmf_api_clients_rs::ApiClientRegistry;
use serde::Deserialize;

#[derive(Deserialize)]
struct Catalog {
    id: String,
}

# async fn run() -> opentmf_api_clients_rs::Result<()> {
let clients = ApiClientRegistry::from_yaml_str(include_str!("clients.yml")).await?;

let catalog = clients.openid("catalog")?;
let response = catalog
    .named("getCatalog")?
    .send_json::<Catalog>()
    .await?;

let legacy = clients.basic("legacy")?;
let health = legacy.get("/health").send_text().await?;
# Ok(())
# }
```

For Axum applications, load the registry during startup and place it in application state. Handlers can borrow the named client they need and call `get`, `post`, or a configured `named` path.

## Authentication

Basic clients emit a `Basic` authorization header from configured username/password credentials. `UTF-8` and `ISO-8859-1` credentials are supported.

OpenID clients call a configured token endpoint with form data and optional token endpoint Basic auth. Tokens are cached for the configured fixed TTL using `cache-expiry-seconds`; provider `expires_in` handling is intentionally deferred.

## Retries, Proxy, Tracing, Metrics

Retries are attempted for `408`, `429`, `502`, `503`, and `504`. `num-retries` is the number of retries after the first attempt.

`proxy-config.proxy-url` is applied through `reqwest::Proxy`, and `no-proxy` entries are passed to `reqwest::NoProxy`.

The crate emits `tracing` events for outbound requests, retryable responses, token cache hits/misses, and token refresh failures. Enable the optional `metrics` feature to record lightweight request and token-cache counters/histograms through the `metrics` crate.

Payload logging is opt-in through a dedicated `tracing` target. Set the target to `debug` to log outbound JSON request payloads and response payload previews for this crate only:

```shell
RUST_LOG=info,opentmf_api_clients_rs::payload=debug
```

On PowerShell:

```powershell
$env:RUST_LOG="info,opentmf_api_clients_rs::payload=debug"
```

Payload logs are capped by `payload-log-max-bytes`, which defaults to `8192`. Set it to `0` for a client to suppress payload preview logging even when the tracing target is enabled. Authorization headers and OpenID token endpoint payloads are not logged by this client payload logger. Binary response bodies, non-text content types, and content-encoded responses are logged only as skipped metadata, not as payload content.

## Coverage

Install `cargo-llvm-cov`, then run:

```shell
cargo coverage-check
```

The coverage gate matches the current OpenTMF Rust security crate style: 80% lines, 80% regions, and 80% functions.

## Limitations

mTLS, generated helper methods from configured paths, Tower outbound middleware, and token refresh based on provider `expires_in` are deferred for a later version.
