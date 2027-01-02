mod chat_text;
mod game_schedules;
mod location;
mod menu;
mod new_login;
mod newest;
mod tab_header;
mod try_limit;
mod waits;

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use azalea::app::PluginGroup;
use azalea::bot::DefaultBotPlugins;
use azalea::chat_signing::ChatSigningPlugin;
use azalea::prelude::*;
use azalea::task_pool::{TaskPoolOptions, TaskPoolPlugin, TaskPoolThreadAssignmentPolicy};
use azalea::{ClientBuilder, DefaultPlugins, Event as GameEvent, NoState};
use tokio::sync::{Notify, mpsc};
use tracing::{Span, debug, error, info, warn};
use tracing_opentelemetry::OpenTelemetrySpanExt;

use crate::bridge::{Event, Logout, PlayerUuid, SEND_INTERVAL, Side, stop_reason};
use crate::instruments::Queue;
use crate::microsoft_login::{LoginError, LoginStop, blocking, login, login_client};
use crate::store::Store;
use crate::telemetry::{FULL_ERROR, Traced, queue_waited};
use chat_text::chat_text;
use game_schedules::{SingleThreadedSchedules, SlowerMain};
use location::{LocationEvents, registration};
pub use menu::MenuInput;
use menu::{GameMenus, Menus};
use new_login::after_disconnect;
use newest::Newest;
use tab_header::TabHeaders;
use try_limit::{NO_ANSWER, TryLimit, no_answer};
use waits::{Ended, NextTry, reconnects, wait};

const SERVER: &str = "mc.hypixel.net";

// Each failure in a row doubles the wait, from FIRST_DELAY up to MAX_DELAY. A session
// that lasts STABLE_SESSION counts as a success.
const FIRST_DELAY: Duration = Duration::from_secs(5);
const MAX_DELAY: Duration = Duration::from_secs(300);
const STABLE_SESSION: Duration = Duration::from_secs(60);
const FORCED_DELAY: Duration = Duration::from_secs(1);

// The answer to the registration names the server where the bridge account is at that time. Right
// after a login, it can come behind the location event of the move to Limbo and still name the
// lobby. The `limbo` of a login takes less than half a second.
const REGISTER_DELAY: Duration = Duration::from_secs(5);

pub enum ToMinecraft {
    Send(Traced<String>),
    Menu(Traced<MenuInput>),
    // With the time it was asked, because the client reads it only on a game tick.
    Reconnect(Instant),
}

#[derive(Default)]
struct Session {
    failures: u32,
    since: Option<Instant>,
    // Hypixel sends the location events of this connection.
    registered: bool,
    forced: bool,
    // The core spaces its sends, but a slow Discord request can delay one send
    // until the next is due, so the gap is kept here too.
    last_command: Option<Instant>,
    held: Option<(String, Span)>,
    // A handle for /logout, which stops the client from outside its handler.
    client: Option<Client>,
    // Disconnects in a row that came before the game let the account in.
    tries: u32,
    // The held login does not get into the game, so the client stopped for a new one.
    relogin: bool,
    try_limit: TryLimit,
}

impl Session {
    // azalea looks up the address before the first event, which sets the client.
    fn problem(&self, after_lookup: &str) -> String {
        if self.client.is_none() {
            return format!("Cannot find the address of {SERVER}.");
        }
        after_lookup.into()
    }
}

// azalea needs a Default state, so the channels are optional although run always sets them.
#[derive(Clone, Component, Default)]
struct State {
    events: Option<mpsc::Sender<Event>>,
    to_minecraft: Option<Arc<Mutex<mpsc::Receiver<ToMinecraft>>>>,
    waits: Option<mpsc::Sender<Ended>>,
    session: Arc<Mutex<Session>>,
    in_limbo: Newest<bool>,
    tab_header: Newest<String>,
    menus: Menus,
}

fn backoff(failures: u32) -> Duration {
    FIRST_DELAY
        .saturating_mul(2u32.saturating_pow(failures))
        .min(MAX_DELAY)
}

pub async fn run(
    events: mpsc::Sender<Event>,
    to_minecraft: mpsc::Receiver<ToMinecraft>,
    mut logout: mpsc::Receiver<Logout>,
    mut start: mpsc::Receiver<()>,
    try_now: Arc<Notify>,
    store: Store,
    stop: LoginStop,
) {
    let http = login_client();
    let to_minecraft = Arc::new(Mutex::new(to_minecraft));
    // The failures in a row before a login that follows a stopped client, so the wait grows.
    let mut carried_failures = None;
    let mut refresh = false;
    loop {
        // A /logout that waited for the next client would throw the new login away.
        let account = tokio::select! {
            account = async {
                if let Some(failures) = carried_failures {
                    wait(&events, &try_now, backoff(failures)).await;
                }
                account(&http, &events, &try_now, &store, &stop, &mut refresh).await
            } => account,
            Some(_) = logout.recv() => {
                info!("logging out of Minecraft for /logout before the new login");
                blocking(&store, Store::clear_microsoft_token).await;
                carried_failures = None;
                continue;
            }
        };
        let Some(account) = account else {
            return;
        };
        info!(username = account.username(), "logged in to Minecraft");
        let _ = events
            .send(Event::BridgeAccount {
                name: account.username().to_string(),
                uuid: PlayerUuid::parse(&account.uuid().simple().to_string())
                    .expect("a simple UUID is 32 lowercase hex digits"),
            })
            .await;
        let failures = carried_failures.take().unwrap_or(0);
        let mut session = Session {
            failures,
            ..Session::default()
        };
        session.try_limit.start(Instant::now());
        let session = Arc::new(Mutex::new(session));
        // A client has one wait at a time.
        let (waits, waits_rx) = mpsc::channel(1);
        let client = client_builder()
            .set_handler(handle)
            // azalea's own wait tells nobody when it starts and ends.
            .reconnect_after(None)
            .set_state(State {
                events: Some(events.clone()),
                to_minecraft: Some(to_minecraft.clone()),
                waits: Some(waits),
                session: session.clone(),
                in_limbo: Newest::default(),
                tab_header: Newest::default(),
                menus: Menus::default(),
            })
            .start(account, SERVER);
        tokio::pin!(client);
        let log_out = tokio::select! {
            _ = &mut client => {
                let (failures, problem) = {
                    let session = session
                        .lock()
                        .expect("no handler panics while it holds the lock");
                    if session.relogin {
                        info!("the held login does not get into the game, logging in again");
                        (session.failures, None)
                    } else {
                        error!("the Minecraft client stopped, logging in again");
                        let problem = session.problem("The Minecraft client stopped.");
                        (session.failures + 1, Some(problem))
                    }
                };
                carried_failures = Some(failures);
                if let Some(problem) = problem {
                    let _ = events.send(Event::ConnectFailed(problem)).await;
                }
                continue;
            }
            () = no_answer(&session) => {
                let (failures, problem) = {
                    let session = session
                        .lock()
                        .expect("no handler panics while it holds the lock");
                    (session.failures + 1, session.problem(NO_ANSWER))
                };
                warn!(error = problem, "cannot connect to Minecraft");
                carried_failures = Some(failures);
                let _ = events.send(Event::ConnectFailed(problem)).await;
                false
            }
            Some(()) = start.recv() => {
                info!("starting a new Minecraft session after a stop reason");
                false
            }
            Some(()) = account_logout(&mut logout) => {
                info!("logging out of Minecraft for /logout");
                true
            }
            Some(never) = reconnects(&events, &try_now, &session, waits_rx) => match never {},
        };
        // azalea stops the client between reconnects too, also for a banned account.
        let running = session
            .lock()
            .expect("no handler panics while it holds the lock")
            .client
            .take();
        match running {
            Some(running) => {
                running.exit();
                if tokio::time::timeout(Duration::from_secs(10), client)
                    .await
                    .is_err()
                {
                    warn!("the Minecraft client did not stop within 10 seconds");
                }
            }
            None => warn!("no Minecraft client to stop"),
        }
        // The stop can last for days, so the new session starts with a new login from the kept token.
        if !log_out {
            continue;
        }
        blocking(&store, Store::clear_microsoft_token).await;
        info!("logged out of Minecraft, starting a new login");
        let _ = events.send(Event::Disconnected(Side::Minecraft)).await;
    }
}

// The next /logout that ends the running client. One for a failed saved login came too late, because
// the saved login worked after all.
async fn account_logout(logout: &mut mpsc::Receiver<Logout>) -> Option<()> {
    while logout.recv().await? == Logout::SavedLogin {
        info!("ignoring a /logout for a failed login, because the account logged in");
    }
    Some(())
}

// The next account that logs in, or None once the bridge stops.
async fn account(
    http: &reqwest::Client,
    events: &mpsc::Sender<Event>,
    try_now: &Notify,
    store: &Store,
    stop: &LoginStop,
    refresh: &mut bool,
) -> Option<Account> {
    let mut failures = 0;
    loop {
        let _ = events.send(Event::TryStarted).await;
        match login(http, events, store, stop, refresh).await {
            Ok(account) => return Some(account),
            // Nobody logged in in time, which is no failure, so a new code comes at once.
            Err(LoginError::Expired) => {
                info!("the Microsoft login code expired, asking for a new one");
                let _ = events.send(Event::LoginExpired).await;
            }
            Err(LoginError::Failed {
                step,
                problem,
                saved_login,
            }) => {
                // The problem can hold the text of an error of reqwest.
                error!(error = step, "the login failed");
                error!(target: FULL_ERROR, error = problem, "the login failed");
                let failed = Event::LoginFailed {
                    problem,
                    saved_login,
                };
                let _ = events.send(failed).await;
                wait(events, try_now, backoff(failures)).await;
                failures += 1;
            }
            Err(LoginError::Stopped) => return None,
        }
    }
}

fn client_builder() -> ClientBuilder<NoState, ()> {
    let one = TaskPoolThreadAssignmentPolicy {
        min_threads: 1,
        max_threads: 1,
        percent: 0.0,
    };
    // With the systems on azalea's thread, the pools hardly run, so each needs one thread.
    let pools = TaskPoolPlugin {
        task_pool_options: TaskPoolOptions {
            io: one.clone(),
            async_compute: one.clone(),
            compute: one,
            ..TaskPoolOptions::default()
        },
    };
    ClientBuilder::new_without_plugins()
        // Command packets need no chat signing key, see ADR 0005.
        .add_plugins(DefaultPlugins.set(pools).disable::<ChatSigningPlugin>())
        .add_plugins(DefaultBotPlugins)
        .add_plugins(LocationEvents)
        .add_plugins(TabHeaders)
        .add_plugins(GameMenus)
        .add_plugins(SlowerMain)
        .add_plugins(SingleThreadedSchedules)
}

async fn handle(client: Client, event: GameEvent, state: State) {
    let (Some(events), Some(to_minecraft), Some(waits)) =
        (state.events, state.to_minecraft, state.waits)
    else {
        return;
    };
    let mut next_try = None;
    // The next handler needs the lock, so it is released before a send waits for room.
    let events_in_order = {
        let mut session = state
            .session
            .lock()
            .expect("no handler panics while it holds the lock");
        // The bridge stops this client, and the core knows already that the try failed.
        if session.try_limit.given_up() {
            return;
        }
        if session.client.is_none() {
            session.client = Some(client.clone());
        }
        let mut news = Vec::new();
        let event = match event {
            GameEvent::Tick => {
                if session.failures > 0
                    && session
                        .since
                        .is_some_and(|since| since.elapsed() >= STABLE_SESSION)
                {
                    session.failures = 0;
                }
                if !session.registered
                    && session
                        .since
                        .is_some_and(|since| since.elapsed() >= REGISTER_DELAY)
                {
                    session.registered = true;
                    client.write_packet(registration());
                }
                let mut to_minecraft = to_minecraft
                    .lock()
                    .expect("no handler panics while it holds the lock");
                loop {
                    let (line, span, was_held) = match session.held.take() {
                        Some((line, span)) => (line, span, true),
                        None => match to_minecraft.try_recv() {
                            Ok(ToMinecraft::Send(queued)) => {
                                let (line, span) = queued.start(Queue::ToMinecraft);
                                (line, span, false)
                            }
                            Ok(ToMinecraft::Menu(queued)) => {
                                let (input, span) = queued.start(Queue::ToMinecraft);
                                news.extend(span.in_scope(|| state.menus.run(&client, input)));
                                continue;
                            }
                            Ok(ToMinecraft::Reconnect(asked)) => {
                                queue_waited(Queue::ToMinecraft, asked.elapsed());
                                // A session that logged in after the ask is new already.
                                if session.since.is_some_and(|since| since > asked) {
                                    info!("dropping a reconnect from before this session");
                                } else {
                                    info!("starting a new Minecraft session");
                                    session.forced = true;
                                    client.disconnect();
                                }
                                continue;
                            }
                            Err(_) => break,
                        },
                    };
                    if session
                        .last_command
                        .is_some_and(|last| last.elapsed() < SEND_INTERVAL)
                    {
                        if !was_held {
                            span.add_event("held", Vec::new());
                        }
                        session.held = Some((line, span));
                        break;
                    }
                    // A command packet carries no signature, so the bridge sends unsigned chat.
                    span.in_scope(|| {
                        info!("sending a command");
                        debug!(line, "sending a command");
                        session.last_command = Some(Instant::now());
                        client.write_command_packet(&line);
                    });
                }
                // A move ends before Hypixel opens a menu in the new place.
                news.extend(state.in_limbo.take().map(Event::InLimbo));
                // The core ignores a header from before the login.
                if session.since.is_some() {
                    news.extend(state.tab_header.take().map(Event::TabHeader));
                }
                news.extend(state.menus.take());
                let Some(last) = news.pop() else {
                    return;
                };
                last
            }
            GameEvent::Login => {
                session.since = Some(Instant::now());
                session.try_limit.end();
                Event::Connected(Side::Minecraft)
            }
            GameEvent::Chat(packet) => {
                let line = chat_text(&packet.message());
                debug!(line = line.text, colors = ?line.colors, sender = ?line.sender, "chat line");
                Event::ChatLine(line)
            }
            GameEvent::Disconnect(reason) => {
                let reason = reason.map(|text| text.to_string()).unwrap_or_default();
                warn!(reason, "disconnected from Minecraft");
                let short = session
                    .since
                    .is_none_or(|since| since.elapsed() < STABLE_SESSION);
                if !short {
                    session.failures = 0;
                }
                let delay = if std::mem::take(&mut session.forced) {
                    FORCED_DELAY
                } else {
                    let wait = backoff(session.failures);
                    session.failures += u32::from(short);
                    wait
                };
                session.try_limit.end();
                let reached_game = session.since.take().is_some();
                let (tries, log_in) = after_disconnect(session.tries, reached_game, &reason);
                session.tries = tries;
                session.registered = false;
                // The core forgets these at a disconnect, so none may come after it.
                state.in_limbo.take();
                state.tab_header.take();
                state.menus.clear();
                // azalea connects with the account of the first login, whose name or session Hypixel
                // or Microsoft no longer accepts, so only a new login can get in.
                if log_in {
                    session.relogin = true;
                    client.exit();
                } else {
                    next_try = Some(match stop_reason(&reason) {
                        Some(_) => NextTry::Never,
                        None => NextTry::After(delay),
                    });
                }
                if !reason.is_empty() {
                    news.push(Event::Closed(reason));
                }
                Event::Disconnected(Side::Minecraft)
            }
            GameEvent::KeepAlive(_) => Event::KeepAlive,
            GameEvent::ConnectionFailed(err) => {
                warn!(error = %err, "cannot connect to Minecraft");
                next_try = Some(NextTry::After(backoff(session.failures)));
                session.failures += 1;
                session.try_limit.end();
                Event::ConnectFailed(err.to_string())
            }
            _ => return,
        };
        news.push(event);
        news
    };
    // azalea starts the handlers in order on one thread, and a full queue gives room in the
    // order that the handlers wait, so the events keep their order.
    for event in events_in_order {
        let _ = events.send(event).await;
    }
    // Last, because the core learns of the wait after its reason.
    if let Some(next_try) = next_try {
        let _ = waits.send(Ended { client, next_try }).await;
    }
}
