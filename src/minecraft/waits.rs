use std::convert::Infallible;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use azalea::auto_reconnect::InternalReconnectAfter;
use azalea::prelude::*;
use tokio::sync::{Notify, mpsc};
use tracing::info;

use super::Session;
use crate::bridge::Event;

pub(super) enum NextTry {
    After(Duration),
    // Hypixel gave a stop reason.
    Never,
}

// A connection of the running client that ended.
pub(super) struct Ended {
    pub(super) client: Client,
    pub(super) next_try: NextTry,
}

// The wait before the next try, which /reconnect ends early.
pub(super) async fn wait(events: &mpsc::Sender<Event>, try_now: &Notify, delay: Duration) {
    // Made before the event, so a /reconnect right after the event already ends this wait.
    let asked = try_now.notified();
    let _ = events.send(Event::WaitStarted).await;
    tokio::select! {
        () = tokio::time::sleep(delay) => {}
        () = asked => info!("ending the wait for the next try for /reconnect"),
    }
}

// Connects the running client again after each of its waits, and ends at a stop reason or once the
// client is gone. Only a new client connects after a stop reason.
pub(super) async fn reconnects(
    events: &mpsc::Sender<Event>,
    try_now: &Notify,
    session: &Mutex<Session>,
    mut waits: mpsc::Receiver<Ended>,
) -> Option<Infallible> {
    loop {
        let Ended { client, next_try } = waits.recv().await?;
        let NextTry::After(delay) = next_try else {
            return None;
        };
        let waited = wait(events, try_now, delay);
        tokio::pin!(waited);
        // The end of one connection can come as two disconnects. The second one does not change the
        // wait or connect again, but its stop reason counts.
        loop {
            tokio::select! {
                newer = waits.recv() => {
                    if matches!(newer?.next_try, NextTry::Never) {
                        return None;
                    }
                }
                () = &mut waited => break,
            }
        }
        // The core gets it before the events of the try itself.
        let _ = events.send(Event::TryStarted).await;
        {
            let mut session = session
                .lock()
                .expect("no handler panics while it holds the lock");
            // azalea ignores a try while the account is in the game, and no login would end it.
            if session.since.is_none() {
                session.try_limit.start(Instant::now());
            }
        }
        connect_again(&client);
    }
}

// azalea connects a client with this component once its time has come.
fn connect_again(client: &Client) {
    client
        .ecs
        .write()
        .entity_mut(client.entity)
        .insert(InternalReconnectAfter {
            instant: Instant::now(),
        });
}
