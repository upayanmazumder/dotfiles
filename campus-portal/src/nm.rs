//! Reads and changes Wi-Fi state through `nmcli`.

use std::collections::HashMap;
use std::net::Ipv4Addr;
use std::process::Stdio;
use std::sync::Arc;
use std::time::Duration;

use thiserror::Error;
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::Command;
use tokio::sync::Notify;
use tracing::{debug, warn};

use crate::ssid::is_campus_ssid;

const QUERY_TIMEOUT: Duration = Duration::from_secs(15);
const ACTIVATION_TIMEOUT: Duration = Duration::from_secs(50);
const MONITOR_RESTART: Duration = Duration::from_secs(5);

#[derive(Debug, Error)]
pub enum NmError {
    #[error("could not run nmcli: {0}")]
    Spawn(#[from] std::io::Error),
    #[error("nmcli {args} did not finish in time")]
    Timeout { args: String },
    #[error("nmcli {args} failed: {stderr}")]
    Failed { args: String, stderr: String },
}

/// A Wi-Fi connection profile in use on the device.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Network {
    pub ssid: String,
    pub uuid: String,
    /// True for an open infrastructure network with a campus name.
    pub campus: bool,
}

/// The state of the Wi-Fi client device.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Link {
    WifiOff,
    NoDevice,
    /// `autoconnect` is false after the user disconnects the device manually.
    Disconnected {
        autoconnect: bool,
    },
    Activating {
        network: Network,
    },
    Connected {
        network: Network,
        gateway: Option<Ipv4Addr>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Observation {
    pub device: Option<String>,
    pub link: Link,
}

/// Talks to NetworkManager. `interface` overrides the automatic device choice.
#[derive(Debug, Clone, Default)]
pub struct NmCli {
    interface: Option<String>,
}

impl NmCli {
    pub fn new(interface: Option<String>) -> Self {
        Self { interface }
    }

    pub async fn observe(&self) -> Result<Observation, NmError> {
        if run(&["radio", "wifi"], QUERY_TIMEOUT).await?.trim() != "enabled" {
            return Ok(Observation {
                device: None,
                link: Link::WifiOff,
            });
        }
        let devices =
            parse_devices(&run(&["-t", "-f", "DEVICE,TYPE,STATE", "device"], QUERY_TIMEOUT).await?);
        let Some(device) = choose_device(&devices, self.interface.as_deref()) else {
            return Ok(Observation {
                device: None,
                link: Link::NoDevice,
            });
        };
        let fields = parse_fields(
            &run(
                &[
                    "-t",
                    "-f",
                    "GENERAL.STATE,GENERAL.CON-UUID,GENERAL.AUTOCONNECT,IP4.GATEWAY",
                    "device",
                    "show",
                    &device,
                ],
                QUERY_TIMEOUT,
            )
            .await?,
        );
        let state = fields.get("GENERAL.STATE").map_or(0, |s| state_code(s));
        let uuid = fields.get("GENERAL.CON-UUID").filter(|u| !u.is_empty());
        let autoconnect = fields.get("GENERAL.AUTOCONNECT").is_none_or(|v| v == "yes");
        let gateway = fields.get("IP4.GATEWAY").and_then(|g| g.parse().ok());

        let link = match (DeviceState::from_code(state), uuid) {
            (DeviceState::Activated, Some(uuid)) => Link::Connected {
                network: self.describe(uuid).await?,
                gateway,
            },
            (DeviceState::Activating, Some(uuid)) => Link::Activating {
                network: self.describe(uuid).await?,
            },
            _ => Link::Disconnected { autoconnect },
        };
        Ok(Observation {
            device: Some(device),
            link,
        })
    }

    async fn describe(&self, uuid: &str) -> Result<Network, NmError> {
        let text = run(
            &[
                "-t",
                "-f",
                "connection.id,802-11-wireless.ssid,802-11-wireless.mode,802-11-wireless-security.key-mgmt",
                "connection",
                "show",
                "uuid",
                uuid,
            ],
            QUERY_TIMEOUT,
        )
        .await?;
        Ok(profile_network(uuid, &parse_fields(&text)))
    }

    /// Activates the strongest visible campus network on `device`.
    ///
    /// A saved profile is preferred. Returns the SSID, or `None` when no open
    /// campus network is in range.
    pub async fn bring_up_campus(&self, device: &str) -> Result<Option<String>, NmError> {
        let list = run(
            &[
                "-t",
                "-f",
                "SSID,SECURITY,SIGNAL",
                "device",
                "wifi",
                "list",
                "ifname",
                device,
                "--rescan",
                "auto",
            ],
            QUERY_TIMEOUT,
        )
        .await?;
        let Some(target) = best_campus_network(parse_wifi_list(&list)) else {
            return Ok(None);
        };

        let profiles = parse_profiles(
            &run(
                &["-t", "-f", "UUID,TYPE", "connection", "show"],
                QUERY_TIMEOUT,
            )
            .await?,
        );
        for uuid in profiles {
            let network = self.describe(&uuid).await?;
            if network.campus && network.ssid == target.ssid {
                run(
                    &[
                        "--wait",
                        "45",
                        "connection",
                        "up",
                        "uuid",
                        &uuid,
                        "ifname",
                        device,
                    ],
                    ACTIVATION_TIMEOUT,
                )
                .await?;
                return Ok(Some(target.ssid));
            }
        }
        run(
            &[
                "--wait",
                "45",
                "device",
                "wifi",
                "connect",
                &target.ssid,
                "ifname",
                device,
            ],
            ACTIVATION_TIMEOUT,
        )
        .await?;
        Ok(Some(target.ssid))
    }
}

/// Wakes `notify` on each NetworkManager event. Restarts `nmcli monitor` when it exits.
pub fn spawn_monitor(notify: Arc<Notify>) {
    tokio::spawn(async move {
        loop {
            match Command::new("nmcli")
                .arg("monitor")
                .env("LC_ALL", "C")
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .kill_on_drop(true)
                .spawn()
            {
                Ok(mut child) => {
                    if let Some(stdout) = child.stdout.take() {
                        let mut lines = BufReader::new(stdout).lines();
                        while let Ok(Some(line)) = lines.next_line().await {
                            debug!(event = %line, "network event");
                            notify.notify_one();
                        }
                    }
                    let _ = child.wait().await;
                    warn!("nmcli monitor stopped. Restarting it.");
                }
                Err(error) => warn!(%error, "could not start nmcli monitor"),
            }
            tokio::time::sleep(MONITOR_RESTART).await;
        }
    });
}

async fn run(args: &[&str], timeout: Duration) -> Result<String, NmError> {
    let command = Command::new("nmcli")
        .args(args)
        .env("LC_ALL", "C")
        .stdin(Stdio::null())
        .kill_on_drop(true)
        .output();
    let joined = || args.join(" ");
    let output = tokio::time::timeout(timeout, command)
        .await
        .map_err(|_| NmError::Timeout { args: joined() })??;
    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    } else {
        Err(NmError::Failed {
            args: joined(),
            stderr: String::from_utf8_lossy(&output.stderr).trim().to_owned(),
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DeviceState {
    Activated,
    Activating,
    Inactive,
}

impl DeviceState {
    /// Maps `NMDeviceState` codes. 40 to 90 are the activation steps. 110 is deactivating.
    fn from_code(code: u32) -> Self {
        match code {
            100 => Self::Activated,
            40..=90 => Self::Activating,
            _ => Self::Inactive,
        }
    }
}

fn state_code(value: &str) -> u32 {
    value
        .split_whitespace()
        .next()
        .and_then(|n| n.parse().ok())
        .unwrap_or(0)
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct DeviceRow {
    name: String,
    kind: String,
    state: String,
}

fn choose_device(devices: &[DeviceRow], preferred: Option<&str>) -> Option<String> {
    devices
        .iter()
        .filter(|d| d.kind == "wifi" && d.state != "unmanaged")
        .find(|d| preferred.is_none_or(|name| d.name == name))
        .map(|d| d.name.clone())
}

fn profile_network(uuid: &str, fields: &HashMap<String, String>) -> Network {
    let ssid = fields
        .get("802-11-wireless.ssid")
        .cloned()
        .unwrap_or_default();
    let infrastructure = fields
        .get("802-11-wireless.mode")
        .is_none_or(|m| m.is_empty() || m == "infrastructure");
    // An open profile has no security setting. `none` means static WEP, which is not open.
    let open = fields
        .get("802-11-wireless-security.key-mgmt")
        .is_none_or(String::is_empty);
    let campus = !ssid.is_empty() && infrastructure && open && is_campus_ssid(&ssid);
    Network {
        ssid,
        uuid: uuid.to_owned(),
        campus,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Visible {
    ssid: String,
    open: bool,
    signal: u8,
}

fn best_campus_network(visible: Vec<Visible>) -> Option<Visible> {
    visible
        .into_iter()
        .filter(|v| v.open && is_campus_ssid(&v.ssid))
        .max_by_key(|v| v.signal)
}

/// Splits one line of `nmcli -t` output. Fields are separated by `:` and
/// literal colons and backslashes are escaped with a backslash.
fn split_terse(line: &str) -> Vec<String> {
    let mut fields = Vec::new();
    let mut current = String::new();
    let mut chars = line.chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' => current.extend(chars.next()),
            ':' => fields.push(std::mem::take(&mut current)),
            _ => current.push(c),
        }
    }
    fields.push(current);
    fields
}

fn parse_devices(text: &str) -> Vec<DeviceRow> {
    text.lines()
        .filter_map(|line| match split_terse(line).as_slice() {
            [name, kind, state] => Some(DeviceRow {
                name: name.clone(),
                kind: kind.clone(),
                state: state.clone(),
            }),
            _ => None,
        })
        .collect()
}

/// Parses `FIELD:value` lines from `nmcli -t -f ... show`.
fn parse_fields(text: &str) -> HashMap<String, String> {
    text.lines()
        .filter_map(|line| {
            let (name, value) = line.split_once(':')?;
            let value = split_terse(value).join(":");
            Some((name.to_owned(), value))
        })
        .collect()
}

fn parse_wifi_list(text: &str) -> Vec<Visible> {
    text.lines()
        .filter_map(|line| match split_terse(line).as_slice() {
            [ssid, security, signal] if !ssid.is_empty() => Some(Visible {
                ssid: ssid.clone(),
                open: security.is_empty() || security == "--",
                signal: signal.parse().unwrap_or(0),
            }),
            _ => None,
        })
        .collect()
}

fn parse_profiles(text: &str) -> Vec<String> {
    text.lines()
        .filter_map(|line| match split_terse(line).as_slice() {
            [uuid, kind] if kind == "802-11-wireless" => Some(uuid.clone()),
            _ => None,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn terse_lines_respect_escapes() {
        assert_eq!(split_terse(r"a\:b:c\\d:"), ["a:b", r"c\d", ""]);
    }

    #[test]
    fn chooses_the_managed_client_device() {
        let devices = parse_devices(
            "wlan0:wifi:connected\ntailscale0:tun:connected (externally)\np2p-dev-wlan0:wifi-p2p:disconnected\nap0:wifi:unmanaged\n",
        );
        assert_eq!(choose_device(&devices, None).as_deref(), Some("wlan0"));
        assert_eq!(choose_device(&devices, Some("ap0")), None);
        assert_eq!(choose_device(&devices, Some("wlp1s0")), None);
    }

    #[test]
    fn device_fields_are_parsed() {
        let fields = parse_fields(
            "GENERAL.STATE:100 (connected)\nGENERAL.CON-UUID:eea7\nGENERAL.AUTOCONNECT:yes\nIP4.GATEWAY:172.17.104.1\n",
        );
        assert_eq!(
            DeviceState::from_code(state_code(&fields["GENERAL.STATE"])),
            DeviceState::Activated
        );
        assert_eq!(fields["IP4.GATEWAY"], "172.17.104.1");
        assert_eq!(
            DeviceState::from_code(state_code("70 (connecting (getting IP configuration))")),
            DeviceState::Activating
        );
        assert_eq!(
            DeviceState::from_code(state_code("30 (disconnected)")),
            DeviceState::Inactive
        );
        assert_eq!(
            DeviceState::from_code(state_code("garbage")),
            DeviceState::Inactive
        );
    }

    #[test]
    fn open_campus_profile_is_campus() {
        let fields = parse_fields(
            "connection.id:T-VIT\n802-11-wireless.ssid:T-VIT\n802-11-wireless.mode:infrastructure\n",
        );
        assert!(profile_network("u", &fields).campus);
    }

    #[test]
    fn secured_or_other_profiles_are_not_campus() {
        let secured = parse_fields(
            "802-11-wireless.ssid:VIT5G\n802-11-wireless.mode:infrastructure\n802-11-wireless-security.key-mgmt:wpa-psk\n",
        );
        assert!(!profile_network("u", &secured).campus);
        let wep =
            parse_fields("802-11-wireless.ssid:VIT\n802-11-wireless-security.key-mgmt:none\n");
        assert!(!profile_network("u", &wep).campus);
        let hotspot = parse_fields("802-11-wireless.ssid:VIT\n802-11-wireless.mode:ap\n");
        assert!(!profile_network("u", &hotspot).campus);
        let phone = parse_fields(
            "802-11-wireless.ssid:Nitesh's S23 Ultra\n802-11-wireless.mode:infrastructure\n",
        );
        assert!(!profile_network("u", &phone).campus);
    }

    #[test]
    fn picks_the_strongest_open_campus_network() {
        let visible = parse_wifi_list(
            " :ignored\nT-VIT::75\nVIT5G:WPA2:99\nLHA-VIT::35\nHome\\:Net::100\n:WPA2:20\n",
        );
        assert!(visible.iter().any(|v| v.ssid == "Home:Net"));
        assert_eq!(
            best_campus_network(visible).map(|v| v.ssid),
            Some("T-VIT".to_owned())
        );
        assert_eq!(best_campus_network(parse_wifi_list("Home::90\n")), None);
    }

    #[test]
    fn lists_only_wifi_profiles() {
        let profiles = parse_profiles("aaa:802-11-wireless\nbbb:tun\nccc:802-11-wireless\n");
        assert_eq!(profiles, ["aaa", "ccc"]);
    }
}
