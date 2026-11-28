mod config;

use std::fs::OpenOptions;
use std::io::{self, Write};
use std::process::ExitCode;

use axum::Router;
use axum::http::{StatusCode, header};
use axum::response::IntoResponse;
use axum::routing::get;
use prometheus_client::encoding::text::encode;
use prometheus_client::metrics::info::Info;
use prometheus_client::registry::Registry;
use tokio::net::TcpListener;
use tokio::signal::unix::{SignalKind, signal};
use tracing::{error, info};

use crate::config::{CONFIG_FILE, Config, DEFAULT_FILE, HEALTH_PORT};

#[tokio::main]
async fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .as_slice()
    {
        [] => {}
        ["config", "init"] => {
            print!("{DEFAULT_FILE}");
            return ExitCode::SUCCESS;
        }
        _ => {
            tracing_subscriber::fmt().json().init();
            error!(?args, "unknown command, the only command is `config init`");
            return ExitCode::from(2);
        }
    }
    tracing_subscriber::fmt().json().init();

    let config_file = match read_config_file() {
        Ok(text) => text,
        Err(err) => {
            error!(errors = %err, "invalid configuration");
            return ExitCode::FAILURE;
        }
    };
    // std::env::vars panics on variables that are not valid UTF-8.
    let env = std::env::vars_os()
        .filter_map(|(key, value)| Some((key.into_string().ok()?, value.into_string().ok()?)));
    let config = match config::resolve(env, config_file.as_deref(), |path| {
        std::fs::read_to_string(path)
    }) {
        Ok(config) => config,
        Err(errors) => {
            let errors: Vec<String> = errors.iter().map(ToString::to_string).collect();
            error!(errors = errors.join("; "), "invalid configuration");
            return ExitCode::FAILURE;
        }
    };
    log_config(&config);

    let servers = async {
        let health = serve("health", HEALTH_PORT, health_router());
        if config.metrics.enabled.value {
            let metrics = serve("metrics", config.metrics.port.value, metrics_router());
            tokio::try_join!(health, metrics).map(|_| ())
        } else {
            health.await
        }
    };
    let result = tokio::select! {
        result = servers => result,
        () = shutdown_signal() => {
            info!("shutting down");
            Ok(())
        }
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            error!(error = %err, "server failed");
            ExitCode::FAILURE
        }
    }
}

fn read_config_file() -> Result<Option<String>, String> {
    match std::fs::read_to_string(CONFIG_FILE) {
        Ok(text) => Ok(Some(text)),
        Err(err) if err.kind() == io::ErrorKind::NotFound => {
            write_default_file();
            Ok(None)
        }
        Err(err) => Err(format!("cannot read {CONFIG_FILE}: {err}")),
    }
}

fn write_default_file() {
    // create_new fails on an existing file, so an operator's file is never changed.
    let written = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(CONFIG_FILE)
        .and_then(|mut file| file.write_all(DEFAULT_FILE.as_bytes()));
    match written {
        Ok(()) => info!(
            path = CONFIG_FILE,
            "wrote a commented default configuration file"
        ),
        Err(err) => info!(
            path = CONFIG_FILE,
            reason = %err,
            "no configuration file and none can be written, using environment variables only"
        ),
    }
}

fn log_config(config: &Config) {
    let token = &config.discord.token;
    info!(setting = "discord.token", value = ?token.value, source = %token.source, "configuration");
    let enabled = &config.metrics.enabled;
    info!(setting = "metrics.enabled", value = enabled.value, source = %enabled.source, "configuration");
    let port = &config.metrics.port;
    info!(setting = "metrics.port", value = port.value, source = %port.source, "configuration");
}

// As PID 1 in a container, the process gets no default handler for SIGTERM.
async fn shutdown_signal() {
    let mut terminate = signal(SignalKind::terminate()).expect("installing a SIGTERM handler");
    tokio::select! {
        _ = terminate.recv() => {}
        _ = tokio::signal::ctrl_c() => {}
    }
}

async fn serve(name: &'static str, port: u16, router: Router) -> std::io::Result<()> {
    let listener = TcpListener::bind(("0.0.0.0", port)).await?;
    info!(server = name, port, "listening");
    axum::serve(listener, router).await
}

fn health_router() -> Router {
    Router::new()
        .route(
            "/health",
            get(|| async {
                (
                    StatusCode::SERVICE_UNAVAILABLE,
                    [(header::CONTENT_TYPE, "application/json")],
                    r#"{"live":true,"ready":false}"#,
                )
            }),
        )
        .route("/healthz/liveness", get(|| async { "live" }))
        .route(
            "/healthz/readiness",
            get(|| async { (StatusCode::SERVICE_UNAVAILABLE, "not ready") }),
        )
}

fn metrics_router() -> Router {
    let mut registry = Registry::default();
    registry.register(
        "hybridge_build",
        "Build information",
        Info::new(vec![("version", env!("CARGO_PKG_VERSION"))]),
    );
    let mut body = String::new();
    encode(&mut body, &registry).expect("writing to a String does not fail");
    Router::new().route("/metrics", get(move || metrics(body.clone())))
}

async fn metrics(body: String) -> impl IntoResponse {
    (
        [(
            header::CONTENT_TYPE,
            "application/openmetrics-text; version=1.0.0; charset=utf-8",
        )],
        body,
    )
}
