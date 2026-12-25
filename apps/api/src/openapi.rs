//! OpenAPI document generated from code (research R3). The committed
//! `packages/api-client/openapi.json` is the single authoritative contract.

use axum::Router;
use utoipa::OpenApi;
use utoipa_axum::router::OpenApiRouter;

use crate::AppState;
use crate::core::error::Problem;
use crate::features;

#[derive(OpenApi)]
#[openapi(
    info(
        title = "Personal Engineering Platform API",
        description = "Errors use RFC 9457 Problem Details (application/problem+json)."
    ),
    servers((url = "/api/v1")),
    components(schemas(Problem))
)]
struct ApiDoc;

/// Versioned API routes (mounted at `/api/v1`) and their OpenAPI document.
pub fn split() -> (Router<AppState>, utoipa::openapi::OpenApi) {
    OpenApiRouter::with_openapi(ApiDoc::openapi())
        .nest("/health", features::health::router())
        .nest("/public", features::portfolio::public::router())
        .nest(
            "/auth",
            features::identity::routes::router().layer(axum::extract::DefaultBodyLimit::max(
                features::identity::routes::BODY_LIMIT,
            )),
        )
        .nest(
            "/owner",
            features::identity::routes::owner_router()
                .layer(axum::extract::DefaultBodyLimit::max(
                    features::identity::routes::BODY_LIMIT,
                ))
                // Feature 005 owner media (its own 10 MB body limit).
                .merge(features::media::routes::router())
                // Feature 005 owner portfolio (case studies need more than 4 KiB).
                .merge(features::portfolio::owner::router().layer(
                    axum::extract::DefaultBodyLimit::max(features::portfolio::owner::BODY_LIMIT),
                )),
        )
        .split_for_parts()
}

/// The contract as pretty JSON with a trailing newline (written by `api openapi`).
pub fn json() -> String {
    let (_, doc) = split();
    let mut out = doc.to_pretty_json().unwrap_or_default();
    out.push('\n');
    out
}
