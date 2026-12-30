//! Shared helpers for integration tests.
#![allow(dead_code)]

pub mod identity;
pub mod roles;

use axum::body::Body;
use axum::http::{Request, Response};
use http_body_util::BodyExt;
use sqlx::PgPool;
use tower::ServiceExt;

/// A pool that can never connect (nothing listens on port 1).
pub fn unreachable_pool() -> PgPool {
    sqlx::postgres::PgPoolOptions::new()
        .acquire_timeout(std::time::Duration::from_millis(300))
        .connect_lazy("postgres://nobody:nothing@127.0.0.1:1/none")
        .unwrap()
}

/// Identity settings for tests: the development origin, no trusted proxy and a fixed test key.
pub fn identity() -> api::features::identity::Settings {
    api::features::identity::Settings {
        site_origin: "http://localhost:8080".to_owned(),
        secure_cookies: false,
        trusted_proxies: Vec::new(),
        totp_key: api::config::TotpKey::new("test", [7; 32]),
        hasher: api::features::identity::password::Hasher::default(),
        // Race tests order requests by holding locks from another connection for as long as a
        // step takes on a loaded host; the bounded production wait has tests of its own.
        lock_wait: std::time::Duration::from_secs(60),
    }
}

pub fn state(pool: PgPool) -> api::AppState {
    api::AppState::new(pool, identity())
}

/// A migrated test database and a pool acting as `app_runtime`, as the API does in production,
/// so every identity test also proves the runtime grants are enough.
pub async fn runtime_pool(pool: &PgPool) -> PgPool {
    roles::migrated(pool).await;
    sqlx::postgres::PgPoolOptions::new()
        .max_connections(4)
        .after_connect(|conn, _| {
            Box::pin(async move {
                sqlx::raw_sql("SET ROLE app_runtime").execute(conn).await?;
                Ok(())
            })
        })
        .connect_with(pool.connect_options().as_ref().clone())
        .await
        .unwrap()
}

/// Attaches a TCP peer, as `serve` does with `into_make_service_with_connect_info`.
pub fn with_peer(app: axum::Router, peer: &str) -> axum::Router {
    app.layer(axum::extract::connect_info::MockConnectInfo(
        peer.parse::<std::net::SocketAddr>().unwrap(),
    ))
}

pub async fn send(app: axum::Router, req: Request<Body>) -> Response<Body> {
    app.oneshot(req).await.unwrap()
}

pub fn get(uri: &str) -> Request<Body> {
    Request::get(uri).body(Body::empty()).unwrap()
}

pub async fn body_json(res: Response<Body>) -> serde_json::Value {
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    serde_json::from_slice(&bytes).unwrap()
}

pub async fn body_text(res: Response<Body>) -> String {
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    String::from_utf8(bytes.to_vec()).unwrap()
}

/// Makes a test database look like production (research R10): the `app_migrator` group role owns
/// it, and therefore the `public` schema. The cluster-level roles come from
/// `infra/db/init/10-app-role.sh` (`make db-roles` locally, the role-init step in CI).
pub async fn own_by_migrator(pool: &PgPool) {
    let roles = sqlx::query_scalar!(
        r#"SELECT count(*) AS "n!" FROM pg_roles
           WHERE rolname IN ('app_migrator', 'app_runtime', 'app_retention')"#
    )
    .fetch_one(pool)
    .await
    .unwrap();
    assert_eq!(
        roles, 3,
        "group roles missing: run `make db-roles` (CI: the role-init step)"
    );
    let db = sqlx::query_scalar!(r#"SELECT current_database() AS "db!""#)
        .fetch_one(pool)
        .await
        .unwrap();
    // DDL cannot be parameterized; the name comes from the server, not from input.
    sqlx::raw_sql(sqlx::AssertSqlSafe(format!(
        r#"ALTER DATABASE "{db}" OWNER TO app_migrator"#
    )))
    .execute(pool)
    .await
    .unwrap();
}
