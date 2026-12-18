//! AT-22: graceful shutdown drains in-flight requests, stops the migrator, closes the pool.
mod common;

use std::time::{Duration, Instant};

use api::AppState;
use api::core::db::{MigrationStatus, spawn_migrator};
use axum::routing::get;
use common::*;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::watch;

async fn raw_get(addr: std::net::SocketAddr, path: &str) -> String {
    let mut stream = TcpStream::connect(addr).await.unwrap();
    let req = format!("GET {path} HTTP/1.1\r\nHost: test\r\nConnection: close\r\n\r\n");
    stream.write_all(req.as_bytes()).await.unwrap();
    let mut out = String::new();
    stream.read_to_string(&mut out).await.unwrap();
    out
}

#[tokio::test]
async fn shutdown_drains_requests_stops_migrator_and_closes_pool() {
    // The migrator is stuck retrying against an unreachable database.
    let pool = unreachable_pool();
    let status = MigrationStatus::new();
    let (tx, rx) = watch::channel(false);
    let migrator = spawn_migrator(pool.clone(), status.clone(), rx.clone());

    let app = api::build_app(AppState::with_migrations(pool.clone(), status)).route(
        "/slow",
        get(|| async {
            tokio::time::sleep(Duration::from_millis(500)).await;
            "done"
        }),
    );
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let server = tokio::spawn(api::run(listener, app, pool.clone(), migrator, rx));

    let in_flight = tokio::spawn(raw_get(addr, "/slow"));
    tokio::time::sleep(Duration::from_millis(100)).await;
    let started = Instant::now();
    tx.send(true).unwrap();

    let response = in_flight.await.unwrap();
    assert!(response.starts_with("HTTP/1.1 200"), "{response}");
    assert!(response.ends_with("done"), "{response}");

    tokio::time::timeout(Duration::from_secs(10), server)
        .await
        .expect("shutdown must finish within 10 s")
        .unwrap()
        .unwrap();
    assert!(started.elapsed() < Duration::from_secs(10));
    assert!(pool.is_closed());
}
