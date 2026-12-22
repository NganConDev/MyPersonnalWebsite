//! Owner identity (Feature 004): one owner, password + required TOTP, server-side sessions,
//! recovery codes, rate limiting and append-only security events.
//! Design: specs/004-auth-workspace/plan.md § Architecture and research.md R1–R19.

pub mod cli;
pub mod events;
pub mod extract;
pub mod jobs;
pub mod password;
pub mod recovery;
pub mod routes;
pub mod sessions;
pub mod throttle;
pub mod totp;
