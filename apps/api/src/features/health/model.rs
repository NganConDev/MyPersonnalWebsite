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
