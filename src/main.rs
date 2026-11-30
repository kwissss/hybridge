mod api;
mod bridge;
mod config;
mod discord;
mod link_store;
mod minecraft;
mod role_sync;
mod slash_commands;

use std::fs::OpenOptions;
use std::io::{self, Write};
use std::num::NonZeroU64;
use std::process::ExitCode;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use axum::Router;
use axum::http::{StatusCode, header};
use axum::response::IntoResponse;
use axum::routing::get;
use prometheus_client::encoding::text::encode;
use prometheus_client::metrics::gauge::Gauge;
use prometheus_client::metrics::info::Info;
use prometheus_client::registry::Registry;
use tokio::net::TcpListener;
use tokio::signal::unix::{SignalKind, signal};
use tokio::sync::mpsc;
use tracing::{error, info, warn};
use tracing_subscriber::EnvFilter;

use crate::api::Api;
use crate::bridge::{AccountState, Action, Core, Event, RoleSync, Settings};
use crate::config::{CONFIG_FILE, Config, HEALTH_PORT, default_file};
use crate::discord::Poster;
use crate::minecraft::ToMinecraft;
use crate::role_sync::RoleJob;

#[tokio::main]
async fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args == ["config", "init"] {
        print!("{}", default_file());
        return ExitCode::SUCCESS;
    }
    tracing_subscriber::fmt()
        .json()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();
    if !args.is_empty() {
        error!(?args, "unknown command, the only command is `config init`");
        return ExitCode::from(2);
    }

    let mut errors = Vec::new();
    let config_file = read_or_create_config_file().unwrap_or_else(|err| {
        errors.push(err);
        None
    });
    let resolved = config::resolve(std::env::vars_os(), config_file.as_deref(), |path| {
        std::fs::read_to_string(path)
    });
    let config = match resolved {
        Ok(config) if errors.is_empty() => config,
        resolved => {
            errors.extend(resolved.err().into_iter().flatten().map(|e| e.to_string()));
            error!(errors = errors.join("; "), "invalid configuration");
            return ExitCode::FAILURE;
        }
    };
    log_config(&config);
    rustls::crypto::aws_lc_rs::default_provider()
        .install_default()
        .expect("no other crypto provider is installed");

    let readiness = Arc::new(AtomicBool::new(false));
    let (events, events_rx) = mpsc::unbounded_channel();
    let (to_minecraft, to_minecraft_rx) = mpsc::unbounded_channel();
    let token = config.discord.token.value.expose().to_string();
    let poster = Poster::new(token.clone());
    let (role_jobs, role_worker) =
        role_sync::spawn(token.clone(), config.discord.guild_channel.value);
    let api_key = config
        .hypixel
        .api_key
        .value
        .as_ref()
        .map(|key| key.expose().to_string());
    let core = Core::new(Settings {
        guild_channel: config.discord.guild_channel.value,
        officer_channel: config.discord.officer_channel.value,
        activity_channel: config.guild_activity_channel(),
        admin_channel: config.discord.admin_channel.value,
        link_encoder: config.relay.link_encoder.value,
        blocked_words: config.relay.blocked_words.value.clone(),
        command_prefix: config.commands.prefix.value.clone(),
        officer_roles: config.discord.officer_roles.value.clone(),
        operator_roles: config.discord.operator_roles.value.clone(),
        settings_rows: config.rows(),
        lookups: api_key.is_some(),
        links: link_store::load(),
        mutes: link_store::load_mutes(),
        roles: RoleSync {
            linked: config.discord.linked_role.value,
            member: config.discord.member_role.value,
            ranks: config.discord.rank_roles.value.0.clone(),
            nicknames: config.discord.sync_nicknames.value,
        },
    });
    let shutdown = events.clone();
    let fetched = events.clone();
    tokio::spawn(discord::run_gateway(token, events.clone()));
    // azalea's client future is not Send, so it gets its own thread and runtime.
    std::thread::spawn(move || {
        tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .expect("building the Minecraft runtime")
            .block_on(minecraft::run(events, to_minecraft_rx));
    });
    // NaN means unknown until Hypixel shows how the bridge account stands.
    let account_muted = AccountGauge::default();
    let account_in_guild = AccountGauge::default();
    account_muted.set(f64::NAN);
    account_in_guild.set(f64::NAN);
    let mut registry = Registry::default();
    registry.register(
        "hybridge_build",
        "Build information",
        Info::new(vec![("version", env!("CARGO_PKG_VERSION"))]),
    );
    registry.register(
        "hybridge_bridge_account_muted",
        "1 while Hypixel reports the bridge account as muted",
        account_muted.clone(),
    );
    registry.register(
        "hybridge_bridge_account_in_guild",
        "0 while Hypixel reports the bridge account outside a guild",
        account_in_guild.clone(),
    );
    let effects = Effects {
        to_minecraft,
        poster,
        api: Api::new(api_key),
        fetched,
        readiness: readiness.clone(),
        admin_channel: config.discord.admin_channel.value,
        role_jobs,
        account_muted,
        account_in_guild,
    };
    let core_task = tokio::spawn(run_core(core, events_rx, effects));

    let servers = async {
        let health = serve("health", HEALTH_PORT, health_router(readiness));
        if config.metrics.enabled.value {
            let metrics = serve(
                "metrics",
                config.metrics.port.value,
                metrics_router(registry),
            );
            tokio::try_join!(health, metrics).map(|_| ())
        } else {
            health.await
        }
    };
    let result = tokio::select! {
        result = servers => result,
        () = shutdown_signal() => {
            info!("shutting down");
            let _ = shutdown.send(Event::ShuttingDown);
            // The offline notice must not hold up the stop for long.
            let _ = tokio::time::timeout(Duration::from_secs(5), core_task).await;
            // A role removal after /unlink is saved nowhere else, so the queue empties first.
            // Docker and Kubernetes wait 30 seconds before they kill the process.
            let _ = tokio::time::timeout(Duration::from_secs(10), role_worker).await;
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

fn read_or_create_config_file() -> Result<Option<String>, String> {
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
        .and_then(|mut file| file.write_all(default_file().as_bytes()));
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
    for (setting, value, source) in config.rows() {
        info!(setting, value, source, "configuration");
    }
}

type AccountGauge = Gauge<f64, AtomicU64>;

struct Effects {
    to_minecraft: mpsc::UnboundedSender<ToMinecraft>,
    poster: Poster,
    api: Api,
    fetched: mpsc::UnboundedSender<Event>,
    readiness: Arc<AtomicBool>,
    admin_channel: Option<NonZeroU64>,
    role_jobs: mpsc::UnboundedSender<RoleJob>,
    account_muted: AccountGauge,
    account_in_guild: AccountGauge,
}

impl Effects {
    async fn apply(&self, action: Action) {
        match action {
            Action::PostEmbeds { channel, embeds } => {
                self.poster.post(channel, &embeds, &[], None).await
            }
            Action::Reply {
                channel,
                message,
                embed,
                buttons,
            } => {
                self.poster
                    .post(channel, &[embed], &buttons, Some(message))
                    .await
            }
            Action::SendInGame(text) => {
                let _ = self.to_minecraft.send(ToMinecraft::Send(text));
            }
            Action::ReconnectMinecraft => {
                let _ = self.to_minecraft.send(ToMinecraft::Reconnect);
            }
            // A slow API must not hold up the relay, so each fetch runs on its own.
            Action::Fetch(fetch) => {
                let (api, fetched) = (self.api.clone(), self.fetched.clone());
                tokio::spawn(async move {
                    let _ = fetched.send(Event::Fetched(api.fetch(fetch).await));
                });
            }
            Action::AddReaction {
                channel,
                message,
                emoji,
            } => self.poster.add_reaction(channel, message, emoji).await,
            Action::RemoveReaction {
                channel,
                message,
                emoji,
            } => self.poster.remove_reaction(channel, message, emoji).await,
            Action::Alert(alert) => {
                warn!(alert = alert.description, title = alert.author, "alert");
                if let Some(channel) = self.admin_channel {
                    self.poster.post(channel, &[alert], &[], None).await;
                }
            }
            Action::PostButtons {
                channel,
                embed,
                buttons,
            } => self.poster.post(channel, &[embed], &buttons, None).await,
            Action::FollowUp { token, embed } => self.poster.follow_up(&token, embed).await,
            Action::SaveLinks(links) => link_store::save(&links),
            Action::SaveMutes(mutes) => link_store::save_mutes(&mutes),
            Action::SyncRoles {
                member,
                add,
                remove,
                nickname,
            } => {
                let _ = self.role_jobs.send(RoleJob {
                    member,
                    add,
                    remove,
                    nickname,
                });
            }
            Action::Audit(entry) => {
                info!(audit = ?entry.fields, title = entry.author, "audit entry");
                if let Some(channel) = self.admin_channel {
                    self.poster.post(channel, &[entry], &[], None).await;
                }
            }
            Action::SetAccountState(state) => {
                self.account_muted
                    .set(f64::from(u8::from(state == AccountState::Muted)));
                self.account_in_guild
                    .set(f64::from(u8::from(state != AccountState::OutsideGuild)));
            }
            Action::Respond {
                interaction,
                response,
            } => self.poster.respond(interaction, response).await,
            Action::EditResponse { token, embed } => {
                self.poster.edit_response(&token, embed, &[]).await
            }
            Action::EditButtons {
                token,
                embed,
                buttons,
            } => self.poster.edit_response(&token, embed, &buttons).await,
            Action::SetReadiness(ready) => {
                self.readiness.store(ready, Ordering::Relaxed);
                info!(ready, "readiness changed");
            }
        }
    }
}

async fn run_core(mut core: Core, mut events: mpsc::UnboundedReceiver<Event>, effects: Effects) {
    let mut ticks = tokio::time::interval(Duration::from_millis(100));
    loop {
        let event = tokio::select! {
            event = events.recv() => match event {
                Some(event) => event,
                None => return,
            },
            _ = ticks.tick() => Event::Tick,
        };
        let stop = event == Event::ShuttingDown;
        for action in core.handle(event, Instant::now()) {
            effects.apply(action).await;
        }
        if stop {
            return;
        }
    }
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

fn health_router(readiness: Arc<AtomicBool>) -> Router {
    let health = readiness.clone();
    Router::new()
        .route(
            "/health",
            get(move || async move {
                let ready = health.load(Ordering::Relaxed);
                (
                    ready_code(ready),
                    [(header::CONTENT_TYPE, "application/json")],
                    format!(r#"{{"live":true,"ready":{ready}}}"#),
                )
            }),
        )
        .route("/healthz/liveness", get(|| async { "live" }))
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

fn metrics_router(registry: Registry) -> Router {
    let registry = Arc::new(registry);
    Router::new().route(
        "/metrics",
        get(move || {
            let mut body = String::new();
            encode(&mut body, &registry).expect("writing to a String does not fail");
            metrics(body)
        }),
    )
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
