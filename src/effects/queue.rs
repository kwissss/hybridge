use std::pin::Pin;

use tokio::sync::mpsc;
use tokio::task::JoinHandle;

use crate::bridge::Event;
use crate::telemetry::Linked;

pub type PostJob = Pin<Box<dyn Future<Output = ()> + Send>>;

// The task runs its jobs in order, each on a task of its own, so a panic ends only its job. It
// ends once the sender is gone and the queue is empty, so a stop can wait for it.
pub fn spawn_queue() -> (mpsc::Sender<PostJob>, JoinHandle<()>) {
    let (jobs, mut queue) = mpsc::channel::<PostJob>(256);
    let worker = tokio::spawn(async move {
        while let Some(job) = queue.recv().await {
            let _ = tokio::spawn(job).await;
        }
    });
    (jobs, worker)
}

// The answer that a queued job owes the core, which waits for it. A job that panics, or that a
// full queue loses, drops its debt unpaid, and the debt answers with the failed form.
pub(super) struct Owed {
    priority: Linked<Event>,
    failed: Option<Event>,
}

impl Owed {
    pub(super) fn new(priority: Linked<Event>, failed: Event) -> Self {
        Owed {
            priority,
            failed: Some(failed),
        }
    }

    pub(super) fn pay(mut self, answer: Option<Event>) {
        self.failed = None;
        if let Some(answer) = answer {
            let _ = self.priority.send(answer);
        }
    }
}

impl Drop for Owed {
    fn drop(&mut self) {
        if let Some(failed) = self.failed.take() {
            let _ = self.priority.send(failed);
        }
    }
}
