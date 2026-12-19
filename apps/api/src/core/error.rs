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
    /// Always `about:blank` in this version.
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
    pub fn internal(
        context: &'static str,
        err: impl std::error::Error + Send + Sync + 'static,
    ) -> Self {
        Self::Internal {
            context,
            source: Box::new(err),
        }
    }

    fn parts(&self) -> (StatusCode, &'static str, &'static str) {
        match self {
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
            kind: "about:blank",
            title,
            status: status.as_u16(),
            detail: None,
            code,
            request_id: telemetry::current_request_id(),
        };
        let mut res = (status, axum::Json(problem)).into_response();
        res.headers_mut()
            .insert(header::CONTENT_TYPE, HeaderValue::from_static(PROBLEM_JSON));
        res
    }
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
