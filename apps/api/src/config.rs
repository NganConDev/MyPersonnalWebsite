//! Environment configuration (research R8, data-model.md § Environment variables).

use std::collections::HashMap;
use std::fmt;
use std::net::{IpAddr, SocketAddr};
use std::path::{Path, PathBuf};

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

impl LogFormat {
    /// For subcommands that do not load the full configuration: `LOG_FORMAT=pretty`, else JSON.
    pub fn from_env_or_json() -> Self {
        match std::env::var("LOG_FORMAT").as_deref() {
            Ok("pretty") => Self::Pretty,
            _ => Self::Json,
        }
    }
}

/// The TOTP encryption key (research R18): 32 bytes and a short label. Never printed.
#[derive(Clone)]
pub struct TotpKey {
    id: String,
    key: [u8; 32],
}

impl TotpKey {
    pub fn new(id: impl Into<String>, key: [u8; 32]) -> Self {
        Self { id: id.into(), key }
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn bytes(&self) -> &[u8; 32] {
        &self.key
    }
}

impl fmt::Debug for TotpKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "TotpKey({}, ***)", self.id)
    }
}

/// An IP network such as `172.31.240.0/24` (research R6, trusted proxies).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cidr {
    addr: IpAddr,
    prefix: u8,
}

impl Cidr {
    pub fn parse(text: &str) -> Option<Self> {
        let (addr, prefix) = text.trim().split_once('/')?;
        let addr: IpAddr = addr.parse().ok()?;
        let prefix: u8 = prefix.parse().ok()?;
        let max = if addr.is_ipv4() { 32 } else { 128 };
        (prefix <= max).then_some(Self { addr, prefix })
    }

    pub fn contains(&self, ip: IpAddr) -> bool {
        fn bits(ip: IpAddr) -> (u128, u8) {
            match ip {
                IpAddr::V4(v4) => (u128::from(u32::from(v4)), 32),
                IpAddr::V6(v6) => (u128::from(v6), 128),
            }
        }
        let ip = match ip {
            IpAddr::V6(v6) => v6.to_ipv4_mapped().map_or(IpAddr::V6(v6), IpAddr::V4),
            v4 => v4,
        };
        let (net, width) = bits(self.addr);
        let (candidate, cwidth) = bits(ip);
        if width != cwidth {
            return false;
        }
        let shift = u32::from(width - self.prefix);
        if shift >= 128 {
            return true;
        }
        (net >> shift) == (candidate >> shift)
    }
}

/// Default `MEDIA_ROOT`: the Compose `media` volume mount point.
pub const DEFAULT_MEDIA_ROOT: &str = "/var/lib/platform/media";

#[derive(Debug, Clone)]
pub struct Config {
    pub app_env: AppEnv,
    pub database_url: Secret,
    /// Purge-only credentials for the retention job (R10, R11). Required in production.
    pub retention_database_url: Option<Secret>,
    pub bind_addr: SocketAddr,
    pub log_filter: String,
    pub log_format: LogFormat,
    pub totp_key: TotpKey,
    /// Exact browser origin for CSRF origin checks (R7).
    pub site_origin: String,
    /// Peers whose `X-Forwarded-For` is trusted (R6). Empty: none.
    pub trusted_proxies: Vec<Cidr>,
    /// Directory holding media bytes (Feature 005 R8). Absolute; the `media` volume in Compose.
    pub media_root: PathBuf,
    /// Concurrent media ingests (005 security review F3): `MEDIA_INGEST_PERMITS`, 1–8, default 2.
    pub media_ingest_permits: usize,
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
        let production = app_env == Some(AppEnv::Production);

        // Fails closed in every environment (FR-014, R18): no key, no second factor, no start.
        let key_bytes = match get("TOTP_ENCRYPTION_KEY") {
            None => {
                missing.push("TOTP_ENCRYPTION_KEY");
                None
            }
            Some(v) => match crate::core::encoding::from_base64(v).map(<[u8; 32]>::try_from) {
                Some(Ok(bytes)) => Some(bytes),
                _ => {
                    invalid.push(("TOTP_ENCRYPTION_KEY", "32 bytes in base64"));
                    None
                }
            },
        };
        let key_id = match get("TOTP_KEY_ID") {
            None => {
                missing.push("TOTP_KEY_ID");
                None
            }
            // The column allows 1-32 characters (`owner_totp.key_id`, security review F8): a
            // longer id would start the API and then fail every enrollment.
            Some(v) if v.len() <= 32 && v.bytes().all(|b| b.is_ascii_graphic()) => Some(v),
            Some(_) => {
                invalid.push(("TOTP_KEY_ID", "at most 32 printable characters"));
                None
            }
        };

        let site_origin = match get("SITE_ORIGIN") {
            None if production => {
                missing.push("SITE_ORIGIN");
                None
            }
            None => Some("http://localhost:8080".to_owned()),
            // Production needs https (security review F15), except a loopback host, which
            // `make prod-up` may still carry from a development `.env`.
            Some(v) if production && is_origin(v) && !is_secure_or_loopback(v) => {
                invalid.push(("SITE_ORIGIN", "an https:// origin in production"));
                None
            }
            Some(v) if is_origin(v) => Some(v.to_owned()),
            Some(_) => {
                invalid.push((
                    "SITE_ORIGIN",
                    "a scheme and host such as https://example.com",
                ));
                None
            }
        };

        let trusted_proxies = match get("TRUSTED_PROXY_CIDRS") {
            None if production => {
                missing.push("TRUSTED_PROXY_CIDRS");
                None
            }
            None => Some(Vec::new()),
            Some(v) => match v.split(',').map(Cidr::parse).collect::<Option<Vec<_>>>() {
                Some(list) => Some(list),
                None => {
                    invalid.push((
                        "TRUSTED_PROXY_CIDRS",
                        "comma-separated CIDRs such as 10.0.0.0/24",
                    ));
                    None
                }
            },
        };

        let media_root = match get("MEDIA_ROOT") {
            None => Some(PathBuf::from(DEFAULT_MEDIA_ROOT)),
            Some(v) if Path::new(v).is_absolute() && !v.contains('\0') => Some(PathBuf::from(v)),
            Some(_) => {
                invalid.push(("MEDIA_ROOT", "an absolute directory path"));
                None
            }
        };

        let media_ingest_permits = match get("MEDIA_INGEST_PERMITS") {
            None => Some(crate::features::media::pool::DEFAULT_INGEST_PERMITS),
            Some(v) => match v.parse::<usize>() {
                Ok(n) if (1..=8).contains(&n) => Some(n),
                _ => {
                    invalid.push(("MEDIA_INGEST_PERMITS", "a whole number from 1 to 8"));
                    None
                }
            },
        };

        let retention_database_url = match get("RETENTION_DATABASE_URL") {
            None if production => {
                missing.push("RETENTION_DATABASE_URL");
                None
            }
            None => Some(None),
            Some(v) if v.starts_with("postgres://") || v.starts_with("postgresql://") => {
                Some(Some(Secret::new(v)))
            }
            Some(_) => {
                invalid.push(("RETENTION_DATABASE_URL", "a postgres:// URL"));
                None
            }
        };

        match (
            app_env,
            database_url,
            bind_addr,
            log_format,
            key_bytes,
            key_id,
            site_origin,
            trusted_proxies,
            media_root,
            media_ingest_permits,
            retention_database_url,
        ) {
            (
                Some(app_env),
                Some(database_url),
                Some(bind_addr),
                Some(log_format),
                Some(key),
                Some(key_id),
                Some(site_origin),
                Some(trusted_proxies),
                Some(media_root),
                Some(media_ingest_permits),
                Some(retention_database_url),
            ) if missing.is_empty() && invalid.is_empty() => Ok(Self {
                app_env,
                database_url,
                retention_database_url,
                bind_addr,
                log_filter,
                log_format,
                totp_key: TotpKey::new(key_id, key),
                site_origin,
                trusted_proxies,
                media_root,
                media_ingest_permits,
            }),
            _ => Err(ConfigError { missing, invalid }),
        }
    }
}

impl Config {
    pub fn is_trusted_proxy(&self, ip: IpAddr) -> bool {
        self.trusted_proxies.iter().any(|c| c.contains(ip))
    }
}

/// `scheme://host[:port]` with no path, query or trailing slash.
fn is_origin(v: &str) -> bool {
    let rest = v
        .strip_prefix("https://")
        .or_else(|| v.strip_prefix("http://"));
    rest.is_some_and(|host| {
        !host.is_empty()
            && host
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-.:[]".contains(&b))
    })
}

/// `https://…`, or `http://` to a loopback host (`localhost`, `127.0.0.1`, `[::1]`).
fn is_secure_or_loopback(origin: &str) -> bool {
    if origin.starts_with("https://") {
        return true;
    }
    let Some(authority) = origin.strip_prefix("http://") else {
        return false;
    };
    let host = match authority.strip_prefix('[') {
        Some(rest) => rest.split(']').next().unwrap_or(""),
        None => authority.split(':').next().unwrap_or(""),
    };
    matches!(host, "localhost" | "127.0.0.1" | "::1")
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
    // 32 bytes of 0x2a, base64. Test-only; never a real key.
    const KEY: &str = "KioqKioqKioqKioqKioqKioqKioqKioqKioqKioqKio=";

    /// The minimum valid non-production configuration, plus `extra` (later entries win).
    fn base(extra: &[(&str, &str)]) -> HashMap<String, String> {
        let mut all = vec![
            ("APP_ENV", "test"),
            ("DATABASE_URL", URL),
            ("TOTP_ENCRYPTION_KEY", KEY),
            ("TOTP_KEY_ID", "ktest"),
        ];
        all.extend_from_slice(extra);
        vars(&all)
    }

    #[test]
    fn reports_all_missing_required_variables_at_once() {
        let err = Config::from_map(&vars(&[])).unwrap_err();
        assert_eq!(
            err.missing,
            vec![
                "APP_ENV",
                "DATABASE_URL",
                "TOTP_ENCRYPTION_KEY",
                "TOTP_KEY_ID"
            ]
        );
        let msg = err.to_string();
        assert!(
            msg.contains("APP_ENV") && msg.contains("DATABASE_URL"),
            "{msg}"
        );
    }

    #[test]
    fn media_ingest_permits_default_to_two_and_are_bounded() {
        let cfg = Config::from_map(&base(&[])).unwrap();
        assert_eq!(cfg.media_ingest_permits, 2);
        let cfg = Config::from_map(&base(&[("MEDIA_INGEST_PERMITS", "1")])).unwrap();
        assert_eq!(cfg.media_ingest_permits, 1);
        for bad in ["0", "9", "two", "-1"] {
            let err = Config::from_map(&base(&[("MEDIA_INGEST_PERMITS", bad)])).unwrap_err();
            assert_eq!(
                err.invalid,
                vec![("MEDIA_INGEST_PERMITS", "a whole number from 1 to 8")],
                "{bad}"
            );
        }
    }

    #[test]
    fn media_root_defaults_and_requires_an_absolute_path() {
        let cfg = Config::from_map(&base(&[])).unwrap();
        assert_eq!(cfg.media_root, Path::new(DEFAULT_MEDIA_ROOT));
        let cfg = Config::from_map(&base(&[("MEDIA_ROOT", "/tmp/media")])).unwrap();
        assert_eq!(cfg.media_root, Path::new("/tmp/media"));
        let err = Config::from_map(&base(&[("MEDIA_ROOT", "media/relative")])).unwrap_err();
        assert_eq!(
            err.invalid,
            vec![("MEDIA_ROOT", "an absolute directory path")]
        );
    }

    #[test]
    fn rejects_invalid_log_format() {
        let err = Config::from_map(&base(&[("LOG_FORMAT", "xml")])).unwrap_err();
        assert_eq!(err.invalid, vec![("LOG_FORMAT", "one of json|pretty")]);
    }

    #[test]
    fn invalid_secret_value_is_never_echoed() {
        let err =
            Config::from_map(&base(&[("DATABASE_URL", "mysql://u:s3cr3t-value@x/y")])).unwrap_err();
        assert!(!err.to_string().contains("s3cr3t-value"));
    }

    #[test]
    fn applies_defaults() {
        let cfg = Config::from_map(&base(&[])).unwrap();
        assert_eq!(cfg.bind_addr.to_string(), "0.0.0.0:8080");
        assert_eq!(cfg.log_format, LogFormat::Json);
        assert_eq!(cfg.log_filter, "info");
        assert_eq!(cfg.app_env, AppEnv::Test);
    }

    #[test]
    fn secret_is_redacted_in_debug_and_display() {
        let cfg = Config::from_map(&base(&[])).unwrap();
        let debug = format!("{cfg:?}");
        assert!(!debug.contains("s3cr3t-value"), "{debug}");
        assert_eq!(format!("{}", cfg.database_url), "***");
        assert_eq!(cfg.database_url.expose(), URL);
    }

    // --- Feature 004: the TOTP key fails closed in every environment (FR-014, R18) ---

    #[test]
    fn totp_key_is_required_in_every_environment() {
        for env in ["development", "test", "production"] {
            let mut v = base(&[("APP_ENV", env)]);
            v.remove("TOTP_ENCRYPTION_KEY");
            let err = Config::from_map(&v).unwrap_err();
            assert!(err.missing.contains(&"TOTP_ENCRYPTION_KEY"), "{env}: {err}");
        }
    }

    #[test]
    fn malformed_totp_key_fails_without_echoing_it() {
        for bad in [
            "not base64 at all!!",
            "c2hvcnQ=",
            "KioqKioqKioqKioqKioqKioqKioqKioqKioqKioqKioqKio=",
        ] {
            let err = Config::from_map(&base(&[("TOTP_ENCRYPTION_KEY", bad)])).unwrap_err();
            assert!(
                err.invalid.iter().any(|(k, _)| *k == "TOTP_ENCRYPTION_KEY"),
                "{bad}: {err}"
            );
            assert!(!err.to_string().contains(bad), "{err}");
        }
    }

    #[test]
    fn totp_key_id_is_required_and_short() {
        let mut v = base(&[]);
        v.remove("TOTP_KEY_ID");
        assert!(
            Config::from_map(&v)
                .unwrap_err()
                .missing
                .contains(&"TOTP_KEY_ID")
        );
        let long = "k".repeat(65);
        let err = Config::from_map(&base(&[("TOTP_KEY_ID", &long)])).unwrap_err();
        assert!(err.invalid.iter().any(|(k, _)| *k == "TOTP_KEY_ID"));
    }

    // Security review F8: the same limit as `owner_totp.key_id` (1-32 characters).
    #[test]
    fn totp_key_id_fits_the_database_column() {
        let max = "k".repeat(32);
        let cfg = Config::from_map(&base(&[("TOTP_KEY_ID", &max)])).unwrap();
        assert_eq!(cfg.totp_key.id(), max);
        let over = "k".repeat(33);
        let err = Config::from_map(&base(&[("TOTP_KEY_ID", &over)])).unwrap_err();
        assert!(err.invalid.iter().any(|(k, _)| *k == "TOTP_KEY_ID"));
        let err = Config::from_map(&base(&[("TOTP_KEY_ID", "has space")])).unwrap_err();
        assert!(err.invalid.iter().any(|(k, _)| *k == "TOTP_KEY_ID"));
    }

    // Security review F15: production refuses a plain-http public origin at startup.
    #[test]
    fn production_requires_an_https_origin_except_loopback() {
        let prod = |origin: &str| {
            Config::from_map(&base(&[
                ("APP_ENV", "production"),
                ("SITE_ORIGIN", origin),
                ("TRUSTED_PROXY_CIDRS", "172.31.240.0/24"),
                ("RETENTION_DATABASE_URL", URL),
            ]))
        };
        for bad in [
            "http://example.test",
            "http://example.test:8080",
            "http://10.0.0.5",
        ] {
            let err = prod(bad).unwrap_err();
            assert!(
                err.invalid.iter().any(|(k, _)| *k == "SITE_ORIGIN"),
                "{bad}"
            );
        }
        for ok in [
            "https://example.test",
            "https://localhost:8443",
            "http://localhost:8080",
            "http://127.0.0.1:8080",
            "http://[::1]:8080",
        ] {
            assert!(prod(ok).is_ok(), "{ok}");
        }
        // Development keeps accepting http.
        assert!(Config::from_map(&base(&[("SITE_ORIGIN", "http://example.test")])).is_ok());
    }

    #[test]
    fn totp_key_is_redacted() {
        let cfg = Config::from_map(&base(&[])).unwrap();
        let debug = format!("{cfg:?}");
        assert!(!debug.contains(KEY), "{debug}");
        assert!(!debug.contains("42, 42"), "{debug}");
        assert_eq!(cfg.totp_key.id(), "ktest");
        assert_eq!(cfg.totp_key.bytes(), &[42u8; 32]);
    }

    #[test]
    fn production_requires_origin_proxies_and_retention_url() {
        let err = Config::from_map(&base(&[("APP_ENV", "production")])).unwrap_err();
        for name in [
            "SITE_ORIGIN",
            "TRUSTED_PROXY_CIDRS",
            "RETENTION_DATABASE_URL",
        ] {
            assert!(err.missing.contains(&name), "{name}: {err}");
        }
        let ok = Config::from_map(&base(&[
            ("APP_ENV", "production"),
            ("SITE_ORIGIN", "https://example.test"),
            ("TRUSTED_PROXY_CIDRS", "172.31.240.0/24"),
            ("RETENTION_DATABASE_URL", URL),
        ]));
        assert!(ok.is_ok(), "{ok:?}");
    }

    #[test]
    fn development_defaults_origin_and_trusts_no_proxy() {
        let cfg = Config::from_map(&base(&[])).unwrap();
        assert_eq!(cfg.site_origin, "http://localhost:8080");
        assert!(cfg.trusted_proxies.is_empty());
        assert!(cfg.retention_database_url.is_none());
    }

    #[test]
    fn origin_must_be_scheme_and_host_only() {
        for bad in [
            "localhost:8080",
            "http://localhost:8080/",
            "https://x.test/path",
            "ftp://x",
        ] {
            let err = Config::from_map(&base(&[("SITE_ORIGIN", bad)])).unwrap_err();
            assert!(
                err.invalid.iter().any(|(k, _)| *k == "SITE_ORIGIN"),
                "{bad}"
            );
        }
    }

    #[test]
    fn parses_and_matches_cidrs() {
        let cfg = Config::from_map(&base(&[(
            "TRUSTED_PROXY_CIDRS",
            "172.31.240.0/24, 127.0.0.1/32,::1/128",
        )]))
        .unwrap();
        let ip = |s: &str| s.parse::<std::net::IpAddr>().unwrap();
        assert!(cfg.is_trusted_proxy(ip("172.31.240.7")));
        assert!(cfg.is_trusted_proxy(ip("127.0.0.1")));
        assert!(cfg.is_trusted_proxy(ip("::1")));
        assert!(!cfg.is_trusted_proxy(ip("172.31.241.7")));
        assert!(!cfg.is_trusted_proxy(ip("10.0.0.1")));
        for bad in ["172.31.240.0", "300.1.1.1/8", "10.0.0.0/33", "::/129"] {
            let err = Config::from_map(&base(&[("TRUSTED_PROXY_CIDRS", bad)])).unwrap_err();
            assert!(
                err.invalid.iter().any(|(k, _)| *k == "TRUSTED_PROXY_CIDRS"),
                "{bad}"
            );
        }
    }
}
