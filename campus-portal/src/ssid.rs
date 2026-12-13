//! Recognizes the names of the open campus Wi-Fi networks.

/// Returns true when `ssid` names a campus network.
///
/// A campus name has one token that is `VIT`, or `VIT` with a band suffix
/// such as `5G` or `2.4G`. Tokens are separated by `-`, `_` or spaces, so
/// `T-VIT`, `LHA-VIT` and `D-ANX-VIT` match. `VITAL` and `MyVIT` do not.
///
/// A name match alone never allows a sign-in. The caller also requires an
/// open network and a portal intercept that points at the campus portal.
pub fn is_campus_ssid(ssid: &str) -> bool {
    ssid.split(['-', '_', ' ']).any(is_campus_token)
}

fn is_campus_token(token: &str) -> bool {
    let Some(prefix) = token.get(..3) else {
        return false;
    };
    if !prefix.eq_ignore_ascii_case("VIT") {
        return false;
    }
    let rest = &token[3..];
    rest.is_empty() || is_band_suffix(rest)
}

/// Accepts `5G`, `2.4G` and `6G`: digits with at most one dot, then `G`.
fn is_band_suffix(rest: &str) -> bool {
    let Some(number) = rest.strip_suffix(['G', 'g']) else {
        return false;
    };
    let mut dots = 0;
    let mut digits = 0;
    for c in number.chars() {
        match c {
            '0'..='9' => digits += 1,
            '.' => dots += 1,
            _ => return false,
        }
    }
    digits > 0 && dots <= 1 && !number.starts_with('.') && !number.ends_with('.')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_campus_names() {
        for ssid in [
            "VIT",
            "VIT5G",
            "VIT2.4G",
            "vit5g",
            "T-VIT",
            "S-VIT",
            "LHA-VIT",
            "D-ANX-VIT",
            "VIT-5G",
            "VIT_Guest",
        ] {
            assert!(is_campus_ssid(ssid), "{ssid} must be a campus name");
        }
    }

    #[test]
    fn rejects_other_names() {
        for ssid in [
            "",
            "VITAL",
            "MyVIT",
            "Redmi VITx",
            "VIT5",
            "VIT.5G",
            "VIT5.G",
            "VIT2..4G",
            "Airtel_part_7570",
            "Nitesh's S23 Ultra",
            "V",
            "VI",
        ] {
            assert!(!is_campus_ssid(ssid), "{ssid} must not be a campus name");
        }
    }

    #[test]
    fn non_ascii_names_do_not_panic() {
        assert!(!is_campus_ssid("Anjali’s iPhone"));
        assert!(!is_campus_ssid("ü"));
        assert!(!is_campus_ssid("Vé"));
    }
}
