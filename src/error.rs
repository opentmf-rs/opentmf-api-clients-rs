use http::StatusCode;
use thiserror::Error;

pub type Result<T> = std::result::Result<T, ApiClientError>;

#[derive(Debug, Error)]
pub enum ApiClientError {
    #[error("configuration error: {0}")]
    Config(String),

    #[error("YAML configuration error: {0}")]
    Yaml(#[from] serde_yaml::Error),

    #[error("invalid URL `{value}` for {field}: {source}")]
    Url {
        field: &'static str,
        value: String,
        #[source]
        source: url::ParseError,
    },

    #[error("HTTP client error: {0}")]
    Http(#[from] reqwest::Error),

    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),

    #[error("invalid header value for `{0}`")]
    Header(String),

    #[error("client `{0}` was not found")]
    ClientNotFound(String),

    #[error("named path `{path}` was not found for client `{client}`")]
    PathNotFound { client: String, path: String },

    #[error("authentication error: {0}")]
    Auth(String),

    #[error("token response did not contain field `{0}`")]
    MissingTokenField(String),

    #[error("request failed after {attempts} attempts with status {status}")]
    RetryExhausted { attempts: usize, status: StatusCode },

    #[error("response status {status}: {body}")]
    ResponseStatus { status: StatusCode, body: String },
}
