use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::{Duration, SystemTime};

use rusqlite::InterruptHandle;
use tokio::sync::{Notify, mpsc};
use tokio::task::{JoinHandle, spawn_blocking};

use super::PlayerHistory;
use crate::bridge::{Event, PlayerHistoryEntry, PlayerHistoryNews};
use crate::config::{HistoryKeep, Setting};
use crate::instruments::Queue;
use crate::telemetry::{Linked, Traced};

// An answer has up to 5 MB, and the pod has 128 MiB.
const QUEUE: usize = 4;

// SQLite ends no commit and no rollback early, and a slow disk can take long for one.
const INTERRUPTING: Duration = Duration::from_secs(3);

pub struct Worker {
    task: JoinHandle<()>,
    stop: Arc<Stop>,
}

#[derive(Default)]
struct Stop {
    out_of_time: AtomicBool,
    // Wakes a worker that waits for an entry, because a core that hangs never closes the queue.
    wake: Notify,
    connection: OnceLock<InterruptHandle>,
}

impl Worker {
    // Whether all writes were done in this time. What is left after it is lost. The runtime waits
    // for a spawn_blocking that runs, so its statement must end too, or the process stays.
    pub async fn finish(mut self, wait: Duration) -> bool {
        if tokio::time::timeout(wait, &mut self.task).await.is_ok() {
            return true;
        }
        self.stop.out_of_time.store(true, Ordering::Relaxed);
        self.stop.wake.notify_one();
        // An interrupt ends only the statement that runs, and another one can follow it.
        let interrupts = async {
            while !self.task.is_finished() {
                if let Some(connection) = self.stop.connection.get() {
                    connection.interrupt();
                }
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        };
        let _ = tokio::time::timeout(INTERRUPTING, interrupts).await;
        false
    }
}

// It opens the file itself, because the first deletes and the vacuum of a large file take time that
// the start of the bridge must not wait for. The worker ends when it cannot use the file, and the
// closed queue then drops each entry.
pub fn spawn(
    path: PathBuf,
    keep: Setting<HistoryKeep>,
    priority: Linked<Event>,
) -> (mpsc::Sender<Traced<PlayerHistoryEntry>>, Worker) {
    let (entries, mut queue) = mpsc::channel::<Traced<PlayerHistoryEntry>>(QUEUE);
    let stop = Arc::new(Stop::default());
    let stopped = stop.clone();
    let task = tokio::spawn(async move {
        let out_of_time = || stopped.out_of_time.load(Ordering::Relaxed);
        let tell = |news| {
            if !out_of_time() {
                let _ = priority.send(Event::PlayerHistory(news));
            }
        };
        let opening = stopped.clone();
        let open = move || {
            let connected = |handle| {
                let _ = opening.connection.set(handle);
            };
            PlayerHistory::open(&path, &keep, SystemTime::now(), connected)
                .map_err(|err| err.to_string())
        };
        let opened = (spawn_blocking(open).await)
            .unwrap_or_else(|panicked| Err(format!("opening it failed with `{panicked}`")));
        let history = match opened {
            Ok(history) => history,
            Err(err) => return tell(PlayerHistoryNews::Off(err)),
        };
        if history.variable_missing {
            tell(PlayerHistoryNews::NothingDeleted);
        }
        let history = Arc::new(Mutex::new(history));
        let mut failing = false;
        let mut next = async || {
            tokio::select! {
                biased;
                () = stopped.wake.notified() => None,
                queued = queue.recv() => queued,
            }
        };
        while let Some(queued) = next().await {
            let (entry, span) = queued.start(Queue::PlayerHistory);
            let (history, job_span) = (history.clone(), span.clone());
            let written = spawn_blocking(move || {
                job_span.in_scope(|| {
                    let mut history = history.lock().unwrap_or_else(PoisonError::into_inner);
                    let written = history.write(&entry, SystemTime::now())?;
                    Some(written.map_err(|err| err.to_string()))
                })
            })
            .await
            .unwrap_or_else(|panicked| Some(Err(panicked.to_string())));
            if let Some(written) = written
                && (written.is_err() || failing)
            {
                failing = written.is_err();
                span.in_scope(|| tell(PlayerHistoryNews::Written(written)));
            }
        }
    });
    (entries, Worker { task, stop })
}
