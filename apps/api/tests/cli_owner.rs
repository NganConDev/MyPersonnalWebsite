//! Feature 004 T076, `owner create` cases (pulled forward for the MVP; `owner reset` follows in
//! US6). Runs the real binary against a test database with the runtime login, as compose does.
mod common;

use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::process::{Command, Output, Stdio};

use common::roles::{login, runtime_user};
use sqlx::PgPool;

const GOOD: &str = "tide-lantern-orbit-42";

fn runtime_url(admin: &PgPool) -> String {
    let o = admin.connect_options();
    format!(
        "postgres://{}:{}@{}:{}/{}",
        runtime_user(),
        login("APP_DB_PASSWORD", ""),
        o.get_host(),
        o.get_port(),
        o.get_database().unwrap()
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
