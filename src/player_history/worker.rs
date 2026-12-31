use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::SystemTime;

use tokio::sync::mpsc;
use tokio::task::{JoinHandle, spawn_blocking};

use super::PlayerHistory;
use crate::bridge::{Event, PlayerHistoryEntry, PlayerHistoryNews};
use crate::config::{HistoryKeep, Setting};
use crate::instruments::Queue;
use crate::telemetry::{Linked, Traced};

// An answer has up to 5 MB, and the pod has 128 MiB.
const QUEUE: usize = 4;

// It opens the file itself, because the first deletes and the vacuum of a large file take time that
// the start of the bridge must not wait for. The worker ends when it cannot use the file, and the
// closed queue then drops each entry.
pub fn spawn(
    path: PathBuf,
    keep: Setting<HistoryKeep>,
    priority: Linked<Event>,
) -> (mpsc::Sender<Traced<PlayerHistoryEntry>>, JoinHandle<()>) {
    let (entries, mut queue) = mpsc::channel::<Traced<PlayerHistoryEntry>>(QUEUE);
    let worker = tokio::spawn(async move {
        let tell = |news| {
            let _ = priority.send(Event::PlayerHistory(news));
        };
        let open = move || {
            PlayerHistory::open(&path, &keep, SystemTime::now()).map_err(|err| err.to_string())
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
        while let Some(queued) = queue.recv().await {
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
    (entries, worker)
}
