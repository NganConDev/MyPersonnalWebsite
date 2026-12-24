//! Portfolio content (profile, experience, projects, …). Stub until the owner API lands (005).

pub mod import;
pub mod owner;
pub mod preview;
pub mod public;
pub mod usage;
pub mod validation;

/// The publishing registry of every portfolio and media table (R3).
pub fn registry() -> crate::features::publishing::registry::Registry {
    crate::features::publishing::registry::Registry::new(validation::publishers())
        .with_singletons(validation::singletons())
}
