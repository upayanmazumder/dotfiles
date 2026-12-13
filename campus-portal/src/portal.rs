//! Classifies connectivity probes and portal sign-in responses.
//!
//! Every function here is pure, so the rules that decide when credentials are
//! sent can be tested without a network.

/// The host that the campus network redirects intercepted requests to.
pub const PORTAL_HOST: &str = "phc.prontonetworks.com";
/// The public address of the same portal, used when its name does not resolve.
pub const PORTAL_ADDR: &str = "136.233.9.110";

/// The result of one connectivity probe.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProbeOutcome {
    /// The probe reached the internet.
    Online,
    /// The campus portal intercepted the probe. A sign-in is necessary.
    CampusPortal,
    /// Something else intercepted the probe. No credentials may be sent.
    OtherPortal,
    /// No answer, for example during the nightly outage.
    Unreachable(String),
}

/// The result of one sign-in request, before the probe confirms it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SignInOutcome {
    Accepted,
    AlreadySignedIn,
    /// The portal refused the credentials. Sending them again counts towards a lockout.
    Rejected,
    /// The account has the maximum number of sessions.
    SessionLimit,
    /// The portal answered with something that this program does not know.
    Unrecognized(u16),
}

/// Classifies the response to the plain-HTTP connectivity probe.
pub fn classify_probe(status: u16, location: Option<&str>, body: &[u8]) -> ProbeOutcome {
    if status == 204 {
        return ProbeOutcome::Online;
    }
    if points_at_portal(location, body) {
        ProbeOutcome::CampusPortal
    } else {
        ProbeOutcome::OtherPortal
    }
}

/// Returns true when a redirect, or the page sent instead of one, names the campus portal.
///
/// The redirect must have the portal as its exact host. A page must contain the
/// portal as the host part of a URL, so `//phc.prontonetworks.com.example` does
/// not qualify.
pub fn points_at_portal(location: Option<&str>, body: &[u8]) -> bool {
    if location.and_then(url_host).is_some_and(is_portal_host) {
        return true;
    }
    let page = String::from_utf8_lossy(body).to_ascii_lowercase();
    [PORTAL_HOST, PORTAL_ADDR]
        .iter()
        .any(|host| contains_url_host(&page, host))
}

fn is_portal_host(host: &str) -> bool {
    host.eq_ignore_ascii_case(PORTAL_HOST) || host == PORTAL_ADDR
}

/// Extracts the host from an absolute `http://` or `https://` URL.
fn url_host(url: &str) -> Option<&str> {
    let (scheme, rest) = url.trim().split_once("://")?;
    if !scheme.eq_ignore_ascii_case("http") && !scheme.eq_ignore_ascii_case("https") {
        return None;
    }
    let authority = rest.split(['/', '?', '#']).next()?;
    let host_port = authority.rsplit('@').next()?;
    let host = host_port.split(':').next()?;
    (!host.is_empty()).then_some(host)
}

fn contains_url_host(page: &str, host: &str) -> bool {
    let needle = format!("//{host}");
    page.match_indices(&needle).any(|(start, _)| {
        let after = page[start + needle.len()..].chars().next();
        matches!(
            after,
            None | Some('/' | ':' | '?' | '#' | '"' | '\'' | ' ' | '<')
        )
    })
}

/// Classifies the portal's answer to a sign-in POST.
///
/// The portal reports most results only as HTML text, so the body is matched
/// against known phrases. The caller confirms every success with a probe.
pub fn classify_sign_in(status: u16, body: &[u8]) -> SignInOutcome {
    match status {
        301 | 302 | 303 | 307 | 308 => return SignInOutcome::Accepted,
        200 => {}
        other => return SignInOutcome::Unrecognized(other),
    }
    let page = String::from_utf8_lossy(body).to_ascii_lowercase();
    let has = |phrases: &[&str]| phrases.iter().any(|p| page.contains(p));

    if has(&["already logged in"]) {
        SignInOutcome::AlreadySignedIn
    } else if has(&[
        "session limit",
        "max session",
        "maximum session",
        "maximum number of sessions",
    ]) {
        SignInOutcome::SessionLimit
    } else if has(&[
        "invalid",
        "incorrect",
        "wrong password",
        "authentication failed",
        "user not found",
        "account expired",
        "login failed",
        "sorry",
    ]) {
        SignInOutcome::Rejected
    } else if has(&[
        "successfully",
        "logged in",
        "access granted",
        "welcome",
        "success",
    ]) {
        SignInOutcome::Accepted
    } else {
        SignInOutcome::Unrecognized(200)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_content_means_online() {
        assert_eq!(classify_probe(204, None, b""), ProbeOutcome::Online);
    }

    #[test]
    fn redirect_to_campus_portal_is_recognized() {
        let location = "http://phc.prontonetworks.com/redirect.html?URI=http://172.17.104.1/";
        assert_eq!(
            classify_probe(302, Some(location), b""),
            ProbeOutcome::CampusPortal
        );
        assert_eq!(
            classify_probe(302, Some("http://136.233.9.110:80/x"), b""),
            ProbeOutcome::CampusPortal
        );
        assert_eq!(
            classify_probe(302, Some("HTTP://PHC.PRONTONETWORKS.COM"), b""),
            ProbeOutcome::CampusPortal
        );
    }

    #[test]
    fn lookalike_hosts_are_not_the_campus_portal() {
        for location in [
            "http://phc.prontonetworks.com.example/",
            "http://example.com/?next=phc.prontonetworks.com",
            "http://phc.prontonetworks.com@evil.example/",
            "ftp://phc.prontonetworks.com/",
        ] {
            assert_eq!(
                classify_probe(302, Some(location), b""),
                ProbeOutcome::OtherPortal,
                "{location}"
            );
        }
        let page = b"<a href='http://phc.prontonetworks.com.evil/'>x</a>";
        assert_eq!(classify_probe(200, None, page), ProbeOutcome::OtherPortal);
    }

    #[test]
    fn page_redirect_to_campus_portal_is_recognized() {
        let page = br#"<script>window.location.href="http://phc.prontonetworks.com/cgi-bin/authlogin";</script>"#;
        assert_eq!(classify_probe(200, None, page), ProbeOutcome::CampusPortal);
    }

    #[test]
    fn hotel_portal_is_another_portal() {
        assert_eq!(
            classify_probe(302, Some("http://login.hotel.example/"), b""),
            ProbeOutcome::OtherPortal
        );
        assert_eq!(
            classify_probe(200, None, b"<html>Welcome</html>"),
            ProbeOutcome::OtherPortal
        );
    }

    #[test]
    fn sign_in_answers_are_classified() {
        let cases: [(u16, &[u8], SignInOutcome); 8] = [
            (
                200,
                b"<b> You are already logged in </b>",
                SignInOutcome::AlreadySignedIn,
            ),
            (
                200,
                b"Congratulations! You have successfully logged in",
                SignInOutcome::Accepted,
            ),
            (
                200,
                b"Sorry, please check your username and password",
                SignInOutcome::Rejected,
            ),
            (
                200,
                b"Authentication failed: invalid password",
                SignInOutcome::Rejected,
            ),
            (
                200,
                b"Your max session limit has been reached",
                SignInOutcome::SessionLimit,
            ),
            (
                200,
                b"<html>maintenance</html>",
                SignInOutcome::Unrecognized(200),
            ),
            (302, b"", SignInOutcome::Accepted),
            (503, b"", SignInOutcome::Unrecognized(503)),
        ];
        for (status, body, expected) in cases {
            assert_eq!(
                classify_sign_in(status, body),
                expected,
                "{}",
                String::from_utf8_lossy(body)
            );
        }
    }
}
