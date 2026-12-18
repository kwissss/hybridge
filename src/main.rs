mod api;
mod bridge;
mod config;
mod discord;
mod effects;
mod heads;
mod minecraft;
mod store;
mod telemetry;

use std::path::Path;
use std::process::ExitCode;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant, SystemTime};

use axum::Router;
use axum::http::{StatusCode, header};
use axum::routing::get;
use tokio::net::TcpListener;
use tokio::signal::unix::{SignalKind, signal};
use tokio::sync::{mpsc, oneshot};
use tokio::task::JoinHandle;
use tracing::{Instrument, Span, error, info, info_span, warn};

use crate::api::Api;
use crate::bridge::{Core, Event, Key, SettingValue, Settings};
use crate::config::{Config, HEALTH_PORT};
use crate::discord::members::MemberFinder;
use crate::discord::panel::PanelPoster;
use crate::discord::post::Poster;
use crate::effects::Effects;
use crate::heads::Heads;
use crate::store::Store;
use crate::telemetry::{Instruments, Telemetry};

#[tokio::main]
async fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let stdout = tracing::subscriber::set_default(telemetry::stdout());
    if !args.is_empty() {
        error!(
            ?args,
            "Hybridge takes no arguments, only environment variables"
        );
        return ExitCode::from(2);
    }

    let store = match Store::open(Path::new(store::DATABASE)) {
        Ok(store) => store,
        Err(err) => {
            error!(error = %err, "cannot open the database");
            return ExitCode::FAILURE;
        }
    };
    let resolved = config::resolve(std::env::vars_os(), &store.settings(), |path| {
        std::fs::read_to_string(path)
    });
    let config = match resolved {
        Ok(config) => config,
        Err(errors) => {
            let errors: Vec<String> = errors.iter().map(ToString::to_string).collect();
            error!(errors = errors.join("; "), "invalid configuration");
            return ExitCode::FAILURE;
        }
    };
    let telemetry = match Telemetry::init(&config.otlp) {
        Ok(telemetry) => telemetry,
        Err(err) => {
            error!(error = %err, "cannot set up the OTLP export");
            return ExitCode::FAILURE;
        }
    };
    drop(stdout);
    log_config(&config);
    if config.setting(Key::GuildChannel).0 == &SettingValue::Channel(None) {
        warn!(
            "no guild channel is set, so nothing is relayed. Run /config in Discord to finish the setup"
        );
    }
    rustls::crypto::aws_lc_rs::default_provider()
        .install_default()
        .expect("no other crypto provider is installed");

    let readiness = Arc::new(AtomicBool::new(false));
    let (events, events_rx) = mpsc::unbounded_channel();
    let (to_minecraft, to_minecraft_rx) = mpsc::unbounded_channel();
    let (logout, logout_rx) = mpsc::unbounded_channel();
    let token = config.discord.token.value.expose().to_string();
    let api_key = config
        .hypixel
        .api_key
        .value
        .as_ref()
        .map(|key| key.expose().to_string());
    let api = Api::new(api_key.clone());
    let poster = Poster::new(token.clone(), Heads::new(api.clone()));
    let (role_jobs, mut role_worker) = discord::role_sync::spawn(token.clone());
    let panel_poster = PanelPoster::new(token.clone());
    let member_finder = Arc::new(MemberFinder::new(token.clone()));
    let mut settings = Settings {
        lookups: api_key.is_some(),
        links: store.links(),
        link_notices: store.link_notices(),
        link_refusals: store.link_refusals(),
        mutes: store.mutes(SystemTime::now()),
        old_rows: store.old_rows(SystemTime::now()),
        wall_start: SystemTime::now(),
        history: store.history(5),
        last_seen: store.last_seen(),
        bans: store.bans(),
        waitlist: store.waitlist(SystemTime::now()),
        motd_schedule: store.motd_schedule(),
        inactivity_notices: store.inactivity_notices(),
        limit_uses: store.limit_uses(),
        join_dates: store.join_dates(),
        player_names: store.player_names(),
        departures: store.departures(),
        pending_approvals: store.pending_approvals(),
        ..Settings::default()
    };
    for (key, value, source) in &config.settings {
        settings.set(*key, value.clone());
        settings.sources.push((*key, source.clone()));
    }
    let core = Core::new(settings);
    let (store_jobs, mut store_worker) = store::spawn(store.clone());
    let shutdown = events.clone();
    let fetched = events.clone();
    let gateway = tokio::spawn(discord::run_gateway(token, events.clone()));
    let token_refresh = tokio::spawn(minecraft::refresh_token_cache(
        events.clone(),
        store.clone(),
    ));
    let (minecraft_alive, minecraft_stopped) = oneshot::channel::<()>();
    // azalea's client future is not Send, so it gets its own thread and runtime.
    std::thread::spawn(move || {
        // The sender drops when the thread ends, also by a panic, and so wakes main.
        let _alive = minecraft_alive;
        tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .expect("building the Minecraft runtime")
            .block_on(minecraft::run(events, to_minecraft_rx, logout_rx, store));
    });
    let effects = Effects {
        to_minecraft,
        poster,
        api,
        fetched,
        readiness: readiness.clone(),
        panel_poster,
        member_finder,
        role_jobs,
        store_jobs,
        logout,
        instruments: Instruments::new(),
    };
    let _ = shutdown.send(Event::CheckKey);
    let mut core_task = tokio::spawn(run_core(core, events_rx, effects));

    let servers = async {
        let health = serve("health", HEALTH_PORT, health_router(readiness));
        if config.metrics.enabled.value {
            let metrics = serve(
                "metrics",
                config.metrics.port.value,
                telemetry.metrics_router(),
            );
            tokio::try_join!(health, metrics).map(|_| ())
        } else {
            health.await
        }
    };
    // The health checks cannot see a lost part, so the process exits and the container restarts.
    let code = tokio::select! {
        result = servers => match result {
            Ok(()) => ExitCode::SUCCESS,
            Err(err) => {
                error!(error = %err, "server failed");
                ExitCode::FAILURE
            }
        },
        part = async {
            tokio::select! {
                _ = &mut core_task => "the core",
                _ = gateway => "the Discord gateway",
                _ = minecraft_stopped => "the Minecraft thread",
                _ = token_refresh => "the token refresh",
                _ = &mut role_worker => "the role sync",
                _ = &mut store_worker => "the database writer",
            }
        } => {
            error!(part, "a part of the bridge stopped, so the process exits");
            stop(&shutdown, core_task, role_worker, store_worker).await;
            ExitCode::FAILURE
        }
        () = shutdown_signal() => {
            info!("shutting down");
            stop(&shutdown, core_task, role_worker, store_worker).await;
            ExitCode::SUCCESS
        }
    };
    telemetry.shutdown();
    code
}

// A finished task is skipped, because a JoinHandle panics when it is awaited a second time.
async fn stop(
    shutdown: &mpsc::UnboundedSender<Event>,
    core_task: JoinHandle<()>,
    role_worker: JoinHandle<()>,
    store_worker: JoinHandle<()>,
) {
    let _ = shutdown.send(Event::ShuttingDown);
    // The offline notice must not hold up the stop for long.
    if !core_task.is_finished() {
        let _ = tokio::time::timeout(Duration::from_secs(5), core_task).await;
    }
    // A role removal after /unlink is saved nowhere else, so the queue empties first.
    // With the telemetry flush, a stop can take 31 seconds, so the grace period of the
    // container runtime must be longer.
    if !role_worker.is_finished() {
        let _ = tokio::time::timeout(Duration::from_secs(10), role_worker).await;
    }
    if !store_worker.is_finished() {
        let _ = tokio::time::timeout(Duration::from_secs(5), store_worker).await;
    }
}

fn log_config(config: &Config) {
    for (setting, value, source) in config.rows() {
        info!(setting, value, source, "configuration");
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
        match event {
            Event::Connected(side) => effects.instruments.connection(side, true),
            Event::Disconnected(side) => effects.instruments.connection(side, false),
            _ => {}
        }
        let name = telemetry::event_name(&event);
        let now = Instant::now();
        let event_span = || info_span!("event", otel.name = name);
        // Ticks come ten times a second, so only a tick with actions gets a span.
        let span = match event {
            Event::Tick => Span::none(),
            _ => event_span(),
        };
        let actions = span.in_scope(|| core.handle(event, now));
        let span = if span.is_none() && !actions.is_empty() {
            event_span()
        } else {
            span
        };
        async {
            for action in actions {
                let span = info_span!("action", otel.name = telemetry::action_name(&action));
                effects.apply(action).instrument(span).await;
            }
        }
        .instrument(span)
        .await;
        effects.instruments.event(name, now.elapsed());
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
