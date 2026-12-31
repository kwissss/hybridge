use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize};

use tokio::sync::mpsc;
use tokio::sync::mpsc::error::TrySendError;
use tracing::Instrument;

use crate::api::Api;
use crate::bridge::{Event, Fetch, Fetched, HypixelKey, PlayerHistoryEntry, StopReason};
use crate::discord::members::MemberFinder;
use crate::discord::panel::PanelPoster;
use crate::discord::post::Poster;
use crate::discord::role_sync::QueuedJob;
use crate::instruments::{Instruments, Queue};
use crate::minecraft::ToMinecraft;
use crate::networth::Networth;
use crate::store::StoreJob;
use crate::telemetry::{self, Linked, Traced, start_action_span};

mod apply;
mod edits;
#[cfg(test)]
mod full_sync_tests;
mod game_lines;
mod key_requests;
mod networth;
mod player_log;
mod posts;
mod queue;
mod reactions;
mod run;

pub use queue::{PostJob, spawn_queue};

pub struct Effects {
    pub to_minecraft: mpsc::Sender<ToMinecraft>,
    pub poster: Arc<Poster>,
    pub posts: mpsc::Sender<PostJob>,
    // The edits of interaction messages, such as a panel or a deferred answer, in order.
    pub edits: mpsc::Sender<PostJob>,
    // The reads and the sets of the slash commands, in order.
    pub slash_commands: mpsc::Sender<PostJob>,
    // The jobs in the queue of edits that wait or run.
    pub pending_edits: Arc<AtomicUsize>,
    pub api: Api,
    pub networth: Networth,
    pub priority: Linked<Event>,
    pub readiness: Arc<AtomicBool>,
    pub panel_poster: Arc<PanelPoster>,
    pub member_finder: Arc<MemberFinder>,
    pub role_jobs: mpsc::Sender<Traced<QueuedJob>>,
    pub store_jobs: mpsc::Sender<Traced<StoreJob>>,
    // Closed when the file of the history cannot be used.
    pub player_history: mpsc::Sender<Traced<PlayerHistoryEntry>>,
    pub logout: mpsc::Sender<()>,
    pub start_minecraft: mpsc::Sender<()>,
    pub stop: mpsc::Sender<StopReason>,
    pub instruments: Instruments,
    pub stopping: bool,
}

impl Effects {
    // The core waits for the answer, so a panic in the work answers with the failed form.
    fn reply(&self, failed: Event, work: impl Future<Output = Event> + Send + 'static) {
        let priority = self.priority.clone();
        start_action_span().in_scope(|| {
            let work = tokio::spawn(work.in_current_span());
            tokio::spawn(
                async move {
                    let _ = priority.send(work.await.unwrap_or(failed));
                }
                .in_current_span(),
            );
        });
    }

    fn fetch(&self, fetch: Fetch, key: HypixelKey) {
        let api = self.api.clone();
        self.reply(
            Event::Fetched(Fetched {
                fetch: fetch.clone(),
                result: Err("the fetch panicked".into()),
            }),
            async move { Event::Fetched(api.fetch(fetch, key).await) },
        );
    }

    fn queue_commands(&self, job: impl Future<Output = ()> + Send + 'static) {
        let job = Traced::current(job).run(Queue::SlashCommands);
        if let Err(TrySendError::Full(_)) = self.slash_commands.try_send(Box::pin(job)) {
            telemetry::warn_failed!("the queue of slash commands is full", "a change is lost");
            self.instruments.dropped(Queue::SlashCommands);
        }
    }

    // The core sends no more role jobs than the queue holds, so a full queue is a bug. The core
    // counts the lost job as done, so the queue gets its place back.
    fn role_job(&self, job: QueuedJob) {
        let failed = job.failed();
        if let Err(TrySendError::Full(lost)) = self.role_jobs.try_send(Traced::current(job)) {
            lost.root().in_scope(|| {
                telemetry::warn_failed!("the role sync queue is full", "a role job is lost");
                self.instruments.dropped(Queue::RoleSync);
                if let Some(failed) = failed {
                    self.priority.send(failed);
                }
                self.priority.send(Event::RoleJobDone);
            });
        }
    }

    // The history is an extra, so the core does not wait for it.
    fn keep_player_history(&self, entry: PlayerHistoryEntry) {
        let queued = self.player_history.try_send(Traced::current(entry));
        if let Err(TrySendError::Full(lost)) = queued {
            lost.root().in_scope(|| {
                telemetry::warn_failed!(
                    "the queue of the player history is full",
                    "a record is lost"
                );
                self.instruments.dropped(Queue::PlayerHistory);
            });
        }
    }

    // A full queue means a long disconnect. The new line or menu input is lost, because one that
    // waited that long would be stale.
    fn to_game(&self, message: ToMinecraft) {
        if let Err(TrySendError::Full(_)) = self.to_minecraft.try_send(message) {
            telemetry::warn_failed!(
                "the queue to Minecraft is full",
                "a line or a menu input is lost"
            );
            self.instruments.dropped(Queue::ToMinecraft);
        }
    }
}
