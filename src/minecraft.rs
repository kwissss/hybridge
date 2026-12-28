mod location;

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use azalea::app::{App, Main, Plugin, PluginGroup};
use azalea::auto_reconnect::{AutoReconnectDelay, InternalReconnectAfter};
use azalea::bot::DefaultBotPlugins;
use azalea::chat_signing::ChatSigningPlugin;
use azalea::ecs::prelude::{Local, World};
use azalea::ecs::schedule::{ScheduleLabel, Schedules, SingleThreadedExecutor};
use azalea::prelude::*;
use azalea::task_pool::{TaskPoolOptions, TaskPoolPlugin, TaskPoolThreadAssignmentPolicy};
use azalea::{ClientBuilder, DefaultPlugins, Event as GameEvent, FormattedText, NoState};
use tokio::sync::mpsc;
use tracing::{Span, debug, error, info, warn};
use tracing_opentelemetry::OpenTelemetrySpanExt;

use crate::bridge::{ChatText, Event, PlayerUuid, SEND_INTERVAL, Side, stop_reason};
use crate::instruments::Queue;
use crate::microsoft_login::{LoginError, LoginStop, blocking, login, login_client};
use crate::store::Store;
use crate::telemetry::{FULL_ERROR, Traced, queue_waited};
use location::{LocationEvents, NewLocation, registration};

const SERVER: &str = "mc.hypixel.net";
const WHITE: u32 = 0xFFFFFF;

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
    // Hypixel could not verify the username, so the client stopped for a new login.
    relogin: bool,
}

// azalea needs a Default state, so the channels are optional although run always sets them.
#[derive(Clone, Component, Default)]
struct State {
    events: Option<mpsc::Sender<Event>>,
    to_minecraft: Option<Arc<Mutex<mpsc::Receiver<ToMinecraft>>>>,
    session: Arc<Mutex<Session>>,
    location: NewLocation,
}

fn backoff(failures: u32) -> Duration {
    FIRST_DELAY
        .saturating_mul(2u32.saturating_pow(failures))
        .min(MAX_DELAY)
}

pub async fn run(
    events: mpsc::Sender<Event>,
    to_minecraft: mpsc::Receiver<ToMinecraft>,
    mut logout: mpsc::Receiver<()>,
    mut start: mpsc::Receiver<()>,
    store: Store,
    stop: LoginStop,
) {
    let http = login_client();
    let to_minecraft = Arc::new(Mutex::new(to_minecraft));
    // A new login after a refused username keeps the failures in a row, so the wait grows.
    let mut carried_failures = 0;
    loop {
        let mut failures = 0;
        let account = loop {
            match login(&http, &events, &store, &stop).await {
                Ok(account) => break account,
                // Nobody logged in in time, which is no failure, so a new code comes at once.
                Err(LoginError::Expired) => {
                    info!("the Microsoft login code expired, asking for a new one");
                    let _ = events.send(Event::LoginExpired).await;
                }
                Err(LoginError::Failed { step, problem }) => {
                    // The problem can hold the text of an error of reqwest.
                    error!(error = step, "the login failed");
                    error!(target: FULL_ERROR, error = problem, "the login failed");
                    let _ = events.send(Event::LoginFailed(problem)).await;
                    tokio::time::sleep(backoff(failures)).await;
                    failures += 1;
                }
                Err(LoginError::Stopped) => return,
            }
        };
        info!(username = account.username(), "logged in to Minecraft");
        let _ = events
            .send(Event::BridgeAccount {
                name: account.username().to_string(),
                uuid: PlayerUuid::parse(&account.uuid().simple().to_string())
                    .expect("a simple UUID is 32 lowercase hex digits"),
            })
            .await;
        let session = Arc::new(Mutex::new(Session {
            failures: std::mem::take(&mut carried_failures),
            ..Session::default()
        }));
        let client = client_builder()
            .set_handler(handle)
            .reconnect_after(FIRST_DELAY)
            .set_state(State {
                events: Some(events.clone()),
                to_minecraft: Some(to_minecraft.clone()),
                session: session.clone(),
                location: NewLocation::default(),
            })
            .start(account, SERVER);
        tokio::pin!(client);
        let log_out = tokio::select! {
            _ = &mut client => {
                let relogin = {
                    let session = session
                        .lock()
                        .expect("no handler panics while it holds the lock");
                    session.relogin.then_some(session.failures)
                };
                match relogin {
                    Some(failures) => {
                        info!("Hypixel could not verify the username, logging in again");
                        tokio::time::sleep(backoff(failures)).await;
                        carried_failures = failures;
                    }
                    None => error!("the Minecraft client stopped, logging in again"),
                }
                continue;
            }
            Some(()) = start.recv() => {
                info!("starting a new Minecraft session after a stop reason");
                false
            }
            Some(()) = logout.recv() => {
                info!("logging out of Minecraft for /logout");
                true
            }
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

// The bridge only reads and writes chat, so 20 runs a second are enough, like Minecraft's own ticks.
const MAIN_INTERVAL: Duration = Duration::from_millis(50);

#[derive(Clone, Debug, PartialEq, Eq, Hash, ScheduleLabel)]
struct MainWhenDue;

// azalea's loop makes about 110 passes a second, also in Limbo, and each pass runs the update
// schedule, which is Main by default. The loop forgets a removed component after two passes, so a
// system in Main can miss a removal from before its own run. azalea's login needs only the
// removals of the same run.
struct SlowerMain;

impl Plugin for SlowerMain {
    fn build(&self, app: &mut App) {
        app.add_systems(MainWhenDue, run_main_when_due);
        app.main_mut().update_schedule = Some(MainWhenDue.intern());
    }
}

fn run_main_when_due(world: &mut World, mut due: Local<Option<Instant>>) {
    let now = Instant::now();
    let due_at = due.unwrap_or(now);
    if now < due_at {
        return;
    }
    // The passes come up to 18 ms late, so the next run counts from the time when this one was due.
    *due = Some((due_at + MAIN_INTERVAL).max(now));
    world.run_schedule(Main);
}

// Main and GameTick each run 20 times a second, also in Limbo. The multi-threaded executor wakes
// the threads of its pool for each run, which costs more than the systems themselves, most of all
// on an older CPU, so the systems run on azalea's own thread.
struct SingleThreadedSchedules;

impl Plugin for SingleThreadedSchedules {
    fn build(&self, _app: &mut App) {}

    // The other plugins add their schedules in build, so they all exist here.
    fn cleanup(&self, app: &mut App) {
        let mut schedules = app.world_mut().resource_mut::<Schedules>();
        for (_, schedule) in schedules.iter_mut() {
            schedule.set_executor(SingleThreadedExecutor::new());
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
        .add_plugins(SlowerMain)
        .add_plugins(SingleThreadedSchedules)
}

// azalea reads the delay when the disconnect happens, so it is set ahead of time.
fn set_reconnect_delay(client: &Client, delay: Duration) {
    client
        .ecs
        .write()
        .insert_resource(AutoReconnectDelay::new(delay));
}

async fn handle(client: Client, event: GameEvent, state: State) {
    let (Some(events), Some(to_minecraft)) = (state.events, state.to_minecraft) else {
        return;
    };
    // The next handler needs the lock, so it is released before a send waits for room.
    let (closed, event) = {
        let mut session = state
            .session
            .lock()
            .expect("no handler panics while it holds the lock");
        if session.client.is_none() {
            session.client = Some(client.clone());
        }
        let mut closed = None;
        let event = match event {
            GameEvent::Tick => {
                if session.failures > 0
                    && session
                        .since
                        .is_some_and(|since| since.elapsed() >= STABLE_SESSION)
                {
                    session.failures = 0;
                    set_reconnect_delay(&client, FIRST_DELAY);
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
                            Ok(ToMinecraft::Reconnect(asked)) => {
                                queue_waited(Queue::ToMinecraft, asked.elapsed());
                                // A session that logged in after the ask is new already.
                                if session.since.is_some_and(|since| since > asked) {
                                    info!("dropping a reconnect from before this session");
                                } else {
                                    info!("starting a new Minecraft session");
                                    session.forced = true;
                                    set_reconnect_delay(&client, FORCED_DELAY);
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
                let Some(in_limbo) = state.location.take() else {
                    return;
                };
                Event::InLimbo(in_limbo)
            }
            GameEvent::Login => {
                session.since = Some(Instant::now());
                Event::Connected(Side::Minecraft)
            }
            GameEvent::Chat(packet) => {
                let mut line = ChatText {
                    text: String::new(),
                    colors: Vec::new(),
                };
                flatten_chat(&packet.message(), None, &mut line);
                debug!(line = line.text, colors = ?line.colors, "chat line");
                Event::ChatLine(line)
            }
            GameEvent::Disconnect(reason) => {
                let reason = reason.map(|text| text.to_string()).unwrap_or_default();
                warn!(reason, "disconnected from Minecraft");
                let short = session
                    .since
                    .is_none_or(|since| since.elapsed() < STABLE_SESSION);
                if !session.forced {
                    session.failures = if short { session.failures + 1 } else { 0 };
                }
                session.forced = false;
                session.since = None;
                session.registered = false;
                // The core forgets the place at a disconnect, so none may come after it.
                state.location.take();
                set_reconnect_delay(&client, backoff(session.failures));
                // azalea has planned its reconnect before this handler runs, so the stop cancels
                // it here and cannot wait for the core.
                if stop_reason(&reason).is_some() {
                    let mut ecs = client.ecs.write();
                    ecs.remove_resource::<AutoReconnectDelay>();
                    ecs.entity_mut(client.entity)
                        .remove::<InternalReconnectAfter>();
                }
                // azalea reconnects with the account of the first login, whose name or session
                // Hypixel no longer accepts, so only a new login can get in.
                if needs_new_login(&reason) {
                    session.relogin = true;
                    client.ecs.write().remove_resource::<AutoReconnectDelay>();
                    client.exit();
                }
                if !reason.is_empty() {
                    closed = Some(Event::Closed(reason));
                }
                Event::Disconnected(Side::Minecraft)
            }
            GameEvent::KeepAlive(_) => Event::KeepAlive,
            GameEvent::ConnectionFailed(err) => {
                warn!(error = %err, "cannot connect to Minecraft");
                session.failures += 1;
                set_reconnect_delay(&client, backoff(session.failures));
                Event::Problem(format!("Cannot connect to Hypixel: {err}"))
            }
            _ => return,
        };
        (closed, event)
    };
    // azalea starts the handlers in order on one thread, and a full queue gives room in the
    // order that the handlers wait, so the events keep their order.
    for event in closed.into_iter().chain([event]) {
        let _ = events.send(event).await;
    }
}

fn needs_new_login(reason: &str) -> bool {
    reason
        .to_ascii_lowercase()
        .contains("failed to verify username")
}

// Walks the components in the order that azalea's own text conversion uses.
// A translation's text component already holds the translation's siblings.
fn flatten_chat(component: &FormattedText, parent_color: Option<u32>, line: &mut ChatText) {
    let text = match component.clone() {
        FormattedText::Text(text) => text,
        FormattedText::Translatable(c) => c.into_text_component().unwrap_or_default(),
        FormattedText::Keybind(c) => c.into_text_component(),
        FormattedText::Score(c) => c.into_text_component(),
        FormattedText::Selector(c) => c.into_text_component(),
        FormattedText::Nbt(c) => c.into_text_component(),
        FormattedText::Object(c) => c.into_text_component(),
    };
    let color = text
        .base
        .style
        .color
        .as_ref()
        .map(|color| color.value)
        .or(parent_color);
    // Minecraft shows text without a color in white, so a run starts there too.
    let shown = color.unwrap_or(WHITE);
    if !text.text.is_empty() {
        line.colors.push((line.text.len(), shown));
        line.text.push_str(&text.text);
    }
    for sibling in &text.base.siblings {
        flatten_chat(sibling, color, line);
    }
}
