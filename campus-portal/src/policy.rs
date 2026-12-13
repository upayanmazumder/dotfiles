//! Decisions that protect the user's own network choices and the campus account.

use std::time::{Duration, Instant};

use crate::nm::Link;
use crate::schedule::backoff;

/// How long a non-campus Wi-Fi connection blocks a switch back to campus.
pub const FOREIGN_HOLD: Duration = Duration::from_secs(60);
/// How long NetworkManager gets to reconnect by itself before this program acts.
pub const DISCONNECT_GRACE: Duration = Duration::from_secs(30);
/// The minimum time between two campus activations made by this program.
pub const ACTIVATION_SPACING: Duration = Duration::from_secs(60);

/// Why this program does not bring a campus network up now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hold {
    /// The Wi-Fi device is not disconnected, or the user disabled autoconnect on it.
    NotApplicable,
    /// A non-campus Wi-Fi network was in use less than [`FOREIGN_HOLD`] ago.
    RecentOtherNetwork(Duration),
    /// NetworkManager can still reconnect by itself.
    Grace(Duration),
    /// This program tried an activation recently.
    Spacing(Duration),
}

/// Tracks the Wi-Fi history that decides whether a campus network may be activated.
///
/// The rule protects manual switches: this program never leaves a network that
/// the user chose. It activates a campus network only after the Wi-Fi device
/// has been disconnected for [`DISCONNECT_GRACE`] and no other Wi-Fi network
/// was active or activating during the last [`FOREIGN_HOLD`].
#[derive(Debug, Default)]
pub struct SwitchGuard {
    last_foreign: Option<Instant>,
    disconnected_since: Option<Instant>,
    last_activation: Option<Instant>,
}

impl SwitchGuard {
    pub fn observe(&mut self, link: &Link, now: Instant) {
        match link {
            Link::Connected { network, .. } | Link::Activating { network } => {
                if !network.campus {
                    self.last_foreign = Some(now);
                }
                self.disconnected_since = None;
            }
            Link::Disconnected { .. } => {
                self.disconnected_since.get_or_insert(now);
            }
            Link::WifiOff | Link::NoDevice => self.disconnected_since = None,
        }
    }

    /// Returns `Ok(())` when a campus activation is allowed now.
    pub fn check(&self, link: &Link, now: Instant) -> Result<(), Hold> {
        let (Link::Disconnected { autoconnect: true }, Some(since)) =
            (link, self.disconnected_since)
        else {
            return Err(Hold::NotApplicable);
        };
        if let Some(left) = remaining(self.last_foreign, FOREIGN_HOLD, now) {
            return Err(Hold::RecentOtherNetwork(left));
        }
        if let Some(left) = remaining(Some(since), DISCONNECT_GRACE, now) {
            return Err(Hold::Grace(left));
        }
        if let Some(left) = remaining(self.last_activation, ACTIVATION_SPACING, now) {
            return Err(Hold::Spacing(left));
        }
        Ok(())
    }

    pub fn record_activation(&mut self, now: Instant) {
        self.last_activation = Some(now);
    }
}

fn remaining(since: Option<Instant>, hold: Duration, now: Instant) -> Option<Duration> {
    let elapsed = now.saturating_duration_since(since?);
    hold.checked_sub(elapsed).filter(|left| !left.is_zero())
}

/// What the sign-in gate allows now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gate {
    Allowed,
    Wait(Duration),
}

const FAILURE_BASE: Duration = Duration::from_secs(5);
const FAILURE_MAX: Duration = Duration::from_secs(300);
/// A refusal waits longer than other failures. While it restarts after the
/// nightly outage, the portal can show its login page for valid credentials,
/// so a refusal is never permanent.
const REFUSAL_BASE: Duration = Duration::from_secs(60);
const REFUSAL_MAX: Duration = Duration::from_secs(1800);
/// The wait after the portal reports that the account has the maximum number of sessions.
pub const SESSION_LIMIT_WAIT: Duration = Duration::from_secs(120);

/// Limits sign-in attempts so that the portal never locks the account.
#[derive(Debug, Default)]
pub struct SignInGate {
    failures: u32,
    refusals: u32,
    not_before: Option<Instant>,
    refused: Option<u64>,
}

impl SignInGate {
    /// `fingerprint` identifies the credentials without keeping a copy of them.
    /// Credentials other than the refused ones skip the refusal wait.
    pub fn check(&self, fingerprint: u64, now: Instant) -> Gate {
        if self.refused.is_some_and(|refused| refused != fingerprint) {
            return Gate::Allowed;
        }
        match self.not_before {
            Some(at) if at > now => Gate::Wait(at - now),
            _ => Gate::Allowed,
        }
    }

    pub fn on_online(&mut self) {
        *self = Self::default();
    }

    pub fn on_failure(&mut self, now: Instant) -> Duration {
        self.failures = self.failures.saturating_add(1);
        let wait = backoff(FAILURE_BASE, FAILURE_MAX, self.failures);
        self.not_before = Some(now + wait);
        wait
    }

    pub fn on_session_limit(&mut self, now: Instant) {
        self.not_before = Some(now + SESSION_LIMIT_WAIT);
    }

    /// True when the portal refused these credentials since the last success.
    pub fn refused(&self, fingerprint: u64) -> bool {
        self.refused == Some(fingerprint)
    }

    /// Returns the wait before the same credentials are tried again.
    pub fn on_rejected(&mut self, fingerprint: u64, now: Instant) -> Duration {
        if self.refused != Some(fingerprint) {
            self.refusals = 0;
        }
        self.refusals = self.refusals.saturating_add(1);
        self.refused = Some(fingerprint);
        let wait = backoff(REFUSAL_BASE, REFUSAL_MAX, self.refusals);
        self.not_before = Some(now + wait);
        wait
    }

    /// Clears every block. A reload from the settings page calls this.
    pub fn reset(&mut self) {
        *self = Self::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nm::Network;

    fn network(campus: bool) -> Network {
        Network {
            ssid: if campus { "T-VIT" } else { "Hotspot" }.into(),
            uuid: "u".into(),
            campus,
        }
    }

    const DISCONNECTED: Link = Link::Disconnected { autoconnect: true };

    #[test]
    fn waits_for_networkmanager_first() {
        let start = Instant::now();
        let mut guard = SwitchGuard::default();
        guard.observe(&DISCONNECTED, start);
        assert_eq!(
            guard.check(&DISCONNECTED, start + Duration::from_secs(10)),
            Err(Hold::Grace(Duration::from_secs(20)))
        );
        assert_eq!(guard.check(&DISCONNECTED, start + DISCONNECT_GRACE), Ok(()));
    }

    #[test]
    fn manual_switch_to_other_network_blocks_reconnect_for_a_minute() {
        let start = Instant::now();
        let mut guard = SwitchGuard::default();
        guard.observe(
            &Link::Connected {
                network: network(false),
                gateway: None,
            },
            start,
        );
        let dropped = start + Duration::from_secs(5);
        guard.observe(&DISCONNECTED, dropped);

        let check = guard.check(&DISCONNECTED, dropped + DISCONNECT_GRACE);
        assert_eq!(
            check,
            Err(Hold::RecentOtherNetwork(Duration::from_secs(25)))
        );
        assert_eq!(guard.check(&DISCONNECTED, start + FOREIGN_HOLD), Ok(()));
    }

    #[test]
    fn activating_other_network_counts_as_a_manual_choice() {
        let start = Instant::now();
        let mut guard = SwitchGuard::default();
        guard.observe(&DISCONNECTED, start);
        guard.observe(
            &Link::Activating {
                network: network(false),
            },
            start + Duration::from_secs(40),
        );
        guard.observe(&DISCONNECTED, start + Duration::from_secs(45));
        assert!(matches!(
            guard.check(&DISCONNECTED, start + Duration::from_secs(80)),
            Err(Hold::RecentOtherNetwork(_))
        ));
    }

    #[test]
    fn campus_connections_do_not_start_the_hold() {
        let start = Instant::now();
        let mut guard = SwitchGuard::default();
        guard.observe(
            &Link::Connected {
                network: network(true),
                gateway: None,
            },
            start,
        );
        guard.observe(&DISCONNECTED, start);
        assert_eq!(guard.check(&DISCONNECTED, start + DISCONNECT_GRACE), Ok(()));
    }

    #[test]
    fn never_acts_on_connected_off_or_manually_disconnected_wifi() {
        let start = Instant::now();
        let late = start + Duration::from_secs(3600);
        let mut guard = SwitchGuard::default();
        for link in [
            Link::Connected {
                network: network(false),
                gateway: None,
            },
            Link::Activating {
                network: network(true),
            },
            Link::WifiOff,
            Link::NoDevice,
            Link::Disconnected { autoconnect: false },
        ] {
            guard.observe(&link, start);
            assert_eq!(
                guard.check(&link, late),
                Err(Hold::NotApplicable),
                "{link:?}"
            );
        }
    }

    #[test]
    fn activations_are_spaced() {
        let start = Instant::now();
        let mut guard = SwitchGuard::default();
        guard.observe(&DISCONNECTED, start);
        let first = start + DISCONNECT_GRACE;
        guard.record_activation(first);
        assert!(matches!(
            guard.check(&DISCONNECTED, first + Duration::from_secs(1)),
            Err(Hold::Spacing(_))
        ));
        assert_eq!(
            guard.check(&DISCONNECTED, first + ACTIVATION_SPACING),
            Ok(())
        );
    }

    #[test]
    fn failures_back_off_and_success_clears_them() {
        let now = Instant::now();
        let mut gate = SignInGate::default();
        assert_eq!(gate.on_failure(now), Duration::from_secs(5));
        assert_eq!(gate.on_failure(now), Duration::from_secs(10));
        assert_eq!(gate.check(1, now), Gate::Wait(Duration::from_secs(10)));
        for _ in 0..10 {
            gate.on_failure(now);
        }
        assert_eq!(gate.check(1, now), Gate::Wait(FAILURE_MAX));
        gate.on_online();
        assert_eq!(gate.check(1, now), Gate::Allowed);
    }

    #[test]
    fn refusals_back_off_but_never_block_permanently() {
        let now = Instant::now();
        let mut gate = SignInGate::default();
        assert_eq!(gate.on_rejected(7, now), REFUSAL_BASE);
        assert_eq!(gate.check(7, now), Gate::Wait(REFUSAL_BASE));
        assert_eq!(gate.check(7, now + REFUSAL_BASE), Gate::Allowed);
        assert_eq!(gate.on_rejected(7, now), REFUSAL_BASE * 2);
        for _ in 0..20 {
            gate.on_rejected(7, now);
        }
        assert_eq!(gate.check(7, now), Gate::Wait(REFUSAL_MAX));
        assert_eq!(gate.check(7, now + REFUSAL_MAX), Gate::Allowed);
    }

    #[test]
    fn new_credentials_skip_the_refusal_wait() {
        let now = Instant::now();
        let mut gate = SignInGate::default();
        gate.on_rejected(7, now);
        assert_eq!(gate.check(8, now), Gate::Allowed);
        assert_eq!(
            gate.on_rejected(8, now),
            REFUSAL_BASE,
            "a new refusal count starts"
        );
        gate.reset();
        assert_eq!(gate.check(8, now), Gate::Allowed);
    }

    #[test]
    fn going_online_clears_refusals() {
        let now = Instant::now();
        let mut gate = SignInGate::default();
        gate.on_rejected(7, now);
        gate.on_online();
        assert_eq!(gate.check(7, now), Gate::Allowed);
    }

    #[test]
    fn session_limit_waits() {
        let now = Instant::now();
        let mut gate = SignInGate::default();
        gate.on_session_limit(now);
        assert_eq!(gate.check(1, now), Gate::Wait(SESSION_LIMIT_WAIT));
        assert_eq!(gate.check(1, now + SESSION_LIMIT_WAIT), Gate::Allowed);
    }
}
