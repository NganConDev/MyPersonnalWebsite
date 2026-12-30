//! Security events (FR-028–FR-032, research R13): append-only for the runtime role. Details are
//! typed with closed value sets, so no field can carry a password, code, token, key or user input.

use serde::Serialize;
use uuid::Uuid;

use super::extract::CsrfFailure;
use crate::features::publishing::registry::{ContentKind, Trigger};

/// data-model.md `security_events.event_type` (the FR-028 list plus R4–R11 additions).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, sqlx::Type, utoipa::ToSchema)]
#[sqlx(type_name = "security_event_type", rename_all = "snake_case")]
#[serde(rename_all = "snake_case")]
pub enum EventType {
    SignInSucceeded,
    PasswordFailed,
    CodeFailed,
    PasswordVerifiedCodeFailed,
    ChallengeExpired,
    ChallengeExhausted,
    RateLimited,
    SignedOut,
    SessionRevoked,
    OtherSessionsRevoked,
    SessionExpired,
    EnrollmentStarted,
    EnrollmentCompleted,
    AuthenticatorReplaced,
    RecoveryCodesRegenerated,
    RecoveryCodeUsed,
    ReauthSucceeded,
    ReauthFailed,
    PasswordChanged,
    CsrfRejected,
    OwnerProvisioned,
    OperatorPasswordReset,
    OperatorSecondFactorReset,
    TotpDecryptFailed,
    HashCapacityExceeded,
    ThrottleCleared,
    RetentionPurge,
    ContentPublished,
    ContentUnpublished,
    ContentScheduled,
    ContentArchived,
    ContentRestored,
    ContentDeleted,
    ContentScheduleFailed,
    ContentVisibilityChanged,
    MediaUploaded,
    MediaReplaced,
    MediaDeleted,
    MediaUploadRefused,
    ContentImported,
}

impl EventType {
    /// Feature 005 R11: the content and media events (the activity page's "Content" filter).
    pub const CONTENT: [Self; 13] = [
        Self::ContentPublished,
        Self::ContentUnpublished,
        Self::ContentScheduled,
        Self::ContentArchived,
        Self::ContentRestored,
        Self::ContentDeleted,
        Self::ContentScheduleFailed,
        Self::ContentVisibilityChanged,
        Self::MediaUploaded,
        Self::MediaReplaced,
        Self::MediaDeleted,
        Self::MediaUploadRefused,
        Self::ContentImported,
    ];

    pub fn is_content(self) -> bool {
        Self::CONTENT.contains(&self)
    }

    /// The database label (`security_event_type`), as serialized.
    pub fn as_str(self) -> String {
        serde_json::to_value(self)
            .ok()
            .and_then(|v| v.as_str().map(str::to_owned))
            .unwrap_or_default()
    }

    pub const ALL: [Self; 40] = [
        Self::SignInSucceeded,
        Self::PasswordFailed,
        Self::CodeFailed,
        Self::PasswordVerifiedCodeFailed,
        Self::ChallengeExpired,
        Self::ChallengeExhausted,
        Self::RateLimited,
        Self::SignedOut,
        Self::SessionRevoked,
        Self::OtherSessionsRevoked,
        Self::SessionExpired,
        Self::EnrollmentStarted,
        Self::EnrollmentCompleted,
        Self::AuthenticatorReplaced,
        Self::RecoveryCodesRegenerated,
        Self::RecoveryCodeUsed,
        Self::ReauthSucceeded,
        Self::ReauthFailed,
        Self::PasswordChanged,
        Self::CsrfRejected,
        Self::OwnerProvisioned,
        Self::OperatorPasswordReset,
        Self::OperatorSecondFactorReset,
        Self::TotpDecryptFailed,
        Self::HashCapacityExceeded,
        Self::ThrottleCleared,
        Self::RetentionPurge,
        Self::ContentPublished,
        Self::ContentUnpublished,
        Self::ContentScheduled,
        Self::ContentArchived,
        Self::ContentRestored,
        Self::ContentDeleted,
        Self::ContentScheduleFailed,
        Self::ContentVisibilityChanged,
        Self::MediaUploaded,
        Self::MediaReplaced,
        Self::MediaDeleted,
        Self::MediaUploadRefused,
        Self::ContentImported,
    ];
}

/// data-model.md `security_events.outcome`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, sqlx::Type, utoipa::ToSchema)]
#[sqlx(type_name = "security_event_outcome", rename_all = "snake_case")]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    Success,
    Failure,
    Info,
}

/// Which throttle stopped an attempt (R6).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, utoipa::ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ThrottleScope {
    Source,
    Account,
    Ceiling,
    /// Feature 005 R12: uploads per session.
    MediaUpload,
}

/// Which step an event refers to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, utoipa::ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Step {
    SignIn,
    SecondFactor,
    RecoveryCode,
    Enrollment,
    Reauthentication,
}

/// data-model.md `security_events.details`: every field is a number or a closed enum.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct Details {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub count: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub retry_after_secs: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scope: Option<ThrottleScope>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub step: Option<Step>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(value_type = Option<String>)]
    pub csrf: Option<CsrfFailure>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub recovery_codes_remaining: Option<i64>,
    /// Feature 005 R11: which content an event is about (`{kind, id}`), and what caused it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kind: Option<ContentKind>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(value_type = Option<String>)]
    pub id: Option<Uuid>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub trigger: Option<Trigger>,
}

/// One event to record. `source` is the validated client address and `browser` the summary.
#[derive(Debug, Clone)]
pub struct Event {
    pub kind: EventType,
    pub outcome: Outcome,
    pub session_id: Option<Uuid>,
    pub source: Option<String>,
    pub browser: Option<String>,
    pub details: Details,
}

impl Event {
    pub fn new(kind: EventType, outcome: Outcome) -> Self {
        Self {
            kind,
            outcome,
            session_id: None,
            source: None,
            browser: None,
            details: Details::default(),
        }
    }

    pub fn session(mut self, id: Uuid) -> Self {
        self.session_id = Some(id);
        self
    }

    pub fn client(mut self, source: &str, browser: &str) -> Self {
        self.source = Some(truncate(source));
        self.browser = Some(truncate(browser));
        self
    }

    pub fn details(mut self, details: Details) -> Self {
        self.details = details;
        self
    }
}

/// Appends one event (T027). The application can only insert and read events (R10).
pub async fn record<'e>(
    executor: impl sqlx::PgExecutor<'e>,
    event: &Event,
) -> Result<(), sqlx::Error> {
    // Details are typed numbers and closed enums, so serializing cannot fail.
    let details = serde_json::to_string(&event.details).unwrap_or_else(|_| "{}".to_owned());
    sqlx::query!(
        r#"INSERT INTO security_events (event_type, outcome, session_id, source, browser, details)
           VALUES ($1, $2, $3, $4, $5, ($6::text)::jsonb)"#,
        event.kind as EventType,
        event.outcome as Outcome,
        event.session_id,
        event.source,
        event.browser,
        details,
    )
    .execute(executor)
    .await?;
    Ok(())
}

/// [`record`] where the response does not depend on it (a refusal is returned either way). A
/// failure is logged by kind only.
pub async fn record_or_log(pool: &sqlx::PgPool, event: &Event) {
    if let Err(err) = record(pool, event).await {
        tracing::error!(event = ?event.kind, error = crate::core::db::error_kind(&err), "security event not recorded");
    }
}

/// The data-model limit for `source` and `browser`.
fn truncate(s: &str) -> String {
    s.chars().take(64).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Values that must never appear in a serialized event (US7 scenario 2).
    const SECRETS: [&str; 6] = [
        "correct horse battery staple",            // a password
        "492039",                                  // a TOTP code
        "JBSWY3DPEHPK3PXP",                        // a setup key
        "ABCD-EFGH-JKMN-PQRS-TVWX",                // a recovery code
        "q1w2e3r4t5y6u7i8o9p0a1s2d3f4g5h6j7k8l9z", // a token
        "postgres://",                             // a connection string
    ];

    fn every_detail() -> Details {
        Details {
            count: Some(42),
            retry_after_secs: Some(60),
            scope: Some(ThrottleScope::Ceiling),
            step: Some(Step::RecoveryCode),
            csrf: Some(CsrfFailure::ForeignOrigin),
            recovery_codes_remaining: Some(9),
            kind: Some(ContentKind::SkillGroup),
            id: Some(Uuid::nil()),
            trigger: Some(Trigger::Schedule),
        }
    }

    // T025 [V:A]
    #[test]
    fn every_event_serializes_without_secrets() {
        for kind in EventType::ALL {
            for outcome in [Outcome::Success, Outcome::Failure, Outcome::Info] {
                let event = Event::new(kind, outcome)
                    .client("203.0.113.9", "Firefox on Windows")
                    .details(every_detail());
                let json = serde_json::json!({
                    "type": event.kind,
                    "outcome": event.outcome,
                    "source": event.source,
                    "browser": event.browser,
                    "details": event.details,
                })
                .to_string();
                for secret in SECRETS {
                    assert!(!json.contains(secret), "{kind:?}: {json}");
                }
            }
        }
    }

    #[test]
    fn details_hold_only_numbers_and_closed_values() {
        let value = serde_json::to_value(every_detail()).unwrap();
        let obj = value.as_object().unwrap();
        let mut keys: Vec<_> = obj.keys().map(String::as_str).collect();
        keys.sort_unstable();
        assert_eq!(
            keys,
            [
                "count",
                "csrf",
                "id",
                "kind",
                "recoveryCodesRemaining",
                "retryAfterSecs",
                "scope",
                "step",
                "trigger"
            ]
        );
        for (k, v) in obj {
            // `id` is a content uuid (005 R11): an identifier, never user text.
            let uuid = k == "id" && v.as_str().is_some_and(|s| Uuid::try_parse(s).is_ok());
            let closed = uuid
                || v.is_number()
                || v.as_str().is_some_and(|s| {
                    s.bytes().all(|b| b.is_ascii_lowercase() || b == b'_') && s.len() <= 32
                });
            assert!(closed, "{k}: {v}");
        }
        assert_eq!(serde_json::to_string(&Details::default()).unwrap(), "{}");
    }

    #[test]
    fn client_fields_are_truncated_to_the_column_limit() {
        let e = Event::new(EventType::SignedOut, Outcome::Success)
            .client(&"9".repeat(100), &"b".repeat(100));
        assert_eq!(e.source.unwrap().chars().count(), 64);
        assert_eq!(e.browser.unwrap().chars().count(), 64);
    }
}

/// A stored event as `GET /owner/security-events` reads it.
#[derive(Debug, Clone)]
pub struct Row {
    pub id: i64,
    pub occurred_at: time::OffsetDateTime,
    pub event_type: EventType,
    pub outcome: Outcome,
    pub source: Option<String>,
    pub browser: Option<String>,
    /// The stored `details` object as JSON text (typed numbers and closed enums only).
    pub details: String,
}

/// A keyset position over DM `security_events.occurred_at` and `security_events.id`, written as
/// `<unix microseconds>.<id>`. It names a row, never a secret.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cursor {
    pub at: time::OffsetDateTime,
    pub id: i64,
}

impl Cursor {
    pub fn of(row: &Row) -> Self {
        Self {
            at: row.occurred_at,
            id: row.id,
        }
    }

    pub fn encode(&self) -> String {
        format!("{}.{}", self.at.unix_timestamp_nanos() / 1_000, self.id)
    }

    /// Strict: digits only, within range; anything else is `None`.
    pub fn decode(raw: &str) -> Option<Self> {
        let (micros, id) = raw.split_once('.')?;
        let digits =
            |s: &str| !s.is_empty() && s.len() <= 19 && s.bytes().all(|b| b.is_ascii_digit());
        if !digits(micros) || !digits(id) {
            return None;
        }
        let micros: i128 = micros.parse().ok()?;
        let at =
            time::OffsetDateTime::from_unix_timestamp_nanos(micros.checked_mul(1_000)?).ok()?;
        Some(Self {
            at,
            id: id.parse().ok()?,
        })
    }
}

/// Which page: the newest, older than a cursor, or newer than one.
#[derive(Debug, Clone, Copy)]
pub enum Page {
    Newest,
    Before(Cursor),
    After(Cursor),
}

/// One page of events, newest first, and whether more exist beyond each end it was read toward.
/// Reads `limit + 1` rows to learn whether there is a further page.
/// `only`: restrict the page (and so its cursors) to these types; `None` is every type.
pub async fn page(
    pool: &sqlx::PgPool,
    which: Page,
    limit: i64,
    only: Option<&[EventType]>,
) -> Result<(Vec<Row>, bool), sqlx::Error> {
    let take = limit + 1;
    let only: Option<Vec<String>> = only.map(|t| t.iter().map(|e| e.as_str()).collect());
    let mut rows = match which {
        Page::Newest => {
            sqlx::query_as!(
                Row,
                r#"SELECT id, occurred_at, event_type AS "event_type: EventType",
                          outcome AS "outcome: Outcome", source, browser,
                          details::text AS "details!"
                   FROM security_events
                   WHERE ($2::text[] IS NULL OR event_type::text = ANY($2))
                   ORDER BY occurred_at DESC, id DESC
                   LIMIT $1"#,
                take,
                only.as_deref(),
            )
            .fetch_all(pool)
            .await?
        }
        Page::Before(c) => {
            sqlx::query_as!(
                Row,
                r#"SELECT id, occurred_at, event_type AS "event_type: EventType",
                          outcome AS "outcome: Outcome", source, browser,
                          details::text AS "details!"
                   FROM security_events
                   WHERE (occurred_at, id) < ($1, $2)
                     AND ($4::text[] IS NULL OR event_type::text = ANY($4))
                   ORDER BY occurred_at DESC, id DESC
                   LIMIT $3"#,
                c.at,
                c.id,
                take,
                only.as_deref(),
            )
            .fetch_all(pool)
            .await?
        }
        Page::After(c) => {
            sqlx::query_as!(
                Row,
                r#"SELECT id, occurred_at, event_type AS "event_type: EventType",
                          outcome AS "outcome: Outcome", source, browser,
                          details::text AS "details!"
                   FROM security_events
                   WHERE (occurred_at, id) > ($1, $2)
                     AND ($4::text[] IS NULL OR event_type::text = ANY($4))
                   ORDER BY occurred_at ASC, id ASC
                   LIMIT $3"#,
                c.at,
                c.id,
                take,
                only.as_deref(),
            )
            .fetch_all(pool)
            .await?
        }
    };
    let more = rows.len() as i64 > limit;
    rows.truncate(usize::try_from(limit).unwrap_or(0));
    if matches!(which, Page::After(_)) {
        rows.reverse();
    }
    Ok((rows, more))
}
