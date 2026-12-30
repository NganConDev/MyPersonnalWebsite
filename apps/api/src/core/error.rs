//! RFC 9457 Problem Details for every error response (research R6).

use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use serde::Serialize;

use crate::core::telemetry;

pub const PROBLEM_JSON: &str = "application/problem+json";

/// The only error type handlers return. Internal causes are neither sent nor logged: cause text
/// can carry credentials, hosts or user input. Only the reviewed static `context` is logged.
#[derive(Debug, thiserror::Error)]
pub enum ApiError {
    #[error("not found")]
    NotFound,
    #[error("method not allowed")]
    MethodNotAllowed,
    #[error("request timed out")]
    Timeout,
    /// Wrong credentials of any kind: one generic answer (Feature 004 FR-005).
    #[error("authentication failed")]
    AuthFailed,
    /// No valid session or challenge.
    #[error("unauthenticated")]
    Unauthenticated,
    /// A valid session below the level the route needs.
    #[error("enrollment required")]
    EnrollmentRequired,
    #[error("reauthentication required")]
    ReauthenticationRequired,
    #[error("csrf check failed")]
    Csrf,
    /// Throttled; never says whether the credentials were right (R6).
    #[error("rate limited")]
    RateLimited { retry_after_secs: u64 },
    /// Password hashing capacity saturated (R6), or a lock wait timed out (Feature 004 R21).
    #[error("busy")]
    Busy { retry_after_secs: u64 },
    #[error("payload too large")]
    PayloadTooLarge,
    #[error("invalid request")]
    BadRequest,
    /// `version` mismatch on an update (005 R4).
    #[error("content changed elsewhere")]
    ContentChangedElsewhere { current_version: i32 },
    /// Publish or schedule validation failed; carries every problem (005 FR-006).
    #[error("publish invalid")]
    PublishInvalid { problems: Vec<FieldProblem> },
    /// A save whose input breaks a rule only the server can check (e.g. a slug in use); same
    /// `problems` shape as `publish-invalid`.
    #[error("invalid input")]
    InvalidInput { problems: Vec<FieldProblem> },
    /// Delete of an item that something still references (005 FR-013).
    #[error("in use")]
    InUse { used_by: Vec<UsedBy> },
    /// The action is not allowed from the item's current state (005 data model § State
    /// transitions); `state` is that state (`draft`, `scheduled`, `published`, `archived`).
    #[error("invalid transition")]
    InvalidTransition { state: &'static str },
    /// An upload was refused (005 FR-016, FR-017).
    #[error("media refused")]
    MediaRefused { reason: MediaRefusal },
    #[error("internal error: {context}")]
    Internal {
        context: &'static str,
        #[source]
        source: Box<dyn std::error::Error + Send + Sync>,
    },
}

/// One publish-validation problem, shared by the `publish-invalid` response and the stored
/// `attention` list (005 data model).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, utoipa::ToSchema)]
pub struct FieldProblem {
    pub field: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub locale: Option<String>,
    /// Stable kebab-case code, e.g. `missing-locale`.
    pub code: &'static str,
    pub message: String,
}

/// An item that references something being deleted.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, utoipa::ToSchema)]
pub struct UsedBy {
    pub kind: String,
    #[schema(value_type = String)]
    pub id: uuid::Uuid,
    pub title: String,
}

/// Why an upload was refused (`media-refused` problem `reason`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, utoipa::ToSchema)]
#[serde(rename_all = "kebab-case")]
pub enum MediaRefusal {
    Type,
    Size,
    Dimensions,
    PdfUnsafe,
    Corrupt,
}

impl MediaRefusal {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Type => "type",
            Self::Size => "size",
            Self::Dimensions => "dimensions",
            Self::PdfUnsafe => "pdf-unsafe",
            Self::Corrupt => "corrupt",
        }
    }
}

/// Optimistic-lock check (005 R4) for `UPDATE … WHERE id=$1 AND version=$2`: pass the rows
/// affected and, when none were, the row's current version (`None` if the row is gone).
pub fn ensure_version_matched(
    rows_affected: u64,
    current_version: Option<i32>,
) -> Result<(), ApiError> {
    if rows_affected > 0 {
        return Ok(());
    }
    match current_version {
        Some(current_version) => Err(ApiError::ContentChangedElsewhere { current_version }),
        None => Err(ApiError::NotFound),
    }
}

/// RFC 9457 Problem Details, returned as `application/problem+json` for every error.
#[derive(Debug, Serialize, utoipa::ToSchema)]
pub struct Problem {
    /// `about:blank`, or `about:blank#<code>` for identity errors (contracts/auth-api.md).
    #[serde(rename = "type")]
    pub kind: &'static str,
    pub title: &'static str,
    pub status: u16,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<&'static str>,
    /// Stable machine-readable snake_case code.
    pub code: &'static str,
    /// Equals the `x-request-id` response header.
    pub request_id: String,
    #[serde(rename = "currentVersion", skip_serializing_if = "Option::is_none")]
    pub current_version: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub problems: Option<Vec<FieldProblem>>,
    #[serde(rename = "usedBy", skip_serializing_if = "Option::is_none")]
    pub used_by: Option<Vec<UsedBy>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<MediaRefusal>,
    /// `invalid-transition`: the item's current state.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub state: Option<&'static str>,
}

impl ApiError {
    /// `context` is a fixed, reviewed description of the failed operation (never user input).
    ///
    /// A lock wait that passed `lock_timeout` anywhere in the cause chain is [`ApiError::Busy`]
    /// instead (Feature 004 R21): the request changed nothing and can be retried.
    pub fn internal(
        context: &'static str,
        err: impl std::error::Error + Send + Sync + 'static,
    ) -> Self {
        if lock_timed_out(&err) {
            tracing::warn!(context, "lock wait timed out");
            return Self::Busy {
                retry_after_secs: crate::core::db::LOCK_RETRY_AFTER_SECS,
            };
        }
        Self::Internal {
            context,
            source: Box::new(err),
        }
    }

    fn kind(&self) -> &'static str {
        match self {
            Self::AuthFailed => "about:blank#auth-failed",
            Self::Unauthenticated => "about:blank#unauthenticated",
            Self::EnrollmentRequired => "about:blank#enrollment-required",
            Self::ReauthenticationRequired => "about:blank#reauthentication-required",
            Self::Csrf => "about:blank#csrf",
            Self::RateLimited { .. } => "about:blank#rate-limited",
            Self::Busy { .. } => "about:blank#busy",
            Self::ContentChangedElsewhere { .. } => "about:blank#content-changed-elsewhere",
            Self::PublishInvalid { .. } => "about:blank#publish-invalid",
            Self::InvalidInput { .. } => "about:blank#invalid-input",
            Self::InUse { .. } => "about:blank#in-use",
            Self::InvalidTransition { .. } => "about:blank#invalid-transition",
            Self::MediaRefused { .. } => "about:blank#media-refused",
            _ => "about:blank",
        }
    }

    fn retry_after(&self) -> Option<u64> {
        match self {
            Self::RateLimited { retry_after_secs } | Self::Busy { retry_after_secs } => {
                Some((*retry_after_secs).max(1))
            }
            _ => None,
        }
    }

    fn parts(&self) -> (StatusCode, &'static str, &'static str) {
        match self {
            Self::AuthFailed => (
                StatusCode::UNAUTHORIZED,
                "Authentication failed",
                "auth_failed",
            ),
            Self::Unauthenticated => (
                StatusCode::UNAUTHORIZED,
                "Unauthenticated",
                "unauthenticated",
            ),
            Self::EnrollmentRequired => (
                StatusCode::FORBIDDEN,
                "Enrollment required",
                "enrollment_required",
            ),
            Self::ReauthenticationRequired => (
                StatusCode::FORBIDDEN,
                "Reauthentication required",
                "reauthentication_required",
            ),
            Self::Csrf => (StatusCode::FORBIDDEN, "Forbidden", "csrf"),
            Self::RateLimited { .. } => (
                StatusCode::TOO_MANY_REQUESTS,
                "Too Many Requests",
                "rate_limited",
            ),
            Self::Busy { .. } => (
                StatusCode::SERVICE_UNAVAILABLE,
                "Service Unavailable",
                "busy",
            ),
            Self::PayloadTooLarge => (
                StatusCode::PAYLOAD_TOO_LARGE,
                "Payload Too Large",
                "payload_too_large",
            ),
            Self::ContentChangedElsewhere { .. } => (
                StatusCode::CONFLICT,
                "Content changed elsewhere",
                "content_changed_elsewhere",
            ),
            Self::PublishInvalid { .. } => (
                StatusCode::UNPROCESSABLE_ENTITY,
                "Publish validation failed",
                "publish_invalid",
            ),
            Self::InvalidInput { .. } => (
                StatusCode::UNPROCESSABLE_ENTITY,
                "Invalid input",
                "invalid_input",
            ),
            Self::InUse { .. } => (StatusCode::CONFLICT, "In use", "in_use"),
            Self::InvalidTransition { .. } => (
                StatusCode::CONFLICT,
                "Not allowed in this state",
                "invalid_transition",
            ),
            Self::MediaRefused { reason } => match reason {
                MediaRefusal::Size | MediaRefusal::Dimensions => (
                    StatusCode::PAYLOAD_TOO_LARGE,
                    "Upload refused",
                    "media_refused",
                ),
                _ => (
                    StatusCode::UNSUPPORTED_MEDIA_TYPE,
                    "Upload refused",
                    "media_refused",
                ),
            },
            Self::BadRequest => (StatusCode::BAD_REQUEST, "Bad Request", "bad_request"),
            Self::NotFound => (StatusCode::NOT_FOUND, "Not Found", "not_found"),
            Self::MethodNotAllowed => (
                StatusCode::METHOD_NOT_ALLOWED,
                "Method Not Allowed",
                "method_not_allowed",
            ),
            Self::Timeout => (
                StatusCode::SERVICE_UNAVAILABLE,
                "Service Unavailable",
                "timeout",
            ),
            Self::Internal { .. } => (
                StatusCode::INTERNAL_SERVER_ERROR,
                "Internal Server Error",
                "internal_error",
            ),
        }
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        if let Self::Internal { context, .. } = &self {
            tracing::error!(context = *context, "internal error");
        }
        let (status, title, code) = self.parts();
        let mut problem = Problem {
            kind: self.kind(),
            title,
            status: status.as_u16(),
            detail: None,
            code,
            request_id: telemetry::current_request_id(),
            current_version: None,
            problems: None,
            used_by: None,
            reason: None,
            state: None,
        };
        match &self {
            Self::ContentChangedElsewhere { current_version } => {
                problem.current_version = Some(*current_version);
            }
            Self::PublishInvalid { problems } | Self::InvalidInput { problems } => {
                problem.problems = Some(problems.clone())
            }
            Self::InUse { used_by } => problem.used_by = Some(used_by.clone()),
            Self::MediaRefused { reason } => problem.reason = Some(*reason),
            Self::InvalidTransition { state } => problem.state = Some(state),
            _ => {}
        }
        let mut res = (status, axum::Json(problem)).into_response();
        res.headers_mut()
            .insert(header::CONTENT_TYPE, HeaderValue::from_static(PROBLEM_JSON));
        if let Some(secs) = self.retry_after() {
            res.headers_mut()
                .insert(header::RETRY_AFTER, HeaderValue::from(secs));
        }
        res
    }
}

fn lock_timed_out(err: &(dyn std::error::Error + 'static)) -> bool {
    let mut cause = Some(err);
    while let Some(e) = cause {
        if e.downcast_ref::<sqlx::Error>()
            .is_some_and(crate::core::db::is_lock_timeout)
        {
            return true;
        }
        cause = e.source();
    }
    false
}

pub async fn not_found() -> ApiError {
    ApiError::NotFound
}

pub async fn method_not_allowed() -> ApiError {
    ApiError::MethodNotAllowed
}

#[cfg(test)]
mod tests {
    use super::*;
    use http_body_util::BodyExt;

    #[tokio::test]
    async fn internal_error_hides_its_cause() {
        let cause = std::io::Error::other("db password=hunter2 at 10.0.0.5");
        let res = ApiError::internal("test", cause).into_response();
        assert_eq!(res.status(), StatusCode::INTERNAL_SERVER_ERROR);
        assert_eq!(res.headers()[header::CONTENT_TYPE], PROBLEM_JSON);
        let body = res.into_body().collect().await.unwrap().to_bytes();
        let text = String::from_utf8(body.to_vec()).unwrap();
        assert!(text.contains("\"code\":\"internal_error\""), "{text}");
        assert!(
            !text.contains("hunter2") && !text.contains("10.0.0.5"),
            "{text}"
        );
    }

    async fn body_of(err: ApiError) -> (StatusCode, serde_json::Value) {
        let res = err.into_response();
        let status = res.status();
        let bytes = res.into_body().collect().await.unwrap().to_bytes();
        (status, serde_json::from_slice(&bytes).unwrap())
    }

    #[tokio::test]
    async fn content_changed_elsewhere_reports_current_version() {
        let (status, v) = body_of(ApiError::ContentChangedElsewhere { current_version: 7 }).await;
        assert_eq!(status, StatusCode::CONFLICT);
        assert_eq!(v["type"], "about:blank#content-changed-elsewhere");
        assert_eq!(v["currentVersion"], 7);
    }

    #[tokio::test]
    async fn publish_invalid_lists_every_problem() {
        let problems = vec![
            FieldProblem {
                field: "title".into(),
                locale: Some("vi".into()),
                code: "missing-locale",
                message: "m".into(),
            },
            FieldProblem {
                field: "summary".into(),
                locale: None,
                code: "required",
                message: "m".into(),
            },
        ];
        let (status, v) = body_of(ApiError::PublishInvalid { problems }).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(v["type"], "about:blank#publish-invalid");
        assert_eq!(v["problems"].as_array().unwrap().len(), 2);
        assert_eq!(v["problems"][0]["locale"], "vi");
        assert!(v["problems"][1].get("locale").is_none());
    }

    #[tokio::test]
    async fn in_use_lists_referrers() {
        let used_by = vec![UsedBy {
            kind: "project".into(),
            id: uuid::Uuid::nil(),
            title: "T".into(),
        }];
        let (status, v) = body_of(ApiError::InvalidTransition { state: "published" }).await;
        assert_eq!(status, StatusCode::CONFLICT);
        assert_eq!(v["type"], "about:blank#invalid-transition");
        assert_eq!(v["state"], "published");
        let (status, v) = body_of(ApiError::InUse { used_by }).await;
        assert_eq!(status, StatusCode::CONFLICT);
        assert_eq!(v["type"], "about:blank#in-use");
        assert_eq!(v["usedBy"][0]["kind"], "project");
    }

    #[tokio::test]
    async fn media_refused_maps_reason_to_status() {
        for (reason, status, text) in [
            (MediaRefusal::Type, 415, "type"),
            (MediaRefusal::Corrupt, 415, "corrupt"),
            (MediaRefusal::PdfUnsafe, 415, "pdf-unsafe"),
            (MediaRefusal::Size, 413, "size"),
            (MediaRefusal::Dimensions, 413, "dimensions"),
        ] {
            let (got, v) = body_of(ApiError::MediaRefused { reason }).await;
            assert_eq!(got.as_u16(), status);
            assert_eq!(v["type"], "about:blank#media-refused");
            assert_eq!(v["reason"], text);
            assert_eq!(reason.as_str(), text);
        }
    }

    #[test]
    fn optimistic_lock_helper() {
        assert!(ensure_version_matched(1, None).is_ok());
        assert!(matches!(
            ensure_version_matched(0, Some(3)),
            Err(ApiError::ContentChangedElsewhere { current_version: 3 })
        ));
        assert!(matches!(
            ensure_version_matched(0, None),
            Err(ApiError::NotFound)
        ));
    }

    #[tokio::test]
    async fn invalid_input_is_422_with_problems() {
        let problems = vec![FieldProblem {
            field: "slug".into(),
            locale: None,
            code: "slug-taken",
            message: "Taken.".into(),
        }];
        let (status, v) = body_of(ApiError::InvalidInput { problems }).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(v["type"], "about:blank#invalid-input");
        assert_eq!(v["problems"][0]["code"], "slug-taken");
    }
}
