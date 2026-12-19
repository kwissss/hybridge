use std::time::Duration;

use azalea::auth::cache::ExpiringValue;
use azalea::auth::{self, AccessTokenResponse};
use azalea::prelude::Account;
use tokio::sync::mpsc;
use tracing::{info, warn};

use crate::bridge::Event;
use crate::store::Store;

// azalea refreshes the Microsoft token only in memory, so the cache needs its own refresh.
const TOKEN_REFRESH_INTERVAL: Duration = Duration::from_secs(3600);
// reqwest has no timeout by default, so a stalled login would never reach the retry.
const LOGIN_TIMEOUT: Duration = Duration::from_secs(30);

pub(crate) fn login_client() -> reqwest::Client {
    reqwest::Client::builder()
        .timeout(LOGIN_TIMEOUT)
        .build()
        .expect("the HTTP client has a valid configuration")
}

pub(crate) async fn login(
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
pub(crate) async fn blocking<T: Send + 'static>(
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
