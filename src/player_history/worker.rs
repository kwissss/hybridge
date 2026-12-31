use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::{Duration, Instant, SystemTime};

use rusqlite::InterruptHandle;
use tokio::sync::{Notify, mpsc};
use tokio::task::{JoinHandle, spawn_blocking};

use super::PlayerHistory;
use crate::bridge::{Event, GainQuestion, PlayerHistoryEntry, PlayerHistoryNews};
use crate::config::{PlayerHistoryKeep, Setting};
use crate::instruments::Queue;
use crate::telemetry::{Linked, Traced};

// An answer has up to 5 MB, and the pod has 128 MiB.
const QUEUE: usize = 4;

// SQLite ends no commit and no rollback early, and a slow disk can take long for one.
const INTERRUPTING: Duration = Duration::from_secs(3);

pub enum Job {
    Keep(PlayerHistoryEntry),
    Read(GainQuestion),
}

pub struct Worker {
    task: JoinHandle<()>,
    stop: Arc<Stop>,
}

#[derive(Default)]
struct Stop {
    out_of_time: AtomicBool,
    // Wakes a worker that waits for a job, because a core that hangs never closes the queue.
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

fn locked(history: &Mutex<PlayerHistory>) -> MutexGuard<'_, PlayerHistory> {
    history.lock().unwrap_or_else(PoisonError::into_inner)
}

// It opens the file itself, because the first deletes and the vacuum of a large file take time that
// the start of the bridge must not wait for. The worker ends when it cannot use the file, and the
// closed queue then drops each job.
pub fn spawn(
    path: PathBuf,
    keep: Setting<PlayerHistoryKeep>,
    free_space: fn(&Path) -> io::Result<u64>,
    priority: Linked<Event>,
) -> (mpsc::Sender<Traced<Job>>, Worker) {
    let (jobs, mut queue) = mpsc::channel::<Traced<Job>>(QUEUE);
    let stop = Arc::new(Stop::default());
    let stopped = stop.clone();
    let task = tokio::spawn(async move {
        let out_of_time = || stopped.out_of_time.load(Ordering::Relaxed);
        let tell = |news| {
            if !out_of_time() {
                let _ = priority.send(Event::PlayerHistory(news));
            }
        };
        let (opening, opened_path) = (stopped.clone(), path.clone());
        let open = move || {
            let connected = |handle| {
                let _ = opening.connection.set(handle);
            };
            let history = PlayerHistory::open(&opened_path, &keep, SystemTime::now(), connected)
                .map_err(|err| err.to_string())?;
            // A stop interrupts one step, and the next one must not start.
            history.give_space_back(|| !opening.out_of_time.load(Ordering::Relaxed));
            Ok(history)
        };
        let opened = (spawn_blocking(open).await).unwrap_or_else(|panicked| {
            Err(format!(
                "opening it failed with `{panicked}`. Restart Hybridge to try again"
            ))
        });
        let history = match opened {
            Ok(history) => history,
            Err(err) => return tell(PlayerHistoryNews::Off(err)),
        };
        if history.variable_missing {
            tell(PlayerHistoryNews::NothingDeleted);
        }
        let history = Arc::new(Mutex::new(history));
        let mut failing = false;
        let mut told_of_room = false;
        let mut next = async || {
            tokio::select! {
                biased;
                () = stopped.wake.notified() => None,
                queued = queue.recv() => queued,
            }
        };
        while let Some(queued) = next().await {
            let (job, span) = queued.start(Queue::PlayerHistory);
            let (history, job_span, path) = (history.clone(), span.clone(), path.clone());
            let entry = match job {
                Job::Keep(entry) => entry,
                Job::Read(question) => {
                    let id = question.id;
                    let read = move || {
                        let waits = || Instant::now() < question.until;
                        job_span.in_scope(|| locked(&history).earlier(&question, waits).ok())
                    };
                    let earlier = spawn_blocking(read).await.unwrap_or_default();
                    if !out_of_time() {
                        span.in_scope(|| {
                            priority.send(Event::PlayerHistoryRead {
                                question: id,
                                earlier,
                            })
                        });
                    }
                    continue;
                }
            };
            let (written, short) = spawn_blocking(move || {
                job_span.in_scope(|| {
                    let mut history = locked(&history);
                    // Without the number, the history stores as on a volume with much space.
                    let free = free_space(&path).unwrap_or(u64::MAX);
                    let written = history.write(&entry, SystemTime::now(), free);
                    let written = written.map(|written| written.map_err(|err| err.to_string()));
                    (written, history.short_of_room.take())
                })
            })
            .await
            .unwrap_or_else(|panicked| (Some(Err(panicked.to_string())), None));
            let refused = short == Some(PlayerHistoryNews::NothingStored);
            // A volume can stay nearly full for days, so one alert for each start is enough.
            if let Some(news) = short
                && !std::mem::replace(&mut told_of_room, true)
            {
                span.in_scope(|| tell(news));
            }
            // A record that was not stored does not say that the writes work again.
            if let Some(written) = written
                && (written.is_err() || failing && !refused)
            {
                failing = written.is_err();
                span.in_scope(|| tell(PlayerHistoryNews::Written(written)));
            }
        }
    });
    (jobs, Worker { task, stop })
}
