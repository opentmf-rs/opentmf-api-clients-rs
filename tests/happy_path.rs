use opentmf_api_clients_rs::ApiClientRegistry;
use serde_json::Value;
use std::io::{self, Write};
use std::sync::{Arc, Mutex};
use tracing::Level;
use tracing_subscriber::fmt::MakeWriter;
use wiremock::matchers::{
    basic_auth, bearer_token, body_json, body_string_contains, header, method, path,
};
use wiremock::{Mock, MockServer, ResponseTemplate};

#[derive(Clone, Default)]
struct SharedLogs(Arc<Mutex<Vec<u8>>>);

struct SharedLogWriter(Arc<Mutex<Vec<u8>>>);

impl SharedLogs {
    fn contents(&self) -> String {
        String::from_utf8(self.0.lock().unwrap().clone()).unwrap()
    }
}

impl Write for SharedLogWriter {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl<'a> MakeWriter<'a> for SharedLogs {
    type Writer = SharedLogWriter;

    fn make_writer(&'a self) -> Self::Writer {
        SharedLogWriter(self.0.clone())
    }
}

#[tokio::test]
async fn basic_client_injects_headers_and_auth() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/health"))
        .and(basic_auth("user", "pass"))
        .and(header("Accept", "application/json"))
        .respond_with(ResponseTemplate::new(200).set_body_string("ok"))
        .expect(1)
        .mount(&server)
        .await;

    let yaml = format!(
        r#"
opentmf:
  webclient:
    basic:
      legacy:
        base-url: {}
        fixed-headers:
          Accept: application/json
        token-config:
          username: user
          password: pass
"#,
        server.uri()
    );

    let registry = ApiClientRegistry::from_yaml_str(&yaml).await.unwrap();
    let body = registry
        .basic("legacy")
        .unwrap()
        .get("/health")
        .send_text()
        .await
        .unwrap();

    assert_eq!(body, "ok");
}

#[tokio::test]
async fn openid_client_uses_named_path_scope_and_token_cache() {
    let server = MockServer::start().await;

    Mock::given(method("POST"))
        .and(path("/token"))
        .and(basic_auth("client-id", "client-secret"))
        .and(body_string_contains("grant_type=client_credentials"))
        .and(body_string_contains("scope=catalog%3Aread"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "access_token": "catalog-token"
        })))
        .expect(1)
        .mount(&server)
        .await;

    Mock::given(method("GET"))
        .and(path("/catalog"))
        .and(bearer_token("catalog-token"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "id": "catalog"
        })))
        .expect(2)
        .mount(&server)
        .await;

    let yaml = format!(
        r#"
opentmf:
  webclient:
    openid:
      catalog:
        base-url: {}
        paths:
          getCatalog:
            path: /catalog
            scope: catalog:read
        token-config:
          token-url: {}/token
          basic-auth-username: client-id
          basic-auth-password: client-secret
          cache-expiry-seconds: 600
          form-data:
            grant_type: client_credentials
"#,
        server.uri(),
        server.uri()
    );

    let registry = ApiClientRegistry::from_yaml_str(&yaml).await.unwrap();
    let catalog = registry.openid("catalog").unwrap();

    let first: Value = catalog
        .named("getCatalog")
        .unwrap()
        .send_json()
        .await
        .unwrap();
    let second: Value = catalog
        .named("getCatalog")
        .unwrap()
        .send_json()
        .await
        .unwrap();

    assert_eq!(first["id"], "catalog");
    assert_eq!(second["id"], "catalog");
}

#[tokio::test]
async fn client_retries_retryable_responses() {
    let server = MockServer::start().await;

    Mock::given(method("GET"))
        .and(path("/unstable"))
        .respond_with(ResponseTemplate::new(503))
        .with_priority(1)
        .up_to_n_times(1)
        .mount(&server)
        .await;

    Mock::given(method("GET"))
        .and(path("/unstable"))
        .respond_with(ResponseTemplate::new(200).set_body_string("recovered"))
        .with_priority(2)
        .expect(1)
        .mount(&server)
        .await;

    let yaml = format!(
        r#"
opentmf:
  webclient:
    basic:
      legacy:
        base-url: {}
        num-retries: 1
        retry-wait-millis: 1
        token-config:
          username: user
          password: pass
"#,
        server.uri()
    );

    let registry = ApiClientRegistry::from_yaml_str(&yaml).await.unwrap();
    let body = registry
        .basic("legacy")
        .unwrap()
        .get("/unstable")
        .send_text()
        .await
        .unwrap();

    assert_eq!(body, "recovered");
}

#[tokio::test]
async fn client_sends_json_body_and_reads_json_response() {
    let server = MockServer::start().await;

    Mock::given(method("POST"))
        .and(path("/catalog"))
        .and(body_json(serde_json::json!({
            "name": "catalog"
        })))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "id": "catalog",
            "status": "created"
        })))
        .expect(1)
        .mount(&server)
        .await;

    let yaml = format!(
        r#"
opentmf:
  webclient:
    basic:
      legacy:
        base-url: {}
        payload-log-max-bytes: 128
        token-config:
          username: user
          password: pass
"#,
        server.uri()
    );

    let registry = ApiClientRegistry::from_yaml_str(&yaml).await.unwrap();
    let body: Value = registry
        .basic("legacy")
        .unwrap()
        .post("/catalog")
        .json(&serde_json::json!({ "name": "catalog" }))
        .unwrap()
        .send_json()
        .await
        .unwrap();

    assert_eq!(body["status"], "created");
}

#[tokio::test]
async fn put_and_delete_operations_work() {
    let server = MockServer::start().await;

    Mock::given(method("PUT"))
        .and(path("/catalog/123"))
        .and(body_json(serde_json::json!({
            "name": "updated"
        })))
        .respond_with(ResponseTemplate::new(200).set_body_string("updated"))
        .expect(1)
        .mount(&server)
        .await;

    Mock::given(method("DELETE"))
        .and(path("/catalog/123"))
        .respond_with(ResponseTemplate::new(200).set_body_string("deleted"))
        .expect(1)
        .mount(&server)
        .await;

    let registry = ApiClientRegistry::from_yaml_str(&basic_yaml(&server.uri()))
        .await
        .unwrap();
    let client = registry.basic("legacy").unwrap();

    let put = client
        .put("/catalog/123")
        .json(&serde_json::json!({ "name": "updated" }))
        .unwrap()
        .send_text()
        .await
        .unwrap();
    let delete = client.delete("/catalog/123").send_text().await.unwrap();

    assert_eq!(put, "updated");
    assert_eq!(delete, "deleted");
}

#[tokio::test]
async fn get_and_post_payload_logs_preview_content_and_still_work() {
    let logs = SharedLogs::default();
    let subscriber = tracing_subscriber::fmt()
        .with_max_level(Level::DEBUG)
        .with_ansi(false)
        .with_writer(logs.clone())
        .finish();
    let _guard = tracing::subscriber::set_default(subscriber);

    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/catalog"))
        .respond_with(
            ResponseTemplate::new(200)
                .insert_header("content-type", "text/plain")
                .set_body_string("abcdefghijklmnopqrstuvwxyz0123456789"),
        )
        .expect(1)
        .mount(&server)
        .await;

    Mock::given(method("POST"))
        .and(path("/catalog"))
        .and(body_json(serde_json::json!({
            "name": "catalog-payload"
        })))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "id": "catalog",
            "description": "response-payload"
        })))
        .expect(1)
        .mount(&server)
        .await;

    let yaml = format!(
        r#"
opentmf:
  webclient:
    basic:
      legacy:
        base-url: {}
        payload-log-max-bytes: 32
        token-config:
          username: user
          password: pass
"#,
        server.uri()
    );
    let registry = ApiClientRegistry::from_yaml_str(&yaml).await.unwrap();
    let client = registry.basic("legacy").unwrap();

    let get_body = client.get("/catalog").send_text().await.unwrap();
    let post_body: Value = client
        .post("/catalog")
        .json(&serde_json::json!({ "name": "catalog-payload" }))
        .unwrap()
        .send_json()
        .await
        .unwrap();

    assert_eq!(get_body, "abcdefghijklmnopqrstuvwxyz0123456789");
    assert_eq!(post_body["id"], "catalog");

    let logs = logs.contents();
    assert!(logs.contains("outbound response payload"));
    assert!(logs.contains("abcdefghijklmnopqrstuvwxyz012345"));
    assert!(!logs.contains("abcdefghijklmnopqrstuvwxyz0123456789"));
    assert!(logs.contains("outbound request payload"));
    assert!(logs.contains("catalog-pay"));
    assert!(logs.contains("payload_truncated=true"));
}

#[tokio::test]
async fn binary_and_encoded_response_payloads_are_not_logged() {
    let logs = SharedLogs::default();
    let subscriber = tracing_subscriber::fmt()
        .with_max_level(Level::DEBUG)
        .with_ansi(false)
        .with_writer(logs.clone())
        .finish();
    let _guard = tracing::subscriber::set_default(subscriber);

    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/binary"))
        .respond_with(
            ResponseTemplate::new(200).set_body_raw([0xff, 0xfe, 0xfd], "application/octet-stream"),
        )
        .expect(1)
        .mount(&server)
        .await;

    Mock::given(method("GET"))
        .and(path("/encoded"))
        .respond_with(
            ResponseTemplate::new(200)
                .insert_header("content-encoding", "gzip")
                .insert_header("content-type", "text/plain")
                .set_body_string("do-not-log-this-encoded-content"),
        )
        .expect(1)
        .mount(&server)
        .await;

    let registry = ApiClientRegistry::from_yaml_str(&basic_yaml(&server.uri()))
        .await
        .unwrap();
    let client = registry.basic("legacy").unwrap();

    let binary = client.get("/binary").send_bytes().await.unwrap();
    let encoded = client.get("/encoded").send_text().await.unwrap();

    assert_eq!(binary.as_ref(), &[0xff, 0xfe, 0xfd]);
    assert_eq!(encoded, "do-not-log-this-encoded-content");

    let logs = logs.contents();
    assert!(logs.contains("outbound response payload skipped"));
    assert!(logs.contains("non-text content-type"));
    assert!(logs.contains("content-encoded"));
    assert!(!logs.contains("do-not-log-this-encoded-content"));
    assert!(!logs.contains("payload=<"));
}

fn basic_yaml(base_url: &str) -> String {
    format!(
        r#"
opentmf:
  webclient:
    basic:
      legacy:
        base-url: {base_url}
        payload-log-max-bytes: 128
        token-config:
          username: user
          password: pass
"#
    )
}
