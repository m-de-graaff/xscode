//! The network: GPUI's `HttpClient` over `ureq`, with the TLS and the certificates of the system.
//! Only `https:` is allowed, also after a redirect, and nothing about the user is sent.

use std::sync::Arc;
use std::time::Duration;

use futures::channel::oneshot;
use futures::future::BoxFuture;
use gpui::http_client::http::HeaderValue;
use gpui::http_client::{
    AsyncBody, HttpClient, Method, Request, RequestTimeout, Response, StatusCode, Url,
};
use ureq::tls::{RootCerts, TlsConfig, TlsProvider};

const USER_AGENT: &str = "xscode";
const TIMEOUT: Duration = Duration::from_secs(60);
/// The largest answer that is read: 32 MiB.
const MAX_BODY: u64 = 32 * 1024 * 1024;

pub struct WebClient {
    agent: ureq::Agent,
    user_agent: HeaderValue,
}

impl WebClient {
    pub fn new() -> Arc<Self> {
        let tls = TlsConfig::builder()
            .provider(TlsProvider::NativeTls)
            .root_certs(RootCerts::PlatformVerifier)
            .build();
        let config = ureq::Agent::config_builder()
            .https_only(true)
            .http_status_as_error(false)
            .tls_config(tls)
            .user_agent(USER_AGENT)
            .timeout_global(Some(TIMEOUT))
            .build();
        Arc::new(Self {
            agent: config.into(),
            user_agent: HeaderValue::from_static(USER_AGENT),
        })
    }
}

/// Gets a page. Blocks until all of it is here.
fn get(
    agent: &ureq::Agent,
    request: &Request<AsyncBody>,
) -> Result<(StatusCode, Vec<u8>), ureq::Error> {
    let timeout = request.extensions().get::<RequestTimeout>();
    let mut response = agent
        .get(request.uri().to_string())
        .config()
        .timeout_global(Some(timeout.map_or(TIMEOUT, |timeout| timeout.0)))
        .build()
        .call()?;
    let status = response.status();
    let body = response.body_mut().with_config().limit(MAX_BODY);
    Ok((status, body.read_to_vec()?))
}

impl HttpClient for WebClient {
    fn user_agent(&self) -> Option<&HeaderValue> {
        Some(&self.user_agent)
    }

    fn proxy(&self) -> Option<&Url> {
        None
    }

    fn send(
        &self,
        request: Request<AsyncBody>,
    ) -> BoxFuture<'static, Result<Response<AsyncBody>, anyhow::Error>> {
        let agent = self.agent.clone();
        let (sender, receiver) = oneshot::channel();
        Box::pin(async move {
            anyhow::ensure!(request.method() == Method::GET, "only GET is supported");
            std::thread::Builder::new()
                .name("web".into())
                .spawn(move || {
                    // No one waits any more: the preview is closed.
                    let _ = sender.send(get(&agent, &request));
                })?;
            let (status, body) = receiver.await??;
            Ok(Response::builder().status(status).body(body.into())?)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_https_is_allowed() {
        let request = Request::get("http://127.0.0.1:9/a.png")
            .body(AsyncBody::empty())
            .unwrap();
        let error = get(&WebClient::new().agent, &request).unwrap_err();
        assert!(matches!(error, ureq::Error::RequireHttpsOnly(_)), "{error}");
    }
}
