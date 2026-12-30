//! Entry point. Subcommands: `serve` (default), `migrate`, `owner …`, `portfolio import …`,
//! `healthcheck [--ready]`, `openapi`.

use std::process::ExitCode;
use std::time::Duration;

use api::config::{Config, Secret};
use api::core::db::{self, ApplyError, RetryPolicy};
use api::core::telemetry;
use api::{AppState, build_app};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::watch;

/// Hard deadline for graceful shutdown (research R15).
const SHUTDOWN_DEADLINE: Duration = Duration::from_secs(10);

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let runtime = match tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
    {
        Ok(rt) => rt,
        Err(err) => {
            eprintln!("failed to start async runtime: {err}");
            return ExitCode::FAILURE;
        }
    };
    match args.first().map(String::as_str) {
        None | Some("serve") => runtime.block_on(serve()),
        Some("openapi") => {
            print!("{}", api::openapi::json());
            ExitCode::SUCCESS
        }
        Some("migrate") => runtime.block_on(migrate()),
        Some("owner") => runtime.block_on(api::features::identity::cli::owner(&args[1..])),
        Some("portfolio") => runtime.block_on(api::features::portfolio::import::cli(&args[1..])),
        Some("healthcheck") => runtime.block_on(healthcheck(args.iter().any(|a| a == "--ready"))),
        Some(other) => {
            eprintln!(
                "unknown command `{other}`; expected serve | migrate | owner | portfolio import | healthcheck [--ready] | openapi"
            );
            ExitCode::from(2)
        }
    }
}

async fn serve() -> ExitCode {
    let config = match Config::from_env() {
        Ok(c) => c,
        Err(err) => {
            eprintln!("{err}");
            return ExitCode::from(2);
        }
    };
    telemetry::init(config.log_format, &config.log_filter);

    let pool = match db::connect_lazy(&config.database_url) {
        Ok(p) => p,
        Err(err) => {
            tracing::error!(error = %err, "invalid database configuration");
            return ExitCode::from(2);
        }
    };

    let listener = match TcpListener::bind(config.bind_addr).await {
        Ok(l) => l,
        Err(err) if err.kind() == std::io::ErrorKind::AddrInUse => {
            tracing::error!(
                addr = %config.bind_addr,
                "address already in use: stop the other process or set API_BIND_ADDR to a free port"
            );
            return ExitCode::from(3);
        }
        Err(err) => {
            tracing::error!(addr = %config.bind_addr, error = %err, "failed to bind");
            return ExitCode::FAILURE;
        }
    };

    let (shutdown_tx, shutdown_rx) = watch::channel(false);
    let media = api::features::media::Media::from_config(&config);
    let media_store = media.store.clone();
    let app = build_app(
        AppState::new(
            pool.clone(),
            api::features::identity::Settings::from_config(&config),
        )
        .with_media(media)
        .with_app_env(config.app_env),
    );
    tracing::info!(addr = %config.bind_addr, version = api::VERSION, "api listening");

    let retention = match config
        .retention_database_url
        .as_ref()
        .map(|u| u.expose().parse())
    {
        None => None,
        Some(Ok(options)) => Some(options),
        Some(Err(_)) => {
            tracing::error!("invalid RETENTION_DATABASE_URL");
            return ExitCode::from(2);
        }
    };
    let cleanup =
        api::features::identity::jobs::spawn(pool.clone(), retention, shutdown_rx.clone());
    let sweep = api::features::media::sweep::spawn(pool.clone(), media_store, shutdown_rx.clone());
    let scheduler = api::features::publishing::scheduler::spawn(
        pool.clone(),
        api::features::portfolio::registry(),
        shutdown_rx.clone(),
    );
    let server = tokio::spawn(api::run(listener, app, pool, shutdown_rx));

    shutdown_signal().await;
    tracing::info!("shutdown signal received; draining requests");
    let _ = shutdown_tx.send(true);

    // The cleanup stops at the signal; a run in progress rolls back.
    cleanup.abort();
    sweep.abort();
    scheduler.abort();
    match tokio::time::timeout(SHUTDOWN_DEADLINE, server).await {
        Ok(Ok(Ok(()))) => {
            tracing::info!("shutdown complete");
            ExitCode::SUCCESS
        }
        Ok(_) => {
            tracing::error!("server failed during shutdown");
            ExitCode::FAILURE
        }
        Err(_) => {
            tracing::error!("shutdown deadline exceeded; exiting");
            ExitCode::FAILURE
        }
    }
}

/// How long `migrate` waits for the database before giving up.
const MIGRATE_DEADLINE: Duration = Duration::from_secs(60);

/// `api migrate` (research R17): applies embedded migrations as `app_migrator` using
/// `MIGRATION_DATABASE_URL`, then exits. Exit codes: 0 applied, 1 failed, 2 configuration,
/// 6 roles not upgraded (run `make db-roles`).
async fn migrate() -> ExitCode {
    telemetry::init(
        api::config::LogFormat::from_env_or_json(),
        &std::env::var("RUST_LOG").unwrap_or_else(|_| "info".to_owned()),
    );
    let url = match std::env::var("MIGRATION_DATABASE_URL") {
        Ok(v) if v.starts_with("postgres://") || v.starts_with("postgresql://") => Secret::new(v),
        Ok(_) => {
            eprintln!("invalid configuration: MIGRATION_DATABASE_URL (expected a postgres:// URL)");
            return ExitCode::from(2);
        }
        Err(_) => {
            eprintln!("missing configuration: MIGRATION_DATABASE_URL");
            return ExitCode::from(2);
        }
    };
    match db::migrate(
        &url,
        &db::MIGRATOR,
        RetryPolicy::default(),
        MIGRATE_DEADLINE,
    )
    .await
    {
        Ok(()) => {
            tracing::info!(version = api::VERSION, "migrations applied");
            ExitCode::SUCCESS
        }
        Err(err @ ApplyError::RolesNotUpgraded) => {
            tracing::error!(error = %err, "migrate stopped");
            ExitCode::from(6)
        }
        Err(err) => {
            tracing::error!(error = %err, "migrate failed");
            ExitCode::FAILURE
        }
    }
}

async fn shutdown_signal() {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };
    #[cfg(unix)]
    let term = async {
        match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            Ok(mut s) => {
                s.recv().await;
            }
            Err(_) => std::future::pending::<()>().await,
        }
    };
    #[cfg(not(unix))]
    let term = std::future::pending::<()>();
    tokio::select! {
        () = ctrl_c => {},
        () = term => {},
    }
}

/// Container health check without curl: minimal HTTP/1.1 GET over TCP. Exit 0 only on 200.
async fn healthcheck(ready: bool) -> ExitCode {
    let port = std::env::var("API_BIND_ADDR")
        .ok()
        .and_then(|a| a.rsplit(':').next().map(str::to_owned))
        .unwrap_or_else(|| "8080".to_owned());
    let path = if ready {
        "/api/v1/health/ready"
    } else {
        "/api/v1/health/live"
    };
    let probe = async {
        let mut stream = TcpStream::connect(format!("127.0.0.1:{port}")).await?;
        let req = format!("GET {path} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n");
        stream.write_all(req.as_bytes()).await?;
        let mut head = [0u8; 12];
        stream.read_exact(&mut head).await?;
        Ok::<bool, std::io::Error>(head.starts_with(b"HTTP/1.1 200"))
    };
    match tokio::time::timeout(Duration::from_secs(3), probe).await {
        Ok(Ok(true)) => ExitCode::SUCCESS,
        _ => ExitCode::FAILURE,
    }
}
