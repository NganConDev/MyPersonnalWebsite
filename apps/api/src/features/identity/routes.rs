//! Identity routes (contracts/auth-api.md). Every decision is made here, in Rust (R1): the web
//! app only forwards. Each handler states its access level through its extractors; a handler
//! with none is public.
//!
//! Order on credential steps (R6): CSRF, then the source reservation, then the account (and
//! challenge) reservation, then hashing off the runtime with no connection held, then one short
//! statement or transaction to record the result. Transactions that touch sessions or credentials
//! begin with the identity lock (`lock.rs`, R21).

use axum::Json;
use axum::extract::State;
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{AppendHeaders, IntoResponse, Response};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use super::events::{self, Details, Event, EventType, Outcome, Step, ThrottleScope};
use super::extract::{self, Client, JsonBody, Session, level};
use super::sessions::{self, CookieKind, EndReason, Level, NewToken};
use super::{challenge, lock, owner, password, recovery, throttle, totp};
use crate::AppState;
use crate::core::error::{ApiError, Problem};

/// Bodies of authentication requests are at most 4 KiB (R6).
pub const BODY_LIMIT: usize = 4 * 1024;

pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(csrf))
        .routes(routes!(sign_in))
        .routes(routes!(challenge_view))
        .routes(routes!(second_factor))
        .routes(routes!(sign_out))
        .routes(routes!(session))
        .routes(routes!(enrollment_view, enrollment_start))
        .routes(routes!(enrollment_verify))
        .routes(routes!(reauthenticate))
}

/// `Cache-Control: no-store` and `Pragma: no-cache` on every `/auth` and `/owner` response,
/// errors included, even 404 and 405 from the global fallbacks (R19, contracts § Conventions).
pub async fn no_store(req: axum::extract::Request, next: axum::middleware::Next) -> Response {
    let path = req.uri().path();
    let sensitive = ["/api/v1/auth", "/api/v1/owner"]
        .iter()
        .any(|p| path == *p || path.starts_with(&format!("{p}/")));
    let mut res = next.run(req).await;
    if !sensitive {
        return res;
    }
    let h = res.headers_mut();
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    h.insert(header::PRAGMA, HeaderValue::from_static("no-cache"));
    res
}

fn internal(context: &'static str) -> impl FnOnce(sqlx::Error) -> ApiError {
    move |e| ApiError::internal(context, e)
}

fn set_cookie(value: String) -> (header::HeaderName, String) {
    (header::SET_COOKIE, value)
}

/// A CSRF refusal before any session exists. Every request is refused, but the
/// `csrf_rejected` event is written at most once per source and throttle window (security
/// review F1): these paths run before any reservation, so they must not let a flood of
/// unauthenticated requests fill the append-only log.
async fn refuse_csrf(state: &AppState, client: &Client, why: extract::CsrfFailure) -> ApiError {
    let key = throttle::event_key("csrf", &extract::source_key(client.ip));
    match throttle::first_in_window(&state.pool, &key, throttle::SOURCE_WINDOW).await {
        Ok(false) => {}
        // Record when the cap cannot be read: the refusal stands either way.
        Ok(true) | Err(_) => {
            let event = Event::new(EventType::CsrfRejected, Outcome::Failure)
                .client(&client.source, &client.browser)
                .details(Details {
                    csrf: Some(why),
                    ..Details::default()
                });
            events::record_or_log(&state.pool, &event).await;
        }
    }
    ApiError::Csrf
}

/// The source reservation, with its one `rate_limited` event per window.
async fn reserve_source(state: &AppState, client: &Client) -> Result<(), ApiError> {
    let key = extract::source_key(client.ip);
    match throttle::reserve_source(&state.pool, &key)
        .await
        .map_err(internal("source throttle"))?
    {
        throttle::Source::Allowed => Ok(()),
        throttle::Source::Limited { retry_after, first } => {
            let retry_after_secs = throttle::retry_after_secs(retry_after);
            if first {
                let event = Event::new(EventType::RateLimited, Outcome::Failure)
                    .client(&client.source, &client.browser)
                    .details(Details {
                        scope: Some(ThrottleScope::Source),
                        retry_after_secs: Some(retry_after_secs),
                        ..Details::default()
                    });
                events::record_or_log(&state.pool, &event).await;
            }
            Err(ApiError::RateLimited { retry_after_secs })
        }
    }
}

/// The account reservation. `Ok(None)`: no owner is provisioned.
async fn reserve_account(
    state: &AppState,
    client: &Client,
) -> Result<Option<owner::Credentials>, ApiError> {
    match owner::reserve(&state.pool)
        .await
        .map_err(internal("account throttle"))?
    {
        owner::Reservation::Go(c) => Ok(c),
        owner::Reservation::Wait(wait) => {
            let retry_after_secs = throttle::retry_after_secs(wait.duration);
            // FR-028 "rate limit triggered" (security review F4): once per gap or pause.
            let first = match wait.until {
                Some(until) => {
                    throttle::first_for(&state.pool, throttle::ACCOUNT_EVENT_KEY, until).await
                }
                None => Ok(false),
            };
            if let Err(e) = &first {
                tracing::error!(error = crate::core::db::error_kind(e), "account event cap");
            }
            if matches!(first, Ok(true)) {
                let scope = if wait.ceiling {
                    ThrottleScope::Ceiling
                } else {
                    ThrottleScope::Account
                };
                let event = Event::new(EventType::RateLimited, Outcome::Failure)
                    .client(&client.source, &client.browser)
                    .details(Details {
                        scope: Some(scope),
                        retry_after_secs: Some(retry_after_secs),
                        ..Details::default()
                    });
                events::record_or_log(&state.pool, &event).await;
            }
            Err(ApiError::RateLimited { retry_after_secs })
        }
    }
}

async fn busy(state: &AppState, client: &Client) -> ApiError {
    let event = Event::new(EventType::HashCapacityExceeded, Outcome::Failure)
        .client(&client.source, &client.browser);
    events::record_or_log(&state.pool, &event).await;
    ApiError::Busy {
        retry_after_secs: 2,
    }
}

/// A failed credential step: the account counters, the event, and the generic `401`.
async fn fail(state: &AppState, client: &Client, kind: EventType, step: Step) -> ApiError {
    let tripped = match owner::record_failure(&state.pool).await {
        Ok(t) => t,
        Err(e) => return ApiError::internal("account failure", e),
    };
    let event = Event::new(kind, Outcome::Failure)
        .client(&client.source, &client.browser)
        .details(Details {
            step: Some(step),
            ..Details::default()
        });
    events::record_or_log(&state.pool, &event).await;
    if tripped {
        let event = Event::new(EventType::RateLimited, Outcome::Failure)
            .client(&client.source, &client.browser)
            .details(Details {
                scope: Some(ThrottleScope::Ceiling),
                retry_after_secs: Some(throttle::CEILING_PAUSE.as_secs()),
                ..Details::default()
            });
        events::record_or_log(&state.pool, &event).await;
    }
    ApiError::AuthFailed
}

/// A new recovery batch (R8) and its Argon2id hashes, made off the runtime with no connection
/// held. The plain codes are returned once, to be shown once.
async fn new_recovery_batch(
    state: &AppState,
    client: &Client,
) -> Result<(Vec<recovery::NewCode>, Vec<(String, String)>), ApiError> {
    let codes = recovery::generate_batch().map_err(|e| ApiError::internal("recovery codes", e))?;
    let secrets: Vec<(String, String)> = codes
        .iter()
        .map(|c| (c.lookup.clone(), c.secret().to_owned()))
        .collect();
    match state
        .identity
        .hasher
        .run(move || {
            secrets
                .into_iter()
                .map(|(lookup, secret)| password::hash(&secret).map(|h| (lookup, h)))
                .collect::<Result<Vec<_>, _>>()
        })
        .await
    {
        Ok(Ok(h)) => Ok((codes, h)),
        Ok(Err(e)) => Err(ApiError::internal("recovery hash", e)),
        Err(password::Saturated) => Err(busy(state, client).await),
    }
}

/// The code checked against the verified authenticator: `Some(step)` when it matches. A secret
/// that cannot be opened fails closed with a `totp_decrypt_failed` event (R18).
async fn verified_step(
    state: &AppState,
    client: &Client,
    owner_id: uuid::Uuid,
    code: &str,
) -> Result<Option<u64>, ApiError> {
    let Some(stored) = totp::stored(&state.pool, owner_id)
        .await
        .map_err(internal("totp lookup"))?
    else {
        return Ok(None);
    };
    let Ok(secret) = totp::open(
        &state.identity.totp_key,
        owner_id,
        &stored.secret_ciphertext,
        &stored.nonce,
        &stored.key_id,
    ) else {
        let event = Event::new(EventType::TotpDecryptFailed, Outcome::Failure)
            .client(&client.source, &client.browser);
        events::record_or_log(&state.pool, &event).await;
        return Ok(None);
    };
    let now = time::OffsetDateTime::now_utc().unix_timestamp().max(0) as u64;
    Ok(totp::check(&secret, code, now))
}

/// Begins an identity transaction for a session that is still live once the lock is held. One
/// that a concurrent request ended or rotated is `401`: it must not end other sessions.
async fn begin_as(
    state: &AppState,
    live: &sessions::Live,
) -> Result<sqlx::Transaction<'static, sqlx::Postgres>, ApiError> {
    let mut tx = lock::begin(&state.pool, state.identity.lock_wait)
        .await
        .map_err(internal("begin"))?;
    if sessions::not_ended(&mut *tx, live.id)
        .await
        .map_err(internal("session recheck"))?
    {
        Ok(tx)
    } else {
        Err(ApiError::Unauthenticated)
    }
}

/// Rotates the current session in `tx` (R3), keeping its absolute expiry. A session that a
/// concurrent request already rotated or revoked is `401`.
async fn rotate_current(
    tx: &mut sqlx::PgConnection,
    session_live: &sessions::Live,
    owner_id: uuid::Uuid,
    client: &Client,
) -> Result<sessions::Issued, ApiError> {
    match sessions::rotate(
        tx,
        session_live,
        owner_id,
        Level::Full,
        true,
        &client.source,
        &client.browser,
    )
    .await
    {
        Ok(i) => Ok(i),
        Err(sessions::CreateError::Database(sqlx::Error::RowNotFound)) => {
            Err(ApiError::Unauthenticated)
        }
        Err(e) => Err(ApiError::internal("session rotate", e)),
    }
}

// --- GET /auth/csrf -------------------------------------------------------------------------------

/// Issues the pre-sign-in double-submit token (R7): set as a cookie and echoed in `X-CSRF-Token`.
#[utoipa::path(
    get,
    path = "/csrf",
    operation_id = "getSignInCsrf",
    tag = "auth",
    responses(
        (status = 204, description = "Token set in the cookie and echoed in the X-CSRF-Token header",
            headers(("x-csrf-token" = String, description = "The token to send back"))),
        (status = "default", description = "Error", body = Problem, content_type = "application/problem+json"),
    )
)]
async fn csrf(State(state): State<AppState>) -> Result<Response, ApiError> {
    let token = NewToken::generate().map_err(|e| ApiError::internal("csrf token", e))?;
    let cookie = sessions::set_cookie(
        CookieKind::Csrf,
        state.identity.secure_cookies,
        token.expose(),
    );
    let mut res = (StatusCode::NO_CONTENT, AppendHeaders([set_cookie(cookie)])).into_response();
    res.headers_mut().insert(
        extract::X_CSRF_TOKEN,
        HeaderValue::from_str(token.expose()).map_err(|e| ApiError::internal("csrf header", e))?,
    );
    Ok(res)
}

// --- POST /auth/sign-in ---------------------------------------------------------------------------

#[derive(Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct SignInRequest {
    pub username: String,
    pub password: String,
}

impl std::fmt::Debug for SignInRequest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("SignInRequest(***)")
    }
}

#[derive(Debug, Clone, Copy, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum SignInNext {
    SecondFactor,
    Enroll,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct SignInResponse {
    pub next: SignInNext,
    /// The challenge's CSRF token for the code step (R7). Present with `second_factor`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub csrf_token: Option<String>,
}

/// Step 1: username and password. Every failure is the same `401` (FR-005).
#[utoipa::path(
    post,
    path = "/sign-in",
    operation_id = "signIn",
    tag = "auth",
    request_body = SignInRequest,
    params(("x-csrf-token" = String, Header, description = "The pre-sign-in token from GET /auth/csrf")),
    responses(
        (status = 200, description = "Password accepted: a challenge or an enrollment session", body = SignInResponse),
        (status = 401, description = "Authentication failed", body = Problem, content_type = "application/problem+json"),
        (status = 403, description = "CSRF or Origin check failed", body = Problem, content_type = "application/problem+json"),
        (status = 413, description = "Body over 4 KiB", body = Problem, content_type = "application/problem+json"),
        (status = 429, description = "Rate limited; see Retry-After", body = Problem, content_type = "application/problem+json"),
        (status = 503, description = "Busy: hashing capacity saturated or a lock wait timed out; see Retry-After", body = Problem, content_type = "application/problem+json"),
        (status = "default", description = "Error", body = Problem, content_type = "application/problem+json"),
    )
)]
async fn sign_in(
    State(state): State<AppState>,
    client: Client,
    headers: HeaderMap,
    JsonBody(body): JsonBody<SignInRequest>,
) -> Result<Response, ApiError> {
    let secure = state.identity.secure_cookies;
    if let Err(why) = extract::check_double_submit(
        &headers,
        &state.identity.site_origin,
        sessions::cookie_name(CookieKind::Csrf, secure),
    ) {
        return Err(refuse_csrf(&state, &client, why).await);
    }
    reserve_source(&state, &client).await?;
    let account = reserve_account(&state, &client).await?;

    // An unknown or malformed username is checked against the dummy hash: the same work (FR-004).
    let wanted = owner::normalize_username(&body.username);
    let matched = account.filter(|a| wanted.as_deref() == Some(a.username.as_str()));
    let stored = matched.as_ref().map(|a| a.password_hash.clone());
    let candidate = body.password;
    let verdict = match state
        .identity
        .hasher
        .verify(candidate.clone(), stored)
        .await
    {
        Ok(v) => v,
        Err(password::Saturated) => return Err(busy(&state, &client).await),
    };
    let (owner, needs_rehash) = match (verdict, matched) {
        (password::Verification::Match { needs_rehash }, Some(owner)) => (owner, needs_rehash),
        _ => return Err(fail(&state, &client, EventType::PasswordFailed, Step::SignIn).await),
    };
    if needs_rehash
        && let Ok(Ok(hash)) = state
            .identity
            .hasher
            .run(move || password::hash(&password::normalize(&candidate)))
            .await
    {
        owner::update_hash(&state.pool, owner.id, &owner.password_hash, &hash)
            .await
            .map_err(internal("rehash"))?;
    }

    // Decided under the identity lock: a password change, reset or enrollment finishing now either
    // ends what is made here or is already seen, so nothing earned from a password outlives it.
    let mut tx = lock::begin(&state.pool, state.identity.lock_wait)
        .await
        .map_err(internal("begin"))?;
    if !owner::password_unchanged(&mut *tx, &owner)
        .await
        .map_err(internal("password recheck"))?
    {
        // The password checked above is no longer the owner's: a wrong password.
        tx.rollback().await.map_err(internal("rollback"))?;
        return Err(fail(&state, &client, EventType::PasswordFailed, Step::SignIn).await);
    }
    let verified = totp::has_verified(&mut *tx, owner.id)
        .await
        .map_err(internal("totp lookup"))?;
    if !verified {
        // FR-002: no authenticator yet, so the password opens a 10-minute enrollment session.
        let issued = sessions::create(
            &mut *tx,
            owner.id,
            Level::Enrollment,
            &client.source,
            &client.browser,
        )
        .await
        .map_err(|e| ApiError::internal("session create", e))?;
        owner::record_success(&mut *tx)
            .await
            .map_err(internal("account success"))?;
        throttle::clear_source(&mut *tx, &extract::source_key(client.ip))
            .await
            .map_err(internal("source clear"))?;
        let event = Event::new(EventType::SignInSucceeded, Outcome::Success)
            .session(issued.id)
            .client(&client.source, &client.browser)
            .details(Details {
                step: Some(Step::SignIn),
                ..Details::default()
            });
        events::record(&mut *tx, &event)
            .await
            .map_err(internal("event"))?;
        tx.commit().await.map_err(internal("commit"))?;
        let cookie = sessions::set_cookie(CookieKind::Session, secure, issued.token.expose());
        let body = SignInResponse {
            next: SignInNext::Enroll,
            csrf_token: None,
        };
        return Ok((AppendHeaders([set_cookie(cookie)]), Json(body)).into_response());
    }

    let issued = challenge::create(&mut *tx, &client.source, &client.browser)
        .await
        .map_err(|e| ApiError::internal("challenge create", e))?;
    tx.commit().await.map_err(internal("commit"))?;
    let cookie = sessions::set_cookie(CookieKind::Challenge, secure, issued.token.expose());
    let body = SignInResponse {
        next: SignInNext::SecondFactor,
        csrf_token: Some(sessions::csrf_token(issued.token.expose())),
    };
    Ok((AppendHeaders([set_cookie(cookie)]), Json(body)).into_response())
}

// --- GET /auth/challenge ---------------------------------------------------------------------------

/// The pending code step, so the sign-in page can render its form after a redirect.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ChallengeView {
    /// The challenge's CSRF token for the code form (R7). Secret-bearing: `no-store` body only.
    pub csrf_token: String,
}

/// Level `challenge`: a usable challenge cookie. Grants nothing but this view and the code step.
#[utoipa::path(
    get,
    path = "/challenge",
    operation_id = "getChallenge",
    tag = "auth",
    responses(
        (status = 200, description = "A usable challenge", body = ChallengeView),
        (status = 401, description = "No usable challenge", body = Problem, content_type = "application/problem+json"),
        (status = "default", description = "Error", body = Problem, content_type = "application/problem+json"),
    )
)]
async fn challenge_view(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<ChallengeView>, ApiError> {
    let name = sessions::cookie_name(CookieKind::Challenge, state.identity.secure_cookies);
    let raw = sessions::read_cookie(&headers, name).ok_or(ApiError::Unauthenticated)?;
    let hash = sessions::hash_presented(raw).ok_or(ApiError::Unauthenticated)?;
    match challenge::find(&state.pool, &hash)
        .await
        .map_err(internal("challenge lookup"))?
    {
        Some(found) if found.usable => Ok(Json(ChallengeView {
            csrf_token: sessions::csrf_token(raw),
        })),
        _ => Err(ApiError::Unauthenticated),
    }
}

// --- POST /auth/second-factor ---------------------------------------------------------------------

#[derive(Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct SecondFactorRequest {
    /// Six digits from the authenticator.
    #[serde(default)]
    pub code: Option<String>,
    /// Or one recovery code (FR-021), which gives an enrollment session.
    #[serde(default, rename = "recoveryCode")]
    pub recovery_code: Option<String>,
}

impl std::fmt::Debug for SecondFactorRequest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("SecondFactorRequest(***)")
    }
}

#[derive(Debug, Clone, Copy, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum SecondFactorNext {
    Workspace,
    /// Signed in with a recovery code: set up a new authenticator first.
    Enroll,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct SecondFactorResponse {
    pub next: SecondFactorNext,
}

/// Step 2: a TOTP code against the challenge. Success starts a full session with a new token and
/// consumes the challenge.
#[utoipa::path(
    post,
    path = "/second-factor",
    operation_id = "secondFactor",
    tag = "auth",
    request_body = SecondFactorRequest,
    params(("x-csrf-token" = String, Header, description = "The challenge's token from the sign-in response")),
    responses(
        (status = 200, description = "Signed in", body = SecondFactorResponse),
        (status = 401, description = "Authentication failed", body = Problem, content_type = "application/problem+json"),
        (status = 403, description = "CSRF or Origin check failed", body = Problem, content_type = "application/problem+json"),
        (status = 413, description = "Body over 4 KiB", body = Problem, content_type = "application/problem+json"),
        (status = 429, description = "Rate limited; see Retry-After", body = Problem, content_type = "application/problem+json"),
        (status = 503, description = "Busy: a lock wait timed out; see Retry-After", body = Problem, content_type = "application/problem+json"),
        (status = "default", description = "Error", body = Problem, content_type = "application/problem+json"),
    )
)]
async fn second_factor(
    State(state): State<AppState>,
    client: Client,
    headers: HeaderMap,
    JsonBody(body): JsonBody<SecondFactorRequest>,
) -> Result<Response, ApiError> {
    let secure = state.identity.secure_cookies;
    let raw = sessions::read_cookie(
        &headers,
        sessions::cookie_name(CookieKind::Challenge, secure),
    )
    .ok_or(ApiError::AuthFailed)?;
    let hash = sessions::hash_presented(raw).ok_or(ApiError::AuthFailed)?;
    let Some(found) = challenge::find(&state.pool, &hash)
        .await
        .map_err(internal("challenge lookup"))?
    else {
        return Err(ApiError::AuthFailed);
    };
    if let Err(why) = extract::check_csrf(&headers, &state.identity.site_origin, &found.csrf_hash) {
        return Err(refuse_csrf(&state, &client, why).await);
    }
    if body.code.is_some() == body.recovery_code.is_some() {
        return Err(ApiError::BadRequest);
    }
    if !found.usable {
        // Before any reservation, so recorded once per challenge, like an expired session.
        if found.expired
            && let Err(e) =
                challenge::take_expired(&state.pool, found.id, &client.source, &client.browser)
                    .await
        {
            tracing::error!(
                error = crate::core::db::error_kind(&e),
                "challenge expiry not recorded"
            );
        }
        return Err(ApiError::AuthFailed);
    }
    reserve_source(&state, &client).await?;
    // The account before the challenge (security review F16): a refusal by the account gap must
    // not spend one of the challenge's five attempts.
    let Some(owner) = reserve_account(&state, &client).await? else {
        return Err(ApiError::AuthFailed);
    };
    let Some(attempt) = challenge::reserve(&state.pool, found.id)
        .await
        .map_err(internal("challenge reserve"))?
    else {
        return Err(ApiError::AuthFailed);
    };

    // A six-digit code, or a recovery code (FR-021): proof of the second factor.
    let proof = match &body.recovery_code {
        None => {
            let code = body.code.as_deref().unwrap_or("");
            let accepted = match totp::stored(&state.pool, owner.id)
                .await
                .map_err(internal("totp lookup"))?
            {
                None => None,
                Some(stored) => {
                    let secret = match totp::open(
                        &state.identity.totp_key,
                        owner.id,
                        &stored.secret_ciphertext,
                        &stored.nonce,
                        &stored.key_id,
                    ) {
                        Ok(s) => s,
                        Err(_) => {
                            // Fail closed (R18): a wrong key or tampered row never verifies.
                            let event = Event::new(EventType::TotpDecryptFailed, Outcome::Failure)
                                .client(&client.source, &client.browser);
                            events::record_or_log(&state.pool, &event).await;
                            return Err(ApiError::AuthFailed);
                        }
                    };
                    let now = time::OffsetDateTime::now_utc().unix_timestamp().max(0) as u64;
                    totp::check(&secret, code, now)
                }
            };

            Proof::Code(accepted)
        }
        Some(raw) => {
            // The same Argon2 work whether or not the lookup exists (FR-004).
            let presented = recovery::parse(raw);
            let candidate = match &presented {
                Some(p) => recovery::find_unused(&state.pool, owner.id, &p.lookup)
                    .await
                    .map_err(internal("recovery lookup"))?,
                None => None,
            };
            let secret = presented.map(|p| p.secret).unwrap_or_default();
            let stored = candidate.as_ref().map(|c| c.secret_hash.clone());
            let verdict = match state.identity.hasher.verify(secret, stored).await {
                Ok(v) => v,
                Err(password::Saturated) => return Err(busy(&state, &client).await),
            };
            Proof::Recovery(match (verdict, candidate) {
                (password::Verification::Match { .. }, Some(c)) => Some(c.id),
                _ => None,
            })
        }
    };
    let by_recovery = matches!(proof, Proof::Recovery(_));
    let step = if by_recovery {
        Step::RecoveryCode
    } else {
        Step::SecondFactor
    };
    if matches!(proof, Proof::Code(None) | Proof::Recovery(None)) {
        // Refused without waiting for the identity lock.
        return Err(code_failed(&state, &client, step, attempt).await);
    }

    let mut tx = lock::begin(&state.pool, state.identity.lock_wait)
        .await
        .map_err(internal("begin"))?;
    let fresh = match proof {
        Proof::Code(Some(at)) => totp::use_step(&mut *tx, owner.id, at)
            .await
            .map_err(internal("totp step"))?,
        Proof::Recovery(Some(id)) => recovery::mark_used(&mut *tx, id)
            .await
            .map_err(internal("recovery redeem"))?,
        _ => false,
    };
    if !fresh
        || !challenge::consume(&mut *tx, found.id)
            .await
            .map_err(internal("challenge consume"))?
    {
        tx.rollback().await.map_err(internal("rollback"))?;
        return Err(code_failed(&state, &client, step, attempt).await);
    }
    // FR-027: a recovery code gives an enrollment session only, and every other session ends.
    let (source, browser) = (&client.source, &client.browser);
    let issued = if by_recovery {
        sessions::create_from_recovery(&mut *tx, owner.id, source, browser).await
    } else {
        sessions::create(&mut *tx, owner.id, Level::Full, source, browser).await
    }
    .map_err(|e| ApiError::internal("session create", e))?;
    if by_recovery {
        sessions::revoke_others(&mut *tx, issued.id, EndReason::RecoveryUsed)
            .await
            .map_err(internal("revoke others"))?;
    }
    owner::record_success(&mut *tx)
        .await
        .map_err(internal("account success"))?;
    throttle::clear_source(&mut *tx, &extract::source_key(client.ip))
        .await
        .map_err(internal("source clear"))?;
    let event = Event::new(EventType::SignInSucceeded, Outcome::Success)
        .session(issued.id)
        .client(&client.source, &client.browser)
        .details(Details {
            step: Some(step),
            ..Details::default()
        });
    events::record(&mut *tx, &event)
        .await
        .map_err(internal("event"))?;
    if by_recovery {
        let left = recovery::remaining(&mut *tx, owner.id)
            .await
            .map_err(internal("recovery remaining"))?;
        let event = Event::new(EventType::RecoveryCodeUsed, Outcome::Success)
            .session(issued.id)
            .client(&client.source, &client.browser)
            .details(Details {
                recovery_codes_remaining: Some(left),
                ..Details::default()
            });
        events::record(&mut *tx, &event)
            .await
            .map_err(internal("event"))?;
    }
    tx.commit().await.map_err(internal("commit"))?;

    let cookies = AppendHeaders([
        set_cookie(sessions::set_cookie(
            CookieKind::Session,
            secure,
            issued.token.expose(),
        )),
        set_cookie(sessions::clear_cookie(CookieKind::Challenge, secure)),
    ]);
    let body = SecondFactorResponse {
        next: if by_recovery {
            SecondFactorNext::Enroll
        } else {
            SecondFactorNext::Workspace
        },
    };
    Ok((cookies, Json(body)).into_response())
}

/// A refused second factor; the fifth attempt burns the challenge.
async fn code_failed(state: &AppState, client: &Client, step: Step, attempt: i16) -> ApiError {
    let err = fail(state, client, EventType::PasswordVerifiedCodeFailed, step).await;
    if attempt >= throttle::CHALLENGE_ATTEMPTS {
        let event = Event::new(EventType::ChallengeExhausted, Outcome::Failure)
            .client(&client.source, &client.browser);
        events::record_or_log(&state.pool, &event).await;
    }
    err
}

/// The second factor presented: a TOTP step that matched, or the recovery code row that did.
enum Proof {
    Code(Option<u64>),
    Recovery(Option<uuid::Uuid>),
}

// --- POST /auth/sign-out --------------------------------------------------------------------------

/// Ends the current session server-side and clears the cookie.
#[utoipa::path(
    post,
    path = "/sign-out",
    operation_id = "signOut",
    tag = "auth",
    params(("x-csrf-token" = String, Header, description = "The session's token")),
    responses(
        (status = 204, description = "Signed out"),
        (status = 401, description = "No valid session", body = Problem, content_type = "application/problem+json"),
        (status = 403, description = "CSRF or Origin check failed", body = Problem, content_type = "application/problem+json"),
        (status = 503, description = "Busy: a lock wait timed out; see Retry-After", body = Problem, content_type = "application/problem+json"),
        (status = "default", description = "Error", body = Problem, content_type = "application/problem+json"),
    )
)]
async fn sign_out(
    State(state): State<AppState>,
    session: Session<level::Enrollment>,
) -> Result<Response, ApiError> {
    let mut tx = lock::begin(&state.pool, state.identity.lock_wait)
        .await
        .map_err(internal("begin"))?;
    // Also when another request of this session rotated its token meanwhile.
    let ended = sessions::revoke_sign_in(&mut *tx, session.live.id, EndReason::SignOut)
        .await
        .map_err(internal("revoke"))?;
    let event = Event::new(EventType::SignedOut, Outcome::Success)
        .session(ended.unwrap_or(session.live.id))
        .client(&session.client.source, &session.client.browser);
    events::record(&mut *tx, &event)
        .await
        .map_err(internal("event"))?;
    tx.commit().await.map_err(internal("commit"))?;
    let cookie = sessions::clear_cookie(CookieKind::Session, state.identity.secure_cookies);
    Ok((StatusCode::NO_CONTENT, AppendHeaders([set_cookie(cookie)])).into_response())
}

// --- GET /auth/session ----------------------------------------------------------------------------

/// The current session, as the web app checks it before every workspace render.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct SessionView {
    pub level: Level,
    pub username: String,
    #[serde(with = "time::serde::rfc3339")]
    #[schema(value_type = String, format = DateTime)]
    pub signed_in_at: time::OffsetDateTime,
    #[serde(with = "time::serde::rfc3339")]
    #[schema(value_type = String, format = DateTime)]
    pub idle_expires_at: time::OffsetDateTime,
    #[serde(with = "time::serde::rfc3339")]
    #[schema(value_type = String, format = DateTime)]
    pub absolute_expires_at: time::OffsetDateTime,
    #[serde(
        with = "time::serde::rfc3339::option",
        skip_serializing_if = "Option::is_none"
    )]
    #[schema(value_type = Option<String>, format = DateTime)]
    pub reauthenticated_at: Option<time::OffsetDateTime>,
    /// For the page's forms (R7). Secret-bearing: only in this `no-store` body.
    pub csrf_token: String,
}

#[utoipa::path(
    get,
    path = "/session",
    operation_id = "getSession",
    tag = "auth",
    responses(
        (status = 200, description = "The current session", body = SessionView),
        (status = 401, description = "No valid session", body = Problem, content_type = "application/problem+json"),
        (status = "default", description = "Error", body = Problem, content_type = "application/problem+json"),
    )
)]
async fn session(
    State(state): State<AppState>,
    session: Session<level::Enrollment>,
) -> Result<Json<SessionView>, ApiError> {
    let username = owner::username(&state.pool)
        .await
        .map_err(internal("owner lookup"))?
        .ok_or(ApiError::Unauthenticated)?;
    Ok(Json(SessionView {
        level: session.live.level,
        username,
        signed_in_at: session.live.created_at,
        idle_expires_at: session.live.idle_expires_at,
        absolute_expires_at: session.live.absolute_expires_at,
        reauthenticated_at: session.live.reauthenticated_at,
        csrf_token: session.csrf_token,
    }))
}

// --- POST /auth/totp/enrollment ---------------------------------------------------------------------

/// A pending authenticator for the enrollment page (R5). Secret-bearing: `no-store` body only.
#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct TotpEnrollment {
    /// Base32, grouped in fours, for manual entry.
    pub setup_key: String,
    pub otpauth_uri: String,
    pub qr: totp::Qr,
    #[serde(with = "time::serde::rfc3339")]
    #[schema(value_type = String, format = DateTime)]
    pub expires_at: time::OffsetDateTime,
}

impl std::fmt::Debug for TotpEnrollment {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("TotpEnrollment(***)")
    }
}

/// Enrollment access (contracts § Endpoints). With no verified authenticator, any session. Once
/// one is verified (replacing it, US5 and US6): a full session reauthenticated in the last 5
/// minutes, or the enrollment session of a recovery-code sign-in. A password alone is not enough,
/// so any other enrollment session is `401`: its owner signs in again, now with the code step.
async fn enrollment_owner(
    state: &AppState,
    session: &Session<level::Enrollment>,
) -> Result<(uuid::Uuid, bool), ApiError> {
    let owner_id = owner::id(&state.pool)
        .await
        .map_err(internal("owner lookup"))?
        .ok_or(ApiError::Unauthenticated)?;
    let verified = totp::has_verified(&state.pool, owner_id)
        .await
        .map_err(internal("totp lookup"))?;
    if verified {
        match session.live.level {
            Level::Full => <level::Recent as extract::Requirement>::check(&session.live)?,
            Level::Enrollment if session.live.recovery_sign_in => {}
            Level::Enrollment => return Err(ApiError::Unauthenticated),
        }
    }
    Ok((owner_id, verified))
}

/// The pending authenticator, so the enrollment page can show it after a redirect.
#[utoipa::path(
    get,
    path = "/totp/enrollment",
    operation_id = "getTotpEnrollment",
    tag = "auth",
    responses(
        (status = 200, description = "The pending authenticator", body = TotpEnrollment),
        (status = 401, description = "No valid session", body = Problem, content_type = "application/problem+json"),
        (status = 403, description = "Reauthentication required", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "No pending authenticator (none started, or it expired)", body = Problem, content_type = "application/problem+json"),
        (status = "default", description = "Error", body = Problem, content_type = "application/problem+json"),
    )
)]
async fn enrollment_view(
    State(state): State<AppState>,
    session: Session<level::Enrollment>,
) -> Result<Json<TotpEnrollment>, ApiError> {
    let (owner_id, _) = enrollment_owner(&state, &session).await?;
    let Some((stored, expires_at)) = totp::pending(&state.pool, owner_id, session.live.sign_in_id)
        .await
        .map_err(internal("totp lookup"))?
    else {
        return Err(ApiError::NotFound);
    };
    let secret = totp::open(
        &state.identity.totp_key,
        owner_id,
        &stored.secret_ciphertext,
        &stored.nonce,
        &stored.key_id,
    )
    .map_err(|_| ApiError::NotFound)?;
    let username = owner::username(&state.pool)
        .await
        .map_err(internal("owner lookup"))?
        .ok_or(ApiError::Unauthenticated)?;
    let uri = totp::otpauth_uri(&secret, &username);
    let qr = totp::qr(&uri).ok_or_else(|| ApiError::internal("totp qr", NoQr))?;
    Ok(Json(TotpEnrollment {
        setup_key: totp::setup_key(&secret),
        otpauth_uri: uri,
        qr,
        expires_at,
    }))
}

/// Starts or restarts enrollment: a new pending secret, sealed at rest, valid 10 minutes.
#[utoipa::path(
    post,
    path = "/totp/enrollment",
    operation_id = "startTotpEnrollment",
    tag = "auth",
    params(("x-csrf-token" = String, Header, description = "The session's token")),
    responses(
        (status = 201, description = "A pending authenticator", body = TotpEnrollment),
        (status = 401, description = "No valid session", body = Problem, content_type = "application/problem+json"),
        (status = 403, description = "CSRF, or reauthentication required", body = Problem, content_type = "application/problem+json"),
        (status = "default", description = "Error", body = Problem, content_type = "application/problem+json"),
    )
)]
async fn enrollment_start(
    State(state): State<AppState>,
    session: Session<level::Enrollment>,
) -> Result<Response, ApiError> {
    let (owner_id, _) = enrollment_owner(&state, &session).await?;
    let username = owner::username(&state.pool)
        .await
        .map_err(internal("owner lookup"))?
        .ok_or(ApiError::Unauthenticated)?;
    let secret = totp::new_secret().map_err(|e| ApiError::internal("totp secret", e))?;
    let sealed = totp::seal(&state.identity.totp_key, owner_id, &secret)
        .map_err(|e| ApiError::internal("totp seal", e))?;
    let expires_at = totp::store_pending(&state.pool, owner_id, session.live.sign_in_id, &sealed)
        .await
        .map_err(internal("totp store"))?;
    let uri = totp::otpauth_uri(&secret, &username);
    let qr = totp::qr(&uri).ok_or_else(|| ApiError::internal("totp qr", NoQr))?;
    let event = Event::new(EventType::EnrollmentStarted, Outcome::Info)
        .session(session.live.id)
        .client(&session.client.source, &session.client.browser);
    events::record_or_log(&state.pool, &event).await;
    let body = TotpEnrollment {
        setup_key: totp::setup_key(&secret),
        otpauth_uri: uri,
        qr,
        expires_at,
    };
    Ok((StatusCode::CREATED, Json(body)).into_response())
}

#[derive(Debug, thiserror::Error)]
#[error("the otpauth URI does not fit a QR code")]
struct NoQr;

// --- POST /auth/totp/enrollment/verify --------------------------------------------------------------

#[derive(Deserialize, ToSchema)]
pub struct VerifyRequest {
    pub code: String,
}

impl std::fmt::Debug for VerifyRequest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("VerifyRequest(***)")
    }
}

/// Ten single-use codes, shown once (R8). Secret-bearing: `no-store` body only.
#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct RecoveryCodes {
    pub recovery_codes: Vec<String>,
}

impl std::fmt::Debug for RecoveryCodes {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("RecoveryCodes(***)")
    }
}

/// Verifies the pending authenticator. In one transaction: the code's step is used, the secret
/// promoted (an older one deleted), a new recovery batch issued, every other session and
/// challenge ended (FR-027), and this session rotated to `full`.
#[utoipa::path(
    post,
    path = "/totp/enrollment/verify",
    operation_id = "verifyTotpEnrollment",
    tag = "auth",
    request_body = VerifyRequest,
    params(("x-csrf-token" = String, Header, description = "The session's token")),
    responses(
        (status = 200, description = "Verified; the session is rotated to full", body = RecoveryCodes),
        (status = 401, description = "Wrong code, expired key or no valid session", body = Problem, content_type = "application/problem+json"),
        (status = 403, description = "CSRF, or reauthentication required", body = Problem, content_type = "application/problem+json"),
        (status = 429, description = "Rate limited; see Retry-After", body = Problem, content_type = "application/problem+json"),
        (status = 503, description = "Busy: hashing capacity saturated or a lock wait timed out; see Retry-After", body = Problem, content_type = "application/problem+json"),
        (status = "default", description = "Error", body = Problem, content_type = "application/problem+json"),
    )
)]
async fn enrollment_verify(
    State(state): State<AppState>,
    session: Session<level::Enrollment>,
    JsonBody(body): JsonBody<VerifyRequest>,
) -> Result<Response, ApiError> {
    let (owner_id, replacing) = enrollment_owner(&state, &session).await?;
    let client = session.client.clone();
    reserve_source(&state, &client).await?;
    let Some((stored, _)) = totp::pending(&state.pool, owner_id, session.live.sign_in_id)
        .await
        .map_err(internal("totp lookup"))?
    else {
        return Err(ApiError::AuthFailed);
    };
    let secret = totp::open(
        &state.identity.totp_key,
        owner_id,
        &stored.secret_ciphertext,
        &stored.nonce,
        &stored.key_id,
    )
    .map_err(|_| ApiError::AuthFailed)?;
    let now = time::OffsetDateTime::now_utc().unix_timestamp().max(0) as u64;
    let Some(step) = totp::check(&secret, &body.code, now) else {
        let event = Event::new(EventType::CodeFailed, Outcome::Failure)
            .session(session.live.id)
            .client(&client.source, &client.browser)
            .details(Details {
                step: Some(Step::Enrollment),
                ..Details::default()
            });
        events::record_or_log(&state.pool, &event).await;
        return Err(ApiError::AuthFailed);
    };

    // Hash the new batch before the transaction: no connection is held while Argon2 runs.
    let (codes, hashed) = new_recovery_batch(&state, &client).await?;

    let mut tx = lock::begin(&state.pool, state.identity.lock_wait)
        .await
        .map_err(internal("begin"))?;
    if !totp::promote(&mut tx, owner_id, &stored, step)
        .await
        .map_err(internal("totp promote"))?
    {
        tx.rollback().await.map_err(internal("rollback"))?;
        return Err(ApiError::AuthFailed);
    }
    recovery::replace_batch(&mut tx, owner_id, &hashed)
        .await
        .map_err(internal("recovery batch"))?;
    let reason = if replacing {
        EndReason::AuthenticatorReplaced
    } else {
        EndReason::AuthenticatorEnrolled
    };
    sessions::revoke_others(&mut *tx, session.live.id, reason)
        .await
        .map_err(internal("revoke others"))?;
    // A challenge started before this is cancelled too (security review F6).
    challenge::cancel_all(&mut *tx)
        .await
        .map_err(internal("cancel challenges"))?;
    let issued = match sessions::rotate(
        &mut tx,
        &session.live,
        owner_id,
        Level::Full,
        session.live.level == Level::Full,
        &client.source,
        &client.browser,
    )
    .await
    {
        Ok(i) => i,
        Err(sessions::CreateError::Database(sqlx::Error::RowNotFound)) => {
            // A concurrent rotation or revocation won: this session no longer exists.
            tx.rollback().await.map_err(internal("rollback"))?;
            return Err(ApiError::Unauthenticated);
        }
        Err(e) => return Err(ApiError::internal("session rotate", e)),
    };
    let kind = if replacing {
        EventType::AuthenticatorReplaced
    } else {
        EventType::EnrollmentCompleted
    };
    let event = Event::new(kind, Outcome::Success)
        .session(issued.id)
        .client(&client.source, &client.browser)
        .details(Details {
            recovery_codes_remaining: Some(i64::try_from(codes.len()).unwrap_or(10)),
            ..Details::default()
        });
    events::record(&mut *tx, &event)
        .await
        .map_err(internal("event"))?;
    tx.commit().await.map_err(internal("commit"))?;

    let cookie = sessions::set_cookie(
        CookieKind::Session,
        state.identity.secure_cookies,
        issued.token.expose(),
    );
    let body = RecoveryCodes {
        recovery_codes: codes.iter().map(recovery::NewCode::display).collect(),
    };
    Ok((AppendHeaders([set_cookie(cookie)]), Json(body)).into_response())
}

// --- /owner ------------------------------------------------------------------------------------

/// Routes under `/owner` (contracts/auth-api.md): the owner's own account, sessions and events.
pub fn owner_router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(list_sessions))
        .routes(routes!(revoke_session))
        .routes(routes!(revoke_other_sessions))
        .routes(routes!(list_security_events))
        .routes(routes!(account))
        .routes(routes!(change_password))
        .routes(routes!(regenerate_recovery_codes))
}

// --- GET /owner/sessions ---------------------------------------------------------------------------

/// A live session of the owner (contracts: `SessionSummary`).
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct SessionSummary {
    /// The session id (a UUID).
    pub id: String,
    /// A summary such as "Chrome on macOS", never the raw User-Agent (data-model.md).
    pub browser: String,
    /// The validated client address.
    pub source: String,
    #[serde(with = "time::serde::rfc3339")]
    #[schema(value_type = String, format = DateTime)]
    pub created_at: time::OffsetDateTime,
    #[serde(with = "time::serde::rfc3339")]
    #[schema(value_type = String, format = DateTime)]
    pub last_seen_at: time::OffsetDateTime,
    /// The session making this request.
    pub current: bool,
}

/// The owner's live sessions, the current one first (US4).
#[utoipa::path(
    get,
    path = "/sessions",
    operation_id = "listSessions",
    tag = "owner",
    responses(
        (status = 200, description = "Live sessions, current first", body = Vec<SessionSummary>),
        (status = 401, description = "No valid session", body = Problem, content_type = "application/problem+json"),
        (status = 403, description = "Enrollment required", body = Problem, content_type = "application/problem+json"),
        (status = "default", description = "Error", body = Problem, content_type = "application/problem+json"),
    )
)]
async fn list_sessions(
    State(state): State<AppState>,
    session: Session<level::Full>,
) -> Result<Json<Vec<SessionSummary>>, ApiError> {
    let rows = sessions::list(&state.pool, session.live.id)
        .await
        .map_err(internal("session list"))?;
    Ok(Json(
        rows.into_iter()
            .map(|r| SessionSummary {
                current: r.id == session.live.id,
                id: r.id.to_string(),
                browser: r.browser,
                source: r.source,
                created_at: r.created_at,
                last_seen_at: r.last_seen_at,
            })
            .collect(),
    ))
}

// --- DELETE /owner/sessions/{id} -------------------------------------------------------------------

/// Ends one live session (DM `sessions.revoked_reason` = `revoked`). Revoking the current session
/// also clears its cookie. An unknown, malformed or already ended id is 404.
#[utoipa::path(
    delete,
    path = "/sessions/{id}",
    operation_id = "revokeSession",
    tag = "owner",
    params(
        ("id" = String, Path, description = "The session id"),
        ("x-csrf-token" = String, Header, description = "The session's token"),
    ),
    responses(
        (status = 204, description = "Revoked"),
        (status = 401, description = "No valid session", body = Problem, content_type = "application/problem+json"),
        (status = 403, description = "CSRF, Origin or level check failed", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "No such live session", body = Problem, content_type = "application/problem+json"),
        (status = 503, description = "Busy: a lock wait timed out; see Retry-After", body = Problem, content_type = "application/problem+json"),
        (status = "default", description = "Error", body = Problem, content_type = "application/problem+json"),
    )
)]
async fn revoke_session(
    State(state): State<AppState>,
    session: Session<level::Full>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Response, ApiError> {
    let id = uuid::Uuid::parse_str(&id).map_err(|_| ApiError::NotFound)?;
    let mut tx = begin_as(&state, &session.live).await?;
    // Only a session of the same owner (one owner today, but the rule is stated here).
    let mine = sqlx::query_scalar!(
        r#"SELECT EXISTS (SELECT 1 FROM sessions s JOIN sessions c ON c.owner_id = s.owner_id
                           WHERE s.id = $1 AND c.id = $2) AS "mine!""#,
        id,
        session.live.id,
    )
    .fetch_one(&mut *tx)
    .await
    .map_err(internal("session owner"))?;
    if !mine {
        return Err(ApiError::NotFound);
    }
    // The list may be older than the session's last rotation: end what it is now.
    let Some(ended) = sessions::revoke_sign_in(&mut *tx, id, EndReason::Revoked)
        .await
        .map_err(internal("revoke"))?
    else {
        return Err(ApiError::NotFound);
    };
    // The related session is the one ended (FR-029, security review F5); the acting client is
    // the event's source and browser.
    let event = Event::new(EventType::SessionRevoked, Outcome::Success)
        .session(ended)
        .client(&session.client.source, &session.client.browser);
    events::record(&mut *tx, &event)
        .await
        .map_err(internal("event"))?;
    tx.commit().await.map_err(internal("commit"))?;
    if ended == session.live.id {
        let cookie = sessions::clear_cookie(CookieKind::Session, state.identity.secure_cookies);
        return Ok((StatusCode::NO_CONTENT, AppendHeaders([set_cookie(cookie)])).into_response());
    }
    Ok(StatusCode::NO_CONTENT.into_response())
}

// --- POST /owner/sessions/revoke-others ------------------------------------------------------------

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct RevokedSessions {
    pub revoked_sessions: u64,
}

/// Ends every other live session (DM `sessions.revoked_reason` = `revoke_others`).
#[utoipa::path(
    post,
    path = "/sessions/revoke-others",
    operation_id = "revokeOtherSessions",
    tag = "owner",
    params(("x-csrf-token" = String, Header, description = "The session's token")),
    responses(
        (status = 200, description = "How many were ended", body = RevokedSessions),
        (status = 401, description = "No valid session", body = Problem, content_type = "application/problem+json"),
        (status = 403, description = "CSRF, Origin or level check failed", body = Problem, content_type = "application/problem+json"),
        (status = 503, description = "Busy: a lock wait timed out; see Retry-After", body = Problem, content_type = "application/problem+json"),
        (status = "default", description = "Error", body = Problem, content_type = "application/problem+json"),
    )
)]
async fn revoke_other_sessions(
    State(state): State<AppState>,
    session: Session<level::Full>,
) -> Result<Json<RevokedSessions>, ApiError> {
    let mut tx = begin_as(&state, &session.live).await?;
    let n = sessions::revoke_others(&mut *tx, session.live.id, EndReason::RevokeOthers)
        .await
        .map_err(internal("revoke others"))?;
    let event = Event::new(EventType::OtherSessionsRevoked, Outcome::Success)
        .session(session.live.id)
        .client(&session.client.source, &session.client.browser)
        .details(Details {
            count: Some(i64::try_from(n).unwrap_or(i64::MAX)),
            ..Details::default()
        });
    events::record(&mut *tx, &event)
        .await
        .map_err(internal("event"))?;
    tx.commit().await.map_err(internal("commit"))?;
    Ok(Json(RevokedSessions {
        revoked_sessions: n,
    }))
}

// --- GET /owner/security-events ----------------------------------------------------------------

/// One recorded event (contracts: `SecurityEvent`). Nothing here is secret: `details` holds only
/// typed numbers and closed enums (data-model.md).
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct SecurityEventView {
    pub id: String,
    #[serde(with = "time::serde::rfc3339")]
    #[schema(value_type = String, format = DateTime)]
    pub occurred_at: time::OffsetDateTime,
    #[serde(rename = "type")]
    pub kind: EventType,
    pub outcome: Outcome,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub browser: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    /// Typed numbers and closed enums only; the keys of [`events::Details`].
    #[schema(value_type = events::Details)]
    pub details: serde_json::Value,
    /// Content and media events (005 R11): what the event is about, named now.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub subject: Option<EventSubject>,
}

/// The content an event is about. `title` is looked up when the page is read (never stored, so
/// renames show and no text is kept in the log), at most 300 characters; absent when the item is
/// gone (the page shows "Deleted <kind>").
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct EventSubject {
    pub kind: crate::features::publishing::registry::ContentKind,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
}

const SUBJECT_TITLE_MAX: usize = 300;

/// `subject` for a content event from its stored `details.kind` and `details.id`.
async fn subject(
    conn: &mut sqlx::PgConnection,
    registry: &crate::features::publishing::registry::Registry,
    details: &serde_json::Value,
) -> Result<Option<EventSubject>, sqlx::Error> {
    use crate::features::publishing::registry::ContentKind;
    let Some(kind) = details["kind"].as_str().and_then(ContentKind::parse) else {
        return Ok(None);
    };
    let id = details["id"]
        .as_str()
        .and_then(|s| uuid::Uuid::try_parse(s).ok());
    let title = registry
        .describe(conn, kind, id)
        .await?
        .map(|t| cap_title(&t));
    Ok(Some(EventSubject { kind, title }))
}

/// At most [`SUBJECT_TITLE_MAX`] characters (not bytes), never splitting a character.
fn cap_title(t: &str) -> String {
    t.chars().take(SUBJECT_TITLE_MAX).collect()
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct SecurityEventPage {
    pub items: Vec<SecurityEventView>,
    /// Older events: pass as `before`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next_cursor: Option<String>,
    /// Newer events: pass as `after`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub prev_cursor: Option<String>,
}

/// Page size: 25 by default, at most 50.
const EVENTS_DEFAULT: i64 = 25;
const EVENTS_MAX: i64 = 50;

/// Reads `before`, `after`, `limit` and `group`; anything malformed, repeated or unknown is a
/// 400. `group=content` keeps the 13 content and media event types only.
fn events_query(
    query: Option<&str>,
) -> Result<(events::Page, i64, Option<&'static [EventType]>), ApiError> {
    let (mut before, mut after, mut limit, mut group) = (None, None, None, None);
    for pair in query.unwrap_or("").split('&').filter(|p| !p.is_empty()) {
        let (k, v) = pair.split_once('=').ok_or(ApiError::BadRequest)?;
        let slot = match k {
            "before" => &mut before,
            "after" => &mut after,
            "limit" => &mut limit,
            "group" => &mut group,
            _ => return Err(ApiError::BadRequest),
        };
        if slot.replace(v).is_some() {
            return Err(ApiError::BadRequest);
        }
    }
    let limit = match limit {
        None => EVENTS_DEFAULT,
        Some(v) => match v.parse::<i64>() {
            Ok(n) if (1..=EVENTS_MAX).contains(&n) && v.bytes().all(|b| b.is_ascii_digit()) => n,
            _ => return Err(ApiError::BadRequest),
        },
    };
    let cursor = |v: &str| events::Cursor::decode(v).ok_or(ApiError::BadRequest);
    let page = match (before, after) {
        (None, None) => events::Page::Newest,
        (Some(b), None) => events::Page::Before(cursor(b)?),
        (None, Some(a)) => events::Page::After(cursor(a)?),
        (Some(_), Some(_)) => return Err(ApiError::BadRequest),
    };
    let only: Option<&'static [EventType]> = match group {
        None => None,
        Some("content") => Some(&EventType::CONTENT),
        Some(_) => return Err(ApiError::BadRequest),
    };
    Ok((page, limit, only))
}

/// Security activity, newest first, with keyset paging over `(occurred_at, id)` (US7).
#[utoipa::path(
    get,
    path = "/security-events",
    operation_id = "listSecurityEvents",
    tag = "owner",
    params(
        ("before" = Option<String>, Query, description = "Older than this cursor (`nextCursor`)"),
        ("after" = Option<String>, Query, description = "Newer than this cursor (`prevCursor`)"),
        ("limit" = Option<i64>, Query, description = "1 to 50; 25 by default"),
        ("group" = Option<String>, Query, description = "`content`: only the content and media events (the page and its cursors)"),
    ),
    responses(
        (status = 200, description = "One page, newest first", body = SecurityEventPage),
        (status = 400, description = "Malformed cursor or limit, or an unknown group", body = Problem, content_type = "application/problem+json"),
        (status = 401, description = "No valid session", body = Problem, content_type = "application/problem+json"),
        (status = 403, description = "Enrollment required", body = Problem, content_type = "application/problem+json"),
        (status = "default", description = "Error", body = Problem, content_type = "application/problem+json"),
    )
)]
async fn list_security_events(
    State(state): State<AppState>,
    _session: Session<level::Full>,
    uri: axum::http::Uri,
) -> Result<Json<SecurityEventPage>, ApiError> {
    let (which, limit, only) = events_query(uri.query())?;
    let (rows, more) = events::page(&state.pool, which, limit, only)
        .await
        .map_err(internal("event page"))?;
    let first = rows.first().map(events::Cursor::of);
    let last = rows.last().map(events::Cursor::of);
    // `more` is about the direction read; the other direction is known from the request.
    let (older, newer) = match which {
        events::Page::Newest => (more, false),
        events::Page::Before(_) => (more, true),
        events::Page::After(_) => (true, more),
    };
    let mut items = Vec::with_capacity(rows.len());
    let mut conn = None;
    for r in rows {
        let details: serde_json::Value =
            serde_json::from_str(&r.details).unwrap_or_else(|_| serde_json::json!({}));
        let subject = if r.event_type.is_content() {
            let c = match &mut conn {
                Some(c) => c,
                None => conn.insert(state.pool.acquire().await.map_err(internal("acquire"))?),
            };
            subject(c, &state.registry, &details)
                .await
                .map_err(internal("event subject"))?
        } else {
            None
        };
        items.push(SecurityEventView {
            id: r.id.to_string(),
            occurred_at: r.occurred_at,
            kind: r.event_type,
            outcome: r.outcome,
            browser: r.browser,
            source: r.source,
            details,
            subject,
        });
    }
    Ok(Json(SecurityEventPage {
        items,
        next_cursor: older.then_some(last).flatten().map(|c| c.encode()),
        prev_cursor: newer.then_some(first).flatten().map(|c| c.encode()),
    }))
}

// --- POST /auth/reauthenticate ---------------------------------------------------------------------

#[derive(Deserialize, ToSchema)]
pub struct ReauthRequest {
    pub password: String,
    pub code: String,
}

impl std::fmt::Debug for ReauthRequest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ReauthRequest(***)")
    }
}

/// Confirms the owner again (password and code) for the next 5 minutes of level `recent`. The
/// token is rotated (DM `sessions.rotated_from`) and DM `sessions.reauthenticated_at` set. A wrong
/// answer is the generic `401` and counts toward the account throttle, like a sign-in.
#[utoipa::path(
    post,
    path = "/reauthenticate",
    operation_id = "reauthenticate",
    tag = "auth",
    request_body = ReauthRequest,
    params(("x-csrf-token" = String, Header, description = "The session's token")),
    responses(
        (status = 200, description = "Reauthenticated; the token is rotated", body = SessionView),
        (status = 401, description = "Authentication failed, or no valid session", body = Problem, content_type = "application/problem+json"),
        (status = 403, description = "CSRF, or enrollment required", body = Problem, content_type = "application/problem+json"),
        (status = 429, description = "Rate limited; see Retry-After", body = Problem, content_type = "application/problem+json"),
        (status = 503, description = "Busy: hashing capacity saturated or a lock wait timed out; see Retry-After", body = Problem, content_type = "application/problem+json"),
        (status = "default", description = "Error", body = Problem, content_type = "application/problem+json"),
    )
)]
async fn reauthenticate(
    State(state): State<AppState>,
    session: Session<level::Full>,
    JsonBody(body): JsonBody<ReauthRequest>,
) -> Result<Response, ApiError> {
    let client = session.client.clone();
    reserve_source(&state, &client).await?;
    let Some(owner) = reserve_account(&state, &client).await? else {
        return Err(ApiError::Unauthenticated);
    };
    // Both are always checked, so a wrong password and a wrong code cost the same.
    let verdict = match state
        .identity
        .hasher
        .verify(body.password, Some(owner.password_hash.clone()))
        .await
    {
        Ok(v) => v,
        Err(password::Saturated) => return Err(busy(&state, &client).await),
    };
    let step = verified_step(&state, &client, owner.id, &body.code).await?;
    let failed = || {
        fail(
            &state,
            &client,
            EventType::ReauthFailed,
            Step::Reauthentication,
        )
    };
    let (true, Some(step)) = (
        matches!(verdict, password::Verification::Match { .. }),
        step,
    ) else {
        return Err(failed().await);
    };

    let mut tx = lock::begin(&state.pool, state.identity.lock_wait)
        .await
        .map_err(internal("begin"))?;
    if !totp::use_step(&mut *tx, owner.id, step)
        .await
        .map_err(internal("totp step"))?
    {
        tx.rollback().await.map_err(internal("rollback"))?;
        return Err(failed().await);
    }
    owner::record_success(&mut *tx)
        .await
        .map_err(internal("account success"))?;
    throttle::clear_source(&mut *tx, &extract::source_key(client.ip))
        .await
        .map_err(internal("source clear"))?;
    let issued = rotate_current(&mut tx, &session.live, owner.id, &client).await?;
    let at = sessions::mark_reauthenticated(&mut tx, issued.id)
        .await
        .map_err(internal("reauthenticated"))?;
    let event = Event::new(EventType::ReauthSucceeded, Outcome::Success)
        .session(issued.id)
        .client(&client.source, &client.browser)
        .details(Details {
            step: Some(Step::Reauthentication),
            ..Details::default()
        });
    events::record(&mut *tx, &event)
        .await
        .map_err(internal("event"))?;
    tx.commit().await.map_err(internal("commit"))?;

    let absolute = session.live.absolute_expires_at;
    let body = SessionView {
        level: Level::Full,
        username: owner.username,
        signed_in_at: session.live.created_at,
        idle_expires_at: (time::OffsetDateTime::now_utc() + sessions::IDLE).min(absolute),
        absolute_expires_at: absolute,
        reauthenticated_at: Some(at),
        csrf_token: sessions::csrf_token(issued.token.expose()),
    };
    let cookie = sessions::set_cookie(
        CookieKind::Session,
        state.identity.secure_cookies,
        issued.token.expose(),
    );
    Ok((AppendHeaders([set_cookie(cookie)]), Json(body)).into_response())
}

// --- GET /owner/account --------------------------------------------------------------------------

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct TotpStatus {
    #[serde(
        with = "time::serde::rfc3339::option",
        skip_serializing_if = "Option::is_none"
    )]
    #[schema(value_type = Option<String>, format = DateTime)]
    pub verified_at: Option<time::OffsetDateTime>,
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct RecoveryStatus {
    pub remaining: i64,
    pub total: i64,
}

/// The owner's account (contracts: `Account`). Nothing secret.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct AccountView {
    pub username: String,
    #[serde(with = "time::serde::rfc3339")]
    #[schema(value_type = String, format = DateTime)]
    pub created_at: time::OffsetDateTime,
    #[serde(with = "time::serde::rfc3339")]
    #[schema(value_type = String, format = DateTime)]
    pub password_changed_at: time::OffsetDateTime,
    pub totp: TotpStatus,
    pub recovery_codes: RecoveryStatus,
}

#[utoipa::path(
    get,
    path = "/account",
    operation_id = "getAccount",
    tag = "owner",
    responses(
        (status = 200, description = "The account", body = AccountView),
        (status = 401, description = "No valid session", body = Problem, content_type = "application/problem+json"),
        (status = 403, description = "Enrollment required", body = Problem, content_type = "application/problem+json"),
        (status = "default", description = "Error", body = Problem, content_type = "application/problem+json"),
    )
)]
async fn account(
    State(state): State<AppState>,
    _session: Session<level::Full>,
) -> Result<Json<AccountView>, ApiError> {
    let a = owner::account(&state.pool)
        .await
        .map_err(internal("account"))?
        .ok_or(ApiError::Unauthenticated)?;
    Ok(Json(AccountView {
        username: a.username,
        created_at: a.created_at,
        password_changed_at: a.password_changed_at,
        totp: TotpStatus {
            verified_at: a.totp_verified_at,
        },
        recovery_codes: RecoveryStatus {
            remaining: a.recovery_remaining,
            total: a.recovery_total,
        },
    }))
}

// --- PUT /owner/account/password -----------------------------------------------------------------

#[derive(Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct PasswordChange {
    pub new_password: String,
}

impl std::fmt::Debug for PasswordChange {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("PasswordChange(***)")
    }
}

/// A refused new password (contracts: `PasswordPolicy`): Problem Details plus the violations.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct PasswordPolicy {
    #[serde(rename = "type")]
    pub kind: &'static str,
    pub title: &'static str,
    pub status: u16,
    pub code: &'static str,
    pub request_id: String,
    pub violations: Vec<password::Violation>,
}

fn policy_problem(violations: Vec<password::Violation>) -> Response {
    let body = PasswordPolicy {
        kind: "about:blank#password-policy",
        title: "Password does not meet the policy",
        status: StatusCode::UNPROCESSABLE_ENTITY.as_u16(),
        code: "password_policy",
        request_id: crate::core::telemetry::current_request_id(),
        violations,
    };
    let mut res = (StatusCode::UNPROCESSABLE_ENTITY, Json(body)).into_response();
    res.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static(crate::core::error::PROBLEM_JSON),
    );
    res
}

/// Changes the password (FR-027): this session is kept with a new token, every other session
/// ends, and the old password stops working. One transaction.
#[utoipa::path(
    put,
    path = "/account/password",
    operation_id = "changePassword",
    tag = "owner",
    request_body = PasswordChange,
    params(("x-csrf-token" = String, Header, description = "The session's token")),
    responses(
        (status = 200, description = "Changed; the token is rotated", body = RevokedSessions),
        (status = 401, description = "No valid session", body = Problem, content_type = "application/problem+json"),
        (status = 403, description = "CSRF, or reauthentication required", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "The new password breaks the policy", body = PasswordPolicy, content_type = "application/problem+json"),
        (status = 503, description = "Busy: hashing capacity saturated or a lock wait timed out; see Retry-After", body = Problem, content_type = "application/problem+json"),
        (status = "default", description = "Error", body = Problem, content_type = "application/problem+json"),
    )
)]
async fn change_password(
    State(state): State<AppState>,
    session: Session<level::Recent>,
    JsonBody(body): JsonBody<PasswordChange>,
) -> Result<Response, ApiError> {
    let normalized = match password::check_new(&body.new_password) {
        Ok(n) => n,
        Err(violations) => return Ok(policy_problem(violations)),
    };
    let client = session.client.clone();
    let owner_id = owner::id(&state.pool)
        .await
        .map_err(internal("owner lookup"))?
        .ok_or(ApiError::Unauthenticated)?;
    let hash = match state
        .identity
        .hasher
        .run(move || password::hash(&normalized))
        .await
    {
        Ok(Ok(h)) => h,
        Ok(Err(e)) => return Err(ApiError::internal("password hash", e)),
        Err(password::Saturated) => return Err(busy(&state, &client).await),
    };

    let mut tx = lock::begin(&state.pool, state.identity.lock_wait)
        .await
        .map_err(internal("begin"))?;
    owner::change_password(&mut *tx, owner_id, &hash)
        .await
        .map_err(internal("password change"))?;
    let revoked = sessions::revoke_others(&mut *tx, session.live.id, EndReason::PasswordChanged)
        .await
        .map_err(internal("revoke others"))?;
    // FR-027: a challenge earned with the old password dies with it (security review F6).
    challenge::cancel_all(&mut *tx)
        .await
        .map_err(internal("cancel challenges"))?;
    let issued = rotate_current(&mut tx, &session.live, owner_id, &client).await?;
    let event = Event::new(EventType::PasswordChanged, Outcome::Success)
        .session(issued.id)
        .client(&client.source, &client.browser)
        .details(Details {
            count: Some(i64::try_from(revoked).unwrap_or(i64::MAX)),
            ..Details::default()
        });
    events::record(&mut *tx, &event)
        .await
        .map_err(internal("event"))?;
    tx.commit().await.map_err(internal("commit"))?;

    let cookie = sessions::set_cookie(
        CookieKind::Session,
        state.identity.secure_cookies,
        issued.token.expose(),
    );
    let body = RevokedSessions {
        revoked_sessions: revoked,
    };
    Ok((AppendHeaders([set_cookie(cookie)]), Json(body)).into_response())
}

// --- POST /owner/account/recovery-codes ----------------------------------------------------------

/// Replaces the whole recovery batch (FR-027): earlier codes stop working; this session is kept
/// with a new token; other sessions are kept. The new codes are shown once.
#[utoipa::path(
    post,
    path = "/account/recovery-codes",
    operation_id = "regenerateRecoveryCodes",
    tag = "owner",
    params(("x-csrf-token" = String, Header, description = "The session's token")),
    responses(
        (status = 201, description = "A new batch, shown once", body = RecoveryCodes),
        (status = 401, description = "No valid session", body = Problem, content_type = "application/problem+json"),
        (status = 403, description = "CSRF, or reauthentication required", body = Problem, content_type = "application/problem+json"),
        (status = 503, description = "Busy: hashing capacity saturated or a lock wait timed out; see Retry-After", body = Problem, content_type = "application/problem+json"),
        (status = "default", description = "Error", body = Problem, content_type = "application/problem+json"),
    )
)]
async fn regenerate_recovery_codes(
    State(state): State<AppState>,
    session: Session<level::Recent>,
) -> Result<Response, ApiError> {
    let client = session.client.clone();
    let owner_id = owner::id(&state.pool)
        .await
        .map_err(internal("owner lookup"))?
        .ok_or(ApiError::Unauthenticated)?;
    let (codes, hashed) = new_recovery_batch(&state, &client).await?;

    let mut tx = lock::begin(&state.pool, state.identity.lock_wait)
        .await
        .map_err(internal("begin"))?;
    recovery::replace_batch(&mut tx, owner_id, &hashed)
        .await
        .map_err(internal("recovery batch"))?;
    let issued = rotate_current(&mut tx, &session.live, owner_id, &client).await?;
    let event = Event::new(EventType::RecoveryCodesRegenerated, Outcome::Success)
        .session(issued.id)
        .client(&client.source, &client.browser)
        .details(Details {
            recovery_codes_remaining: Some(i64::try_from(codes.len()).unwrap_or(10)),
            ..Details::default()
        });
    events::record(&mut *tx, &event)
        .await
        .map_err(internal("event"))?;
    tx.commit().await.map_err(internal("commit"))?;

    let cookie = sessions::set_cookie(
        CookieKind::Session,
        state.identity.secure_cookies,
        issued.token.expose(),
    );
    let body = RecoveryCodes {
        recovery_codes: codes.iter().map(recovery::NewCode::display).collect(),
    };
    Ok((
        StatusCode::CREATED,
        AppendHeaders([set_cookie(cookie)]),
        Json(body),
    )
        .into_response())
}

#[cfg(test)]
mod tests {
    #[test]
    fn subject_titles_cap_at_300_characters() {
        assert_eq!(super::cap_title(&"ü".repeat(320)).chars().count(), 300);
        assert_eq!(super::cap_title("Atlas"), "Atlas");
    }
}
