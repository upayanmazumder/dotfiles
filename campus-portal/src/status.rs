//! The daemon's state, published in `$XDG_RUNTIME_DIR/campus-portal/status.json`.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::config::write_private;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    Starting,
    Online,
    SigningIn,
    PortalUnreachable,
    ScheduledOutage,
    OtherPortal,
    OtherNetwork,
    Connecting,
    Disconnected,
    Reconnecting,
    WifiOff,
    NoDevice,
    NeedsCredentials,
    CredentialsRejected,
    Paused,
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Status {
    pub state: State,
    pub detail: String,
    pub ssid: Option<String>,
    /// When `state` last changed.
    pub since: DateTime<Utc>,
    pub last_sign_in: Option<DateTime<Utc>>,
    pub pid: u32,
}

pub fn default_path() -> Result<PathBuf> {
    let runtime = std::env::var_os("XDG_RUNTIME_DIR")
        .filter(|v| !v.is_empty())
        .context("XDG_RUNTIME_DIR is not set")?;
    Ok(PathBuf::from(runtime)
        .join("campus-portal")
        .join("status.json"))
}

pub fn write(path: &Path, status: &Status) -> Result<()> {
    write_private(path, &serde_json::to_vec_pretty(status)?)
}

pub fn read(path: &Path) -> Result<Option<Status>> {
    match fs::read(path) {
        Ok(bytes) => {
            Ok(Some(serde_json::from_slice(&bytes).with_context(|| {
                format!("{} is not valid", path.display())
            })?))
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error).with_context(|| format!("could not read {}", path.display())),
    }
}

/// True when the process that wrote `status` still runs this program.
pub fn writer_alive(status: &Status) -> bool {
    fs::read_to_string(format!("/proc/{}/comm", status.pid))
        .is_ok_and(|comm| comm.trim() == "campus-portal")
}
