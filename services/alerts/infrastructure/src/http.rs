//! The one HTTPS setup every network adapter shares: rustls with the ring provider, certificates checked against
//! Windows' own store, and explicit timeouts (ADR-0015).

use std::sync::Arc;
use std::time::Duration;

use rustls::ClientConfig;
use rustls_platform_verifier::BuilderVerifierExt;

/// How long a request may take, connecting included. An alert that arrives minutes late has lost its point.
pub(crate) const REQUEST_TIMEOUT: Duration = Duration::from_secs(10);
const USER_AGENT: &str = concat!("japan-disaster-alerts/", env!("CARGO_PKG_VERSION"));

#[derive(Debug, thiserror::Error)]
pub enum HttpSetupError {
    #[error("the TLS settings could not be made")]
    Tls(#[source] rustls::Error),
    #[error("the HTTP client could not be made")]
    Client(#[source] reqwest::Error),
}

/// The TLS settings, shared by the HTTP client and the WebSocket.
pub fn tls_config() -> Result<ClientConfig, HttpSetupError> {
    #[expect(
        deprecated,
        reason = "ring is the provider ADR-0015 chose; the note is about post-quantum key exchange, which ring lacks"
    )]
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    Ok(ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .map_err(HttpSetupError::Tls)?
        .with_platform_verifier()
        .map_err(HttpSetupError::Tls)?
        .with_no_client_auth())
}

/// An HTTP client with a timeout on every request. No idle connection is kept: alerts are rare, and an open one would
/// only hold a socket.
pub fn http_client() -> Result<reqwest::Client, HttpSetupError> {
    reqwest::Client::builder()
        .use_preconfigured_tls(tls_config()?)
        .timeout(REQUEST_TIMEOUT)
        .connect_timeout(REQUEST_TIMEOUT)
        .pool_max_idle_per_host(0)
        .user_agent(USER_AGENT)
        .build()
        .map_err(HttpSetupError::Client)
}
