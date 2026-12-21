use std::pin::Pin;

use tokio::sync::mpsc;
use tokio::task::JoinHandle;
use tracing::Instrument;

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

// Work that a queued job needs, such as the head of its card. It runs on a task of its own from the
// moment the job enters the queue, so the queue waits for it only when the job's turn comes first.
pub(super) struct Ahead<T>(JoinHandle<T>);

impl<T: Send + 'static> Ahead<T> {
    pub(super) fn start(work: impl Future<Output = T> + Send + 'static) -> Self {
        Self(tokio::spawn(work.in_current_span()))
    }

    // None when the work panicked.
    pub(super) async fn take(self) -> Option<T> {
        self.0.await.ok()
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use tokio::sync::oneshot;

    use super::{Ahead, spawn_queue};

    #[tokio::test]
    async fn a_card_job_has_its_head_drawn_while_the_posts_ahead_run() {
        let (jobs, worker) = spawn_queue();
        let (release, held) = oneshot::channel::<()>();
        let _ = jobs
            .send(Box::pin(async {
                let _ = held.await;
            }))
            .await;
        let (drawn, was_drawn) = oneshot::channel();
        let head = Ahead::start(async move {
            let _ = drawn.send(());
            "head"
        });
        let (posted, was_posted) = oneshot::channel();
        let _ = jobs
            .send(Box::pin(async move {
                let _ = posted.send(head.take().await);
            }))
            .await;
        // Only a failed test waits this long.
        let drawn = tokio::time::timeout(Duration::from_secs(5), was_drawn).await;
        assert!(drawn.is_ok(), "the head waited for the post ahead");
        let _ = release.send(());
        assert_eq!(was_posted.await.ok(), Some(Some("head")));
        drop(jobs);
        let _ = worker.await;
    }
}
