use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use azalea::auth::cache::ExpiringValue;
use azalea::auth::{self, AccessTokenResponse};
use azalea::auto_reconnect::AutoReconnectDelay;
use azalea::prelude::*;
use azalea::{ClientBuilder, Event as GameEvent, FormattedText};
use tokio::sync::mpsc;
use tracing::{debug, error, info, warn};

use crate::bridge::{ChatText, Event, PlayerUuid, SEND_INTERVAL, Side, stop_reason};
use crate::store::Store;

const SERVER: &str = "mc.hypixel.net";
const WHITE: u32 = 0xFFFFFF;

// Each failure in a row doubles the wait, from FIRST_DELAY up to MAX_DELAY. A session
// that lasts STABLE_SESSION counts as a success.
const FIRST_DELAY: Duration = Duration::from_secs(5);
const MAX_DELAY: Duration = Duration::from_secs(300);
const STABLE_SESSION: Duration = Duration::from_secs(60);
const FORCED_DELAY: Duration = Duration::from_secs(1);
// azalea refreshes the Microsoft token only in memory, so the cache needs its own refresh.
const TOKEN_REFRESH_INTERVAL: Duration = Duration::from_secs(3600);
// reqwest has no timeout by default, so a stalled login would never reach the retry.
const LOGIN_TIMEOUT: Duration = Duration::from_secs(30);

pub enum ToMinecraft {
    Send(String),
    Reconnect,
}

#[derive(Default)]
struct Session {
    failures: u32,
    since: Option<Instant>,
    forced: bool,
    // The core spaces its sends, but a slow Discord request can delay one send
    // until the next is due, so the gap is kept here too.
    last_command: Option<Instant>,
    held: Option<String>,
    // A handle for /logout, which stops the client from outside its handler.
    client: Option<Client>,
}

// azalea needs a Default state, so the channels are optional although run always sets them.
#[derive(Clone, Component, Default)]
struct State {
    events: Option<mpsc::Sender<Event>>,
    to_minecraft: Option<Arc<Mutex<mpsc::Receiver<ToMinecraft>>>>,
    session: Arc<Mutex<Session>>,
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
    store: Store,
) {
    let http = login_client();
    let to_minecraft = Arc::new(Mutex::new(to_minecraft));
    loop {
        let mut failures = 0;
        let account = loop {
            match login(&http, &events, &store).await {
                Ok(account) => break account,
                Err(problem) => {
                    error!(error = problem, "the login failed");
                    let _ = events.send(Event::Problem(problem)).await;
                    tokio::time::sleep(backoff(failures)).await;
                    failures += 1;
                }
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
        let session: Arc<Mutex<Session>> = Arc::default();
        let client = ClientBuilder::new()
            .set_handler(handle)
            .reconnect_after(FIRST_DELAY)
            .set_state(State {
                events: Some(events.clone()),
                to_minecraft: Some(to_minecraft.clone()),
                session: session.clone(),
            })
            .start(account, SERVER);
        tokio::pin!(client);
        tokio::select! {
            _ = &mut client => {
                error!("the Minecraft client stopped, logging in again");
                continue;
            }
            Some(()) = logout.recv() => info!("logging out of Minecraft for /logout"),
        }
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
        blocking(&store, Store::clear_microsoft_token).await;
        info!("logged out of Minecraft, starting a new login");
        let _ = events.send(Event::Disconnected(Side::Minecraft)).await;
    }
}

fn login_client() -> reqwest::Client {
    reqwest::Client::builder()
        .timeout(LOGIN_TIMEOUT)
        .build()
        .expect("the HTTP client has a valid configuration")
}

async fn login(
    http: &reqwest::Client,
    events: &mpsc::Sender<Event>,
    store: &Store,
) -> Result<Account, String> {
    let token = microsoft_token(http, events, store)
        .await
        .map_err(|err| format!("The Microsoft login failed: {err}"))?;
    // azalea sends these requests with a client of its own, which has no timeout.
    tokio::time::timeout(LOGIN_TIMEOUT, Account::with_microsoft_access_token(token))
        .await
        .map_err(|_| "The Minecraft login timed out".to_string())?
        .map_err(|err| format!("The Minecraft login failed: {err}"))
}

pub async fn refresh_token_cache(events: mpsc::Sender<Event>, store: Store) {
    let http = login_client();
    loop {
        tokio::time::sleep(TOKEN_REFRESH_INTERVAL).await;
        let Some(stored) = blocking(&store, Store::microsoft_token).await else {
            continue;
        };
        let Some(cached) = parse_token_cache(&stored).filter(ExpiringValue::is_expired) else {
            continue;
        };
        match auth::refresh_ms_auth_token(&http, &cached.data.refresh_token, None, None).await {
            Ok(fresh) => {
                let fresh = token_json(&fresh);
                blocking(&store, move |store| {
                    store.replace_microsoft_token(&stored, &fresh);
                })
                .await;
            }
            Err(err) => {
                warn!(error = %err, "cannot refresh the cached Microsoft token");
                let problem = format!(
                    "Cannot refresh the cached Microsoft token, so the next start may need a new login: {err}"
                );
                let _ = events.send(Event::Problem(problem)).await;
            }
        }
    }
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
                let mut to_minecraft = to_minecraft
                    .lock()
                    .expect("no handler panics while it holds the lock");
                loop {
                    let message = match session.held.take() {
                        Some(command) => ToMinecraft::Send(command),
                        None => match to_minecraft.try_recv() {
                            Ok(message) => message,
                            Err(_) => break,
                        },
                    };
                    match message {
                        ToMinecraft::Send(command)
                            if session
                                .last_command
                                .is_some_and(|last| last.elapsed() < SEND_INTERVAL) =>
                        {
                            session.held = Some(command);
                            break;
                        }
                        // A command packet carries no signature, so the bridge sends unsigned chat.
                        ToMinecraft::Send(command) => {
                            debug!(command, "sending a command");
                            session.last_command = Some(Instant::now());
                            client.write_command_packet(&command);
                        }
                        ToMinecraft::Reconnect => {
                            info!("starting a new Minecraft session");
                            session.forced = true;
                            set_reconnect_delay(&client, FORCED_DELAY);
                            client.disconnect();
                        }
                    }
                }
                return;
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
                set_reconnect_delay(&client, backoff(session.failures));
                // azalea reconnects right after this handler, so the stop cannot wait for the core.
                if stop_reason(&reason).is_some() {
                    client.ecs.write().remove_resource::<AutoReconnectDelay>();
                }
                if !reason.is_empty() {
                    closed = Some(Event::Closed(reason));
                }
                Event::Disconnected(Side::Minecraft)
            }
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

// azalea's own login flow prints the device code as plain text, so this flow logs it as JSON
// and sends it to the log channel instead.
async fn microsoft_token(
    http: &reqwest::Client,
    events: &mpsc::Sender<Event>,
    store: &Store,
) -> Result<ExpiringValue<AccessTokenResponse>, String> {
    if let Some(cached) = read_token_cache(store).await {
        if !cached.is_expired() {
            return Ok(cached);
        }
        match auth::refresh_ms_auth_token(http, &cached.data.refresh_token, None, None).await {
            Ok(fresh) => {
                write_token_cache(store, &fresh).await;
                return Ok(fresh);
            }
            Err(err) => {
                warn!(error = %err, "cannot refresh the Microsoft token, starting a new login")
            }
        }
    }
    let code = auth::get_ms_link_code(http, None, None)
        .await
        .map_err(|err| err.to_string())?;
    let link = format!("{}?otc={}", code.verification_uri, code.user_code);
    info!(
        link,
        verification_uri = code.verification_uri,
        user_code = code.user_code,
        "Microsoft login: open the link and log in with the bridge account"
    );
    let _ = events.send(Event::LoginPrompt(link)).await;
    let token = auth::get_ms_auth_token(http, code, None)
        .await
        .map_err(|err| err.to_string())?;
    write_token_cache(store, &token).await;
    Ok(token)
}

async fn read_token_cache(store: &Store) -> Option<ExpiringValue<AccessTokenResponse>> {
    parse_token_cache(&blocking(store, Store::microsoft_token).await?)
}

fn parse_token_cache(stored: &str) -> Option<ExpiringValue<AccessTokenResponse>> {
    serde_json::from_str(stored)
        .inspect_err(|err| warn!(error = %err, "ignoring an unreadable Microsoft token"))
        .ok()
}

async fn write_token_cache(store: &Store, token: &ExpiringValue<AccessTokenResponse>) {
    let token = token_json(token);
    blocking(store, move |store| store.save_microsoft_token(&token)).await;
}

// SQLite blocks, so a store call leaves the async worker threads.
async fn blocking<T: Send + 'static>(
    store: &Store,
    call: impl FnOnce(&Store) -> T + Send + 'static,
) -> T {
    let store = store.clone();
    tokio::task::spawn_blocking(move || call(&store))
        .await
        .expect("a store call does not panic")
}

fn token_json(token: &ExpiringValue<AccessTokenResponse>) -> String {
    serde_json::to_string(token).expect("the token serializes to JSON")
}
