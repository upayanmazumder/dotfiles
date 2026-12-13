//! Probe timing around the nightly campus outage.
//!
//! The campus network keeps the Wi-Fi association during the outage, but the
//! portal and the internet stop. Probing slowly during the outage avoids
//! useless traffic. Probing quickly near its end restores the session within
//! seconds of the portal's return.

use std::time::Duration;

use chrono::{NaiveTime, TimeDelta};

/// The probe interval while the portal is back or nearly back.
pub const RECOVERY_INTERVAL: Duration = Duration::from_secs(10);
/// The probe interval during the outage.
pub const OUTAGE_INTERVAL: Duration = Duration::from_secs(60);
/// The probe interval when the session is healthy.
pub const ONLINE_INTERVAL: Duration = Duration::from_secs(60);

const RECOVERY_LEAD: TimeDelta = TimeDelta::minutes(2);
const RECOVERY_TAIL: TimeDelta = TimeDelta::minutes(20);
const DOWN_BASE: Duration = Duration::from_secs(15);
const DOWN_MAX: Duration = Duration::from_secs(120);
const DAY_SECONDS: i64 = 86_400;

/// A daily local-time window, which can cross midnight.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OutageWindow {
    start: NaiveTime,
    end: NaiveTime,
}

impl OutageWindow {
    /// Returns `None` when `start` equals `end`, because that window is ambiguous.
    pub fn new(start: NaiveTime, end: NaiveTime) -> Option<Self> {
        (start != end).then_some(Self { start, end })
    }

    pub fn contains(&self, t: NaiveTime) -> bool {
        between(t, self.start, self.end)
    }

    /// True from two minutes before the end of the outage to twenty minutes after it.
    pub fn in_recovery(&self, t: NaiveTime) -> bool {
        between(t, self.end - RECOVERY_LEAD, self.end + RECOVERY_TAIL)
    }

    /// The delay before the next probe while the portal does not answer.
    ///
    /// `failures` counts consecutive unanswered probes outside the outage.
    pub fn portal_down_delay(&self, t: NaiveTime, failures: u32) -> Duration {
        if self.in_recovery(t) {
            return RECOVERY_INTERVAL;
        }
        if self.contains(t) {
            let until_recovery = seconds_until(t, self.end - RECOVERY_LEAD);
            return OUTAGE_INTERVAL.min(Duration::from_secs(until_recovery.max(1)));
        }
        backoff(DOWN_BASE, DOWN_MAX, failures)
    }
}

/// Doubles `base` for each failure after the first, up to `max`.
pub fn backoff(base: Duration, max: Duration, failures: u32) -> Duration {
    let shift = failures.saturating_sub(1).min(16);
    base.saturating_mul(1 << shift).min(max)
}

fn between(t: NaiveTime, start: NaiveTime, end: NaiveTime) -> bool {
    if start <= end {
        start <= t && t < end
    } else {
        t >= start || t < end
    }
}

fn seconds_until(from: NaiveTime, to: NaiveTime) -> u64 {
    let delta = (to - from).num_seconds().rem_euclid(DAY_SECONDS);
    u64::try_from(delta).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(h: u32, m: u32) -> NaiveTime {
        NaiveTime::from_hms_opt(h, m, 0).expect("valid test time")
    }

    fn campus() -> OutageWindow {
        OutageWindow::new(t(1, 30), t(3, 30)).expect("valid window")
    }

    #[test]
    fn outage_bounds() {
        let w = campus();
        assert!(!w.contains(t(1, 29)));
        assert!(w.contains(t(1, 30)));
        assert!(w.contains(t(3, 29)));
        assert!(!w.contains(t(3, 30)));
    }

    #[test]
    fn window_across_midnight() {
        let w = OutageWindow::new(t(23, 0), t(1, 0)).expect("valid window");
        assert!(w.contains(t(23, 30)));
        assert!(w.contains(t(0, 30)));
        assert!(!w.contains(t(12, 0)));
    }

    #[test]
    fn empty_window_is_rejected() {
        assert!(OutageWindow::new(t(2, 0), t(2, 0)).is_none());
    }

    #[test]
    fn probes_slowly_during_outage() {
        assert_eq!(campus().portal_down_delay(t(2, 0), 9), OUTAGE_INTERVAL);
    }

    #[test]
    fn last_outage_probe_does_not_pass_recovery_start() {
        // 03:27:30 is 30 seconds before the fast phase starts at 03:28.
        let at = NaiveTime::from_hms_opt(3, 27, 30).expect("valid time");
        assert_eq!(campus().portal_down_delay(at, 0), Duration::from_secs(30));
    }

    #[test]
    fn probes_quickly_around_portal_return() {
        let w = campus();
        for at in [t(3, 28), t(3, 30), t(3, 49)] {
            assert_eq!(w.portal_down_delay(at, 7), RECOVERY_INTERVAL, "{at}");
        }
        assert_ne!(w.portal_down_delay(t(3, 50), 7), RECOVERY_INTERVAL);
    }

    #[test]
    fn daytime_failures_back_off_to_a_limit() {
        let w = campus();
        assert_eq!(w.portal_down_delay(t(12, 0), 0), Duration::from_secs(15));
        assert_eq!(w.portal_down_delay(t(12, 0), 1), Duration::from_secs(15));
        assert_eq!(w.portal_down_delay(t(12, 0), 2), Duration::from_secs(30));
        assert_eq!(w.portal_down_delay(t(12, 0), 4), Duration::from_secs(120));
        assert_eq!(
            w.portal_down_delay(t(12, 0), u32::MAX),
            Duration::from_secs(120)
        );
    }
}
