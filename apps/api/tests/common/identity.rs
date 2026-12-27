//! Identity test helpers: a provisioned owner with a known TOTP secret, and a cookie-keeping
//! browser that talks to the app through a fixed TCP peer, like Caddy-fronted traffic.

use std::collections::BTreeMap;

use api::features::identity::password::{self, Hasher};
use api::features::identity::{owner, totp};
use axum::Router;
use axum::body::Body;
use axum::http::{HeaderMap, Request, StatusCode};
use serde_json::Value;
use sqlx::PgPool;
use uuid::Uuid;

use super::{identity, send, state, with_peer};

pub const USERNAME: &str = "owner.test";
pub const PASSWORD: &str = "tide-lantern-orbit-42";
/// The test-only TOTP secret (never used outside tests).
pub const SECRET: &[u8; 20] = b"nnk-test-totp-secret";
pub const ORIGIN: &str = "http://localhost:8080";

/// Creates the owner, optionally with a verified authenticator using [`SECRET`].
pub async fn provision(pool: &PgPool, with_totp: bool) -> Uuid {
    let id = owner::create(pool, USERNAME, PASSWORD).await.unwrap();
    if with_totp {
        let sealed = totp::seal(&identity().totp_key, id, SECRET).unwrap();
        sqlx::query!(
            r#"INSERT INTO owner_totp (owner_id, state, secret_ciphertext, nonce, key_id,
                                       created_at, verified_at)
               VALUES ($1, 'verified', $2, $3, $4, now(), now())"#,
            id,
            sealed.ciphertext,
            &sealed.nonce[..],
            sealed.key_id,
        )
        .execute(pool)
        .await
        .unwrap();
    }
    id
}

/// Test-only: a hash of [`PASSWORD`] made with weaker parameters, as an earlier release might
/// have, so the next sign-in upgrades it. The password itself has not changed.
pub async fn store_weak_hash(admin: &PgPool) {
    use argon2::password_hash::PasswordHasher;
    let params = argon2::Params::new(8, 1, 1, None).unwrap();
    let weak = argon2::Argon2::new(argon2::Algorithm::Argon2id, argon2::Version::V0x13, params)
        .hash_password_with_salt(PASSWORD.as_bytes(), &[7; 16])
        .unwrap()
        .to_string();
    assert_eq!(
        password::verify(PASSWORD, &weak),
        password::Verification::Match { needs_rehash: true }
    );
    sqlx::query!("UPDATE owner SET password_hash = $1", weak)
        .execute(admin)
        .await
        .unwrap();
}

/// A hasher whose only permit is taken: a request that reaches its password check has read the
/// stored hash and waits there, until the sender is used or dropped.
pub async fn held_hasher() -> (Hasher, std::sync::mpsc::Sender<()>) {
    let hasher = Hasher::new(1, std::time::Duration::from_secs(60));
    let (release, wait) = std::sync::mpsc::channel::<()>();
    let (started, running) = tokio::sync::oneshot::channel();
    let holder = hasher.clone();
    tokio::spawn(async move {
        holder
            .run(move || {
                let _ = started.send(());
                let _ = wait.recv();
            })
            .await
    });
    running.await.unwrap();
    (hasher, release)
}

/// Waits until an attempt later than `after` has read the stored hash (its account reservation
/// is committed); returns when that was.
pub async fn until_reserved(
    admin: &PgPool,
    after: Option<time::OffsetDateTime>,
) -> Option<time::OffsetDateTime> {
    for _ in 0..500 {
        let at = sqlx::query_scalar!("SELECT next_attempt_at FROM owner")
            .fetch_one(admin)
            .await
            .unwrap();
        if at.is_some() && at != after {
            return at;
        }
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
    panic!("no attempt reached the password check");
}

fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs()
}

/// The code for the step `offset` steps from now.
pub fn code(offset: i64) -> String {
    let t = (now() as i64 + offset * 30) as u64;
    totp::code_at(SECRET, t).unwrap()
}

/// A code that is wrong for every accepted step.
pub fn wrong_code() -> String {
    let near: Vec<String> = (-2..=2).map(code).collect();
    (0..1_000_000)
        .map(|n| format!("{n:06}"))
        .find(|c| !near.contains(c))
        .unwrap()
}

#[derive(Debug)]
pub struct Reply {
    pub status: StatusCode,
    pub headers: HeaderMap,
    pub text: String,
}

impl Reply {
    pub fn json(&self) -> Value {
        serde_json::from_str(&self.text).unwrap_or(Value::Null)
    }
    /// The body without its per-request id, for comparing refusals.
    pub fn generic(&self) -> Value {
        let mut v = self.json();
        if let Some(o) = v.as_object_mut() {
            o.remove("request_id");
        }
        v
    }
    pub fn set_cookies(&self) -> Vec<String> {
        self.headers
            .get_all("set-cookie")
            .iter()
            .map(|v| v.to_str().unwrap().to_owned())
            .collect()
    }
}

#[derive(Clone)]
pub struct Browser {
    pub app: Router,
    pub jar: BTreeMap<String, String>,
    pub origin: Option<String>,
}

impl Browser {
    /// Like [`Browser::new`], with password checks going through `hasher`.
    pub fn with_hasher(pool: PgPool, peer: &str, hasher: Hasher) -> Self {
        let settings = api::features::identity::Settings {
            hasher,
            ..identity()
        };
        Self::with_settings(pool, peer, settings)
    }

    /// A browser of an app built with `settings`.
    pub fn with_settings(
        pool: PgPool,
        peer: &str,
        settings: api::features::identity::Settings,
    ) -> Self {
        Self {
            app: with_peer(api::build_app(api::AppState::new(pool, settings)), peer),
            jar: BTreeMap::new(),
            origin: Some(ORIGIN.to_owned()),
        }
    }

    pub fn new(pool: PgPool, peer: &str) -> Self {
        Self {
            app: with_peer(api::build_app(state(pool)), peer),
            jar: BTreeMap::new(),
            origin: Some(ORIGIN.to_owned()),
        }
    }

    pub async fn request(
        &mut self,
        method: &str,
        path: &str,
        body: Option<Value>,
        csrf: Option<&str>,
    ) -> Reply {
        let mut b = Request::builder()
            .method(method)
            .uri(format!("/api/v1{path}"));
        if !self.jar.is_empty() {
            let cookie = self
                .jar
                .iter()
                .map(|(k, v)| format!("{k}={v}"))
                .collect::<Vec<_>>()
                .join("; ");
            b = b.header("cookie", cookie);
        }
        if let Some(o) = &self.origin {
            b = b.header("origin", o);
        }
        if let Some(c) = csrf {
            b = b.header("x-csrf-token", c);
        }
        let req = match body {
            Some(v) => b
                .header("content-type", "application/json")
                .body(Body::from(v.to_string())),
            None => b.body(Body::empty()),
        }
        .unwrap();
        let res = send(self.app.clone(), req).await;
        let status = res.status();
        let headers = res.headers().clone();
        let text = super::body_text(res).await;
        let reply = Reply {
            status,
            headers,
            text,
        };
        for c in reply.set_cookies() {
            let pair = c.split(';').next().unwrap();
            let (k, v) = pair.split_once('=').unwrap();
            if v.is_empty() || c.contains("Max-Age=0") {
                self.jar.remove(k);
            } else {
                self.jar.insert(k.to_owned(), v.to_owned());
            }
        }
        reply
    }

    /// `GET /auth/csrf`: the pre-sign-in token.
    pub async fn csrf(&mut self) -> String {
        let r = self.request("GET", "/auth/csrf", None, None).await;
        assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.text);
        r.headers["x-csrf-token"].to_str().unwrap().to_owned()
    }

    pub async fn sign_in(&mut self, username: &str, password: &str) -> Reply {
        let token = self.csrf().await;
        let body = serde_json::json!({ "username": username, "password": password });
        self.request("POST", "/auth/sign-in", Some(body), Some(&token))
            .await
    }

    pub async fn second_factor(&mut self, code: &str, csrf: &str) -> Reply {
        let body = serde_json::json!({ "code": code });
        self.request("POST", "/auth/second-factor", Some(body), Some(csrf))
            .await
    }

    /// Password then code; returns the session's CSRF token.
    pub async fn sign_in_fully(&mut self) -> String {
        let r = self.sign_in(USERNAME, PASSWORD).await;
        assert_eq!(r.status, StatusCode::OK, "{}", r.text);
        let csrf = r.json()["csrfToken"].as_str().unwrap().to_owned();
        let r = self.second_factor(&code(0), &csrf).await;
        assert_eq!(r.status, StatusCode::OK, "{}", r.text);
        self.session_csrf().await
    }

    pub async fn session_csrf(&mut self) -> String {
        let r = self.request("GET", "/auth/session", None, None).await;
        assert_eq!(r.status, StatusCode::OK, "{}", r.text);
        r.json()["csrfToken"].as_str().unwrap().to_owned()
    }
}
