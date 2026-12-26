use std::time::SystemTime;

use tokio::sync::mpsc;
use tokio::task::JoinHandle;

use super::Store;
use crate::bridge::{Change, Event, Part};
use crate::instruments::Queue;
use crate::telemetry::{Linked, Traced};

pub enum StoreJob {
    Setting(Change),
    Forget(Vec<&'static str>),
    History(Change),
    Save(Part),
    BackUp { day: String, keep: u32 },
}

// SQLite blocks, so the writes leave the core's task, one at a time and in order. A write takes
// milliseconds, so a full queue means a stalled disk, and the core then waits instead of losing
// a write.
// Each failed write goes back to the core with its error, and so does the first write that works
// after one, and the outcome of each backup. The core's priority queue takes them, because one
// comes for each write at most.
pub fn spawn(
    store: Store,
    priority: Linked<Event>,
) -> (mpsc::Sender<Traced<StoreJob>>, JoinHandle<()>) {
    let (jobs, mut queue) = mpsc::channel::<Traced<StoreJob>>(64);
    let worker = tokio::spawn(async move {
        let mut failing = false;
        while let Some(queued) = queue.recv().await {
            let (job, span) = queued.start(Queue::Store);
            let (store, job_span) = (store.clone(), span.clone());
            let backup = matches!(job, StoreJob::BackUp { .. });
            let written = tokio::task::spawn_blocking(move || {
                job_span.in_scope(|| {
                    let written = match job {
                        StoreJob::Setting(change) => store.change_setting(&change),
                        StoreJob::Forget(keys) => store.forget_settings(&keys),
                        StoreJob::History(change) => store.record_change(&change),
                        StoreJob::Save(part) => store.save(&part, SystemTime::now()),
                        StoreJob::BackUp { day, keep } => {
                            return store.back_up(&day, keep).map_err(|err| err.to_string());
                        }
                    };
                    written.map_err(|err| err.to_string())
                })
            })
            .await
            .unwrap_or_else(|panicked| Err(panicked.to_string()));
            let outcome = if backup {
                Event::BackedUp(written)
            } else if written.is_err() || failing {
                failing = written.is_err();
                Event::Written(written)
            } else {
                continue;
            };
            span.in_scope(|| {
                let _ = priority.send(outcome);
            });
        }
    });
    (jobs, worker)
}
