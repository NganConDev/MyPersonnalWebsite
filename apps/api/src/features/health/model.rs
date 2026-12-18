use serde::Serialize;

/// data-model.md § Liveness
#[derive(Debug, Serialize)]
pub struct Liveness {
    pub status: LivenessStatus,
    pub version: &'static str,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum LivenessStatus {
    Alive,
}

/// data-model.md § Readiness
#[derive(Debug, Serialize)]
pub struct Readiness {
    pub status: ReadinessStatus,
    pub checks: ReadinessChecks,
    pub version: &'static str,
}

#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ReadinessStatus {
    Ready,
    NotReady,
}

#[derive(Debug, Serialize)]
pub struct ReadinessChecks {
    pub database: DatabaseCheck,
    pub migrations: crate::core::db::MigrationState,
}

#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum DatabaseCheck {
    Ok,
    Unavailable,
}
