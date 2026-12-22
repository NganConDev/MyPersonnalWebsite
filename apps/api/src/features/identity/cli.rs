//! Operator commands on the API binary (contracts/cli.md, research R12). None is reachable over
//! HTTP. They use the runtime credentials and run each change in one transaction.
//!
//! `owner create` provisions the single owner; `owner reset` is the operator's recovery when the
//! owner has lost a credential (FR-027 operator rows).

use std::io::{IsTerminal, Read};
use std::path::Path;
use std::process::ExitCode;

use super::events::{self, Event, EventType, Outcome};
use super::owner::{self, CreateError};
use super::password::{self, Violation};

pub const EXIT_FAILURE: u8 = 1;
pub const EXIT_EXISTS: u8 = 3;
pub const EXIT_POLICY: u8 = 4;
pub const EXIT_NO_OWNER: u8 = 5;

const USAGE: &str = "usage: api owner create --username <name> [--password-file <path>]
       api owner reset (--password | --second-factor | --all) [--password-file <path>]
       api owner reset --throttle";

/// `api owner …`. `args` starts after `owner`.
pub async fn owner(args: &[String]) -> ExitCode {
    match args.first().map(String::as_str) {
        Some("create") => create(&args[1..]).await,
        Some("reset") => reset(&args[1..]).await,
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
            eprintln!("the password is not accepted: {}", describe(&violations));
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

/// What `owner reset` invalidates (contracts/cli.md).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ResetMode {
    Password,
    SecondFactor,
    All,
    Throttle,
}

fn parse_reset(args: &[String]) -> Option<(ResetMode, Option<String>)> {
    let mut mode = None;
    let mut password_file = None;
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        let m = match arg.as_str() {
            "--password" => ResetMode::Password,
            "--second-factor" => ResetMode::SecondFactor,
            "--all" => ResetMode::All,
            "--throttle" => ResetMode::Throttle,
            "--password-file" => {
                password_file = Some(it.next()?.clone());
                continue;
            }
            _ => return None,
        };
        // Exactly one mode.
        if mode.replace(m).is_some() {
            return None;
        }
    }
    let mode = mode?;
    let needs_password = matches!(mode, ResetMode::Password | ResetMode::All);
    if password_file.is_some() && !needs_password {
        return None;
    }
    Some((mode, password_file))
}

/// One transaction: the chosen credentials, every session and challenge, and the events.
async fn reset(args: &[String]) -> ExitCode {
    let Some((mode, password_file)) = parse_reset(args) else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    let new_hash = if matches!(mode, ResetMode::Password | ResetMode::All) {
        let password = match read_password(password_file.as_deref()) {
            Ok(p) => p,
            Err(err) => {
                eprintln!("{err}");
                return ExitCode::from(EXIT_FAILURE);
            }
        };
        let normalized = match password::check_new(&password) {
            Ok(n) => n,
            Err(violations) => {
                eprintln!("the password is not accepted: {}", describe(&violations));
                return ExitCode::from(EXIT_POLICY);
            }
        };
        match password::hash(&normalized) {
            Ok(h) => Some(h),
            Err(_) => {
                eprintln!("owner reset failed (hash)");
                return ExitCode::from(EXIT_FAILURE);
            }
        }
    } else {
        None
    };
    let Some(pool) = connect().await else {
        return ExitCode::from(EXIT_FAILURE);
    };
    let result = apply_reset(&pool, mode, new_hash.as_deref()).await;
    pool.close().await;
    match result {
        Ok(None) => {
            eprintln!("there is no owner; use `api owner create`");
            ExitCode::from(EXIT_NO_OWNER)
        }
        Ok(Some(revoked)) => {
            let what = match mode {
                ResetMode::Password => "password",
                ResetMode::SecondFactor => "second factor",
                ResetMode::All => "password, second factor",
                ResetMode::Throttle => {
                    println!("owner reset: throttle cleared");
                    return ExitCode::SUCCESS;
                }
            };
            println!("owner reset: {what}; sessions revoked: {revoked}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("owner reset failed ({})", crate::core::db::error_kind(&e));
            ExitCode::from(EXIT_FAILURE)
        }
    }
}

/// `Ok(None)`: no owner. Otherwise how many sessions were revoked.
async fn apply_reset(
    pool: &sqlx::PgPool,
    mode: ResetMode,
    new_hash: Option<&str>,
) -> Result<Option<u64>, sqlx::Error> {
    let mut tx = pool.begin().await?;
    let Some(owner_id) = sqlx::query_scalar!("SELECT id FROM owner FOR UPDATE")
        .fetch_optional(&mut *tx)
        .await?
    else {
        return Ok(None);
    };
    if mode == ResetMode::Throttle {
        // The account gap and ceiling only: no session effects.
        owner::record_success(&mut *tx).await?;
        events::record(
            &mut *tx,
            &Event::new(EventType::ThrottleCleared, Outcome::Info),
        )
        .await?;
        tx.commit().await?;
        return Ok(Some(0));
    }
    if let Some(hash) = new_hash {
        owner::change_password(&mut *tx, owner_id, hash).await?;
        events::record(
            &mut *tx,
            &Event::new(EventType::OperatorPasswordReset, Outcome::Info),
        )
        .await?;
    }
    if matches!(mode, ResetMode::SecondFactor | ResetMode::All) {
        sqlx::query!("DELETE FROM owner_totp WHERE owner_id = $1", owner_id)
            .execute(&mut *tx)
            .await?;
        sqlx::query!("DELETE FROM recovery_codes WHERE owner_id = $1", owner_id)
            .execute(&mut *tx)
            .await?;
        events::record(
            &mut *tx,
            &Event::new(EventType::OperatorSecondFactorReset, Outcome::Info),
        )
        .await?;
    }
    let revoked = sqlx::query!(
        "UPDATE sessions SET revoked_at = now(), revoked_reason = 'operator_reset'
         WHERE revoked_at IS NULL"
    )
    .execute(&mut *tx)
    .await?
    .rows_affected();
    sqlx::query!("UPDATE auth_challenges SET consumed_at = now() WHERE consumed_at IS NULL")
        .execute(&mut *tx)
        .await?;
    // A fresh start for the account counters too: the operator has just proven control.
    owner::record_success(&mut *tx).await?;
    tx.commit().await?;
    Ok(Some(revoked))
}

fn describe(violations: &[Violation]) -> String {
    violations
        .iter()
        .map(|v| match v {
            Violation::TooShort => "shorter than 12 characters",
            Violation::TooLong => "longer than 128 characters",
            Violation::Common => "a commonly used password",
        })
        .collect::<Vec<_>>()
        .join(", ")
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

    #[test]
    fn reset_takes_exactly_one_mode_and_never_a_password_value() {
        assert_eq!(
            parse_reset(&s(&["--password"])),
            Some((ResetMode::Password, None))
        );
        assert_eq!(
            parse_reset(&s(&["--all", "--password-file", "/p"])),
            Some((ResetMode::All, Some("/p".into())))
        );
        assert_eq!(
            parse_reset(&s(&["--throttle"])),
            Some((ResetMode::Throttle, None))
        );
        for bad in [
            &[][..],
            &["--password", "--all"][..],
            &["--password", "hunter2-secret"][..],
            &["--throttle", "--password-file", "/p"][..],
            &["--second-factor", "--password-file", "/p"][..],
            &["--everything"][..],
        ] {
            assert!(parse_reset(&s(bad)).is_none(), "{bad:?}");
        }
    }
}
