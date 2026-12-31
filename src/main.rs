mod answer_body;
mod api;
mod bridge;
mod config;
mod discord;
mod effects;
mod heads;
mod instruments;
mod liveness;
mod microsoft_login;
mod minecraft;
mod networth;
mod spans;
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
use opentelemetry::trace::SpanContext;
use tokio::net::TcpListener;
use tokio::signal::unix::{SignalKind, signal};
use tokio::sync::{mpsc, oneshot, watch};
use tokio::task::JoinHandle;
use tokio::time::MissedTickBehavior;
use tracing::{Instrument, error, info, info_span, warn};

use crate::api::Api;
use crate::bridge::{ByKey, Core, Event, Key, SettingValue, Settings, Side, StopReason};
use crate::config::{Config, HEALTH_PORT};
use crate::discord::application::Application;
use crate::discord::members::MemberFinder;
use crate::discord::panel::PanelPoster;
use crate::discord::post::Poster;
use crate::effects::Effects;
use crate::heads::Heads;
use crate::instruments::Instruments;
use crate::liveness::Heartbeat;
use crate::networth::Networth;
use crate::store::Store;
use crate::telemetry::Telemetry;

// The bridge waits most of the time, and each worker of a runtime wakes up on its own.
#[tokio::main(worker_threads = 2)]
async fn main() -> ExitCode {
    // rustls asks for the provider before the first ClientConfig, which the OTLP exporter builds.
    rustls::crypto::aws_lc_rs::default_provider()
        .install_default()
        .expect("no other crypto provider is installed");
    let args: Vec<String> = std::env::args().skip(1).collect();
    let stdout = tracing::subscriber::set_default(telemetry::stdout());
    if !args.is_empty() {
        error!(
            ?args,
            "Hybridge takes no arguments, only environment variables"
        );
        return ExitCode::from(2);
    }

    // The store reads at the start run once, before the bridge has work for the runtime, so
    // they need no spawn_blocking.
    let store = match Store::open(Path::new(store::DATABASE)) {
        Ok(store) => store,
        Err(err) => {
            error!(error = %err, "cannot open the database");
            return ExitCode::FAILURE;
        }
    };
    let wall_start = SystemTime::now();
    let loaded = store
        .settings()
        .and_then(|settings| Ok((settings, store.kept(wall_start)?)));
    let (stored_settings, kept) = match loaded {
        Ok(loaded) => loaded,
        Err(err) => {
            error!(error = %err, "cannot read the database");
            return ExitCode::FAILURE;
        }
    };
    let resolved = config::resolve(std::env::vars_os(), &stored_settings, |path| {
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
    // A panic on another thread logs only through the global subscriber, which init sets.
    telemetry::log_panics();
    info!(version = env!("CARGO_PKG_VERSION"), "starting Hybridge");
    log_config(&config);
    if config.setting(Key::GuildChannel).0 == &SettingValue::Channel(None) {
        warn!(
            "no guild channel is set, so nothing is relayed. Run /config in Discord to finish the setup"
        );
    }
    if config.raw_commands.value {
        warn!(
            "raw commands are on, so each admin has full control of the bridge account with /raw. Turn them off outside a test install"
        );
    }
    let test_webhook = config.test_webhook.value;
    if let Some(webhook) = test_webhook {
        warn!(
            webhook,
            "the messages of the test webhook count as those of a member. Turn it off outside a test install"
        );
        // scripts/live.sh looks for this text, because an older release would relay a raw line.
        if config.raw_commands.value {
            warn!("the test webhook can send raw lines into the game");
        }
    }

    let readiness = Arc::new(AtomicBool::new(false));
    let heartbeat = Arc::new(Heartbeat::new(Instant::now()));
    // Hypixel answers a command such as /g online with a burst of lines, and the queue holds
    // many bursts while the core is behind. See docs/standards/requests.md for who waits for room.
    let (events, events_rx) = mpsc::channel(1024);
    // The core drains this queue first, and each event on it belongs to something in flight,
    // so it stays small without a bound.
    let (priority, priority_rx) = telemetry::linked();
    // The core sends at most one line each half second, and the client takes the lines on each game
    // tick, so only a long disconnect fills the queue.
    let (to_minecraft, to_minecraft_rx) = mpsc::channel(64);
    let (logout, logout_rx) = mpsc::channel(1);
    let (start_minecraft, start_minecraft_rx) = mpsc::channel(1);
    let (stop_requests, mut stop_rx) = mpsc::channel(1);
    let token = config.discord.token.value.expose().to_string();
    let keys = ByKey {
        application: config.hypixel.api_key.value.as_ref(),
        guild: config.hypixel.guild_key.value.as_ref(),
    };
    let networth = Networth::start();
    let api = Api::new(
        keys.map(|key| key.map_or(String::new(), |key| key.expose().to_string())),
        networth.clone(),
    )
    .with_lowest_bins(config.lowest_bins.value.clone());
    // One client holds one rate limiter, so calls to the same route wait for each other.
    let discord = Arc::new(twilight_http::Client::new(token.clone()));
    let application = Arc::new(Application::new(discord.clone()));
    let poster = Arc::new(Poster::new(
        discord.clone(),
        Heads::new(),
        application.clone(),
        test_webhook,
    ));
    let (posts, mut post_worker) = effects::spawn_queue();
    let (edits, mut edit_worker) = effects::spawn_queue();
    // A stop does not wait for this queue, because the next start compares the commands again.
    let (slash_commands, mut command_worker) = effects::spawn_queue();
    let (role_jobs, mut role_worker) = discord::role_sync::spawn(discord.clone(), priority.clone());
    let panel_poster = Arc::new(PanelPoster::new(discord.clone(), application.clone()));
    let member_finder = Arc::new(MemberFinder::new(discord.clone()));
    let settings = Settings::new(
        keys.map(|key| key.is_some()),
        wall_start,
        config.discord.server.value,
        config.backups.value,
        config.raw_commands.value,
        test_webhook,
        &config.settings,
    )
    .with_admin_users(config.discord.admin_users.value.clone());
    let core = Core::new(settings, kept, Box::new(|below| fastrand::u32(..below)));
    let (store_jobs, mut store_worker) = store::spawn(store.clone(), priority.clone());
    let shutdown = events.clone();
    let instruments = Instruments::new();
    let ready = application.clone();
    let gateway = tokio::spawn(discord::run_gateway(
        token,
        test_webhook,
        discord,
        application,
        events.clone(),
        priority.clone(),
        instruments.clone(),
    ));
    let token_refresh = tokio::spawn(microsoft_login::refresh_token_cache(
        events.clone(),
        store.clone(),
    ));
    let (minecraft_alive, minecraft_stopped) = oneshot::channel::<()>();
    let login_stop = microsoft_login::LoginStop::new();
    let minecraft_login_stop = login_stop.clone();
    // azalea's client future is not Send, so it gets its own thread and runtime.
    std::thread::spawn(move || {
        // The sender drops when the thread ends, also by a panic, and so wakes main.
        let _alive = minecraft_alive;
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .expect("building the Minecraft runtime")
            .block_on(minecraft::run(
                events,
                to_minecraft_rx,
                logout_rx,
                start_minecraft_rx,
                store,
                minecraft_login_stop,
            ));
    });
    let effects = Effects {
        to_minecraft,
        poster,
        posts,
        edits,
        slash_commands,
        pending_edits: Arc::default(),
        api,
        networth,
        priority,
        readiness: readiness.clone(),
        panel_poster,
        member_finder,
        role_jobs,
        store_jobs,
        logout,
        start_minecraft,
        stop: stop_requests,
        instruments,
        stopping: false,
    };
    let _ = shutdown.send(Event::CheckKey).await;
    // The core learns which heads exist, so it uploads only new ones.
    let (head_poster, heads_listed) = (effects.poster.clone(), effects.priority.clone());
    // It waits for the ID from READY, so it makes no call for the ID ahead of READY.
    tokio::spawn(async move {
        ready.ready().await;
        let listing = info_span!("list_head_emojis");
        let listed = head_poster.head_emojis().instrument(listing).await;
        let _ = heads_listed.send(Event::HeadEmojis(listed));
    });
    let mut core_task = tokio::spawn(run_core(
        core,
        events_rx,
        priority_rx,
        effects,
        heartbeat.clone(),
    ));

    let (stop_serving, serving) = watch::channel(());
    // The servers run on their own tasks, so the probes keep their answers during the stop.
    let mut health = tokio::spawn(serve(
        "health",
        HEALTH_PORT,
        health_router(readiness.clone(), heartbeat.clone()),
        serving.clone(),
    ));
    let mut metrics = config.metrics.enabled.value.then(|| {
        tokio::spawn(serve(
            "metrics",
            config.metrics.port.value,
            telemetry.metrics_router(),
            serving,
        ))
    });
    // The health checks cannot see a lost part, so the process exits and the container restarts.
    let (reason, code) = tokio::select! {
        part = async {
            tokio::select! {
                _ = &mut core_task => StopReason::Core,
                _ = gateway => StopReason::DiscordGateway,
                _ = minecraft_stopped => StopReason::MinecraftThread,
                _ = token_refresh => StopReason::TokenRefresh,
                _ = &mut post_worker => StopReason::DiscordPosts,
                _ = &mut edit_worker => StopReason::DiscordEdits,
                _ = &mut command_worker => StopReason::SlashCommands,
                _ = &mut role_worker => StopReason::RoleSync,
                _ = &mut store_worker => StopReason::DatabaseWriter,
                _ = &mut health => StopReason::HealthServer,
                _ = async {
                    match &mut metrics {
                        Some(metrics) => metrics.await,
                        None => std::future::pending().await,
                    }
                } => StopReason::MetricsServer,
            }
        } => {
            error!(part = part.name(), "a part of the bridge stopped, so the process exits");
            (part, ExitCode::FAILURE)
        }
        Some(reason) = stop_rx.recv() => {
            error!(reason = reason.name(), "the core asked for a stop, so the process exits");
            (reason, ExitCode::FAILURE)
        }
        stall = core_stall(&heartbeat) => {
            error!("the core finished no event for a minute, so the process exits");
            (stall, ExitCode::FAILURE)
        }
        signal = shutdown_signal() => (signal, ExitCode::SUCCESS),
    };
    // The span records the stop also when the core is gone and cannot record it.
    let stopping = info_span!("stop", hybridge.shutdown.reason = reason.name());
    async {
        info!(reason = reason.name(), "shutting down");
        readiness.store(false, Ordering::Relaxed);
        stop(
            &shutdown,
            reason,
            core_task,
            [post_worker, edit_worker],
            role_worker,
            store_worker,
        )
        .await;
        login_stop.stop().await;
    }
    .instrument(stopping)
    .await;
    let _ = stop_serving.send(());
    // A client that keeps its connection open must not hold up the exit. A finished server is
    // skipped, because a JoinHandle panics when it is awaited a second time.
    let _ = tokio::time::timeout(Duration::from_secs(1), async {
        for server in std::iter::once(health).chain(metrics) {
            if !server.is_finished() {
                let _ = server.await;
            }
        }
    })
    .await;
    telemetry.shutdown();
    code
}

// A finished task is skipped, because a JoinHandle panics when it is awaited a second time.
async fn stop(
    shutdown: &mpsc::Sender<Event>,
    reason: StopReason,
    core_task: JoinHandle<()>,
    queues: [JoinHandle<()>; 2],
    role_worker: JoinHandle<()>,
    store_worker: JoinHandle<()>,
) {
    // The offline notice must not hold up the stop for long. The core posts it and the
    // stopping alert itself, and the queued posts and edits get what is left of the time.
    let _ = tokio::time::timeout(Duration::from_secs(5), async {
        if !core_task.is_finished() {
            let _ = shutdown.send(Event::ShuttingDown(reason)).await;
            let _ = core_task.await;
        }
        for queue in queues {
            if !queue.is_finished() {
                let _ = queue.await;
            }
        }
    })
    .await;
    // A role change that is still in the queue would wait for the next start, so the
    // queue empties first.
    // With the telemetry flush, a stop can take 32 seconds, so the grace period of the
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
    for (setting, value) in &config.unreadable {
        warn!(
            setting,
            value, "cannot read the stored setting, so its default applies"
        );
    }
}

async fn run_core(
    mut core: Core,
    mut events: mpsc::Receiver<Event>,
    mut priority: mpsc::UnboundedReceiver<(Event, SpanContext)>,
    mut effects: Effects,
    heartbeat: Arc<Heartbeat>,
) {
    let mut traces = spans::Traces::default();
    let mut ticks = tokio::time::interval(Duration::from_millis(100));
    // The core reads the time from each event, so a missed tick needs no catch-up burst.
    ticks.set_missed_tick_behavior(MissedTickBehavior::Delay);
    loop {
        let (event, cause) = tokio::select! {
            biased;
            Some(linked) = priority.recv() => linked,
            _ = ticks.tick() => (Event::Tick, SpanContext::NONE),
            event = events.recv() => match event {
                Some(event) => (event, SpanContext::NONE),
                None => return,
            },
        };
        let stop = matches!(event, Event::ShuttingDown(_));
        effects.stopping = stop;
        match event {
            // The alert on a silent connection also covers one that never sends a keepalive.
            Event::Connected(Side::Minecraft) => {
                effects.instruments.connection(Side::Minecraft, true);
                effects.instruments.keepalive(SystemTime::now());
            }
            Event::Connected(side) => effects.instruments.connection(side, true),
            Event::Disconnected(side) => effects.instruments.connection(side, false),
            Event::ChatLine(_) => effects.instruments.game_line(SystemTime::now()),
            Event::KeepAlive => effects.instruments.keepalive(SystemTime::now()),
            _ => {}
        }
        let name = instruments::event_name(&event);
        let fields = spans::event_fields(&event);
        let now = Instant::now();
        let (actions, note) = core.handle_traced(event, now);
        if let Some(span) = traces.event(name, fields, &actions, cause, &note, now) {
            async {
                for action in actions {
                    let span = traces.action(&action, &note, now);
                    effects.apply(action, span).await;
                }
            }
            .instrument(span)
            .await;
        }
        effects.instruments.event(name, now.elapsed());
        heartbeat.beat(Instant::now());
        if stop {
            return;
        }
    }
}

// Docker and systemd restart a process that exits, but they do not act on the liveness probe.
async fn core_stall(heartbeat: &Heartbeat) -> StopReason {
    let mut checks = tokio::time::interval(Duration::from_secs(30));
    loop {
        checks.tick().await;
        if let Some(stall) = heartbeat.stall(Instant::now()) {
            return stall;
        }
    }
}

// As PID 1 in a container, the process gets no default handler for SIGTERM.
async fn shutdown_signal() -> StopReason {
    let mut terminate = signal(SignalKind::terminate()).expect("installing a SIGTERM handler");
    tokio::select! {
        _ = terminate.recv() => StopReason::Sigterm,
        _ = tokio::signal::ctrl_c() => StopReason::Sigint,
    }
}

async fn serve(name: &'static str, port: u16, router: Router, mut stopping: watch::Receiver<()>) {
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

fn health_router(readiness: Arc<AtomicBool>, heartbeat: Arc<Heartbeat>) -> Router {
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
