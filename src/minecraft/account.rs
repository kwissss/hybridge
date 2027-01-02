// The login of the bridge account with Microsoft, which tries again until an account logs in.
use azalea::prelude::Account;
use tokio::sync::{Notify, mpsc};
use tracing::{error, info};

use super::backoff;
use super::waits::wait;
use crate::bridge::Event;
use crate::microsoft_login::{LoginError, LoginStop, READ_TOKEN_STEP, login};
use crate::store::Store;
use crate::telemetry::FULL_ERROR;

// The next account that logs in, or None once the bridge stops.
pub(super) async fn account(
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
                log_failed_login(step, &problem);
                let failed = Event::LoginFailed {
                    problem,
                    saved_login,
                };
                let _ = events.send(failed).await;
                wait(events, try_now, backoff(failures)).await;
                failures += 1;
            }
            Err(LoginError::TokenUnread(problem)) => {
                log_failed_login(READ_TOKEN_STEP, &problem);
                let _ = events.send(Event::TokenUnread(problem)).await;
                wait(events, try_now, backoff(failures)).await;
                failures += 1;
            }
            Err(LoginError::Stopped) => return None,
        }
    }
}

fn log_failed_login(step: &str, problem: &str) {
    // The problem can hold the text of an error of reqwest.
    error!(error = step, "the login failed");
    error!(target: FULL_ERROR, error = problem, "the login failed");
}
