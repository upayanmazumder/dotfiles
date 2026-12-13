use std::io::Read;
use std::path::PathBuf;
use std::process::{Command, ExitCode};

use anyhow::{Context, Result, bail};
use campus_portal::config::Config;
use campus_portal::credentials::{Keyring, parse_input};
use campus_portal::{daemon, status};
use clap::{Parser, Subcommand};
use serde_json::json;
use tracing_subscriber::EnvFilter;
use zeroize::Zeroizing;

const SERVICE: &str = "campus-portal.service";
const MAX_INPUT: u64 = 4096;

/// Signs in to the open campus Wi-Fi portal and keeps the session alive.
#[derive(Parser)]
#[command(version)]
struct Cli {
    /// Settings file. The default is ~/.config/campus-portal/config.json.
    #[arg(long, global = true)]
    config: Option<PathBuf>,
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Run the daemon. The systemd user service starts it.
    Run,
    /// Show the current state.
    Status {
        /// Print machine-readable JSON.
        #[arg(long)]
        json: bool,
    },
    /// Manage the credentials in the login keyring.
    Credentials {
        #[command(subcommand)]
        action: CredentialAction,
    },
    /// Turn on automatic sign-in.
    Enable,
    /// Turn off automatic sign-in. The current session stays active.
    Disable,
    /// Reload the settings, clear sign-in blocks and check the connection now.
    Reload,
}

#[derive(Subcommand)]
enum CredentialAction {
    /// Read the username and the password from two lines on stdin.
    ///
    /// An empty password line keeps the stored password.
    Set,
    /// Remove the stored username and password.
    Clear,
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .without_time()
        .with_target(false)
        .with_ansi(false)
        .with_writer(std::io::stderr)
        .init();

    let runtime = match tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    {
        Ok(runtime) => runtime,
        Err(error) => {
            eprintln!("error: could not start the runtime: {error}");
            return ExitCode::FAILURE;
        }
    };
    match runtime.block_on(dispatch(cli)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error:#}");
            ExitCode::FAILURE
        }
    }
}

async fn dispatch(cli: Cli) -> Result<()> {
    let config_path = match cli.config {
        Some(path) => path,
        None => Config::default_path()?,
    };
    match cli.command {
        Commands::Run => daemon::run(config_path).await,
        Commands::Status { json } => print_status(&config_path, json).await,
        Commands::Credentials {
            action: CredentialAction::Set,
        } => set_credentials().await,
        Commands::Credentials {
            action: CredentialAction::Clear,
        } => {
            Keyring.clear().await?;
            reload_if_running();
            Ok(())
        }
        Commands::Enable => set_enabled(&config_path, true),
        Commands::Disable => set_enabled(&config_path, false),
        Commands::Reload => reload(),
    }
}

async fn set_credentials() -> Result<()> {
    let mut input = Zeroizing::new(String::new());
    std::io::stdin()
        .take(MAX_INPUT)
        .read_to_string(&mut input)
        .context("could not read stdin")?;
    let parsed = parse_input(&input)?;
    let keyring = Keyring;
    if parsed.password.is_none() && !keyring.has_password().await? {
        bail!("enter a password");
    }
    keyring.store_username(&parsed.username).await?;
    if let Some(password) = &parsed.password {
        keyring.store_password(password).await?;
    }
    println!("Saved the campus credentials.");
    reload_if_running();
    Ok(())
}

fn set_enabled(path: &std::path::Path, enabled: bool) -> Result<()> {
    let mut config = Config::load(path)?;
    config.enabled = enabled;
    config.save(path)?;
    println!(
        "Automatic sign-in is {}.",
        if enabled { "on" } else { "off" }
    );
    reload_if_running();
    Ok(())
}

fn reload() -> Result<()> {
    let status = Command::new("systemctl")
        .args(["--user", "reload", SERVICE])
        .status()
        .context("could not run systemctl")?;
    if !status.success() {
        bail!("could not reload {SERVICE}. Start it with: systemctl --user enable --now {SERVICE}");
    }
    Ok(())
}

fn reload_if_running() {
    let active = Command::new("systemctl")
        .args(["--user", "--quiet", "is-active", SERVICE])
        .status()
        .is_ok_and(|s| s.success());
    if active && let Err(error) = reload() {
        eprintln!("warning: {error:#}");
    }
}

async fn print_status(config_path: &std::path::Path, as_json: bool) -> Result<()> {
    let config = Config::load(config_path)?;
    let current = status::read(&status::default_path()?)?.filter(status::writer_alive);
    let keyring = Keyring;
    let (username, has_password, keyring_error) =
        match (keyring.username().await, keyring.has_password().await) {
            (Ok(username), Ok(has_password)) => (username, has_password, None),
            (Err(error), _) | (_, Err(error)) => (None, false, Some(error.to_string())),
        };

    if as_json {
        let value = json!({
            "running": current.is_some(),
            "enabled": config.enabled,
            "username": username.as_deref().map(String::as_str),
            "has_password": has_password,
            "keyring_error": keyring_error,
            "status": current,
        });
        println!("{value}");
        return Ok(());
    }

    match &current {
        Some(s) => {
            println!("State:     {:?}", s.state);
            println!("Detail:    {}", s.detail);
            if let Some(ssid) = &s.ssid {
                println!("Network:   {ssid}");
            }
            println!(
                "Since:     {}",
                s.since
                    .with_timezone(&chrono::Local)
                    .format("%Y-%m-%d %H:%M:%S")
            );
            if let Some(at) = s.last_sign_in {
                println!(
                    "Signed in: {}",
                    at.with_timezone(&chrono::Local).format("%Y-%m-%d %H:%M:%S")
                );
            }
        }
        None => println!("State:     not running"),
    }
    println!("Automatic: {}", if config.enabled { "on" } else { "off" });
    println!(
        "Username:  {}",
        username.as_deref().map_or("not set", String::as_str)
    );
    println!(
        "Password:  {}",
        if has_password { "saved" } else { "not set" }
    );
    if let Some(error) = keyring_error {
        println!("Keyring:   {error}");
    }
    Ok(())
}
