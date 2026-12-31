use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

use opentelemetry::trace::SpanContext;
use tokio::sync::mpsc;
use tokio::time::MissedTickBehavior;
use tracing::Instrument;

use crate::bridge::{Core, Event, Side, StopReason};
use crate::effects::Effects;
use crate::liveness::Heartbeat;
use crate::{instruments, spans};

pub async fn run_core(
    mut core: Core,
    mut events: mpsc::Receiver<Event>,
    mut priority: mpsc::UnboundedReceiver<(Event, SpanContext)>,
    mut effects: Effects,
    heartbeat: Arc<Heartbeat>,
) {
    let mut traces = spans::Traces::default();
    let mut ticks = tokio::time::interval(Duration::from_millis(100));
    // The core reads the time from each event, so a missed tick needs no catch-up burst.
    ticks.set_missed_tick_behavior(MissedTickBehavior::Delay);
    loop {
        let (event, cause) = tokio::select! {
            biased;
            Some(linked) = priority.recv() => linked,
            _ = ticks.tick() => (Event::Tick, SpanContext::NONE),
            event = events.recv() => match event {
                Some(event) => (event, SpanContext::NONE),
                None => return,
            },
        };
        let stop = matches!(event, Event::ShuttingDown(_));
        effects.stopping = stop;
        match event {
            // The alert on a silent connection also covers one that never sends a keepalive.
            Event::Connected(Side::Minecraft) => {
                effects.instruments.connection(Side::Minecraft, true);
                effects.instruments.keepalive(SystemTime::now());
            }
            Event::Connected(side) => effects.instruments.connection(side, true),
            Event::Disconnected(side) => effects.instruments.connection(side, false),
            Event::ChatLine(_) => effects.instruments.game_line(SystemTime::now()),
            Event::KeepAlive => effects.instruments.keepalive(SystemTime::now()),
            _ => {}
        }
        let name = instruments::event_name(&event);
        let fields = spans::event_fields(&event);
        let now = Instant::now();
        let (actions, note) = core.handle_traced(event, now);
        if let Some(span) = traces.event(name, fields, &actions, cause, &note, now) {
            async {
                for action in actions {
                    let span = traces.action(&action, &note, now);
                    effects.apply(action, span).await;
                }
            }
            .instrument(span)
            .await;
        }
        effects.instruments.event(name, now.elapsed());
        heartbeat.beat(Instant::now());
        if stop {
            return;
        }
    }
}

// Docker and systemd restart a process that exits, but they do not act on the liveness probe.
pub async fn core_stall(heartbeat: &Heartbeat) -> StopReason {
    let mut checks = tokio::time::interval(Duration::from_secs(30));
    loop {
        checks.tick().await;
        if let Some(stall) = heartbeat.stall(Instant::now()) {
            return stall;
        }
    }
}
