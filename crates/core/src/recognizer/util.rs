use std::time::Duration;

use reqwest::{Client, ClientBuilder};

/// Encapsulates standard timeout and keep-alive configuration for STT HTTP clients.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HttpTimeoutConfig {
    pub connect_timeout: Duration,
    pub request_timeout: Duration,
    pub tcp_keepalive: Duration,
}

impl Default for HttpTimeoutConfig {
    fn default() -> Self {
        Self {
            connect_timeout: Duration::from_secs(6),
            request_timeout: Duration::from_secs(60),
            tcp_keepalive: Duration::from_secs(30),
        }
    }
}

/// Formats a reqwest::Error including the full underlying causal chain.
pub fn format_reqwest_error(e: &reqwest::Error) -> String {
    let mut msg = e.to_string();
    let mut source = std::error::Error::source(e);
    while let Some(s) = source {
        msg.push_str(&format!(": {s}"));
        source = std::error::Error::source(s);
    }
    msg
}

/// Creates a reqwest Client tuned for STT Cloud APIs:
/// - Android: HTTP/2 multiplexing + connection pool
/// - Non-Android: HTTP/1.1 only to avoid MTU/PPPoE flow-control stalls
pub fn build_stt_http_client(timeouts: &HttpTimeoutConfig) -> Client {
    #[allow(unused_mut)]
    let mut builder = ClientBuilder::new();

    #[cfg(target_os = "android")]
    {
        builder = builder
            .pool_idle_timeout(Some(Duration::from_secs(60)))
            .pool_max_idle_per_host(2);
    }

    #[cfg(not(target_os = "android"))]
    {
        builder = builder
            .http1_only()
            .pool_idle_timeout(Some(Duration::from_secs(10)))
            .pool_max_idle_per_host(0);
    }

    builder
        .tcp_nodelay(true)
        .connect_timeout(timeouts.connect_timeout)
        .timeout(timeouts.request_timeout)
        .tcp_keepalive(timeouts.tcp_keepalive)
        .build()
        .expect("failed to build STT HTTP client")
}
