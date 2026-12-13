//! The supervision loop: observe Wi-Fi, probe, sign in, publish the state.

use std::net::Ipv4Addr;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use chrono::{Local, Utc};
use tokio::signal::unix::{SignalKind, signal};
use tokio::sync::Notify;
use tracing::{info, warn};

use crate::config::Config;
use crate::credentials::Keyring;
use crate::http::{Endpoints, HttpPortal};
use crate::nm::{Link, Network, NmCli, spawn_monitor};
use crate::policy::{Gate, Hold, SignInGate, SwitchGuard};
use crate::portal::{ProbeOutcome, SignInOutcome};
use crate::schedule::{ONLINE_INTERVAL, OutageWindow};
use crate::status::{self, State, Status};

/// Waiting time after a network event, so that DHCP and routes can settle.
const EVENT_SETTLE: Duration = Duration::from_millis(1500);
const CONFIRM_ATTEMPTS: u32 = 4;
const CONFIRM_SPACING: Duration = Duration::from_secs(1);
const NEEDS_CREDENTIALS_RECHECK: Duration = Duration::from_secs(300);
const REJECTED_RECHECK: Duration = Duration::from_secs(600);
const ERROR_RETRY: Duration = Duration::from_secs(15);
const PAUSED_RECHECK: Duration = Duration::from_secs(3600);
const CONNECTING_RECHECK: Duration = Duration::from_secs(5);
const IDLE_RECHECK: Duration = Duration::from_secs(60);

pub async fn run(config_path: PathBuf) -> Result<()> {
    let config = Config::load(&config_path)?;
    let status_path = status::default_path()?;
    let mut engine = Engine::new(config, status_path.clone())?;

    let events = Arc::new(Notify::new());
    spawn_monitor(Arc::clone(&events));
    let mut hangup = signal(SignalKind::hangup()).context("could not watch SIGHUP")?;
    let mut terminate = signal(SignalKind::terminate()).context("could not watch SIGTERM")?;
    let mut interrupt = signal(SignalKind::interrupt()).context("could not watch SIGINT")?;
    info!("started");

    loop {
        let delay = engine.tick().await;
        tokio::select! {
            () = tokio::time::sleep(delay) => {}
            () = events.notified() => tokio::time::sleep(EVENT_SETTLE).await,
            _ = hangup.recv() => {
                match Config::load(&config_path) {
                    Ok(config) => engine.reload(config),
                    Err(error) => warn!("kept the previous settings: {error:#}"),
                }
            }
            _ = terminate.recv() => break,
            _ = interrupt.recv() => break,
        }
    }
    if let Err(error) = std::fs::remove_file(&status_path) {
        warn!(%error, "could not remove the status file");
    }
    info!("stopped");
    Ok(())
}

struct Engine {
    config: Config,
    outage: OutageWindow,
    nm: NmCli,
    keyring: Keyring,
    portal: Option<(String, HttpPortal)>,
    guard: SwitchGuard,
    gate: SignInGate,
    down_failures: u32,
    status: Status,
    status_path: PathBuf,
}

impl Engine {
    fn new(config: Config, status_path: PathBuf) -> Result<Self> {
        let status = Status {
            state: State::Starting,
            detail: "Checking the Wi-Fi connection.".into(),
            ssid: None,
            since: Utc::now(),
            last_sign_in: None,
            pid: std::process::id(),
        };
        Ok(Self {
            outage: config.outage()?,
            nm: NmCli::new(config.interface.clone()),
            config,
            keyring: Keyring,
            portal: None,
            guard: SwitchGuard::default(),
            gate: SignInGate::default(),
            down_failures: 0,
            status,
            status_path,
        })
    }

    fn reload(&mut self, config: Config) {
        match config.outage() {
            Ok(outage) => self.outage = outage,
            Err(error) => warn!("kept the previous outage window: {error:#}"),
        }
        if config.interface != self.config.interface {
            self.nm = NmCli::new(config.interface.clone());
            self.portal = None;
        }
        self.config = config;
        self.gate.reset();
        self.down_failures = 0;
        info!(enabled = self.config.enabled, "reloaded the settings");
    }

    /// Does one round of work and returns the delay before the next round.
    async fn tick(&mut self) -> Duration {
        if !self.config.enabled {
            self.publish(State::Paused, "Automatic sign-in is off.", None);
            return PAUSED_RECHECK;
        }
        let observation = match self.nm.observe().await {
            Ok(observation) => observation,
            Err(error) => {
                self.publish(
                    State::Error,
                    &format!("NetworkManager did not answer: {error}"),
                    None,
                );
                return ERROR_RETRY;
            }
        };
        let now = Instant::now();
        self.guard.observe(&observation.link, now);

        match (&observation.link, observation.device.as_deref()) {
            (Link::WifiOff, _) => self.idle(State::WifiOff, "Wi-Fi is off.", None),
            (Link::NoDevice, _) | (_, None) => {
                self.idle(State::NoDevice, "No managed Wi-Fi device was found.", None)
            }
            (Link::Activating { network }, Some(_)) => {
                let ssid = Some(network.ssid.clone());
                self.publish(
                    State::Connecting,
                    &format!("Connecting to {}.", network.ssid),
                    ssid,
                );
                CONNECTING_RECHECK
            }
            (Link::Connected { network, .. }, Some(_)) if !network.campus => {
                let detail = format!(
                    "Connected to {}. Campus sign-in waits until you return.",
                    network.ssid
                );
                self.idle(State::OtherNetwork, &detail, Some(network.ssid.clone()))
            }
            (Link::Connected { network, gateway }, Some(device)) => {
                let (network, gateway, device) = (network.clone(), *gateway, device.to_owned());
                self.campus(&device, &network, gateway).await
            }
            (link @ Link::Disconnected { .. }, Some(device)) => {
                let (link, device) = (link.clone(), device.to_owned());
                self.disconnected(&device, &link, now).await
            }
        }
    }

    fn idle(&mut self, state: State, detail: &str, ssid: Option<String>) -> Duration {
        self.down_failures = 0;
        self.publish(state, detail, ssid);
        IDLE_RECHECK
    }

    async fn disconnected(&mut self, device: &str, link: &Link, now: Instant) -> Duration {
        match self.guard.check(link, now) {
            Ok(()) => {}
            Err(Hold::NotApplicable) => {
                return self.idle(
                    State::Disconnected,
                    "Wi-Fi was disconnected manually. Nothing is changed.",
                    None,
                );
            }
            Err(Hold::RecentOtherNetwork(left)) => {
                self.publish(
                    State::Disconnected,
                    "You recently used another network. Campus reconnection waits.",
                    None,
                );
                return left;
            }
            Err(Hold::Grace(left) | Hold::Spacing(left)) => {
                self.publish(
                    State::Disconnected,
                    "Waiting for NetworkManager to reconnect.",
                    None,
                );
                return left;
            }
        }

        self.guard.record_activation(now);
        self.publish(
            State::Reconnecting,
            "Reconnecting to the campus network.",
            None,
        );
        match self.nm.bring_up_campus(device).await {
            Ok(Some(ssid)) => {
                info!(%ssid, "activated a campus network");
                CONNECTING_RECHECK
            }
            Ok(None) => {
                self.publish(
                    State::Disconnected,
                    "No open campus network is in range.",
                    None,
                );
                IDLE_RECHECK
            }
            Err(error) => {
                warn!(%error, "could not activate a campus network");
                self.publish(
                    State::Disconnected,
                    &format!("Could not reconnect: {error}"),
                    None,
                );
                IDLE_RECHECK
            }
        }
    }

    async fn campus(
        &mut self,
        device: &str,
        network: &Network,
        gateway: Option<Ipv4Addr>,
    ) -> Duration {
        let ssid = Some(network.ssid.clone());
        let portal = match self.portal_for(device) {
            Ok(portal) => portal,
            Err(error) => {
                self.publish(
                    State::Error,
                    &format!("Could not create the HTTP client: {error}"),
                    ssid,
                );
                return ERROR_RETRY;
            }
        };

        match portal.probe().await {
            ProbeOutcome::Online => {
                self.online(ssid);
                ONLINE_INTERVAL
            }
            ProbeOutcome::CampusPortal => self.sign_in(&portal, ssid).await,
            // During the outage the network can answer with its own error page.
            ProbeOutcome::OtherPortal if self.outage.contains(Local::now().time()) => {
                self.portal_down(ssid, "an unknown page answered")
            }
            ProbeOutcome::OtherPortal => {
                let detail = "This network shows a portal that is not the campus portal. No credentials were sent.";
                self.idle(State::OtherPortal, detail, ssid)
            }
            ProbeOutcome::Unreachable(reason) => {
                let now = Local::now().time();
                let outage = self.outage.contains(now) && !self.outage.in_recovery(now);
                if !outage
                    && let Some(gateway) = gateway
                    && portal.gateway_fronts_portal(gateway).await
                {
                    return self.sign_in(&portal, ssid).await;
                }
                self.portal_down(ssid, &reason)
            }
        }
    }

    fn portal_down(&mut self, ssid: Option<String>, reason: &str) -> Duration {
        let now = Local::now().time();
        self.down_failures = self.down_failures.saturating_add(1);
        if self.outage.contains(now) {
            let detail =
                "The campus portal is in its nightly outage. Sign-in resumes when it returns.";
            self.publish(State::ScheduledOutage, detail, ssid);
        } else {
            self.publish(
                State::PortalUnreachable,
                &format!("The campus portal does not answer ({reason})."),
                ssid,
            );
        }
        self.outage.portal_down_delay(now, self.down_failures)
    }

    async fn sign_in(&mut self, portal: &HttpPortal, ssid: Option<String>) -> Duration {
        self.down_failures = 0;
        let credentials = match self.keyring.load().await {
            Ok(Some(credentials)) => credentials,
            Ok(None) => {
                self.publish(
                    State::NeedsCredentials,
                    "Enter the campus username and password in Settings.",
                    ssid,
                );
                return NEEDS_CREDENTIALS_RECHECK;
            }
            Err(error) => {
                self.publish(
                    State::Error,
                    &format!("Could not read the credentials: {error}"),
                    ssid,
                );
                return IDLE_RECHECK;
            }
        };
        let fingerprint = credentials.fingerprint();
        match self.gate.check(fingerprint, Instant::now()) {
            Gate::Allowed => {}
            Gate::Rejected => {
                self.publish(
                    State::CredentialsRejected,
                    "The portal refused the saved credentials. Update them in Settings.",
                    ssid,
                );
                return REJECTED_RECHECK;
            }
            Gate::Wait(left) => {
                self.publish(
                    State::SigningIn,
                    "Waiting before the next sign-in attempt.",
                    ssid,
                );
                return left;
            }
        }

        self.publish(
            State::SigningIn,
            "Signing in to the campus portal.",
            ssid.clone(),
        );
        let outcome = portal.sign_in(&credentials).await;
        drop(credentials);
        // The portal's text is not proof either way. A working probe overrides it.
        let outcome = match outcome {
            Ok(SignInOutcome::Rejected | SignInOutcome::SessionLimit)
                if self.confirm(portal).await =>
            {
                Ok(SignInOutcome::Accepted)
            }
            other => other,
        };
        match outcome {
            Ok(SignInOutcome::Rejected) => {
                warn!("the portal refused the credentials");
                self.gate.on_rejected(fingerprint);
                self.publish(
                    State::CredentialsRejected,
                    "The portal refused the saved credentials. Update them in Settings.",
                    ssid,
                );
                REJECTED_RECHECK
            }
            Ok(SignInOutcome::SessionLimit) => {
                warn!("the account has the maximum number of sessions");
                self.gate.on_session_limit(Instant::now());
                let detail =
                    "The account has the maximum number of sessions. Sign out another device.";
                self.publish(State::SigningIn, detail, ssid);
                crate::policy::SESSION_LIMIT_WAIT
            }
            Ok(outcome) => {
                if self.confirm(portal).await {
                    info!(?outcome, "signed in");
                    self.status.last_sign_in = Some(Utc::now());
                    self.online(ssid);
                    return ONLINE_INTERVAL;
                }
                let wait = self.gate.on_failure(Instant::now());
                warn!(
                    ?outcome,
                    ?wait,
                    "the sign-in did not restore internet access"
                );
                self.publish(
                    State::SigningIn,
                    "The portal answered, but internet access did not return yet.",
                    ssid,
                );
                wait
            }
            Err(error) => {
                let wait = self.gate.on_failure(Instant::now());
                warn!(%error, ?wait, "sign-in failed");
                self.publish(
                    State::PortalUnreachable,
                    &format!("Sign-in failed: {error}"),
                    ssid,
                );
                wait
            }
        }
    }

    /// Probes until the internet answers, because the portal's own answer is not proof.
    async fn confirm(&self, portal: &HttpPortal) -> bool {
        for attempt in 0..CONFIRM_ATTEMPTS {
            tokio::time::sleep(CONFIRM_SPACING * attempt).await;
            if portal.probe().await == ProbeOutcome::Online {
                return true;
            }
        }
        false
    }

    fn online(&mut self, ssid: Option<String>) {
        self.gate.on_online();
        self.down_failures = 0;
        let name = ssid.as_deref().unwrap_or("the campus network");
        self.publish(State::Online, &format!("Signed in on {name}."), ssid);
    }

    fn portal_for(&mut self, device: &str) -> reqwest::Result<HttpPortal> {
        if let Some((bound, portal)) = &self.portal
            && bound == device
        {
            return Ok(portal.clone());
        }
        let portal = HttpPortal::new(Some(device), Endpoints::production())?;
        self.portal = Some((device.to_owned(), portal.clone()));
        Ok(portal)
    }

    fn publish(&mut self, state: State, detail: &str, ssid: Option<String>) {
        if self.status.state == state && self.status.detail == detail && self.status.ssid == ssid {
            return;
        }
        if self.status.state != state {
            info!(?state, detail, "state changed");
            self.status.since = Utc::now();
        }
        self.status.state = state;
        self.status.detail = detail.to_owned();
        self.status.ssid = ssid;
        if let Err(error) = status::write(&self.status_path, &self.status) {
            warn!("could not write the status file: {error:#}");
        }
    }
}
