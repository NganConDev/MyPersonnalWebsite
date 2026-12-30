//! Request facts the identity module trusts: the client address (research R6), the CSRF and
//! Origin guard (R7) and the browser summary (R13). Everything here fails closed.

use std::net::{IpAddr, Ipv6Addr};

use axum::http::{HeaderMap, HeaderName, header};

use axum::extract::FromRequestParts;

use super::events::{self, Details, Event, EventType, Outcome};
use super::sessions;
use crate::AppState;
use crate::core::error::ApiError;

pub const X_FORWARDED_FOR: HeaderName = HeaderName::from_static("x-forwarded-for");
pub const X_CSRF_TOKEN: HeaderName = HeaderName::from_static("x-csrf-token");
pub const SEC_FETCH_SITE: HeaderName = HeaderName::from_static("sec-fetch-site");

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ClientAddrError {
    #[error("more than one forwarded address")]
    Multiple,
    #[error("malformed forwarded address")]
    Malformed,
}

/// The client address (R6). `X-Forwarded-For` is read only when the TCP peer is a trusted proxy,
/// and must then hold exactly one address (Caddy replaces whatever the client sent). From any
/// other peer the header is ignored.
pub fn client_address(
    peer: IpAddr,
    headers: &HeaderMap,
    trusted: impl Fn(IpAddr) -> bool,
) -> Result<IpAddr, ClientAddrError> {
    let peer = canonical(peer);
    if !trusted(peer) {
        return Ok(peer);
    }
    let mut values = headers.get_all(X_FORWARDED_FOR).iter();
    let Some(first) = values.next() else {
        return Ok(peer);
    };
    if values.next().is_some() {
        return Err(ClientAddrError::Multiple);
    }
    let text = first.to_str().map_err(|_| ClientAddrError::Malformed)?;
    if text.contains(',') {
        return Err(ClientAddrError::Multiple);
    }
    text.trim()
        .parse::<IpAddr>()
        .map(canonical)
        .map_err(|_| ClientAddrError::Malformed)
}

/// IPv4-mapped IPv6 addresses are treated as IPv4.
fn canonical(ip: IpAddr) -> IpAddr {
    match ip {
        IpAddr::V6(v6) => v6.to_ipv4_mapped().map_or(IpAddr::V6(v6), IpAddr::V4),
        v4 => v4,
    }
}

/// Throttle key for a source (R6): IPv4 as is, IPv6 reduced to its /64.
pub fn source_key(ip: IpAddr) -> String {
    match canonical(ip) {
        IpAddr::V4(v4) => format!("src:{v4}"),
        IpAddr::V6(v6) => {
            let mut s = v6.segments();
            s[4..].fill(0);
            format!("src:{}/64", Ipv6Addr::from(s))
        }
    }
}

/// Why a state-changing request was refused (R7). Recorded in the `csrf_rejected` event.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CsrfFailure {
    MissingToken,
    WrongToken,
    MissingOrigin,
    ForeignOrigin,
    CrossSite,
}

/// Layer 3 of R7: `Origin` must equal `SITE_ORIGIN` exactly, and `Sec-Fetch-Site`, when sent,
/// must be `same-origin`. A missing `Origin` is refused, never filled in.
pub fn check_origin(headers: &HeaderMap, site_origin: &str) -> Result<(), CsrfFailure> {
    if let Some(site) = headers.get(SEC_FETCH_SITE)
        && site.as_bytes() != b"same-origin"
    {
        return Err(CsrfFailure::CrossSite);
    }
    match headers.get(header::ORIGIN) {
        None => Err(CsrfFailure::MissingOrigin),
        Some(origin) if origin.as_bytes() == site_origin.as_bytes() => Ok(()),
        Some(_) => Err(CsrfFailure::ForeignOrigin),
    }
}

/// Layer 2 of R7: the `X-CSRF-Token` header against the stored hash, in constant time.
pub fn check_token(headers: &HeaderMap, stored_hash: &[u8]) -> Result<(), CsrfFailure> {
    let mut values = headers.get_all(X_CSRF_TOKEN).iter();
    let (Some(value), None) = (values.next(), values.next()) else {
        return Err(CsrfFailure::MissingToken);
    };
    let value = value.to_str().map_err(|_| CsrfFailure::WrongToken)?;
    if sessions::matches(stored_hash, value) {
        Ok(())
    } else {
        Err(CsrfFailure::WrongToken)
    }
}

/// Both layers, origin first so a cross-site request learns nothing about tokens.
pub fn check_csrf(
    headers: &HeaderMap,
    site_origin: &str,
    stored_hash: &[u8],
) -> Result<(), CsrfFailure> {
    check_origin(headers, site_origin)?;
    check_token(headers, stored_hash)
}

/// Browser summary such as "Firefox on Windows" (R13). The raw user agent is never stored.
pub fn browser_summary(headers: &HeaderMap) -> String {
    let ua = headers
        .get(header::USER_AGENT)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    let browser = if ua.contains("Edg/") {
        "Edge"
    } else if ua.contains("OPR/") {
        "Opera"
    } else if ua.contains("Firefox/") || ua.contains("FxiOS/") {
        "Firefox"
    } else if ua.contains("Chrome/") || ua.contains("CriOS/") {
        "Chrome"
    } else if ua.contains("Safari/") {
        "Safari"
    } else {
        "Unknown browser"
    };
    let os = if ua.contains("iPhone") || ua.contains("iPad") {
        "iOS"
    } else if ua.contains("Android") {
        "Android"
    } else if ua.contains("CrOS") {
        "ChromeOS"
    } else if ua.contains("Windows") {
        "Windows"
    } else if ua.contains("Macintosh") || ua.contains("Mac OS X") {
        "macOS"
    } else if ua.contains("Linux") {
        "Linux"
    } else {
        "unknown OS"
    };
    format!("{browser} on {os}")
}

/// The pre-sign-in double-submit check (R7): the Origin, then the CSRF cookie repeated in the
/// header. The cookie value is a token like any other, so only its hash is compared.
pub fn check_double_submit(
    headers: &HeaderMap,
    site_origin: &str,
    cookie_name: &str,
) -> Result<(), CsrfFailure> {
    check_origin(headers, site_origin)?;
    let hash = sessions::read_cookie(headers, cookie_name)
        .and_then(sessions::hash_presented)
        .ok_or(CsrfFailure::MissingToken)?;
    check_token(headers, &hash)
}

/// A JSON body, at most 4 KiB on identity routes (R6). Over the limit: `413`; malformed: `400`.
/// Rejections carry no detail that could echo input.
pub struct JsonBody<T>(pub T);

impl<T, S> axum::extract::FromRequest<S> for JsonBody<T>
where
    T: serde::de::DeserializeOwned,
    S: Send + Sync,
{
    type Rejection = ApiError;

    async fn from_request(req: axum::extract::Request, state: &S) -> Result<Self, ApiError> {
        match axum::Json::<T>::from_request(req, state).await {
            Ok(axum::Json(v)) => Ok(Self(v)),
            Err(rejection) if rejection.status() == axum::http::StatusCode::PAYLOAD_TOO_LARGE => {
                Err(ApiError::PayloadTooLarge)
            }
            Err(_) => Err(ApiError::BadRequest),
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Request extractors (T026). Every identity route declares what it needs in its signature, so a
// route without an extractor is public by construction and the access matrix test (T055) can
// check each one.

/// The validated client of a request: its address (R6) and browser summary (R13).
#[derive(Debug, Clone)]
pub struct Client {
    pub ip: IpAddr,
    pub source: String,
    pub browser: String,
}

#[derive(Debug, thiserror::Error)]
#[error("connection info missing: serve with into_make_service_with_connect_info")]
struct NoPeer;

impl FromRequestParts<AppState> for Client {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut axum::http::request::Parts,
        state: &AppState,
    ) -> Result<Self, ApiError> {
        let axum::extract::ConnectInfo(peer) =
            axum::extract::ConnectInfo::<std::net::SocketAddr>::from_request_parts(parts, state)
                .await
                .map_err(|_| ApiError::internal("client address", NoPeer))?;
        let peer = peer.ip();
        let ip = client_address(peer, &parts.headers, |ip| {
            state.identity.is_trusted_proxy(ip)
        })
        .map_err(|_| ApiError::BadRequest)?;
        Ok(Self {
            ip,
            source: canonical(ip).to_string(),
            browser: browser_summary(&parts.headers),
        })
    }
}

/// Access levels (contracts/auth-api.md § Conventions).
pub mod level {
    /// A session at level `enrollment` or `full`.
    pub struct Enrollment;
    /// A `full` session.
    pub struct Full;
    /// A `full` session reauthenticated within the last 5 minutes.
    pub struct Recent;
}

/// What a level demands of a live session.
pub trait Requirement: Send + Sync + 'static {
    /// Judged on the database clock (`live.checked_at`) only.
    fn check(live: &sessions::Live) -> Result<(), ApiError>;
}

impl Requirement for level::Enrollment {
    fn check(_: &sessions::Live) -> Result<(), ApiError> {
        Ok(())
    }
}

impl Requirement for level::Full {
    fn check(live: &sessions::Live) -> Result<(), ApiError> {
        match live.level {
            sessions::Level::Full => Ok(()),
            sessions::Level::Enrollment => Err(ApiError::EnrollmentRequired),
        }
    }
}

impl Requirement for level::Recent {
    fn check(live: &sessions::Live) -> Result<(), ApiError> {
        level::Full::check(live)?;
        // `reauthenticated_at` is the database's `now()`: compare it with the same clock, never
        // the API's, which may differ or step.
        let now = live.checked_at;
        let recent = live
            .reauthenticated_at
            .is_some_and(|at| at <= now && now - at <= sessions::RECENT);
        if recent {
            Ok(())
        } else {
            Err(ApiError::ReauthenticationRequired)
        }
    }
}

/// An authenticated request at level `R` (R3, R7).
///
/// - The session cookie is hashed and validated, and the session touched, in one conditional
///   update; no row means `401 #unauthenticated`.
/// - Unsafe methods must pass the Origin and synchronizer-token checks, or get `403 #csrf` and a
///   `csrf_rejected` event.
/// - A session below `R` gets `403 #enrollment-required` or `#reauthentication-required`.
pub struct Session<R> {
    pub live: sessions::Live,
    /// The derived CSRF token for forms (R7); a secret-bearing value, never logged.
    pub csrf_token: String,
    pub client: Client,
    _level: std::marker::PhantomData<R>,
}

impl<R> std::fmt::Debug for Session<R> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Session")
            .field("id", &self.live.id)
            .field("level", &self.live.level)
            .finish_non_exhaustive()
    }
}

impl<R: Requirement> FromRequestParts<AppState> for Session<R> {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut axum::http::request::Parts,
        state: &AppState,
    ) -> Result<Self, ApiError> {
        let client = Client::from_request_parts(parts, state).await?;
        let name =
            sessions::cookie_name(sessions::CookieKind::Session, state.identity.secure_cookies);
        let raw = sessions::read_cookie(&parts.headers, name).ok_or(ApiError::Unauthenticated)?;
        let hash = sessions::hash_presented(raw).ok_or(ApiError::Unauthenticated)?;
        let Some(live) = sessions::validate_and_touch(&state.pool, &hash)
            .await
            .map_err(|e| ApiError::internal("session lookup", e))?
        else {
            // Expired on use: recorded once (security review F4). The answer is 401 either way.
            if let Err(e) =
                sessions::take_expired(&state.pool, &hash, &client.source, &client.browser).await
            {
                tracing::error!(
                    error = crate::core::db::error_kind(&e),
                    "session expiry not recorded"
                );
            }
            return Err(ApiError::Unauthenticated);
        };
        if !parts.method.is_safe()
            && let Err(why) =
                check_csrf(&parts.headers, &state.identity.site_origin, &live.csrf_hash)
        {
            let event = Event::new(EventType::CsrfRejected, Outcome::Failure)
                .session(live.id)
                .client(&client.source, &client.browser)
                .details(Details {
                    csrf: Some(why),
                    ..Details::default()
                });
            events::record_or_log(&state.pool, &event).await;
            return Err(ApiError::Csrf);
        }
        R::check(&live)?;
        Ok(Self {
            csrf_token: sessions::csrf_token(raw),
            live,
            client,
            _level: std::marker::PhantomData,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::HeaderValue;

    fn ip(s: &str) -> IpAddr {
        s.parse().unwrap()
    }
    fn trusted(peer: IpAddr) -> bool {
        peer == ip("172.31.240.5")
    }
    fn xff(values: &[&str]) -> HeaderMap {
        let mut h = HeaderMap::new();
        for v in values {
            h.append(X_FORWARDED_FOR, HeaderValue::from_str(v).unwrap());
        }
        h
    }

    /// A full session validated at `db_now` by the database clock, reauthenticated at
    /// `reauthenticated` by that clock.
    fn full(
        db_now: time::OffsetDateTime,
        reauthenticated: Option<time::OffsetDateTime>,
    ) -> sessions::Live {
        sessions::Live {
            id: uuid::Uuid::nil(),
            level: sessions::Level::Full,
            csrf_hash: Vec::new(),
            created_at: db_now - time::Duration::hours(1),
            idle_expires_at: db_now + time::Duration::hours(1),
            absolute_expires_at: db_now + time::Duration::hours(11),
            reauthenticated_at: reauthenticated,
            checked_at: db_now,
            recovery_sign_in: false,
            sign_in_id: uuid::Uuid::nil(),
        }
    }

    // The identity_enroll_binding flake: the database clock and the API's differ (or the host
    // clock steps), so recency is judged on the clock that wrote `reauthenticated_at`. Here the
    // database clock runs an hour ahead of, or behind, the API's.
    #[test]
    fn recency_is_judged_by_the_clock_that_wrote_it() {
        use time::Duration as D;
        let ahead = time::OffsetDateTime::now_utc() + D::hours(1);
        let recent = |at| level::Recent::check(&full(ahead, at));
        assert!(
            recent(Some(ahead)).is_ok(),
            "reauthenticated in this instant"
        );
        assert!(recent(Some(ahead - D::minutes(4))).is_ok());
        assert!(
            recent(Some(ahead - D::minutes(6))).is_err(),
            "older than 5 minutes"
        );
        assert!(
            recent(Some(ahead + D::seconds(1))).is_err(),
            "after the check"
        );
        assert!(recent(None).is_err(), "never reauthenticated");
        let behind = time::OffsetDateTime::now_utc() - D::hours(1);
        assert!(level::Recent::check(&full(behind, Some(behind - D::minutes(1)))).is_ok());
    }

    // T023 [V:A,C]
    #[test]
    fn uses_one_forwarded_address_from_a_trusted_peer() {
        let addr = client_address(ip("172.31.240.5"), &xff(&["203.0.113.9"]), trusted);
        assert_eq!(addr, Ok(ip("203.0.113.9")));
        let addr = client_address(ip("172.31.240.5"), &xff(&[" 2001:db8::1 "]), trusted);
        assert_eq!(addr, Ok(ip("2001:db8::1")));
        // A trusted peer without the header is the client itself.
        assert_eq!(
            client_address(ip("172.31.240.5"), &HeaderMap::new(), trusted),
            Ok(ip("172.31.240.5"))
        );
    }

    #[test]
    fn ignores_the_header_from_an_untrusted_peer() {
        let spoofed = xff(&["198.51.100.1"]);
        assert_eq!(
            client_address(ip("203.0.113.50"), &spoofed, trusted),
            Ok(ip("203.0.113.50"))
        );
        // Even a malformed header is irrelevant from an untrusted peer.
        assert_eq!(
            client_address(ip("203.0.113.50"), &xff(&["a, b"]), trusted),
            Ok(ip("203.0.113.50"))
        );
    }

    #[test]
    fn refuses_several_or_malformed_values_from_a_trusted_peer() {
        let peer = ip("172.31.240.5");
        for (h, e) in [
            (
                xff(&["198.51.100.1, 203.0.113.9"]),
                ClientAddrError::Multiple,
            ),
            (
                xff(&["198.51.100.1", "203.0.113.9"]),
                ClientAddrError::Multiple,
            ),
            (xff(&["unknown"]), ClientAddrError::Malformed),
            (xff(&["203.0.113.9:443"]), ClientAddrError::Malformed),
            (xff(&[""]), ClientAddrError::Malformed),
        ] {
            assert_eq!(client_address(peer, &h, trusted), Err(e), "{h:?}");
        }
    }

    #[test]
    fn reduces_ipv6_to_its_64_and_maps_ipv4() {
        assert_eq!(
            source_key(ip("2001:db8:1:2:aaaa:bbbb:cccc:dddd")),
            "src:2001:db8:1:2::/64"
        );
        assert_eq!(
            source_key(ip("2001:db8:1:2::1")),
            source_key(ip("2001:db8:1:2:ffff::9"))
        );
        assert_ne!(
            source_key(ip("2001:db8:1:2::1")),
            source_key(ip("2001:db8:1:3::1"))
        );
        assert_eq!(source_key(ip("203.0.113.9")), "src:203.0.113.9");
        assert_eq!(source_key(ip("::ffff:203.0.113.9")), "src:203.0.113.9");
    }

    // T024 [V:C]
    const ORIGIN: &str = "https://example.test";

    fn request(origin: Option<&str>, site: Option<&str>, token: Option<&str>) -> HeaderMap {
        let mut h = HeaderMap::new();
        if let Some(o) = origin {
            h.insert(header::ORIGIN, HeaderValue::from_str(o).unwrap());
        }
        if let Some(s) = site {
            h.insert(SEC_FETCH_SITE, HeaderValue::from_str(s).unwrap());
        }
        if let Some(t) = token {
            h.insert(X_CSRF_TOKEN, HeaderValue::from_str(t).unwrap());
        }
        h
    }

    #[test]
    fn csrf_guard_accepts_only_the_exact_origin_and_token() {
        let mine = sessions::NewToken::generate().unwrap();
        let other = sessions::NewToken::generate().unwrap();
        let ok = request(Some(ORIGIN), Some("same-origin"), Some(mine.expose()));
        assert_eq!(check_csrf(&ok, ORIGIN, &mine.hash), Ok(()));
        // Sec-Fetch-Site is optional (older browsers, server-side forwarders).
        let ok = request(Some(ORIGIN), None, Some(mine.expose()));
        assert_eq!(check_csrf(&ok, ORIGIN, &mine.hash), Ok(()));

        for (h, why) in [
            (request(Some(ORIGIN), None, None), CsrfFailure::MissingToken),
            (
                request(Some(ORIGIN), None, Some("nope")),
                CsrfFailure::WrongToken,
            ),
            (
                request(Some(ORIGIN), None, Some(other.expose())),
                CsrfFailure::WrongToken,
            ),
            (
                request(None, None, Some(mine.expose())),
                CsrfFailure::MissingOrigin,
            ),
            (
                request(Some("https://evil.test"), None, Some(mine.expose())),
                CsrfFailure::ForeignOrigin,
            ),
            (
                request(
                    Some("https://example.test.evil.test"),
                    None,
                    Some(mine.expose()),
                ),
                CsrfFailure::ForeignOrigin,
            ),
            (
                request(Some("null"), None, Some(mine.expose())),
                CsrfFailure::ForeignOrigin,
            ),
            (
                request(Some(ORIGIN), Some("same-site"), Some(mine.expose())),
                CsrfFailure::CrossSite,
            ),
            (
                request(Some(ORIGIN), Some("cross-site"), Some(mine.expose())),
                CsrfFailure::CrossSite,
            ),
            (
                request(Some(ORIGIN), Some("none"), Some(mine.expose())),
                CsrfFailure::CrossSite,
            ),
        ] {
            assert_eq!(check_csrf(&h, ORIGIN, &mine.hash), Err(why), "{h:?}");
        }
    }

    #[test]
    fn csrf_guard_refuses_a_repeated_token_header() {
        let mine = sessions::NewToken::generate().unwrap();
        let mut h = request(Some(ORIGIN), None, Some(mine.expose()));
        h.append(X_CSRF_TOKEN, HeaderValue::from_str(mine.expose()).unwrap());
        assert_eq!(
            check_csrf(&h, ORIGIN, &mine.hash),
            Err(CsrfFailure::MissingToken)
        );
    }

    #[test]
    fn summarizes_browsers_without_keeping_the_user_agent() {
        let ua = |s: &str| {
            let mut h = HeaderMap::new();
            h.insert(header::USER_AGENT, HeaderValue::from_str(s).unwrap());
            browser_summary(&h)
        };
        assert_eq!(
            ua("Mozilla/5.0 (Windows NT 10.0; Win64; x64; rv:140.0) Gecko/20100101 Firefox/140.0"),
            "Firefox on Windows"
        );
        assert_eq!(
            ua(
                "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/140.0.0.0 Safari/537.36"
            ),
            "Chrome on macOS"
        );
        assert_eq!(
            ua(
                "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/140.0.0.0 Safari/537.36 Edg/140.0.0.0"
            ),
            "Edge on Windows"
        );
        assert_eq!(
            ua(
                "Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.0 Mobile/15E148 Safari/604.1"
            ),
            "Safari on iOS"
        );
        assert_eq!(
            browser_summary(&HeaderMap::new()),
            "Unknown browser on unknown OS"
        );
        assert!(ua(&"x".repeat(4000)).len() <= 64);
    }
}
