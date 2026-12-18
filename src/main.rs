mod api;
mod bridge;
mod config;
mod discord;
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
use tokio::sync::mpsc;
use tracing::{Instrument, Span, error, info, info_span, warn};

use crate::api::Api;
use crate::bridge::{Action, Core, Event, Key, MessageRef, Relayed, SettingValue, Settings, Side};
use crate::config::{Config, HEALTH_PORT};
use crate::discord::members::MemberFinder;
use crate::discord::panel::PanelPoster;
use crate::discord::post::Poster;
use crate::discord::role_sync::RoleJob;
use crate::heads::Heads;
use crate::minecraft::ToMinecraft;
use crate::store::{Store, StoreJob};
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
    let (role_jobs, role_worker) = discord::role_sync::spawn(token.clone());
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
    let (store_jobs, store_worker) = store::spawn(store.clone());
    let shutdown = events.clone();
    let fetched = events.clone();
    tokio::spawn(discord::run_gateway(token, events.clone()));
    // azalea's client future is not Send, so it gets its own thread and runtime.
    std::thread::spawn(move || {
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
    let core_task = tokio::spawn(run_core(core, events_rx, effects));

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
            let _ = tokio::time::timeout(Duration::from_secs(5), store_worker).await;
            Ok(())
        }
    };
    telemetry.shutdown();
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            error!(error = %err, "server failed");
            ExitCode::FAILURE
        }
    }
}

fn log_config(config: &Config) {
    for (setting, value, source) in config.rows() {
        info!(setting, value, source, "configuration");
    }
}

struct Effects {
    to_minecraft: mpsc::UnboundedSender<ToMinecraft>,
    poster: Poster,
    api: Api,
    fetched: mpsc::UnboundedSender<Event>,
    readiness: Arc<AtomicBool>,
    panel_poster: PanelPoster,
    member_finder: Arc<MemberFinder>,
    role_jobs: mpsc::UnboundedSender<RoleJob>,
    store_jobs: mpsc::UnboundedSender<StoreJob>,
    logout: mpsc::UnboundedSender<()>,
    instruments: Instruments,
}

impl Effects {
    async fn apply(&self, action: Action) {
        match action {
            Action::PanelRespond {
                interaction,
                response,
            } => self.panel_poster.respond(interaction, response).await,
            Action::EditPanel { token, panel } => self.panel_poster.edit(&token, &panel).await,
            Action::SaveSetting(change) => {
                let _ = self.store_jobs.send(StoreJob::Setting(change));
            }
            Action::PostEmbeds {
                channel,
                embeds,
                relayed,
            } => {
                let posted = self.poster.post(channel, &embeds, &[], None).await;
                if posted {
                    for Relayed { chat, messages } in relayed {
                        self.instruments.relayed(Side::Discord, chat, messages);
                    }
                }
            }
            Action::PostCard { channel, card } => {
                self.poster.post_card(channel, &card).await;
            }
            Action::Reply {
                channel,
                message,
                embed,
                buttons,
            } => {
                self.poster
                    .post(channel, &[embed], &buttons, Some(message))
                    .await;
            }
            Action::SendInGame(text) => {
                let _ = self.to_minecraft.send(ToMinecraft::Send(text));
            }
            Action::Logout => {
                let _ = self.logout.send(());
            }
            Action::ReconnectMinecraft => {
                let _ = self.to_minecraft.send(ToMinecraft::Reconnect);
            }
            // A slow API must not hold up the relay, so each fetch runs on its own.
            Action::Fetch(fetch) => {
                let (api, fetched) = (self.api.clone(), self.fetched.clone());
                tokio::spawn(
                    async move {
                        let _ = fetched.send(Event::Fetched(api.fetch(fetch).await));
                    }
                    .in_current_span(),
                );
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
            Action::Alert { channel, embed } => {
                warn!(alert = embed.description, title = embed.author, "alert");
                if let Some(channel) = channel {
                    self.poster.post(channel, &[embed], &[], None).await;
                }
            }
            Action::PostJoinRequest {
                channel,
                player,
                card,
            } => {
                let message = self.poster.post_card(channel, &card).await;
                let message = message.map(|message| MessageRef { channel, message });
                let _ = self
                    .fetched
                    .send(Event::JoinRequestPosted { player, message });
            }
            Action::PostApprovalRequest {
                request,
                channel,
                embed,
                buttons,
            } => {
                let message = self.poster.post_buttons(channel, &embed, &buttons).await;
                let message = message.map(|message| MessageRef { channel, message });
                let _ = self
                    .fetched
                    .send(Event::ApprovalRequestPosted { request, message });
            }
            Action::EditPost { message, embed } => self.poster.edit_post(message, &embed).await,
            Action::PostSignUp { channel, card } => {
                let message = self.poster.post_card(channel, &card).await;
                let _ = self.fetched.send(Event::SignUpPosted { channel, message });
            }
            Action::DirectMessage { member, card } => {
                let message = self.poster.direct_message(member, &card).await;
                let _ = self
                    .fetched
                    .send(Event::DirectMessageSent { member, message });
            }
            Action::EditMessage {
                message,
                card,
                enabled,
            } => self.poster.edit_card(message, &card, enabled).await,
            Action::FollowUp { token, embed } => self.poster.follow_up(&token, embed).await,
            Action::SaveLinks(links) => {
                let _ = self.store_jobs.send(StoreJob::Links(links));
            }
            Action::SaveLinkNotices(notices) => {
                let _ = self.store_jobs.send(StoreJob::LinkNotices(notices));
            }
            Action::LinkNotice {
                link,
                panel,
                below,
                channel,
                message,
            } => {
                let sent = self
                    .panel_poster
                    .direct_message(link.discord, &panel, below.as_deref())
                    .await;
                if !sent && !self.panel_poster.reply(channel, message, &panel).await {
                    let _ = self.fetched.send(Event::DirectMessageFailed(link));
                }
            }
            Action::SaveRefusals(refusals) => {
                let _ = self.store_jobs.send(StoreJob::LinkRefusals(refusals));
            }
            Action::ForgetOldRows(name) => {
                let _ = self.store_jobs.send(StoreJob::ForgetOldRows(name));
            }
            Action::FindMember { channel, username } => {
                let (finder, events) = (self.member_finder.clone(), self.fetched.clone());
                tokio::spawn(
                    async move {
                        let search = finder.find(channel, &username).await;
                        let _ = events.send(Event::MemberFound { username, search });
                    }
                    .in_current_span(),
                );
            }
            Action::SaveBans(bans) => {
                let _ = self.store_jobs.send(StoreJob::Bans(bans));
            }
            Action::SavePendingApprovals(pending) => {
                let _ = self.store_jobs.send(StoreJob::PendingApprovals(pending));
            }
            Action::SaveLimitUses(uses) => {
                let _ = self.store_jobs.send(StoreJob::LimitUses(uses));
            }
            Action::SaveWaitlist(waitlist) => {
                let _ = self.store_jobs.send(StoreJob::Waitlist(waitlist));
            }
            Action::SaveInactivityNotices(notices) => {
                let _ = self.store_jobs.send(StoreJob::InactivityNotices(notices));
            }
            Action::SaveMotdSchedule(schedule) => {
                let _ = self.store_jobs.send(StoreJob::MotdSchedule(schedule));
            }
            Action::SaveMutes(mutes) => {
                let _ = self.store_jobs.send(StoreJob::Mutes(mutes));
            }
            Action::SaveSeen(seen) => {
                let _ = self.store_jobs.send(StoreJob::Seen(seen));
            }
            Action::SaveJoinDate(date) => {
                let _ = self.store_jobs.send(StoreJob::JoinDate(date));
            }
            Action::SavePlayerName(name) => {
                let _ = self.store_jobs.send(StoreJob::PlayerName(name));
            }
            Action::SaveDeparture(departure) => {
                let _ = self.store_jobs.send(StoreJob::Departure(departure));
            }
            Action::ForgetSeen(uuid) => {
                let _ = self.store_jobs.send(StoreJob::ForgetSeen(uuid));
            }
            Action::SyncRoles {
                channel,
                member,
                add,
                remove,
                nickname,
            } => {
                let _ = self.role_jobs.send(RoleJob {
                    channel,
                    member,
                    add,
                    remove,
                    nickname,
                });
            }
            Action::Audit { channel, embed } => {
                info!(
                    text = embed.description,
                    fields = ?embed.fields,
                    title = embed.author,
                    "audit entry"
                );
                if let Some(channel) = channel {
                    self.poster.post(channel, &[embed], &[], None).await;
                }
            }
            Action::SetAccountState(state) => self.instruments.account_state(state),
            Action::RelayedToGame(chat) => self.instruments.relayed(Side::Minecraft, chat, 1),
            Action::LogUnhandled { line, count } => {
                info!(target: "hybridge::unhandled", line, count, "unhandled line");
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
