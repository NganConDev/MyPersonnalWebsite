//! Operator commands on the API binary (contracts/cli.md, research R12). None is reachable over
//! HTTP. They use the runtime credentials and run each change in one transaction.
//!
//! `owner create` is pulled forward from US6 (T079) so the MVP can be provisioned locally;
//! `owner reset` follows in US6.

use std::io::{IsTerminal, Read};
use std::path::Path;
use std::process::ExitCode;

use super::owner::{self, CreateError};
use super::password::Violation;

pub const EXIT_FAILURE: u8 = 1;
pub const EXIT_EXISTS: u8 = 3;
pub const EXIT_POLICY: u8 = 4;

const USAGE: &str = "usage: api owner create --username <name> [--password-file <path>]";

/// `api owner …`. `args` starts after `owner`.
pub async fn owner(args: &[String]) -> ExitCode {
    match args.first().map(String::as_str) {
        Some("create") => create(&args[1..]).await,
        _ => {
            eprintln!("{USAGE}");
            ExitCode::from(2)
        }
    }
}

struct CreateArgs {
    username: String,
    password_file: Option<String>,
}

fn parse_create(args: &[String]) -> Option<CreateArgs> {
    let mut username = None;
    let mut password_file = None;
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--username" => username = Some(it.next()?.clone()),
            "--password-file" => password_file = Some(it.next()?.clone()),
            // There is deliberately no --password: it would land in shell history and `ps`.
            _ => return None,
        }
    }
    Some(CreateArgs {
        username: username?,
        password_file,
    })
}

#[derive(Debug, thiserror::Error)]
pub enum PasswordSourceError {
    #[error("the password file must be a regular file with mode 0600 or stricter")]
    FileMode,
    #[error("the password file could not be read")]
    FileRead,
    #[error("standard input could not be read")]
    Stdin,
    #[error("the passwords did not match")]
    Mismatch,
    #[error("no password was given")]
    Empty,
}

/// The password, in the contract's order: a 0600 file, then non-TTY standard input, then a
/// hidden prompt asked twice. One trailing newline is trimmed.
pub fn read_password(file: Option<&str>) -> Result<String, PasswordSourceError> {
    let raw = if let Some(path) = file {
        check_file_mode(Path::new(path))?;
        std::fs::read_to_string(path).map_err(|_| PasswordSourceError::FileRead)?
    } else if !std::io::stdin().is_terminal() {
        let mut s = String::new();
        std::io::stdin()
            .take(64 * 1024)
            .read_to_string(&mut s)
            .map_err(|_| PasswordSourceError::Stdin)?;
        s
    } else {
        let first = rpassword::prompt_password("Owner password: ")
            .map_err(|_| PasswordSourceError::Stdin)?;
        let second = rpassword::prompt_password("Repeat password: ")
            .map_err(|_| PasswordSourceError::Stdin)?;
        if first != second {
            return Err(PasswordSourceError::Mismatch);
        }
        first
    };
    let trimmed = raw
        .strip_suffix("\r\n")
        .or_else(|| raw.strip_suffix('\n'))
        .unwrap_or(&raw)
        .to_owned();
    if trimmed.is_empty() {
        return Err(PasswordSourceError::Empty);
    }
    Ok(trimmed)
}

#[cfg(unix)]
fn check_file_mode(path: &Path) -> Result<(), PasswordSourceError> {
    use std::os::unix::fs::PermissionsExt;
    let meta = std::fs::symlink_metadata(path).map_err(|_| PasswordSourceError::FileRead)?;
    if !meta.file_type().is_file() || meta.permissions().mode() & 0o077 != 0 {
        return Err(PasswordSourceError::FileMode);
    }
    Ok(())
}

#[cfg(not(unix))]
fn check_file_mode(_: &Path) -> Result<(), PasswordSourceError> {
    Err(PasswordSourceError::FileMode)
}

async fn create(args: &[String]) -> ExitCode {
    let Some(args) = parse_create(args) else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    if owner::normalize_username(&args.username).is_none() {
        eprintln!("{}", CreateError::Username);
        return ExitCode::from(EXIT_POLICY);
    }
    let password = match read_password(args.password_file.as_deref()) {
        Ok(p) => p,
        Err(err) => {
            eprintln!("{err}");
            return ExitCode::from(EXIT_FAILURE);
        }
    };
    let pool = match connect().await {
        Some(p) => p,
        None => return ExitCode::from(EXIT_FAILURE),
    };
    let result = owner::create(&pool, &args.username, &password).await;
    pool.close().await;
    match result {
        Ok(_) => {
            println!(
                "owner created: {}",
                owner::normalize_username(&args.username).unwrap_or_default()
            );
            ExitCode::SUCCESS
        }
        Err(CreateError::Exists) => {
            eprintln!("an owner already exists; use `api owner reset` to change credentials");
            ExitCode::from(EXIT_EXISTS)
        }
        Err(CreateError::Username) => {
            eprintln!("{}", CreateError::Username);
            ExitCode::from(EXIT_POLICY)
        }
        Err(CreateError::Policy(violations)) => {
            let why: Vec<&str> = violations
                .iter()
                .map(|v| match v {
                    Violation::TooShort => "shorter than 12 characters",
                    Violation::TooLong => "longer than 128 characters",
                    Violation::Common => "a commonly used password",
                })
                .collect();
            eprintln!("the password is not accepted: {}", why.join(", "));
            ExitCode::from(EXIT_POLICY)
        }
        Err(err) => {
            let kind = match &err {
                CreateError::Database(e) => crate::core::db::error_kind(e),
                _ => "hash",
            };
            eprintln!("owner create failed ({kind})");
            ExitCode::from(EXIT_FAILURE)
        }
    }
}

async fn connect() -> Option<sqlx::PgPool> {
    let Ok(url) = std::env::var("DATABASE_URL") else {
        eprintln!("missing configuration: DATABASE_URL");
        return None;
    };
    match sqlx::postgres::PgPoolOptions::new()
        .max_connections(1)
        .acquire_timeout(std::time::Duration::from_secs(10))
        .connect(&url)
        .await
    {
        Ok(p) => Some(p),
        Err(e) => {
            eprintln!("database unavailable ({})", crate::core::db::error_kind(&e));
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| (*x).to_owned()).collect()
    }

    #[test]
    fn there_is_no_password_flag() {
        assert!(parse_create(&s(&["--username", "nnk", "--password", "x"])).is_none());
        assert!(parse_create(&s(&["--username"])).is_none());
        let a = parse_create(&s(&["--username", "nnk", "--password-file", "/p"])).unwrap();
        assert_eq!(
            (a.username.as_str(), a.password_file.as_deref()),
            ("nnk", Some("/p"))
        );
    }
}
