pub fn record_request(client: &str, outcome: &str, elapsed_ms: f64) {
    metrics::counter!("opentmf_api_client_requests_total", "client" => client.to_string(), "outcome" => outcome.to_string()).increment(1);
    metrics::histogram!("opentmf_api_client_request_duration_ms", "client" => client.to_string())
        .record(elapsed_ms);
}

pub fn record_token_cache(client: &str, outcome: &str) {
    metrics::counter!("opentmf_api_client_token_cache_total", "client" => client.to_string(), "outcome" => outcome.to_string()).increment(1);
}
