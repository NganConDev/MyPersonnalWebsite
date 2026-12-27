//! Feature 004 T076: `owner create` and `owner reset`. Runs the real binary against a test
//! database acting as the runtime role, as compose does.
//!
//! The binary connects with the bootstrap credentials the test harness already authenticated with
//! and becomes the runtime login user at connection start (`options=-c role=…`), so it has exactly
//! that user's privileges. It never uses the runtime user's password: login passwords are
//! cluster-wide and belong to whichever stack's `.env` set them last, so a test that depends on
//! them fails whenever another checkout's run (or `make db-roles`) has set different ones.
mod common;

use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::process::{Command, Output, Stdio};

use common::roles::{refused, runtime_user};
use sqlx::{Connection, PgPool};

const GOOD: &str = "tide-lantern-orbit-42";

fn runtime_url(admin: &PgPool) -> String {
    // The harness's own URL (loaded by sqlx::test, `.env` included), pointed at this test's
    // database, with the session role set to the runtime login user at startup.
    let base = std::env::var("DATABASE_URL").expect("DATABASE_URL");
    let base = base.split('?').next().unwrap();
    let server = &base[..base.rfind('/').expect("DATABASE_URL has a database")];
    format!(
        "{server}/{}?options=-c%20role%3D{}",
        admin.connect_options().get_database().unwrap(),
        runtime_user()
    )
}

fn run(admin: &PgPool, args: &[&str], stdin: Option<&str>) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_api"))
        .arg("owner")
        .args(args)
        .env_clear()
        .env("DATABASE_URL", runtime_url(admin))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    {
        let mut input = child.stdin.take().unwrap();
        if let Some(s) = stdin {
            input.write_all(s.as_bytes()).unwrap();
        }
    }
    child.wait_with_output().unwrap()
}

fn code(o: &Output) -> i32 {
    o.status.code().unwrap()
}

fn text(o: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&o.stdout),
        String::from_utf8_lossy(&o.stderr)
    )
}

async fn owners(admin: &PgPool) -> i64 {
    sqlx::query_scalar!(r#"SELECT count(*) AS "n!" FROM owner"#)
        .fetch_one(admin)
        .await
        .unwrap()
}

/// The binary itself runs as the runtime role: take away one runtime grant it needs (in this
/// test's database only) and the same command fails and changes nothing; a superuser session
/// would not have noticed. Granted back, it succeeds.
#[sqlx::test(migrations = false)]
async fn the_spawned_cli_is_bound_by_the_runtime_grants(admin: PgPool) {
    common::roles::migrated(&admin).await;
    seeded(&admin).await;
    let before = state(&admin).await;
    let grant = |verb: &str| {
        format!(
            r#"{verb} INSERT ON security_events {} app_runtime, "{}""#,
            if verb == "GRANT" { "TO" } else { "FROM" },
            runtime_user()
        )
    };
    sqlx::raw_sql(sqlx::AssertSqlSafe(grant("REVOKE")))
        .execute(&admin)
        .await
        .unwrap();
    let o = run(&admin, &["reset", "--throttle"], None);
    assert_ne!(code(&o), 0, "ran without the runtime grant: {}", text(&o));
    assert_eq!(state(&admin).await.failed, before.failed, "rolled back");
    assert_eq!(events(&admin, "throttle_cleared").await, 0);

    sqlx::raw_sql(sqlx::AssertSqlSafe(grant("GRANT")))
        .execute(&admin)
        .await
        .unwrap();
    let o = run(&admin, &["reset", "--throttle"], None);
    assert_eq!(code(&o), 0, "{}", text(&o));
    assert_eq!(state(&admin).await.failed, 0);
    assert_eq!(events(&admin, "throttle_cleared").await, 1);
}

/// The URL the CLI gets drops to the runtime login user at connection start: the session has that
/// user's privileges and none of the bootstrap superuser's. (Only `RESET ROLE` would undo it; the
/// binary never issues one.)
#[sqlx::test(migrations = false)]
async fn the_cli_connection_has_only_the_runtime_users_privileges(admin: PgPool) {
    common::roles::migrated(&admin).await;
    let mut conn = sqlx::PgConnection::connect(&runtime_url(&admin))
        .await
        .unwrap();
    let (user, superuser): (String, bool) = sqlx::query_as(
        "SELECT current_user::text, rolsuper FROM pg_roles WHERE rolname = current_user",
    )
    .fetch_one(&mut conn)
    .await
    .unwrap();
    assert_eq!(user, runtime_user());
    assert!(!superuser);
    // What only the bootstrap user (or the migrator) may do is refused with 42501.
    for sql in [
        "CREATE ROLE nnk_cli_probe",
        "DELETE FROM security_events",
        "TRUNCATE owner",
        "CREATE TABLE public.cli_probe (id int)",
        "ALTER TABLE owner ADD COLUMN probe int",
    ] {
        assert!(refused(&mut conn, sql).await, "allowed: {sql}");
    }
    // …while the runtime grants the CLI needs still work.
    assert!(!refused(&mut conn, "SELECT count(*) FROM owner").await);
}

#[sqlx::test(migrations = false)]
async fn create_makes_one_owner_without_totp_and_a_second_run_exits_3(admin: PgPool) {
    common::roles::migrated(&admin).await;
    let o = run(
        &admin,
        &["create", "--username", "NNK"],
        Some(&format!("{GOOD}\n")),
    );
    assert_eq!(code(&o), 0, "{}", text(&o));
    assert_eq!(String::from_utf8_lossy(&o.stdout), "owner created: nnk\n");
    assert!(!text(&o).contains(GOOD));
    let totp = sqlx::query_scalar!(r#"SELECT count(*) AS "n!" FROM owner_totp"#)
        .fetch_one(&admin)
        .await
        .unwrap();
    assert_eq!((owners(&admin).await, totp), (1, 0));
    let provisioned = sqlx::query_scalar!(
        r#"SELECT count(*) AS "n!" FROM security_events WHERE event_type = 'owner_provisioned'"#
    )
    .fetch_one(&admin)
    .await
    .unwrap();
    assert_eq!(provisioned, 1);

    let again = run(&admin, &["create", "--username", "other"], Some(GOOD));
    assert_eq!(code(&again), 3, "{}", text(&again));
    assert_eq!(owners(&admin).await, 1);
}

#[sqlx::test(migrations = false)]
async fn concurrent_runs_create_one_owner(admin: PgPool) {
    common::roles::migrated(&admin).await;
    let a = admin.clone();
    let b = admin.clone();
    let (x, y) = tokio::join!(
        tokio::task::spawn_blocking(move || run(
            &a,
            &["create", "--username", "first"],
            Some(GOOD)
        )),
        tokio::task::spawn_blocking(move || run(
            &b,
            &["create", "--username", "second"],
            Some(GOOD)
        )),
    );
    let mut codes = [code(&x.unwrap()), code(&y.unwrap())];
    codes.sort();
    assert_eq!(codes, [0, 3]);
    assert_eq!(owners(&admin).await, 1);
}

#[sqlx::test(migrations = false)]
async fn invalid_usernames_and_weak_passwords_exit_4_and_change_nothing(admin: PgPool) {
    common::roles::migrated(&admin).await;
    for (user, pass) in [
        ("ab", GOOD),
        ("has space", GOOD),
        ("nnk", "Xq7!zz"),
        ("nnk", "password1234"),
    ] {
        let o = run(&admin, &["create", "--username", user], Some(pass));
        assert_eq!(code(&o), 4, "{user}: {}", text(&o));
        assert!(
            !text(&o).contains(pass) || pass == GOOD,
            "never echoes the password"
        );
    }
    assert_eq!(owners(&admin).await, 0);
}

#[sqlx::test(migrations = false)]
async fn the_password_file_must_be_0600(admin: PgPool) {
    common::roles::migrated(&admin).await;
    let dir = std::env::temp_dir().join(format!("nnk-cli-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir(&dir).unwrap();
    let file = dir.join("pw");
    std::fs::write(&file, format!("{GOOD}\n")).unwrap();
    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o644)).unwrap();
    let path = file.to_str().unwrap();
    let o = run(
        &admin,
        &["create", "--username", "nnk", "--password-file", path],
        None,
    );
    assert_eq!(code(&o), 1, "{}", text(&o));
    assert!(text(&o).contains("0600"));
    assert_eq!(owners(&admin).await, 0);

    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o600)).unwrap();
    let o = run(
        &admin,
        &["create", "--username", "nnk", "--password-file", path],
        None,
    );
    assert_eq!(code(&o), 0, "{}", text(&o));
    std::fs::remove_dir_all(dir).unwrap();
}

#[sqlx::test(migrations = false)]
async fn a_failure_partway_through_rolls_back(admin: PgPool) {
    common::roles::migrated(&admin).await;
    // Make the event insert (after the owner insert, same transaction) fail.
    sqlx::query!("REVOKE INSERT ON security_events FROM app_runtime")
        .execute(&admin)
        .await
        .unwrap();
    let o = run(&admin, &["create", "--username", "nnk"], Some(GOOD));
    sqlx::query!("GRANT INSERT ON security_events TO app_runtime")
        .execute(&admin)
        .await
        .unwrap();
    assert_eq!(code(&o), 1, "{}", text(&o));
    assert_eq!(owners(&admin).await, 0, "the owner insert rolled back");
}

const NEW: &str = "cobalt-lantern-river-58";

/// An owner with a verified authenticator, recovery codes, two live sessions, a pending
/// challenge and some failed attempts, made through the runtime pool.
async fn seeded(admin: &PgPool) -> PgPool {
    let pool = common::runtime_pool(admin).await;
    let owner = common::identity::provision(&pool, true).await;
    for (source, browser) in [("192.0.2.1", "A"), ("192.0.2.2", "B")] {
        api::features::identity::sessions::create(
            &pool,
            owner,
            api::features::identity::sessions::Level::Full,
            source,
            browser,
        )
        .await
        .unwrap();
    }
    api::features::identity::challenge::create(&pool, "192.0.2.3", "C")
        .await
        .unwrap();
    sqlx::query!(
        "INSERT INTO recovery_codes (id, owner_id, lookup, secret_hash, batch_id, created_at)
         VALUES ($1, $2, 'ABCD', '$argon2id$v=19$m=8,t=1,p=1$c2FsdHNhbHQ$aGFzaA', $3, now())",
        uuid::Uuid::new_v4(),
        owner,
        uuid::Uuid::new_v4()
    )
    .execute(admin)
    .await
    .unwrap();
    sqlx::query!(
        "UPDATE owner SET failed_attempts = 7, next_attempt_at = now() + interval '30 seconds'"
    )
    .execute(admin)
    .await
    .unwrap();
    pool
}

struct State {
    hash: String,
    totp: i64,
    codes: i64,
    live_sessions: i64,
    open_challenges: i64,
    failed: i32,
}

async fn state(admin: &PgPool) -> State {
    let r = sqlx::query!(
        r#"SELECT password_hash AS "hash!", failed_attempts AS "failed!",
             (SELECT count(*) FROM owner_totp) AS "totp!",
             (SELECT count(*) FROM recovery_codes) AS "codes!",
             (SELECT count(*) FROM sessions WHERE revoked_at IS NULL) AS "live!",
             (SELECT count(*) FROM auth_challenges WHERE consumed_at IS NULL) AS "open!"
           FROM owner"#
    )
    .fetch_one(admin)
    .await
    .unwrap();
    State {
        hash: r.hash,
        totp: r.totp,
        codes: r.codes,
        live_sessions: r.live,
        open_challenges: r.open,
        failed: r.failed,
    }
}

async fn events(admin: &PgPool, kind: &str) -> i64 {
    sqlx::query_scalar!(
        r#"SELECT count(*) AS "n!" FROM security_events WHERE event_type::text = $1"#,
        kind
    )
    .fetch_one(admin)
    .await
    .unwrap()
}

#[sqlx::test(migrations = false)]
async fn reset_password_replaces_it_and_ends_every_session(admin: PgPool) {
    common::roles::migrated(&admin).await;
    seeded(&admin).await;
    let before = state(&admin).await;
    let o = run(&admin, &["reset", "--password"], Some(&format!("{NEW}\n")));
    assert_eq!(code(&o), 0, "{}", text(&o));
    assert_eq!(
        String::from_utf8_lossy(&o.stdout),
        "owner reset: password; sessions revoked: 2\n"
    );
    assert!(!text(&o).contains(NEW));
    let after = state(&admin).await;
    assert_ne!(after.hash, before.hash);
    assert_eq!(
        (after.totp, after.codes),
        (1, 1),
        "the second factor is kept"
    );
    assert_eq!((after.live_sessions, after.open_challenges), (0, 0));
    assert_eq!(after.failed, 0);
    assert_eq!(events(&admin, "operator_password_reset").await, 1);
    let reasons =
        sqlx::query_scalar!(r#"SELECT DISTINCT revoked_reason::text AS "r!" FROM sessions"#)
            .fetch_all(&admin)
            .await
            .unwrap();
    assert_eq!(reasons, ["operator_reset"]);
}

#[sqlx::test(migrations = false)]
async fn reset_second_factor_removes_totp_and_codes_and_keeps_the_password(admin: PgPool) {
    common::roles::migrated(&admin).await;
    seeded(&admin).await;
    let before = state(&admin).await;
    let o = run(&admin, &["reset", "--second-factor"], None);
    assert_eq!(code(&o), 0, "{}", text(&o));
    assert_eq!(
        String::from_utf8_lossy(&o.stdout),
        "owner reset: second factor; sessions revoked: 2\n"
    );
    let after = state(&admin).await;
    assert_eq!(after.hash, before.hash, "the password is kept");
    assert_eq!((after.totp, after.codes), (0, 0));
    assert_eq!((after.live_sessions, after.open_challenges), (0, 0));
    assert_eq!(events(&admin, "operator_second_factor_reset").await, 1);
    assert_eq!(events(&admin, "operator_password_reset").await, 0);
}

#[sqlx::test(migrations = false)]
async fn reset_all_does_both(admin: PgPool) {
    common::roles::migrated(&admin).await;
    seeded(&admin).await;
    let before = state(&admin).await;
    let o = run(&admin, &["reset", "--all"], Some(NEW));
    assert_eq!(code(&o), 0, "{}", text(&o));
    assert_eq!(
        String::from_utf8_lossy(&o.stdout),
        "owner reset: password, second factor; sessions revoked: 2\n"
    );
    let after = state(&admin).await;
    assert_ne!(after.hash, before.hash);
    assert_eq!((after.totp, after.codes, after.live_sessions), (0, 0, 0));
    assert_eq!(events(&admin, "operator_password_reset").await, 1);
    assert_eq!(events(&admin, "operator_second_factor_reset").await, 1);
}

#[sqlx::test(migrations = false)]
async fn reset_throttle_clears_only_the_counters(admin: PgPool) {
    common::roles::migrated(&admin).await;
    seeded(&admin).await;
    let before = state(&admin).await;
    let o = run(&admin, &["reset", "--throttle"], None);
    assert_eq!(code(&o), 0, "{}", text(&o));
    assert_eq!(
        String::from_utf8_lossy(&o.stdout),
        "owner reset: throttle cleared\n"
    );
    let after = state(&admin).await;
    assert_eq!(after.failed, 0);
    assert_eq!(after.hash, before.hash);
    assert_eq!(
        (
            after.totp,
            after.codes,
            after.live_sessions,
            after.open_challenges
        ),
        (
            before.totp,
            before.codes,
            before.live_sessions,
            before.open_challenges
        ),
        "no session or credential effects"
    );
    assert_eq!(events(&admin, "throttle_cleared").await, 1);
}

#[sqlx::test(migrations = false)]
async fn reset_without_an_owner_exits_5_and_a_weak_password_exits_4(admin: PgPool) {
    common::roles::migrated(&admin).await;
    let o = run(&admin, &["reset", "--second-factor"], None);
    assert_eq!(code(&o), 5, "{}", text(&o));
    seeded(&admin).await;
    let before = state(&admin).await;
    let o = run(&admin, &["reset", "--password"], Some("short"));
    assert_eq!(code(&o), 4, "{}", text(&o));
    assert!(!text(&o).contains("short\n"));
    let after = state(&admin).await;
    assert_eq!(after.hash, before.hash);
    assert_eq!(after.live_sessions, 2, "nothing changed");
    let o = run(&admin, &["reset", "--password", "plain-value"], None);
    assert_eq!(code(&o), 2, "no password value on the command line");
}

/// Research R21: a sign-in that checked the password before the reset opens nothing after it,
/// with an authenticator (a challenge) or without one (an enrollment session).
#[sqlx::test(migrations = false)]
async fn a_sign_in_overtaken_by_a_password_reset_is_refused(admin: PgPool) {
    use common::identity::{Browser, PASSWORD, USERNAME, held_hasher, provision, until_reserved};
    let pool = common::runtime_pool(&admin).await;
    provision(&pool, true).await;
    for with_totp in [true, false] {
        if !with_totp {
            let o = run(&admin, &["reset", "--all"], Some(PASSWORD));
            assert_eq!(code(&o), 0, "{}", text(&o));
        }
        let (hasher, release) = held_hasher().await;
        let mut late = Browser::with_hasher(pool.clone(), "198.51.100.7:4000", hasher);
        let sign_in = tokio::spawn(async move { late.sign_in(USERNAME, PASSWORD).await });
        until_reserved(&admin, None).await;
        let o = run(&admin, &["reset", "--password"], Some(NEW));
        assert_eq!(code(&o), 0, "{}", text(&o));
        drop(release);

        let r = sign_in.await.unwrap();
        assert_eq!(r.status, 401, "with_totp {with_totp}: {}", r.text);
        let s = state(&admin).await;
        assert_eq!((s.live_sessions, s.open_challenges), (0, 0));
        // The new password works.
        let mut b = Browser::new(pool.clone(), "203.0.113.9:4000");
        let r = b.sign_in(USERNAME, NEW).await;
        assert_eq!(r.status, 200, "{}", r.text);
        // Back to the first password for the next round.
        let o = run(&admin, &["reset", "--password"], Some(PASSWORD));
        assert_eq!(code(&o), 0, "{}", text(&o));
    }
}
