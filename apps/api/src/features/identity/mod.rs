//! Owner identity (Feature 004): one owner, password + required TOTP, server-side sessions,
//! recovery codes, rate limiting and append-only security events.
//! Design: specs/004-auth-workspace/plan.md § Architecture and research.md R1–R19.

pub mod challenge;
pub mod cli;
pub mod events;
pub mod extract;
pub mod jobs;
pub mod lock;
pub mod owner;
pub mod password;
pub mod recovery;
pub mod routes;
pub mod sessions;
pub mod throttle;
pub mod totp;

use crate::config::{AppEnv, Cidr, Config, TotpKey};

/// What the identity module needs from the configuration, shared through `AppState`.
pub struct Settings {
    /// Exact browser origin for the Origin check (R7).
    pub site_origin: String,
    /// `__Host-` cookie names and `Secure` (production, over HTTPS).
    pub secure_cookies: bool,
    /// Peers whose `X-Forwarded-For` is used (R6).
    pub trusted_proxies: Vec<Cidr>,
    pub totp_key: TotpKey,
    pub hasher: password::Hasher,
    /// The longest lock wait of a request's identity transaction ([`lock::WAIT`]; R21).
    pub lock_wait: std::time::Duration,
}

impl Settings {
    pub fn from_config(config: &Config) -> Self {
        Self {
            site_origin: config.site_origin.clone(),
            secure_cookies: matches!(config.app_env, AppEnv::Production),
            trusted_proxies: config.trusted_proxies.clone(),
            totp_key: config.totp_key.clone(),
            hasher: password::Hasher::default(),
            lock_wait: lock::WAIT,
        }
    }

    pub fn is_trusted_proxy(&self, ip: std::net::IpAddr) -> bool {
        self.trusted_proxies.iter().any(|c| c.contains(ip))
    }
}
