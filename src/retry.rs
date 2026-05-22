use http::StatusCode;
use std::time::Duration;

#[derive(Debug, Clone)]
pub struct RetryPolicy {
    pub max_retries: usize,
    pub wait: Duration,
}

impl RetryPolicy {
    pub fn new(max_retries: usize, wait: Duration) -> Self {
        Self { max_retries, wait }
    }

    pub fn attempts(&self) -> usize {
        self.max_retries + 1
    }

    pub fn is_retryable_status(status: StatusCode) -> bool {
        status == StatusCode::REQUEST_TIMEOUT
            || status == StatusCode::TOO_MANY_REQUESTS
            || status == StatusCode::BAD_GATEWAY
            || status == StatusCode::SERVICE_UNAVAILABLE
            || status == StatusCode::GATEWAY_TIMEOUT
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retry_policy_counts_initial_attempt() {
        assert_eq!(RetryPolicy::new(3, Duration::from_millis(1)).attempts(), 4);
    }

    #[test]
    fn identifies_retryable_statuses() {
        assert!(RetryPolicy::is_retryable_status(
            StatusCode::SERVICE_UNAVAILABLE
        ));
        assert!(RetryPolicy::is_retryable_status(
            StatusCode::TOO_MANY_REQUESTS
        ));
        assert!(!RetryPolicy::is_retryable_status(StatusCode::BAD_REQUEST));
    }
}
