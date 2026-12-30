//! Publishing core shared by every publishable content type (005 R1, R2): lifecycle states,
//! visibility, the transition table and publish validation. Database-free; later modules
//! (`media`, `portfolio`, and 006/007) build on it.

pub mod model;
pub mod registry;
pub mod scheduler;
pub mod validate;

pub use model::{Action, Kind, State, TransitionError, Visibility, transition};
