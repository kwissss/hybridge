use std::convert::Infallible;
use std::time::{Duration, Instant};

use azalea::auto_reconnect::InternalReconnectAfter;
use azalea::prelude::*;
use tokio::sync::{Notify, mpsc};
use tracing::info;

use crate::bridge::Event;

pub(super) enum NextTry {
    After(Duration),
    // Hypixel gave a stop reason.
    Never,
}

// What the running client does after its connection ended.
pub(super) struct Wait {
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

// Connects the running client again after each of its waits, and ends once the client is gone.
pub(super) async fn reconnects(
    events: &mpsc::Sender<Event>,
    try_now: &Notify,
    mut waits: mpsc::Receiver<Wait>,
) -> Option<Infallible> {
    loop {
        let Wait { client, next_try } = waits.recv().await?;
        let NextTry::After(delay) = next_try else {
            continue;
        };
        let waited = wait(events, try_now, delay);
        tokio::pin!(waited);
        // The end of one connection can come as two disconnects. The second one changes neither the
        // length of the wait nor connects a second time, but its stop reason counts.
        let stopped = loop {
            tokio::select! {
                newer = waits.recv() => {
                    if matches!(newer?.next_try, NextTry::Never) {
                        break true;
                    }
                }
                () = &mut waited => break false,
            }
        };
        if !stopped {
            // The core gets it before the events of the try itself.
            let _ = events.send(Event::TryStarted).await;
            connect_again(&client);
        }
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
