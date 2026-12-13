//! HTTP requests to the connectivity probe and the campus portal.

use std::net::Ipv4Addr;
use std::time::Duration;

use reqwest::{Client, Response, header, redirect};
use thiserror::Error;

use crate::credentials::Credentials;
use crate::portal::{
    PORTAL_ADDR, PORTAL_HOST, ProbeOutcome, SignInOutcome, classify_probe, classify_sign_in,
    points_at_portal,
};

const BODY_LIMIT: usize = 16 * 1024;
const PROBE_TIMEOUT: Duration = Duration::from_secs(5);
const SIGN_IN_TIMEOUT: Duration = Duration::from_secs(10);
const CONNECT_TIMEOUT: Duration = Duration::from_secs(4);
const USER_AGENT: &str = concat!("campus-portal/", env!("CARGO_PKG_VERSION"));

/// The URLs that the client uses. Tests point them at a local server.
#[derive(Debug, Clone)]
pub struct Endpoints {
    pub probe: String,
    pub sign_in: String,
    /// Used once when `sign_in` cannot be reached, for example when its name does not resolve.
    pub sign_in_fallback: Option<String>,
}

impl Endpoints {
    pub fn production() -> Self {
        let path = "/cgi-bin/authlogin?URI=http://connectivitycheck.gstatic.com/generate_204";
        Self {
            probe: "http://connectivitycheck.gstatic.com/generate_204".into(),
            sign_in: format!("http://{PORTAL_HOST}{path}"),
            sign_in_fallback: Some(format!("http://{PORTAL_ADDR}{path}")),
        }
    }
}

#[derive(Debug, Error)]
pub enum SignInError {
    #[error("the portal did not answer: {0}")]
    Unreachable(String),
}

/// An HTTP client bound to one network interface, without proxies or redirects.
#[derive(Debug, Clone)]
pub struct HttpPortal {
    client: Client,
    endpoints: Endpoints,
}

impl HttpPortal {
    /// `interface` binds every socket to that device, so a VPN default route cannot take the traffic.
    pub fn new(interface: Option<&str>, endpoints: Endpoints) -> reqwest::Result<Self> {
        let mut builder = Client::builder()
            .no_proxy()
            .redirect(redirect::Policy::none())
            .connect_timeout(CONNECT_TIMEOUT)
            .pool_max_idle_per_host(0)
            .user_agent(USER_AGENT);
        if let Some(interface) = interface {
            builder = builder.interface(interface);
        }
        Ok(Self {
            client: builder.build()?,
            endpoints,
        })
    }

    pub async fn probe(&self) -> ProbeOutcome {
        let request = self
            .client
            .get(&self.endpoints.probe)
            .header(header::CACHE_CONTROL, "no-cache")
            .timeout(PROBE_TIMEOUT);
        match request.send().await {
            Ok(response) => {
                let status = response.status().as_u16();
                let location = location(&response);
                let body = read_limited(response).await;
                classify_probe(status, location.as_deref(), &body)
            }
            Err(error) => ProbeOutcome::Unreachable(describe(&error)),
        }
    }

    /// Asks the gateway by address whether it fronts the campus portal.
    ///
    /// This helps when the probe gets no answer before sign-in, for example
    /// because a VPN resolver cannot resolve names yet. The gateway redirects
    /// even after sign-in, so its answer never proves that the session is active.
    pub async fn gateway_fronts_portal(&self, gateway: Ipv4Addr) -> bool {
        let url = format!("http://{gateway}/");
        let Ok(response) = self.client.get(url).timeout(PROBE_TIMEOUT).send().await else {
            return false;
        };
        let location = location(&response);
        let body = read_limited(response).await;
        points_at_portal(location.as_deref(), &body)
    }

    /// Sends the credentials to the campus portal. Uses the fallback address once if necessary.
    pub async fn sign_in(&self, credentials: &Credentials) -> Result<SignInOutcome, SignInError> {
        match self.post(&self.endpoints.sign_in, credentials).await {
            Ok(outcome) => Ok(outcome),
            Err(first) => match &self.endpoints.sign_in_fallback {
                Some(fallback) => self.post(fallback, credentials).await.map_err(|second| {
                    SignInError::Unreachable(format!(
                        "{}; fallback: {}",
                        describe(&first),
                        describe(&second)
                    ))
                }),
                None => Err(SignInError::Unreachable(describe(&first))),
            },
        }
    }

    async fn post(&self, url: &str, credentials: &Credentials) -> reqwest::Result<SignInOutcome> {
        let form = [
            ("userId", credentials.username()),
            ("password", credentials.password()),
            ("serviceName", "ProntoAuthentication"),
        ];
        let response = self
            .client
            .post(url)
            .form(&form)
            .timeout(SIGN_IN_TIMEOUT)
            .send()
            .await?;
        let status = response.status().as_u16();
        let body = read_limited(response).await;
        let outcome = classify_sign_in(status, &body);
        if !matches!(
            outcome,
            SignInOutcome::Accepted | SignInOutcome::AlreadySignedIn
        ) {
            tracing::warn!(status, ?outcome, page = %page_text(&body), "unexpected sign-in answer");
        }
        Ok(outcome)
    }
}

/// The visible text of a page, without tags, limited to 300 characters.
fn page_text(body: &[u8]) -> String {
    let html = String::from_utf8_lossy(body);
    let mut text = String::new();
    let mut in_tag = false;
    for c in html.chars() {
        match c {
            '<' => in_tag = true,
            '>' => {
                in_tag = false;
                text.push(' ');
            }
            _ if !in_tag => text.push(c),
            _ => {}
        }
    }
    text.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(300)
        .collect()
}

fn location(response: &Response) -> Option<String> {
    response
        .headers()
        .get(header::LOCATION)
        .and_then(|v| v.to_str().ok())
        .map(str::to_owned)
}

/// Reads at most [`BODY_LIMIT`] bytes. A classification never needs more.
async fn read_limited(mut response: Response) -> Vec<u8> {
    let mut body = Vec::new();
    while body.len() < BODY_LIMIT {
        match response.chunk().await {
            Ok(Some(chunk)) => {
                let take = chunk.len().min(BODY_LIMIT - body.len());
                body.extend_from_slice(&chunk[..take]);
            }
            Ok(None) | Err(_) => break,
        }
    }
    body
}

fn describe(error: &reqwest::Error) -> String {
    if error.is_timeout() {
        "timed out".into()
    } else if error.is_connect() {
        "could not connect".into()
    } else {
        error.to_string()
    }
}
