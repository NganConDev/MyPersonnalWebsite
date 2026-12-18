use serde::Serialize;
use utoipa::ToSchema;

/// Process liveness.
#[derive(Debug, Serialize, ToSchema)]
pub struct Liveness {
    pub status: LivenessStatus,
    pub version: &'static str,
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum LivenessStatus {
    Alive,
}

/// Readiness to serve traffic.
#[derive(Debug, Serialize, ToSchema)]
pub struct Readiness {
    pub status: ReadinessStatus,
    pub checks: ReadinessChecks,
    pub version: &'static str,
}

#[derive(Debug, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ReadinessStatus {
    Ready,
    NotReady,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ReadinessChecks {
    pub database: DatabaseCheck,
    pub migrations: crate::core::db::MigrationState,
}

#[derive(Debug, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum DatabaseCheck {
    Ok,
    Unavailable,
}
