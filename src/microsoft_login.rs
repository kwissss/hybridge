use std::fmt::Display;
use std::future::IntoFuture;
use std::sync::Arc;
use std::time::Duration;

use azalea::auth::cache::ExpiringValue;
use azalea::auth::{
    self, AccessTokenResponse, AuthError, CheckOwnershipError, GetMicrosoftAuthTokenError,
    GetProfileError, MinecraftAuthError, MinecraftXstsAuthError, RefreshMicrosoftAuthTokenError,
    XboxLiveAuthError,
};
use azalea::prelude::Account;
use tokio::sync::{Mutex, mpsc, watch};
use tracing::field::Empty;
use tracing::instrument::Instrumented;
use tracing::{Instrument, Span, info, info_span, warn};

use crate::bridge::Event;
use crate::store::{DATABASE, Store};
use crate::telemetry::{self, LOGIN_CODE, NOT_THE_JSON};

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

pub(crate) enum LoginError {
    // Nobody logged in with the login code before it expired.
    Expired,
    // The step names the failure on the trace.
    Failed {
        step: &'static str,
        problem: String,
        // The next try uses the saved token again. A look at the database cannot tell, because a
        // refused token stays there until a new login works.
        saved_login: bool,
    },
    Stopped,
}

// A span exports only when it ends, so the stop ends a login that waits, for up to 15 minutes,
// before the telemetry flushes. Otherwise the trace loses the login's span.
#[derive(Clone)]
pub struct LoginStop {
    stopping: watch::Sender<bool>,
    running: Arc<Mutex<()>>,
}

impl LoginStop {
    pub fn new() -> Self {
        Self {
            stopping: watch::Sender::new(false),
            running: Arc::default(),
        }
    }

    // Returns once no login runs.
    pub async fn stop(&self) {
        self.stopping.send_replace(true);
        let _ = self.running.lock().await;
    }
}

pub(crate) async fn login(
    http: &reqwest::Client,
    events: &mpsc::Sender<Event>,
    store: &Store,
    stop: &LoginStop,
    refresh: &mut bool,
) -> Result<Account, LoginError> {
    // The span ends before the stop can go on.
    let _running = stop.running.lock().await;
    let mut stopping = stop.stopping.subscribe();
    async {
        let result = tokio::select! {
            result = log_in(http, events, store, refresh) => result,
            _ = stopping.wait_for(|stopping| *stopping) => Err(LoginError::Stopped),
        };
        match &result {
            Ok(_) => ended(Ended::LoggedIn),
            Err(LoginError::Expired) => ended(Ended::Expired),
            Err(LoginError::Failed { step, .. }) => ended(Ended::Failed(step)),
            Err(LoginError::Stopped) => ended(Ended::Stopped),
        }
        result
    }
    .instrument(login_span())
    .await
}

async fn log_in(
    http: &reqwest::Client,
    events: &mpsc::Sender<Event>,
    store: &Store,
    refresh: &mut bool,
) -> Result<Account, LoginError> {
    let token = microsoft_token(http, events, store, *refresh).await?;
    // Microsoft can take a token back before it expires, so the next try refreshes it unless this
    // one gets the account.
    *refresh = true;
    let step = "with_microsoft_access_token";
    // azalea sends these requests with a client of its own, which has no timeout.
    let account = tokio::time::timeout(
        LOGIN_TIMEOUT,
        azalea_call(step, Account::with_microsoft_access_token(token)),
    )
    .await
    .map_err(|_| LoginError::Failed {
        step: "timeout",
        problem: "The Minecraft login timed out".into(),
        saved_login: true,
    })?
    .map_err(|err| LoginError::Failed {
        step,
        problem: format!("The Minecraft login failed: {}", login_problem(err)),
        saved_login: true,
    })?;
    *refresh = false;
    Ok(account)
}

// A login or a refresh of the cached token. The trace export drops azalea's spans, so each call
// to azalea gets a span of Hybridge's own, and azalea's logs show as its events.
fn login_span() -> Span {
    info_span!(
        "microsoft_login",
        hybridge.login.outcome = Empty,
        error.type = Empty,
        otel.status_code = Empty,
    )
}

fn azalea_call<F: IntoFuture>(name: &'static str, call: F) -> Instrumented<F::IntoFuture> {
    call.into_future()
        .instrument(info_span!("azalea_call", otel.name = name))
}

// How a login or a refresh ended, which its span records.
enum Ended {
    LoggedIn,
    Expired,
    Refreshed,
    Stopped,
    // The step that failed.
    Failed(&'static str),
}

fn ended(outcome: Ended) {
    let span = Span::current();
    let outcome = match outcome {
        Ended::LoggedIn => "logged_in",
        Ended::Expired => "expired",
        Ended::Refreshed => "refreshed",
        Ended::Stopped => "stopped",
        Ended::Failed(step) => {
            span.record("error.type", step);
            span.record("otel.status_code", "error");
            "failed"
        }
    };
    span.record("hybridge.login.outcome", outcome);
}

pub async fn refresh_token_cache(events: mpsc::Sender<Event>, store: Store) {
    let http = login_client();
    loop {
        tokio::time::sleep(TOKEN_REFRESH_INTERVAL).await;
        let Ok(Some(stored)) = blocking(&store, Store::microsoft_token).await.inspect_err(
            |err| warn!(error = %err, "cannot read the Microsoft token to refresh it"),
        ) else {
            continue;
        };
        let Some(cached) = parse_token_cache(&stored).filter(ExpiringValue::is_expired) else {
            continue;
        };
        let step = "refresh_ms_auth_token";
        let refresh = auth::refresh_ms_auth_token(&http, &cached.data.refresh_token, None, None);
        async {
            match azalea_call(step, refresh).await {
                Ok(fresh) => {
                    let fresh = token_json(&fresh);
                    blocking(&store, move |store| {
                        store.replace_microsoft_token(&stored, &fresh);
                    })
                    .await;
                    ended(Ended::Refreshed);
                }
                Err(err) => {
                    telemetry::log_error!(warn, err, "cannot refresh the cached Microsoft token");
                    ended(Ended::Failed(step));
                    let problem = if refresh_refused(&err) {
                        "Microsoft no longer accepts the saved login, so the bridge asks for a new one when it next needs it. To log in now, use the login link in the log channel, or /logout if there is none.".into()
                    } else {
                        format!(
                            "Cannot refresh the cached Microsoft token. The bridge tries again in an hour: {}",
                            login_problem(err)
                        )
                    };
                    let _ = events.send(Event::Problem(problem)).await;
                }
            }
        }
        .instrument(login_span())
        .await;
    }
}

// azalea's own login flow prints the device code as plain text, so this flow logs it as JSON
// and sends it to the log channel instead.
async fn microsoft_token(
    http: &reqwest::Client,
    events: &mpsc::Sender<Event>,
    store: &Store,
    refresh: bool,
) -> Result<ExpiringValue<AccessTokenResponse>, LoginError> {
    if let Some(cached) = read_token_cache(store).await? {
        if !refresh && !cached.is_expired() {
            return Ok(cached);
        }
        let step = "refresh_ms_auth_token";
        let fresh = auth::refresh_ms_auth_token(http, &cached.data.refresh_token, None, None);
        match azalea_call(step, fresh).await {
            Ok(fresh) => {
                write_token_cache(store, &fresh).await;
                return Ok(fresh);
            }
            Err(err) if refresh_refused(&err) => {
                telemetry::log_error!(
                    warn,
                    err,
                    "Microsoft refused to refresh the token, starting a new login"
                )
            }
            // The saved login can still be good, so nobody has to log in again.
            Err(err) => {
                return Err(LoginError::Failed {
                    step,
                    problem: format!(
                        "Cannot refresh the Microsoft token. The bridge tries again soon: {}",
                        login_problem(err)
                    ),
                    saved_login: true,
                });
            }
        }
    }
    let step = "get_ms_link_code";
    let code = azalea_call(step, auth::get_ms_link_code(http, None, None))
        .await
        .map_err(|err| microsoft_failed(step, err))?;
    let link = format!("{}?otc={}", code.verification_uri, code.user_code);
    info!(
        target: LOGIN_CODE,
        link,
        verification_uri = code.verification_uri,
        user_code = code.user_code,
        "Microsoft login: open the link and log in with the bridge account"
    );
    let _ = events.send(Event::LoginPrompt(link)).await;
    let token = azalea_call(AUTH_TOKEN_STEP, auth::get_ms_auth_token(http, code, None))
        .await
        .map_err(auth_token_failed)?;
    write_token_cache(store, &token).await;
    Ok(token)
}

const AUTH_TOKEN_STEP: &str = "get_ms_auth_token";

// azalea gives up waiting for the login once the login code expires.
pub(crate) fn auth_token_failed(err: GetMicrosoftAuthTokenError) -> LoginError {
    match err {
        GetMicrosoftAuthTokenError::Timeout => LoginError::Expired,
        err => microsoft_failed(AUTH_TOKEN_STEP, err),
    }
}

// What an error of azalea's login says. serde_json can quote a part of a token from an answer that
// it cannot read, so such an error says only that.
pub(crate) fn login_problem(err: impl Into<AuthError> + Display) -> String {
    let text = err.to_string();
    let unreadable = matches!(
        err.into(),
        AuthError::GetMicrosoftAuthToken(GetMicrosoftAuthTokenError::Json(_))
            | AuthError::RefreshMicrosoftAuthToken(RefreshMicrosoftAuthTokenError::Json(_))
            | AuthError::GetXboxLiveAuth(XboxLiveAuthError::Json(_))
            | AuthError::GetXboxLiveAuthToken(MinecraftXstsAuthError::Json(_))
            | AuthError::GetMinecraftAuthToken(MinecraftAuthError::Json(_))
            | AuthError::CheckOwnership(CheckOwnershipError::Json(_))
            | AuthError::GetMinecraftProfile(GetProfileError::Json(_))
    );
    if unreadable {
        NOT_THE_JSON.into()
    } else {
        text
    }
}

// azalea hides the status of the answer, so a refusal is an answer in JSON without the token.
pub(crate) fn refresh_refused(err: &RefreshMicrosoftAuthTokenError) -> bool {
    matches!(err, RefreshMicrosoftAuthTokenError::Json(err) if err.is_data())
}

fn microsoft_failed(step: &'static str, err: GetMicrosoftAuthTokenError) -> LoginError {
    LoginError::Failed {
        step,
        problem: format!("The Microsoft login failed: {}", login_problem(err)),
        saved_login: false,
    }
}

// A failed read is no missing token: a new login would ask the admins for a code although a
// good token is stored, so the login fails and the next try reads the token again.
async fn read_token_cache(
    store: &Store,
) -> Result<Option<ExpiringValue<AccessTokenResponse>>, LoginError> {
    let stored = blocking(store, Store::microsoft_token)
        .await
        .map_err(|err| token_read_failed(err.cause()))?;
    Ok(stored.as_deref().and_then(parse_token_cache))
}

pub(crate) fn token_read_failed(err: &rusqlite::Error) -> LoginError {
    LoginError::Failed {
        step: "read_microsoft_token",
        problem: format!(
            "Hybridge can't read the Microsoft token from {DATABASE}: {err}. It tries again soon, \
             and if this keeps happening, restore the file from a backup."
        ),
        saved_login: false,
    }
}

pub(crate) fn parse_token_cache(stored: &str) -> Option<ExpiringValue<AccessTokenResponse>> {
    // The error of serde_json can quote a part of the token, so no output gets it.
    serde_json::from_str(stored)
        .inspect_err(|_| warn!("ignoring an unreadable Microsoft token"))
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
    let span = Span::current();
    tokio::task::spawn_blocking(move || span.in_scope(|| call(&store)))
        .await
        .expect("a store call does not panic")
}

fn token_json(token: &ExpiringValue<AccessTokenResponse>) -> String {
    serde_json::to_string(token).expect("the token serializes to JSON")
}

#[cfg(test)]
mod tests {
    use azalea::auth::{
        AccessTokenResponse, CheckOwnershipError, GetMicrosoftAuthTokenError, GetProfileError,
        MinecraftAuthError, MinecraftXstsAuthError, RefreshMicrosoftAuthTokenError,
        XboxLiveAuthError,
    };

    use super::{
        LoginError, auth_token_failed, login_client, login_problem, refresh_refused,
        token_read_failed,
    };

    #[test]
    fn a_timed_out_wait_for_the_login_means_the_code_expired() {
        assert!(matches!(
            auth_token_failed(GetMicrosoftAuthTokenError::Timeout),
            LoginError::Expired
        ));
    }

    #[test]
    fn another_error_of_the_wait_fails_at_its_step() {
        let unreadable = serde_json::from_str::<u8>("").unwrap_err();
        let LoginError::Failed {
            step,
            problem,
            saved_login,
        } = auth_token_failed(GetMicrosoftAuthTokenError::Json(unreadable))
        else {
            panic!("an unreadable answer is no expired code");
        };
        assert_eq!(step, "get_ms_auth_token");
        assert!(!saved_login);
        assert_eq!(
            problem,
            "The Microsoft login failed: the answer is not the expected JSON"
        );
    }

    #[test]
    fn a_login_problem_quotes_no_unreadable_answer() {
        let unreadable = || serde_json::from_str::<u8>(r#""EwB4SECRET""#).expect_err("a string");
        let problems = [
            login_problem(GetMicrosoftAuthTokenError::Json(unreadable())),
            login_problem(RefreshMicrosoftAuthTokenError::Json(unreadable())),
            login_problem(XboxLiveAuthError::Json(unreadable())),
            login_problem(MinecraftXstsAuthError::Json(unreadable())),
            login_problem(MinecraftAuthError::Json(unreadable())),
            login_problem(CheckOwnershipError::Json(unreadable())),
            login_problem(GetProfileError::Json(unreadable())),
        ];
        for problem in problems {
            assert_eq!(problem, "the answer is not the expected JSON");
        }
    }

    #[test]
    fn a_login_problem_keeps_the_text_of_another_error() {
        assert_eq!(
            login_problem(XboxLiveAuthError::InvalidExpiryDate("soon".into())),
            "Invalid expiry date: soon"
        );
    }

    #[test]
    fn only_an_answer_in_json_without_a_token_refuses_the_refresh() {
        let answers = [
            (
                r#"{"error":"invalid_grant","error_description":"The user must sign in again."}"#,
                true,
            ),
            ("<html><body>Service Unavailable</body></html>", false),
            ("", false),
        ];
        for (answer, refused) in answers {
            let err = serde_json::from_str::<AccessTokenResponse>(answer).expect_err("no token");
            assert_eq!(refresh_refused(&err.into()), refused, "{answer}");
        }
        let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
        let unsent = login_client().get("no URL").build().expect_err("no URL");
        assert!(!refresh_refused(&unsent.into()));
    }

    // The login loop tries again after its backoff, so the admin only acts on a read that keeps
    // failing.
    #[test]
    fn a_failed_token_read_says_that_the_login_tries_again() {
        let err = rusqlite::Error::SqliteFailure(
            rusqlite::ffi::Error::new(1),
            Some("no such table: microsoft_token".into()),
        );
        let LoginError::Failed {
            step,
            problem,
            saved_login,
        } = token_read_failed(&err)
        else {
            panic!("a failed read is no expired code");
        };
        assert_eq!(step, "read_microsoft_token");
        assert!(!saved_login);
        assert_eq!(
            problem,
            "Hybridge can't read the Microsoft token from /config/hybridge.db: no such table: \
             microsoft_token. It tries again soon, and if this keeps happening, restore the file \
             from a backup."
        );
    }
}
