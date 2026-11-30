use std::fs::{OpenOptions, Permissions};
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use azalea::auth::cache::ExpiringValue;
use azalea::auth::{self, AccessTokenResponse};
use azalea::auto_reconnect::AutoReconnectDelay;
use azalea::prelude::*;
use azalea::{ClientBuilder, Event as GameEvent, FormattedText};
use tokio::sync::mpsc;
use tracing::{debug, error, info, warn};

use crate::bridge::{ChatText, Event, SEND_INTERVAL, Side};

const SERVER: &str = "mc.hypixel.net";
const WHITE: u32 = 0xFFFFFF;
const TOKEN_CACHE: &str = "/data/microsoft-token.json";
const TOKEN_CACHE_TEMP: &str = "/data/microsoft-token.json.tmp";

// Each failure in a row doubles the wait, from FIRST_DELAY up to MAX_DELAY. A session
// that lasts STABLE_SESSION counts as a success.
const FIRST_DELAY: Duration = Duration::from_secs(5);
const MAX_DELAY: Duration = Duration::from_secs(300);
const STABLE_SESSION: Duration = Duration::from_secs(60);
const FORCED_DELAY: Duration = Duration::from_secs(1);
// azalea refreshes the Microsoft token only in memory, so the cache needs its own refresh.
const TOKEN_REFRESH_INTERVAL: Duration = Duration::from_secs(3600);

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
}

// azalea needs a Default state, so the channels are optional although run always sets them.
#[derive(Clone, Component, Default)]
struct State {
    events: Option<mpsc::UnboundedSender<Event>>,
    to_minecraft: Option<Arc<Mutex<mpsc::UnboundedReceiver<ToMinecraft>>>>,
    session: Arc<Mutex<Session>>,
}

fn backoff(failures: u32) -> Duration {
    FIRST_DELAY
        .saturating_mul(2u32.saturating_pow(failures))
        .min(MAX_DELAY)
}

pub async fn run(
    events: mpsc::UnboundedSender<Event>,
    to_minecraft: mpsc::UnboundedReceiver<ToMinecraft>,
) {
    let mut failures = 0;
    let account = loop {
        match login(&events).await {
            Ok(account) => break account,
            Err(problem) => {
                error!(error = problem, "the login failed");
                let _ = events.send(Event::Problem(problem));
                tokio::time::sleep(backoff(failures)).await;
                failures += 1;
            }
        }
    };
    info!(username = account.username(), "logged in to Minecraft");
    let _ = events.send(Event::BridgeAccount(account.username().to_string()));
    tokio::spawn(refresh_token_cache(events.clone()));
    ClientBuilder::new()
        .set_handler(handle)
        .reconnect_after(FIRST_DELAY)
        .set_state(State {
            events: Some(events),
            to_minecraft: Some(Arc::new(Mutex::new(to_minecraft))),
            session: Arc::default(),
        })
        .start(account, SERVER)
        .await;
}

async fn login(events: &mpsc::UnboundedSender<Event>) -> Result<Account, String> {
    let token = microsoft_token(events)
        .await
        .map_err(|err| format!("The Microsoft login failed: {err}"))?;
    Account::with_microsoft_access_token(token)
        .await
        .map_err(|err| format!("The Minecraft login failed: {err}"))
}

async fn refresh_token_cache(events: mpsc::UnboundedSender<Event>) {
    let client = reqwest::Client::new();
    loop {
        tokio::time::sleep(TOKEN_REFRESH_INTERVAL).await;
        let Some(cached) = read_token_cache().filter(ExpiringValue::is_expired) else {
            continue;
        };
        match auth::refresh_ms_auth_token(&client, &cached.data.refresh_token, None, None).await {
            Ok(fresh) => write_token_cache(&fresh),
            Err(err) => {
                warn!(error = %err, "cannot refresh the cached Microsoft token");
                let _ = events.send(Event::Problem(format!(
                    "Cannot refresh the cached Microsoft token, so the next start may need a new login: {err}"
                )));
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
    let mut session = state
        .session
        .lock()
        .expect("no handler panics while it holds the lock");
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
            if !reason.is_empty() {
                let _ = events.send(Event::Problem(format!(
                    "Hypixel closed the connection: {reason}"
                )));
            }
            // Each login of a banned account only shows the ban again, so the bridge stops.
            if ["You are permanently banned", "You are temporarily banned"]
                .iter()
                .any(|ban| reason.contains(ban))
            {
                client.ecs.write().remove_resource::<AutoReconnectDelay>();
                let _ = events.send(Event::Problem(
                    "The bridge account is banned, so Hybridge stops reconnecting. Restart Hybridge after the ban ends.".into(),
                ));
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
    // azalea starts the handlers in order on one thread, so a send without await keeps the order.
    let _ = events.send(event);
}

// Walks the components in the order that azalea's own text conversion uses.
fn flatten_chat(component: &FormattedText, parent_color: Option<u32>, line: &mut ChatText) {
    let base = component.get_base();
    let color = base
        .style
        .color
        .as_ref()
        .map(|color| color.value)
        .or(parent_color);
    // Minecraft shows text without a color in white, so a run starts there too.
    let shown = color.unwrap_or(WHITE);
    match component {
        FormattedText::Text(text) => {
            if !text.text.is_empty() {
                line.colors.push((line.text.len(), shown));
                line.text.push_str(&text.text);
            }
        }
        FormattedText::Translatable(translatable) => {
            if let Ok(text) = translatable.read() {
                flatten_chat(&FormattedText::Text(text), color, line);
            }
        }
    }
    for sibling in &base.siblings {
        flatten_chat(sibling, color, line);
    }
}

// azalea's own login flow prints the device code as plain text, so this flow logs it as JSON
// and sends it to the admin channel instead.
async fn microsoft_token(
    events: &mpsc::UnboundedSender<Event>,
) -> Result<ExpiringValue<AccessTokenResponse>, String> {
    let client = reqwest::Client::new();
    if let Some(cached) = read_token_cache() {
        if !cached.is_expired() {
            return Ok(cached);
        }
        match auth::refresh_ms_auth_token(&client, &cached.data.refresh_token, None, None).await {
            Ok(fresh) => {
                write_token_cache(&fresh);
                return Ok(fresh);
            }
            Err(err) => {
                warn!(error = %err, "cannot refresh the Microsoft token, starting a new login")
            }
        }
    }
    let code = auth::get_ms_link_code(&client, None, None)
        .await
        .map_err(|err| err.to_string())?;
    let link = format!("{}?otc={}", code.verification_uri, code.user_code);
    info!(
        link,
        verification_uri = code.verification_uri,
        user_code = code.user_code,
        "Microsoft login: open the link and log in with the bridge account"
    );
    let _ = events.send(Event::LoginPrompt(link));
    let token = auth::get_ms_auth_token(&client, code, None)
        .await
        .map_err(|err| err.to_string())?;
    write_token_cache(&token);
    Ok(token)
}

fn read_token_cache() -> Option<ExpiringValue<AccessTokenResponse>> {
    let text = std::fs::read_to_string(TOKEN_CACHE).ok()?;
    serde_json::from_str(&text)
        .inspect_err(
            |err| warn!(path = TOKEN_CACHE, error = %err, "ignoring an unreadable token cache"),
        )
        .ok()
}

fn write_token_cache(token: &ExpiringValue<AccessTokenResponse>) {
    let json = serde_json::to_string(token).expect("the token serializes to JSON");
    // The cache holds a refresh token, so only the bridge user may read it. The rename
    // replaces the old cache in one step, so a crash never leaves half a file.
    let written = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .open(TOKEN_CACHE_TEMP)
        .and_then(|mut file| {
            file.set_permissions(Permissions::from_mode(0o600))?;
            file.write_all(json.as_bytes())
        })
        .and_then(|()| std::fs::rename(TOKEN_CACHE_TEMP, TOKEN_CACHE));
    if let Err(err) = written {
        warn!(path = TOKEN_CACHE, error = %err, "cannot write the token cache, the next start needs a new login");
    }
}
