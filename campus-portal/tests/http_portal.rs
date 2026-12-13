//! Runs the real HTTP client against a local fake portal.

use std::net::SocketAddr;
use std::sync::{Arc, Mutex};

use campus_portal::credentials::Credentials;
use campus_portal::http::{Endpoints, HttpPortal};
use campus_portal::portal::{ProbeOutcome, SignInOutcome};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use zeroize::Zeroizing;

#[derive(Debug, Clone)]
struct Recorded {
    request_line: String,
    body: String,
}

struct FakeServer {
    addr: SocketAddr,
    requests: Arc<Mutex<Vec<Recorded>>>,
}

impl FakeServer {
    /// Answers every request with `response`, a complete raw HTTP response.
    async fn start(response: &'static str) -> FakeServer {
        let listener = TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind a local port");
        let addr = listener.local_addr().expect("local address");
        let requests = Arc::new(Mutex::new(Vec::new()));
        let log = Arc::clone(&requests);
        tokio::spawn(async move {
            while let Ok((mut socket, _)) = listener.accept().await {
                let log = Arc::clone(&log);
                tokio::spawn(async move {
                    let Some(recorded) = read_request(&mut socket).await else {
                        return;
                    };
                    log.lock().expect("request log").push(recorded);
                    let _ = socket.write_all(response.as_bytes()).await;
                    let _ = socket.shutdown().await;
                });
            }
        });
        FakeServer { addr, requests }
    }

    fn url(&self, path: &str) -> String {
        format!("http://{}{path}", self.addr)
    }

    fn requests(&self) -> Vec<Recorded> {
        self.requests.lock().expect("request log").clone()
    }
}

async fn read_request(socket: &mut tokio::net::TcpStream) -> Option<Recorded> {
    let mut data = Vec::new();
    let mut buf = [0u8; 4096];
    loop {
        let n = socket.read(&mut buf).await.ok()?;
        if n == 0 {
            return None;
        }
        data.extend_from_slice(&buf[..n]);
        let text = String::from_utf8_lossy(&data).into_owned();
        let Some(header_end) = text.find("\r\n\r\n") else {
            continue;
        };
        let headers = &text[..header_end];
        let length = headers
            .lines()
            .find_map(|l| {
                l.to_ascii_lowercase()
                    .strip_prefix("content-length:")
                    .map(|v| v.trim().to_owned())
            })
            .and_then(|v| v.parse::<usize>().ok())
            .unwrap_or(0);
        let body_start = header_end + 4;
        if data.len() >= body_start + length {
            let body = String::from_utf8_lossy(&data[body_start..body_start + length]).into_owned();
            let request_line = headers.lines().next().unwrap_or_default().to_owned();
            return Some(Recorded { request_line, body });
        }
    }
}

/// A local port with nothing listening on it.
async fn closed_port_url() -> String {
    let listener = TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind a local port");
    let addr = listener.local_addr().expect("local address");
    drop(listener);
    format!("http://{addr}/cgi-bin/authlogin")
}

fn portal(probe: String, sign_in: String, fallback: Option<String>) -> HttpPortal {
    HttpPortal::new(
        None,
        Endpoints {
            probe,
            sign_in,
            sign_in_fallback: fallback,
        },
    )
    .expect("build the client")
}

fn credentials() -> Credentials {
    Credentials::new(
        Zeroizing::new("24ABC0001".into()),
        Zeroizing::new("p&ss w=rd".into()),
    )
    .expect("valid credentials")
}

const NO_CONTENT: &str =
    "HTTP/1.1 204 No Content\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
const CAMPUS_REDIRECT: &str = "HTTP/1.1 302 Found\r\nLocation: http://phc.prontonetworks.com/redirect.html?URI=http://172.17.104.1/\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
const HOTEL_REDIRECT: &str = "HTTP/1.1 302 Found\r\nLocation: http://login.hotel.example/\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
const ALREADY: &str = "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: 52\r\nConnection: close\r\n\r\n<html><body><b> You are already logged in </b></body>";
const REFUSED: &str = "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: 41\r\nConnection: close\r\n\r\nSorry, please check your username and pwd";

#[tokio::test]
async fn probe_reports_online_on_no_content() {
    let server = FakeServer::start(NO_CONTENT).await;
    let client = portal(server.url("/generate_204"), server.url("/login"), None);
    assert_eq!(client.probe().await, ProbeOutcome::Online);
}

#[tokio::test]
async fn probe_recognizes_campus_redirect_without_following_it() {
    let server = FakeServer::start(CAMPUS_REDIRECT).await;
    let client = portal(server.url("/generate_204"), server.url("/login"), None);
    assert_eq!(client.probe().await, ProbeOutcome::CampusPortal);
    assert_eq!(server.requests().len(), 1);
}

#[tokio::test]
async fn probe_treats_other_redirects_as_another_portal() {
    let server = FakeServer::start(HOTEL_REDIRECT).await;
    let client = portal(server.url("/generate_204"), server.url("/login"), None);
    assert_eq!(client.probe().await, ProbeOutcome::OtherPortal);
}

#[tokio::test]
async fn probe_reports_unreachable_when_nothing_answers() {
    let client = portal(closed_port_url().await, closed_port_url().await, None);
    assert!(matches!(client.probe().await, ProbeOutcome::Unreachable(_)));
}

#[tokio::test]
async fn sign_in_posts_encoded_form() {
    let server = FakeServer::start(ALREADY).await;
    let client = portal(
        server.url("/generate_204"),
        server.url("/cgi-bin/authlogin?URI=x"),
        None,
    );
    assert_eq!(
        client
            .sign_in(&credentials())
            .await
            .expect("portal answers"),
        SignInOutcome::AlreadySignedIn
    );

    let requests = server.requests();
    assert_eq!(requests.len(), 1);
    assert_eq!(
        requests[0].request_line,
        "POST /cgi-bin/authlogin?URI=x HTTP/1.1"
    );
    assert_eq!(
        requests[0].body,
        "userId=24ABC0001&password=p%26ss+w%3Drd&serviceName=ProntoAuthentication"
    );
}

#[tokio::test]
async fn sign_in_reports_refused_credentials() {
    let server = FakeServer::start(REFUSED).await;
    let client = portal(server.url("/generate_204"), server.url("/login"), None);
    assert_eq!(
        client
            .sign_in(&credentials())
            .await
            .expect("portal answers"),
        SignInOutcome::Rejected
    );
}

#[tokio::test]
async fn sign_in_uses_fallback_when_primary_is_unreachable() {
    let server = FakeServer::start(ALREADY).await;
    let client = portal(
        server.url("/generate_204"),
        closed_port_url().await,
        Some(server.url("/fallback")),
    );
    assert_eq!(
        client
            .sign_in(&credentials())
            .await
            .expect("fallback answers"),
        SignInOutcome::AlreadySignedIn
    );
    assert_eq!(server.requests()[0].request_line, "POST /fallback HTTP/1.1");
}

#[tokio::test]
async fn sign_in_fails_when_both_endpoints_are_unreachable() {
    let client = portal(
        closed_port_url().await,
        closed_port_url().await,
        Some(closed_port_url().await),
    );
    assert!(client.sign_in(&credentials()).await.is_err());
}
