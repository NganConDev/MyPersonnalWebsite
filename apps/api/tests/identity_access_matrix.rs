//! Feature 004 US2, T055 [V:B] (SC-002, FR-016): every documented identity route, tried at the
//! levels none, challenge, enrollment (from a password or a recovery code), full and recent, is allowed exactly at its contract level.
//! The route list comes from the OpenAPI document, so a new route without an entry here fails.
mod common;

use std::collections::BTreeMap;

use api::features::identity::sessions::{self, Level};
use axum::http::StatusCode;
use common::identity::*;
use common::*;
use serde_json::{Value, json};
use sqlx::PgPool;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Cred {
    None,
    Challenge,
    /// From a password alone, while no authenticator was verified.
    Enrollment,
    /// The enrollment session of a recovery-code sign-in.
    RecoveryEnrollment,
    Full,
    Recent,
}
const ALL: [Cred; 6] = [
    Cred::None,
    Cred::Challenge,
    Cred::Enrollment,
    Cred::RecoveryEnrollment,
    Cred::Full,
    Cred::Recent,
];

/// contracts/auth-api.md § Endpoints: which credentials each route accepts.
fn contract() -> BTreeMap<(&'static str, &'static str), &'static [Cred]> {
    use Cred::*;
    let public: &'static [Cred] = &ALL;
    let enrollment: &'static [Cred] = &[Enrollment, RecoveryEnrollment, Full, Recent];
    let full: &'static [Cred] = &[Full, Recent];
    BTreeMap::from([
        (("get", "/health/live"), public),
        (("get", "/health/ready"), public),
        (("get", "/auth/csrf"), public),
        // Feature 005 public reads (cms-api.md): anonymous, unchanged by any credential.
        (("get", "/public/portfolio"), public),
        (("get", "/public/projects/{slug}"), public),
        (("get", "/public/sitemap"), public),
        (("post", "/auth/sign-in"), public),
        (("get", "/auth/challenge"), &[Challenge][..]),
        (("post", "/auth/second-factor"), &[Challenge][..]),
        (("post", "/auth/sign-out"), enrollment),
        (("get", "/auth/session"), enrollment),
        // The owner here has a verified authenticator, so a full session must be recent and an
        // enrollment session must come from a recovery code.
        (
            ("post", "/auth/totp/enrollment"),
            &[RecoveryEnrollment, Recent][..],
        ),
        // Allowed means "not refused": with no pending secret it answers 404, never a denial.
        (
            ("get", "/auth/totp/enrollment"),
            &[RecoveryEnrollment, Recent][..],
        ),
        (
            ("post", "/auth/totp/enrollment/verify"),
            &[RecoveryEnrollment, Recent][..],
        ),
        (("get", "/owner/sessions"), full),
        // Allowed means "not refused": an unknown id answers 404, never a denial.
        (("delete", "/owner/sessions/{id}"), full),
        (("post", "/owner/sessions/revoke-others"), full),
        (("get", "/owner/security-events"), full),
        (("post", "/auth/reauthenticate"), full),
        (("get", "/owner/account"), full),
        (("put", "/owner/account/password"), &[Recent][..]),
        (("post", "/owner/account/recovery-codes"), &[Recent][..]),
        // Feature 005 owner media (cms-api.md § Owner): a full session. Allowed means "not
        // refused": an empty form answers 400 and an unknown id 404, never a denial.
        (("get", "/owner/media"), full),
        (("post", "/owner/media"), full),
        (("get", "/owner/media/{id}"), full),
        (("put", "/owner/media/{id}"), full),
        (("delete", "/owner/media/{id}"), full),
        (("post", "/owner/media/{id}/replace"), full),
        (("get", "/owner/media/{id}/raw/{variant}"), full),
        // Feature 005 owner portfolio: a full session (unknown ids and types answer 404).
        (("delete", "/owner/education/{id}"), full),
        (("delete", "/owner/experiences/{id}"), full),
        (("delete", "/owner/projects/{id}"), full),
        (("delete", "/owner/skill-groups/{id}"), full),
        (("delete", "/owner/social-profiles/{id}"), full),
        (("get", "/owner/contact"), full),
        (("get", "/owner/education"), full),
        (("get", "/owner/education/{id}"), full),
        (("get", "/owner/experiences"), full),
        (("get", "/owner/experiences/{id}"), full),
        (("get", "/owner/portfolio"), full),
        (("get", "/owner/profile"), full),
        (("get", "/owner/projects"), full),
        (("get", "/owner/projects/{id}"), full),
        (("get", "/owner/projects/{id}/preview"), full),
        (("get", "/owner/profile/preview"), full),
        (("get", "/owner/resumes"), full),
        (("get", "/owner/skill-groups"), full),
        (("get", "/owner/skill-groups/{id}"), full),
        (("get", "/owner/social-profiles"), full),
        (("get", "/owner/social-profiles/{id}"), full),
        (("post", "/owner/education"), full),
        (("post", "/owner/experiences"), full),
        (("post", "/owner/projects"), full),
        (("post", "/owner/skill-groups"), full),
        (("post", "/owner/social-profiles"), full),
        (("post", "/owner/{type}/publish"), full),
        (("post", "/owner/{type}/unpublish"), full),
        (("post", "/owner/{type}/{id}/archive"), full),
        (("post", "/owner/{type}/{id}/cancel-schedule"), full),
        (("post", "/owner/{type}/{id}/publish"), full),
        (("post", "/owner/{type}/{id}/restore"), full),
        (("post", "/owner/{type}/{id}/schedule"), full),
        (("post", "/owner/{type}/{id}/unpublish"), full),
        (("put", "/owner/contact"), full),
        (("put", "/owner/education/{id}"), full),
        (("put", "/owner/experiences/{id}"), full),
        (("put", "/owner/profile"), full),
        (("put", "/owner/projects/{id}"), full),
        (("put", "/owner/resumes/{locale}"), full),
        (("put", "/owner/skill-groups/{id}"), full),
        (("put", "/owner/social-profiles/{id}"), full),
        (("put", "/owner/social-profiles/order"), full),
        (("put", "/owner/experiences/order"), full),
        (("put", "/owner/education/order"), full),
        (("put", "/owner/skill-groups/order"), full),
        (("put", "/owner/projects/order"), full),
        (("put", "/owner/{type}/visibility"), full),
        (("put", "/owner/{type}/{id}/visibility"), full),
    ])
}

fn body_for(path: &str) -> Option<Value> {
    match path {
        "/auth/sign-in" => Some(json!({ "username": USERNAME, "password": "wrong-password-123" })),
        "/auth/second-factor" | "/auth/totp/enrollment/verify" => Some(json!({ "code": "000000" })),
        _ => None,
    }
}

/// A browser holding exactly one credential, and the CSRF token that goes with it.
async fn holder(
    pool: &PgPool,
    admin: &PgPool,
    cred: Cred,
    owner: uuid::Uuid,
    n: usize,
) -> (Browser, Option<String>) {
    // One peer per request (198.18.0.0/15, benchmarking range), so no source throttle interferes.
    let mut b = Browser::new(
        pool.clone(),
        &format!("198.18.{}.{}:4000", n / 250, n % 250 + 1),
    );
    let csrf = match cred {
        Cred::None => None,
        Cred::Challenge => {
            let r = b.sign_in(USERNAME, PASSWORD).await;
            assert_eq!(r.status, StatusCode::OK, "{}", r.text);
            b.jar.remove("nnk_csrf");
            Some(r.json()["csrfToken"].as_str().unwrap().to_owned())
        }
        Cred::Enrollment | Cred::RecoveryEnrollment | Cred::Full | Cred::Recent => {
            let level = if cred == Cred::Enrollment {
                Level::Enrollment
            } else {
                Level::Full
            };
            let s = if cred == Cred::RecoveryEnrollment {
                sessions::create_from_recovery(pool, owner, "192.0.2.1", "Test").await
            } else {
                sessions::create(pool, owner, level, "192.0.2.1", "Test").await
            }
            .unwrap();
            if cred == Cred::Recent {
                sqlx::query!(
                    "UPDATE sessions SET reauthenticated_at = now() WHERE id = $1",
                    s.id
                )
                .execute(admin)
                .await
                .unwrap();
            }
            b.jar
                .insert("nnk_session".into(), s.token.expose().to_owned());
            Some(sessions::csrf_token(s.token.expose()))
        }
    };
    (b, csrf)
}

const DENIALS: [&str; 4] = [
    "about:blank#unauthenticated",
    "about:blank#enrollment-required",
    "about:blank#reauthentication-required",
    "about:blank#csrf",
];

#[sqlx::test(migrations = false)]
async fn every_route_is_allowed_only_at_its_contract_level(admin: PgPool) {
    let pool = runtime_pool(&admin).await;
    let owner = provision(&pool, true).await;
    let doc: Value = serde_json::from_str(&api::openapi::json()).unwrap();
    let mut documented = Vec::new();
    for (path, ops) in doc["paths"].as_object().unwrap() {
        for method in ops.as_object().unwrap().keys() {
            documented.push((method.clone(), path.clone()));
        }
    }
    let contract = contract();
    for (m, p) in &documented {
        assert!(
            contract.contains_key(&(m.as_str(), p.as_str())),
            "no contract level for {m} {p}"
        );
    }

    let mut n = 0;
    for ((method, path), allowed) in &contract {
        for cred in ALL {
            n += 1;
            // Keep throttles out of the way: this test is about access levels only.
            sqlx::query!("UPDATE owner SET failed_attempts = 0, next_attempt_at = NULL")
                .execute(&admin)
                .await
                .unwrap();
            sqlx::query!("DELETE FROM auth_throttle")
                .execute(&admin)
                .await
                .unwrap();
            let (mut b, csrf) = holder(&pool, &admin, cred, owner, n).await;
            let csrf = if *path == "/auth/sign-in" {
                Some(b.csrf().await)
            } else {
                csrf
            };
            let before = sqlx::query_scalar!(
                r#"SELECT COALESCE(sum(attempts), 0)::int AS "n!" FROM auth_challenges"#
            )
            .fetch_one(&admin)
            .await
            .unwrap();
            let target = path
                .replace("{id}", &uuid::Uuid::new_v4().to_string())
                .replace("{variant}", "original")
                // Singleton routes (`/owner/{type}/publish`) take profile; item routes projects.
                .replace(
                    "{type}",
                    if path.matches('/').count() == 3 {
                        "profile"
                    } else {
                        "projects"
                    },
                )
                .replace("{locale}", "en");
            let r = b
                .request(
                    &method.to_uppercase(),
                    &target,
                    body_for(path),
                    csrf.as_deref(),
                )
                .await;
            let kind = r.json()["type"].as_str().unwrap_or("").to_owned();
            let granted = if *path == "/auth/second-factor" {
                // Refusals are deliberately identical here; access shows as a spent attempt.
                let after = sqlx::query_scalar!(
                    r#"SELECT COALESCE(sum(attempts), 0)::int AS "n!" FROM auth_challenges"#
                )
                .fetch_one(&admin)
                .await
                .unwrap();
                after > before
            } else {
                !DENIALS.contains(&kind.as_str()) && r.status != StatusCode::METHOD_NOT_ALLOWED
            };
            assert_eq!(
                granted,
                allowed.contains(&cred),
                "{method} {path} with {cred:?}: {} {}",
                r.status,
                r.text
            );
        }
    }
}
