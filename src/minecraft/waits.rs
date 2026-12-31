use std::convert::Infallible;
use std::time::{Duration, Instant};

use azalea::auto_reconnect::InternalReconnectAfter;
use azalea::prelude::*;
use tokio::sync::{Notify, mpsc};
use tracing::info;

use crate::bridge::Event;

// A wait that the running client asks for before it connects again.
pub(super) struct Wait {
    pub(super) client: Client,
    pub(super) delay: Duration,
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
    let mut next = waits.recv().await?;
    loop {
        next = tokio::select! {
            // One disconnect that comes as two must not connect twice.
            newer = waits.recv() => newer?,
            () = wait(events, try_now, next.delay) => {
                // The core gets it before the events of the try itself.
                let _ = events.send(Event::TryStarted).await;
                connect_again(&next.client);
                waits.recv().await?
            }
        };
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
