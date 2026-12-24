use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use tokio::sync::mpsc::error::TrySendError;
use tracing::Instrument;

use super::Effects;
use crate::bridge::{Interaction, Response};
use crate::instruments::Queue;
use crate::telemetry::{self, Traced, start_action_span};

impl Effects {
    // An interaction's first answer goes out at once on its own task, because Discord drops it
    // after 3 seconds, and a slow one must not hold up the core loop. Each later edit with the
    // interaction's token waits in the queue of edits behind the first answer.
    pub(super) fn answer(&self, answer: impl Future<Output = ()> + Send + 'static) {
        start_action_span().in_scope(|| self.answer_then(answer, async {}));
    }

    fn answer_then(
        &self,
        first: impl Future<Output = ()> + Send + 'static,
        then: impl Future<Output = ()> + Send + 'static,
    ) {
        let answered = tokio::spawn(first.in_current_span());
        self.edit(async move {
            let _ = answered.await;
            then.await;
        });
    }

    pub(super) fn update(
        &self,
        interaction: Interaction,
        edit: impl Future<Output = ()> + Send + 'static,
    ) {
        let poster = self.poster.clone();
        // Discord shows no loading state for a deferred update, so the message keeps its old
        // content until the edit. The edit is the action's work, so it takes the span.
        self.answer_then(
            async move { poster.respond(interaction, Response::Unchanged).await },
            edit,
        );
    }

    // Discord applies overlapping requests in any order. So an answer that replaces a message
    // carries the new content only while no edit waits or runs, and later edits wait behind it in
    // the queue of edits. Otherwise it is a deferred update and its content waits in the queue of
    // edits, so the edits of one message keep their order. Only the core loop adds edits, so none
    // comes in between the check and the answer.
    pub(super) fn edits_pending(&self) -> bool {
        self.pending_edits.load(Ordering::Acquire) > 0
    }

    pub(super) fn edit(&self, job: impl Future<Output = ()> + Send + 'static) {
        self.pending_edits.fetch_add(1, Ordering::Relaxed);
        // A lost or dropped job drops its guard too.
        let pending = PendingEdit(self.pending_edits.clone());
        let job = async move {
            job.await;
            drop(pending);
        };
        let job = Traced::current(job).run(Queue::Edits);
        if let Err(TrySendError::Full(_)) = self.edits.try_send(Box::pin(job)) {
            telemetry::warn_failed!("the queue of interaction edits is full", "an edit is lost");
            self.instruments.dropped(Queue::Edits);
        }
    }
}

struct PendingEdit(Arc<AtomicUsize>);

impl Drop for PendingEdit {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::Release);
    }
}
