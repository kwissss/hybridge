use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use axum::Router;
use axum::http::{StatusCode, header};
use axum::routing::get;
use tokio::net::TcpListener;
use tokio::sync::watch;
use tracing::{error, info};

use crate::liveness::Heartbeat;

pub async fn serve(
    name: &'static str,
    port: u16,
    router: Router,
    mut stopping: watch::Receiver<()>,
) {
    let served = async {
        let listener = TcpListener::bind(("0.0.0.0", port)).await?;
        info!(server = name, port, "listening");
        axum::serve(listener, router)
            .with_graceful_shutdown(async move {
                let _ = stopping.changed().await;
            })
            .await
    };
    if let Err(err) = served.await {
        error!(server = name, error = %err, "server failed");
    }
}

pub fn router(readiness: Arc<AtomicBool>, heartbeat: Arc<Heartbeat>) -> Router {
    let health = readiness.clone();
    let beats = heartbeat.clone();
    Router::new()
        .route(
            "/health",
            get(move || async move {
                let ready = health.load(Ordering::Relaxed);
                let live = beats.live(Instant::now());
                (
                    ready_code(ready),
                    [(header::CONTENT_TYPE, "application/json")],
                    format!(r#"{{"live":{live},"ready":{ready}}}"#),
                )
            }),
        )
        .route(
            "/healthz/liveness",
            get(move || async move {
                let live = heartbeat.live(Instant::now());
                (ready_code(live), if live { "live" } else { "not live" })
            }),
        )
        .route(
            "/healthz/readiness",
            get(move || async move {
                let ready = readiness.load(Ordering::Relaxed);
                (ready_code(ready), if ready { "ready" } else { "not ready" })
            }),
        )
}

fn ready_code(ready: bool) -> StatusCode {
    if ready {
        StatusCode::OK
    } else {
        StatusCode::SERVICE_UNAVAILABLE
    }
}
