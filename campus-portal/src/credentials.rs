//! Campus account credentials in the Secret Service login keyring.
//!
//! `secret-tool` from libsecret talks to the keyring. Secrets pass through
//! its stdin and stdout only, never through command arguments.

use std::fmt;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::process::Stdio;
use std::time::Duration;

use thiserror::Error;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::process::Command;
use zeroize::Zeroizing;

const SERVICE: &str = "campus-portal";
const MAX_USERNAME: usize = 64;
const MAX_PASSWORD: usize = 128;
/// Long enough for the user to answer a keyring unlock prompt.
const KEYRING_TIMEOUT: Duration = Duration::from_secs(120);

#[derive(Debug, Error)]
pub enum CredentialError {
    #[error("enter a username")]
    MissingUsername,
    #[error("enter a password")]
    MissingPassword,
    #[error("the {0} is too long")]
    TooLong(&'static str),
    #[error("the {0} contains a control character")]
    ControlCharacter(&'static str),
    #[error("expected the username on the first line and the password on the second line")]
    BadInput,
    #[error("the keyring did not answer in time")]
    Timeout,
    #[error("the keyring is unavailable: {0}")]
    Keyring(String),
    #[error("could not run secret-tool: {0}")]
    Spawn(#[from] std::io::Error),
}

/// A username and password. Both are zeroed when dropped.
pub struct Credentials {
    username: Zeroizing<String>,
    password: Zeroizing<String>,
}

impl Credentials {
    pub fn new(
        username: Zeroizing<String>,
        password: Zeroizing<String>,
    ) -> Result<Self, CredentialError> {
        validate_username(&username)?;
        validate_password(&password)?;
        Ok(Self { username, password })
    }

    pub fn username(&self) -> &str {
        &self.username
    }

    pub fn password(&self) -> &str {
        &self.password
    }

    /// Identifies these credentials without keeping a copy of them.
    pub fn fingerprint(&self) -> u64 {
        let mut hasher = DefaultHasher::new();
        self.username.hash(&mut hasher);
        self.password.hash(&mut hasher);
        hasher.finish()
    }
}

impl fmt::Debug for Credentials {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Credentials")
            .field("username", &self.username())
            .field("password", &"<redacted>")
            .finish()
    }
}

pub fn validate_username(username: &str) -> Result<(), CredentialError> {
    validate(
        username,
        "username",
        MAX_USERNAME,
        CredentialError::MissingUsername,
    )
}

pub fn validate_password(password: &str) -> Result<(), CredentialError> {
    validate(
        password,
        "password",
        MAX_PASSWORD,
        CredentialError::MissingPassword,
    )
}

fn validate(
    value: &str,
    name: &'static str,
    max: usize,
    empty: CredentialError,
) -> Result<(), CredentialError> {
    if value.is_empty() {
        return Err(empty);
    }
    if value.chars().count() > max {
        return Err(CredentialError::TooLong(name));
    }
    if value.chars().any(char::is_control) {
        return Err(CredentialError::ControlCharacter(name));
    }
    Ok(())
}

/// The values read from the settings page: a username, and a password when it changes.
pub struct CredentialInput {
    pub username: Zeroizing<String>,
    pub password: Option<Zeroizing<String>>,
}

/// Parses `username\npassword\n`. An empty password line keeps the stored password.
pub fn parse_input(input: &str) -> Result<CredentialInput, CredentialError> {
    let mut lines = input
        .split('\n')
        .map(|line| line.strip_suffix('\r').unwrap_or(line));
    let username = lines.next().unwrap_or_default().trim();
    let password = lines.next().unwrap_or_default();
    if lines.any(|rest| !rest.is_empty()) {
        return Err(CredentialError::BadInput);
    }
    validate_username(username)?;
    let password = if password.is_empty() {
        None
    } else {
        validate_password(password)?;
        Some(Zeroizing::new(password.to_owned()))
    };
    Ok(CredentialInput {
        username: Zeroizing::new(username.to_owned()),
        password,
    })
}

#[derive(Clone, Copy)]
enum Field {
    Username,
    Password,
}

impl Field {
    fn attribute(self) -> &'static str {
        match self {
            Self::Username => "username",
            Self::Password => "password",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Username => "Campus Wi-Fi username",
            Self::Password => "Campus Wi-Fi password",
        }
    }
}

/// The login keyring of the current user session.
#[derive(Debug, Default, Clone, Copy)]
pub struct Keyring;

impl Keyring {
    pub async fn load(&self) -> Result<Option<Credentials>, CredentialError> {
        let Some(username) = self.lookup(Field::Username).await? else {
            return Ok(None);
        };
        let Some(password) = self.lookup(Field::Password).await? else {
            return Ok(None);
        };
        Credentials::new(username, password).map(Some)
    }

    pub async fn username(&self) -> Result<Option<Zeroizing<String>>, CredentialError> {
        self.lookup(Field::Username).await
    }

    pub async fn has_password(&self) -> Result<bool, CredentialError> {
        Ok(self.lookup(Field::Password).await?.is_some())
    }

    pub async fn store_username(&self, username: &str) -> Result<(), CredentialError> {
        validate_username(username)?;
        self.store(Field::Username, username).await
    }

    pub async fn store_password(&self, password: &str) -> Result<(), CredentialError> {
        validate_password(password)?;
        self.store(Field::Password, password).await
    }

    pub async fn clear(&self) -> Result<(), CredentialError> {
        for field in [Field::Username, Field::Password] {
            let output = run(
                &["clear", "service", SERVICE, "field", field.attribute()],
                None,
            )
            .await?;
            if !output.success && !output.stderr.is_empty() {
                return Err(CredentialError::Keyring(output.stderr));
            }
        }
        Ok(())
    }

    async fn lookup(&self, field: Field) -> Result<Option<Zeroizing<String>>, CredentialError> {
        let output = run(
            &["lookup", "service", SERVICE, "field", field.attribute()],
            None,
        )
        .await?;
        if output.success {
            return Ok(Some(output.stdout));
        }
        // secret-tool exits with status 1 and prints nothing when no item matches.
        if output.stderr.is_empty() {
            Ok(None)
        } else {
            Err(CredentialError::Keyring(output.stderr))
        }
    }

    async fn store(&self, field: Field, secret: &str) -> Result<(), CredentialError> {
        let label = format!("--label={}", field.label());
        let args = [
            "store",
            label.as_str(),
            "service",
            SERVICE,
            "field",
            field.attribute(),
        ];
        let output = run(&args, Some(secret)).await?;
        if output.success {
            Ok(())
        } else {
            Err(CredentialError::Keyring(output.stderr))
        }
    }
}

struct ToolOutput {
    success: bool,
    stdout: Zeroizing<String>,
    stderr: String,
}

async fn run(args: &[&str], stdin: Option<&str>) -> Result<ToolOutput, CredentialError> {
    let mut child = Command::new("secret-tool")
        .args(args)
        .stdin(if stdin.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()?;

    let exchange = async {
        if let (Some(secret), Some(mut pipe)) = (stdin, child.stdin.take()) {
            pipe.write_all(secret.as_bytes()).await?;
            pipe.shutdown().await?;
        }
        let mut stdout = Zeroizing::new(Vec::new());
        let mut stderr = Vec::new();
        let (mut out_pipe, mut err_pipe) = (child.stdout.take(), child.stderr.take());
        tokio::try_join!(
            async {
                match out_pipe.as_mut() {
                    Some(pipe) => pipe.read_to_end(&mut stdout).await.map(drop),
                    None => Ok(()),
                }
            },
            async {
                match err_pipe.as_mut() {
                    Some(pipe) => pipe.read_to_end(&mut stderr).await.map(drop),
                    None => Ok(()),
                }
            },
        )?;
        let status = child.wait().await?;
        Ok::<_, std::io::Error>((status, stdout, stderr))
    };
    let (status, stdout, stderr) = tokio::time::timeout(KEYRING_TIMEOUT, exchange)
        .await
        .map_err(|_| CredentialError::Timeout)??;

    let stdout = Zeroizing::new(String::from_utf8_lossy(&stdout).into_owned());
    Ok(ToolOutput {
        success: status.success(),
        stdout,
        stderr: String::from_utf8_lossy(&stderr).trim().to_owned(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn secret(value: &str) -> Zeroizing<String> {
        Zeroizing::new(value.to_owned())
    }

    #[test]
    fn parses_username_and_password() -> Result<(), CredentialError> {
        let input = parse_input("24ABC0001\np&ss word=\n")?;
        assert_eq!(input.username.as_str(), "24ABC0001");
        assert_eq!(
            input.password.as_deref().map(String::as_str),
            Some("p&ss word=")
        );
        Ok(())
    }

    #[test]
    fn empty_password_line_keeps_the_stored_password() -> Result<(), CredentialError> {
        assert!(parse_input("24ABC0001\n\n")?.password.is_none());
        assert!(parse_input("24ABC0001")?.password.is_none());
        Ok(())
    }

    #[test]
    fn rejects_bad_input() {
        assert!(matches!(
            parse_input("\nsecret\n"),
            Err(CredentialError::MissingUsername)
        ));
        assert!(matches!(
            parse_input("user\nsecret\nextra\n"),
            Err(CredentialError::BadInput)
        ));
        assert!(matches!(
            parse_input("user\nsec\tret\n"),
            Err(CredentialError::ControlCharacter("password"))
        ));
        let long = "x".repeat(MAX_PASSWORD + 1);
        assert!(matches!(
            parse_input(&format!("user\n{long}\n")),
            Err(CredentialError::TooLong("password"))
        ));
    }

    #[test]
    fn accepts_windows_line_endings() -> Result<(), CredentialError> {
        let input = parse_input("user\r\npass\r\n")?;
        assert_eq!(input.password.as_deref().map(String::as_str), Some("pass"));
        Ok(())
    }

    #[test]
    fn debug_output_hides_the_password() -> Result<(), CredentialError> {
        let creds = Credentials::new(secret("user"), secret("hunter2"))?;
        let shown = format!("{creds:?}");
        assert!(shown.contains("user"));
        assert!(!shown.contains("hunter2"));
        Ok(())
    }

    #[test]
    fn fingerprint_changes_with_either_value() -> Result<(), CredentialError> {
        let a = Credentials::new(secret("user"), secret("one"))?.fingerprint();
        let b = Credentials::new(secret("user"), secret("two"))?.fingerprint();
        let c = Credentials::new(secret("user2"), secret("one"))?.fingerprint();
        assert_ne!(a, b);
        assert_ne!(a, c);
        assert_eq!(
            a,
            Credentials::new(secret("user"), secret("one"))?.fingerprint()
        );
        Ok(())
    }
}
