//! The local, non-secret settings in `~/.config/campus-portal/config.json`.

use std::fs;
use std::io::{self, Write};
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use chrono::NaiveTime;
use serde::{Deserialize, Serialize};

use crate::schedule::OutageWindow;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    /// False pauses automatic sign-in and campus reconnection.
    pub enabled: bool,
    /// The Wi-Fi device to use. The first managed Wi-Fi device is used when this is empty.
    pub interface: Option<String>,
    /// Local start of the nightly campus outage, as `HH:MM`.
    pub outage_start: String,
    /// Local end of the nightly campus outage, as `HH:MM`.
    pub outage_end: String,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            enabled: true,
            interface: None,
            outage_start: "01:30".into(),
            outage_end: "03:30".into(),
        }
    }
}

impl Config {
    pub fn default_path() -> Result<PathBuf> {
        let base = match std::env::var_os("XDG_CONFIG_HOME").filter(|v| !v.is_empty()) {
            Some(dir) => PathBuf::from(dir),
            None => {
                PathBuf::from(std::env::var_os("HOME").context("HOME is not set")?).join(".config")
            }
        };
        Ok(base.join("campus-portal").join("config.json"))
    }

    /// Loads the file, or the defaults when it does not exist.
    pub fn load(path: &Path) -> Result<Self> {
        let config: Self = match fs::read_to_string(path) {
            Ok(text) => serde_json::from_str(&text)
                .with_context(|| format!("{} is not valid", path.display()))?,
            Err(error) if error.kind() == io::ErrorKind::NotFound => Self::default(),
            Err(error) => {
                return Err(error).with_context(|| format!("could not read {}", path.display()));
            }
        };
        config
            .outage()
            .with_context(|| format!("{} has an invalid outage window", path.display()))?;
        Ok(config)
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        let mut text = serde_json::to_string_pretty(self)?;
        text.push('\n');
        write_private(path, text.as_bytes())
    }

    pub fn outage(&self) -> Result<OutageWindow> {
        let start = parse_time(&self.outage_start)?;
        let end = parse_time(&self.outage_end)?;
        match OutageWindow::new(start, end) {
            Some(window) => Ok(window),
            None => bail!("the outage start and end are equal"),
        }
    }
}

fn parse_time(value: &str) -> Result<NaiveTime> {
    NaiveTime::parse_from_str(value, "%H:%M")
        .with_context(|| format!("{value:?} is not a HH:MM time"))
}

/// Replaces `path` atomically with a file that only the owner can read.
pub fn write_private(path: &Path, bytes: &[u8]) -> Result<()> {
    let dir = path.parent().context("the path has no parent directory")?;
    fs::create_dir_all(dir).with_context(|| format!("could not create {}", dir.display()))?;
    fs::set_permissions(dir, fs::Permissions::from_mode(0o700))?;
    let tmp = dir.join(format!(".{}.tmp", std::process::id()));
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(&tmp)
        .with_context(|| format!("could not write {}", tmp.display()))?;
    file.write_all(bytes)?;
    file.sync_all()?;
    fs::rename(&tmp, path).with_context(|| format!("could not replace {}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("campus-portal-test-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn missing_file_gives_defaults() -> Result<()> {
        let dir = temp_dir("missing");
        assert_eq!(Config::load(&dir.join("config.json"))?, Config::default());
        Ok(())
    }

    #[test]
    fn saved_config_round_trips_privately() -> Result<()> {
        let dir = temp_dir("roundtrip");
        let path = dir.join("config.json");
        let config = Config {
            enabled: false,
            interface: Some("wlan0".into()),
            ..Config::default()
        };
        config.save(&path)?;
        assert_eq!(Config::load(&path)?, config);
        assert_eq!(fs::metadata(&path)?.permissions().mode() & 0o777, 0o600);
        fs::remove_dir_all(dir)?;
        Ok(())
    }

    #[test]
    fn partial_file_uses_defaults_for_missing_keys() -> Result<()> {
        let dir = temp_dir("partial");
        let path = dir.join("config.json");
        write_private(&path, br#"{"enabled": false}"#)?;
        let config = Config::load(&path)?;
        assert!(!config.enabled);
        assert_eq!(config.outage_end, "03:30");
        fs::remove_dir_all(dir)?;
        Ok(())
    }

    #[test]
    fn invalid_values_are_rejected() -> Result<()> {
        let dir = temp_dir("invalid");
        let path = dir.join("config.json");
        for text in [
            r#"{"outage_start": "25:00"}"#,
            r#"{"outage_start": "03:30"}"#,
            r#"{"unknown": 1}"#,
            "{",
        ] {
            write_private(&path, text.as_bytes())?;
            assert!(Config::load(&path).is_err(), "{text}");
        }
        fs::remove_dir_all(dir)?;
        Ok(())
    }
}
