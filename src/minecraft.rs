use std::fs::{OpenOptions, Permissions};
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::sync::{Arc, Mutex};

use azalea::auth::cache::ExpiringValue;
use azalea::auth::{self, AccessTokenResponse};
use azalea::prelude::*;
use azalea::{ClientBuilder, Event as GameEvent, FormattedText};
use tokio::sync::mpsc;
use tracing::{debug, error, info, warn};

use crate::bridge::{ChatText, Event, Side};

const SERVER: &str = "mc.hypixel.net";
const TOKEN_CACHE: &str = "/data/microsoft-token.json";
const TOKEN_CACHE_TEMP: &str = "/data/microsoft-token.json.tmp";

// azalea needs a Default state, so the channels are optional although run always sets them.
#[derive(Clone, Component, Default)]
struct State {
    events: Option<mpsc::UnboundedSender<Event>>,
    in_game: Option<Arc<Mutex<mpsc::UnboundedReceiver<String>>>>,
}

pub async fn run(events: mpsc::UnboundedSender<Event>, in_game: mpsc::UnboundedReceiver<String>) {
    let token = match microsoft_token().await {
        Ok(token) => token,
        Err(err) => {
            error!(error = %err, "the Microsoft login failed");
            return;
        }
    };
    let account = match Account::with_microsoft_access_token(token).await {
        Ok(account) => account,
        Err(err) => {
            error!(error = %err, "the Minecraft login failed");
            return;
        }
    };
    info!(username = account.username(), "logged in to Minecraft");
    let _ = events.send(Event::BridgeAccount(account.username().to_string()));
    ClientBuilder::new()
        .set_handler(handle)
        .set_state(State {
            events: Some(events),
            in_game: Some(Arc::new(Mutex::new(in_game))),
        })
        .start(account, SERVER)
        .await;
}

async fn handle(client: Client, event: GameEvent, state: State) {
    let (Some(events), Some(in_game)) = (state.events, state.in_game) else {
        return;
    };
    let event = match event {
        GameEvent::Tick => {
            let mut in_game = in_game
                .lock()
                .expect("no handler panics while it holds the lock");
            // A command packet carries no signature, so the bridge sends unsigned chat.
            while let Ok(command) = in_game.try_recv() {
                debug!(command, "sending a command");
                client.write_command_packet(&command);
            }
            return;
        }
        GameEvent::Login => Event::Connected(Side::Minecraft),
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
            Event::Disconnected(Side::Minecraft)
        }
        GameEvent::ConnectionFailed(err) => {
            warn!(error = %err, "cannot connect to Minecraft");
            return;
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
    match component {
        FormattedText::Text(text) => {
            if !text.text.is_empty() {
                if let Some(color) = color {
                    line.colors.push((line.text.len(), color));
                }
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

// azalea's own login flow prints the device code as plain text, so this flow logs it as JSON instead.
async fn microsoft_token() -> Result<ExpiringValue<AccessTokenResponse>, String> {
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
    info!(
        link = format!("{}?otc={}", code.verification_uri, code.user_code),
        verification_uri = code.verification_uri,
        user_code = code.user_code,
        "Microsoft login: open the link and log in with the bridge account"
    );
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
