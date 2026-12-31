use tokio::sync::mpsc::error::TrySendError;

use super::Effects;
use crate::bridge::{Event, GainQuestion, PlayerHistoryEntry};
use crate::instruments::Queue;
use crate::player_history::Job;
use crate::telemetry::{self, Traced};

impl Effects {
    // The history is an extra, so the core does not wait for it.
    pub(super) fn keep_player_history(&self, entry: PlayerHistoryEntry) {
        let queued = self
            .player_history
            .try_send(Traced::current(Job::Keep(entry)));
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

    // The core waits for the answer, so a lost question answers as a failed read.
    pub(super) fn read_player_history(&self, question: GainQuestion) {
        let failed = Event::PlayerHistoryRead {
            question: question.id,
            earlier: None,
        };
        let job = Traced::current(Job::Read(question));
        let Err(lost) = self.player_history.try_send(job) else {
            return;
        };
        let full = matches!(lost, TrySendError::Full(_));
        lost.into_inner().root().in_scope(|| {
            // It is closed without a file of the history, and that is no failure of this question.
            if full {
                telemetry::warn_failed!(
                    "the queue of the player history is full",
                    "an answer shows no gain"
                );
                self.instruments.dropped(Queue::PlayerHistory);
            }
            self.priority.send(failed);
        });
    }
}

#[cfg(test)]
mod tests {
    use std::time::UNIX_EPOCH;

    use opentelemetry::trace::Status;
    use tokio::sync::mpsc;

    use crate::bridge::tests::STEVE;
    use crate::bridge::tests::gains::question;
    use crate::bridge::{Action, Event, Fetch, PlayerHistoryEntry};
    use crate::effects::apply::tests::{effects, handle_one};
    use crate::telemetry::test_spans::{exporting, statuses};

    #[tokio::test]
    async fn a_full_queue_of_the_player_history_loses_the_record_and_a_closed_one_is_no_failure() {
        let (exporter, _guard) = exporting();
        let (mut effects, _queues) = effects();
        let record = || {
            Action::KeepPlayerHistory(PlayerHistoryEntry::Answer {
                fetch: Fetch::Player(STEVE),
                body: String::new(),
                at: UNIX_EPOCH,
            })
        };
        let (entries, mut waiting) = mpsc::channel(1);
        effects.player_history = entries;
        handle_one(&effects, record()).await;
        exporter.reset();
        handle_one(&effects, record()).await;
        let full = Status::error("the queue of the player history is full");
        assert_eq!(statuses(&exporter), [("tick".into(), full)]);
        assert!(waiting.try_recv().is_ok());
        // The worker ended, because it cannot use the file.
        drop(waiting);
        exporter.reset();
        handle_one(&effects, record()).await;
        assert_eq!(statuses(&exporter), [("tick".into(), Status::Unset)]);
    }

    #[tokio::test]
    async fn a_question_that_no_worker_gets_answers_as_failed_at_once() {
        let (exporter, _guard) = exporting();
        let (mut effects, mut queues) = effects();
        let (jobs, waiting) = mpsc::channel(1);
        effects.player_history = jobs;
        let failed = Event::PlayerHistoryRead {
            question: question().id,
            earlier: None,
        };
        handle_one(&effects, Action::ReadPlayerHistory(question())).await;
        assert!(queues.priority.try_recv().is_err(), "the first one waits");
        exporter.reset();
        handle_one(&effects, Action::ReadPlayerHistory(question())).await;
        let (answer, _) = queues.priority.try_recv().expect("the queue is full");
        assert_eq!(answer, failed);
        let full = Status::error("the queue of the player history is full");
        assert_eq!(statuses(&exporter), [("tick".into(), full)]);
        drop(waiting);
        exporter.reset();
        handle_one(&effects, Action::ReadPlayerHistory(question())).await;
        let (answer, _) = queues.priority.try_recv().expect("no file");
        assert_eq!(answer, failed);
        assert_eq!(statuses(&exporter), [("tick".into(), Status::Unset)]);
    }
}
