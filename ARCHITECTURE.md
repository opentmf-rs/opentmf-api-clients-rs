# Architecture

`opentmf-api-clients-rs` is built around a small explicit startup path:

```mermaid
flowchart TD
  ConfigYaml --> ConfigLoader
  ConfigLoader --> ClientRegistry
  ClientRegistry --> ApiClient
  ApiClient --> AuthProvider
  AuthProvider --> BasicAuthProvider
  AuthProvider --> OpenIdTokenProvider
  OpenIdTokenProvider --> TokenCache
  ApiClient --> ReqwestClient
  ApiClient --> RetryPolicy
  ApiClient --> TracingEvents
  ApiClient --> MetricsFeature
```

## Modules

- `config` owns the serde model for `opentmf.webclient.basic` and `opentmf.webclient.openid`, plus validation.
- `registry` builds named Basic and OpenID clients from configuration.
- `client` wraps `reqwest::Client` with fixed headers, auth, named paths, response helpers, and retry execution.
- `auth::basic` creates Basic authorization header values.
- `auth::openid` retrieves form tokens and uses the fixed TTL cache in `auth::cache`.
- `retry` defines retryable statuses and attempt counts.
- `metrics` is compiled only behind the optional `metrics` feature.
- `error` centralizes typed configuration, auth, HTTP, response, and retry errors.

## Runtime Flow

At service startup, load YAML through `ApiClientRegistry::from_yaml_str`. Each configured client gets its own `reqwest::Client`, with shared OpenID token cache across OpenID clients in the registry. Request execution resolves the path, applies fixed headers, asks the auth provider for an authorization header, sends the request, and retries retryable failures according to the client policy.
