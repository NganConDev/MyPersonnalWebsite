//! Environment configuration (research R8, data-model.md § Environment variables).

use std::collections::HashMap;
use std::fmt;
use std::net::SocketAddr;

/// A value that must never appear in logs or `Debug` output.
#[derive(Clone)]
pub struct Secret(String);

impl Secret {
    pub fn new(value: impl Into<String>) -> Self {
        Self(value.into())
    }

    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("***")
    }
}

impl fmt::Display for Secret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("***")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppEnv {
    Development,
    Test,
    Production,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogFormat {
    Json,
    Pretty,
}

#[derive(Debug, Clone)]
pub struct Config {
    pub app_env: AppEnv,
    pub database_url: Secret,
    pub bind_addr: SocketAddr,
    pub log_filter: String,
    pub log_format: LogFormat,
}

/// Every problem found while reading the environment, reported together.
#[derive(Debug, PartialEq, Eq)]
pub struct ConfigError {
    pub missing: Vec<&'static str>,
    pub invalid: Vec<(&'static str, &'static str)>,
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut problems = Vec::new();
        if !self.missing.is_empty() {
            problems.push(format!(
                "missing required variables: {}",
                self.missing.join(", ")
            ));
        }
        // Never echo the value itself: it may be a secret.
        for (name, expected) in &self.invalid {
            problems.push(format!("{name} must be {expected}"));
        }
        write!(f, "invalid configuration: {}", problems.join("; "))
    }
}

impl std::error::Error for ConfigError {}

impl Config {
    /// Reads the process environment.
    pub fn from_env() -> Result<Self, ConfigError> {
        // `vars_os` + skip: `vars()` panics on non-UTF-8 entries unrelated to us
        // (e.g. a shell's `_` holding a non-ASCII path).
        let vars = std::env::vars_os()
            .filter_map(|(k, v)| Some((k.into_string().ok()?, v.into_string().ok()?)))
            .collect();
        Self::from_map(&vars)
    }

    /// Reads configuration from a variable map (testable without touching process env).
    pub fn from_map(vars: &HashMap<String, String>) -> Result<Self, ConfigError> {
        let get = |name: &str| vars.get(name).map(|v| v.trim()).filter(|v| !v.is_empty());
        let mut missing = Vec::new();
        let mut invalid = Vec::new();

        let app_env = match get("APP_ENV") {
            None => {
                missing.push("APP_ENV");
                None
            }
            Some("development") => Some(AppEnv::Development),
            Some("test") => Some(AppEnv::Test),
            Some("production") => Some(AppEnv::Production),
            Some(_) => {
                invalid.push(("APP_ENV", "one of development|test|production"));
                None
            }
        };

        let database_url = match get("DATABASE_URL") {
            None => {
                missing.push("DATABASE_URL");
                None
            }
            Some(v) if v.starts_with("postgres://") || v.starts_with("postgresql://") => {
                Some(Secret::new(v))
            }
            Some(_) => {
                invalid.push(("DATABASE_URL", "a postgres:// URL"));
                None
            }
        };

        let bind_addr = match get("API_BIND_ADDR").unwrap_or("0.0.0.0:8080").parse() {
            Ok(addr) => Some(addr),
            Err(_) => {
                invalid.push(("API_BIND_ADDR", "a socket address such as 0.0.0.0:8080"));
                None
            }
        };

        let log_format = match get("LOG_FORMAT").unwrap_or("json") {
            "json" => Some(LogFormat::Json),
            "pretty" => Some(LogFormat::Pretty),
            _ => {
                invalid.push(("LOG_FORMAT", "one of json|pretty"));
                None
            }
        };

        let log_filter = get("RUST_LOG").unwrap_or("info").to_owned();

        match (app_env, database_url, bind_addr, log_format) {
            (Some(app_env), Some(database_url), Some(bind_addr), Some(log_format))
                if missing.is_empty() && invalid.is_empty() =>
            {
                Ok(Self {
                    app_env,
                    database_url,
                    bind_addr,
                    log_filter,
                    log_format,
                })
            }
            _ => Err(ConfigError { missing, invalid }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vars(pairs: &[(&str, &str)]) -> HashMap<String, String> {
        pairs
            .iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect()
    }

    const URL: &str = "postgres://u:s3cr3t-value@db:5432/platform";

    #[test]
    fn reports_all_missing_required_variables_at_once() {
        let err = Config::from_map(&vars(&[])).unwrap_err();
        assert_eq!(err.missing, vec!["APP_ENV", "DATABASE_URL"]);
        let msg = err.to_string();
        assert!(
            msg.contains("APP_ENV") && msg.contains("DATABASE_URL"),
            "{msg}"
        );
    }

    #[test]
    fn rejects_invalid_log_format() {
        let err = Config::from_map(&vars(&[
            ("APP_ENV", "test"),
            ("DATABASE_URL", URL),
            ("LOG_FORMAT", "xml"),
        ]))
        .unwrap_err();
        assert_eq!(err.invalid, vec![("LOG_FORMAT", "one of json|pretty")]);
    }

    #[test]
    fn invalid_secret_value_is_never_echoed() {
        let err = Config::from_map(&vars(&[
            ("APP_ENV", "test"),
            ("DATABASE_URL", "mysql://u:s3cr3t-value@x/y"),
        ]))
        .unwrap_err();
        assert!(!err.to_string().contains("s3cr3t-value"));
    }

    #[test]
    fn applies_defaults() {
        let cfg = Config::from_map(&vars(&[("APP_ENV", "test"), ("DATABASE_URL", URL)])).unwrap();
        assert_eq!(cfg.bind_addr.to_string(), "0.0.0.0:8080");
        assert_eq!(cfg.log_format, LogFormat::Json);
        assert_eq!(cfg.log_filter, "info");
        assert_eq!(cfg.app_env, AppEnv::Test);
    }

    #[test]
    fn secret_is_redacted_in_debug_and_display() {
        let cfg = Config::from_map(&vars(&[("APP_ENV", "test"), ("DATABASE_URL", URL)])).unwrap();
        let debug = format!("{cfg:?}");
        assert!(!debug.contains("s3cr3t-value"), "{debug}");
        assert_eq!(format!("{}", cfg.database_url), "***");
        assert_eq!(cfg.database_url.expose(), URL);
    }
}
