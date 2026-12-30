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
    #[error("internal error: {context}")]
    Internal {
        context: &'static str,
        #[source]
        source: Box<dyn std::error::Error + Send + Sync>,
    },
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
        let problem = Problem {
            kind: self.kind(),
            title,
            status: status.as_u16(),
            detail: None,
            code,
            request_id: telemetry::current_request_id(),
        };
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
}
