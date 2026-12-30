//! Publication state, visibility and the transition table (005 data model, "State transitions").
//!
//! Pure functions: callers run the validation (`validate`) before `Publish`/`Schedule` and apply
//! the returned state in SQL with the optimistic-lock `UPDATE`.

use serde::{Deserialize, Serialize};

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema, sqlx::Type,
)]
#[serde(rename_all = "lowercase")]
#[sqlx(type_name = "publish_state", rename_all = "lowercase")]
pub enum State {
    Draft,
    Scheduled,
    Published,
    Archived,
}

impl State {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Draft => "draft",
            Self::Scheduled => "scheduled",
            Self::Published => "published",
            Self::Archived => "archived",
        }
    }
}

impl From<TransitionError> for crate::core::error::ApiError {
    /// `409 #invalid-transition` with the current state.
    fn from(e: TransitionError) -> Self {
        Self::InvalidTransition {
            state: e.from.as_str(),
        }
    }
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema, sqlx::Type,
)]
#[serde(rename_all = "lowercase")]
#[sqlx(type_name = "publish_visibility", rename_all = "lowercase")]
pub enum Visibility {
    Private,
    Public,
}

/// Whether an item has a lifecycle of its own or is a single-row document (profile, contact).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Standard,
    /// Only publish and unpublish are allowed.
    Singleton,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Publish,
    Unpublish,
    Schedule,
    CancelSchedule,
    Archive,
    Restore,
    Delete,
    /// Scheduler job: the time is reached and validation passed.
    ScheduleDue,
    /// Scheduler job: the time is reached but validation failed (item returns to draft with an
    /// `attention` list, FR-031).
    ScheduleInvalid,
}

/// What a legal transition does to the row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// Row moves to this state; visibility is never changed by a transition.
    State(State),
    /// Row is removed (the caller still checks it is unreferenced, FR-013).
    Removed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("{action:?} is not allowed from {from:?}")]
pub struct TransitionError {
    pub from: State,
    pub action: Action,
}

pub fn transition(kind: Kind, from: State, action: Action) -> Result<Outcome, TransitionError> {
    use Action::*;
    use State::*;
    let to = match (from, action) {
        (Draft, Publish) | (Scheduled, ScheduleDue) => Outcome::State(Published),
        (Published, Unpublish) | (Scheduled, CancelSchedule | ScheduleInvalid) => {
            Outcome::State(Draft)
        }
        (Archived, Restore) => Outcome::State(Draft),
        (Draft, Schedule) => Outcome::State(Scheduled),
        (Draft | Published, Archive) => Outcome::State(Archived),
        (Draft | Archived, Delete) => Outcome::Removed,
        _ => return Err(TransitionError { from, action }),
    };
    let singleton_ok = matches!(action, Publish | Unpublish);
    if kind == Kind::Singleton && !singleton_ok {
        return Err(TransitionError { from, action });
    }
    Ok(to)
}

/// The public-read predicate (R2); SQL views encode the same rule.
pub fn is_publicly_visible(state: State, visibility: Visibility) -> bool {
    state == State::Published && visibility == Visibility::Public
}

#[cfg(test)]
mod tests {
    use super::*;
    use Action::*;
    use State::*;

    const ALL_STATES: [State; 4] = [Draft, Scheduled, Published, Archived];
    const ALL_ACTIONS: [Action; 9] = [
        Publish,
        Unpublish,
        Schedule,
        CancelSchedule,
        Archive,
        Restore,
        Delete,
        ScheduleDue,
        ScheduleInvalid,
    ];

    fn allowed() -> Vec<(State, Action, Outcome)> {
        vec![
            (Draft, Publish, Outcome::State(Published)),
            (Published, Unpublish, Outcome::State(Draft)),
            (Draft, Schedule, Outcome::State(Scheduled)),
            (Scheduled, ScheduleDue, Outcome::State(Published)),
            (Scheduled, ScheduleInvalid, Outcome::State(Draft)),
            (Scheduled, CancelSchedule, Outcome::State(Draft)),
            (Draft, Archive, Outcome::State(Archived)),
            (Published, Archive, Outcome::State(Archived)),
            (Archived, Restore, Outcome::State(Draft)),
            (Draft, Delete, Outcome::Removed),
            (Archived, Delete, Outcome::Removed),
        ]
    }

    #[test]
    fn every_allowed_transition_works() {
        for (from, action, out) in allowed() {
            assert_eq!(
                transition(Kind::Standard, from, action),
                Ok(out),
                "{from:?} {action:?}"
            );
        }
    }

    #[test]
    fn every_other_transition_is_refused() {
        let ok = allowed();
        for from in ALL_STATES {
            for action in ALL_ACTIONS {
                if ok.iter().any(|(f, a, _)| *f == from && *a == action) {
                    continue;
                }
                assert_eq!(
                    transition(Kind::Standard, from, action),
                    Err(TransitionError { from, action }),
                    "{from:?} {action:?}"
                );
            }
        }
    }

    #[test]
    fn published_items_cannot_be_deleted_or_rescheduled_directly() {
        assert!(transition(Kind::Standard, Published, Delete).is_err());
        assert!(transition(Kind::Standard, Published, Schedule).is_err());
        assert!(transition(Kind::Standard, Scheduled, Delete).is_err());
    }

    #[test]
    fn singletons_allow_only_publish_and_unpublish() {
        assert_eq!(
            transition(Kind::Singleton, Draft, Publish),
            Ok(Outcome::State(Published))
        );
        assert_eq!(
            transition(Kind::Singleton, Published, Unpublish),
            Ok(Outcome::State(Draft))
        );
        for from in ALL_STATES {
            for action in ALL_ACTIONS {
                if matches!(action, Publish | Unpublish) {
                    continue;
                }
                assert!(
                    transition(Kind::Singleton, from, action).is_err(),
                    "{from:?} {action:?}"
                );
            }
        }
    }

    #[test]
    fn unpublish_returns_to_draft_without_touching_visibility() {
        // Transitions only name a state, so visibility cannot change; the item stays hidden
        // because draft is never public, and republishing restores the old visibility.
        let Ok(Outcome::State(s)) = transition(Kind::Standard, Published, Unpublish) else {
            panic!("unpublish refused");
        };
        assert_eq!(s, Draft);
        assert!(!is_publicly_visible(s, Visibility::Public));
        assert!(is_publicly_visible(Published, Visibility::Public));
    }

    #[test]
    fn only_published_public_is_visible() {
        for s in ALL_STATES {
            for v in [Visibility::Private, Visibility::Public] {
                assert_eq!(
                    is_publicly_visible(s, v),
                    s == Published && v == Visibility::Public
                );
            }
        }
    }

    #[test]
    fn states_serialize_lowercase() {
        assert_eq!(serde_json::to_string(&Scheduled).unwrap(), "\"scheduled\"");
        assert_eq!(
            serde_json::to_string(&Visibility::Public).unwrap(),
            "\"public\""
        );
    }
}
