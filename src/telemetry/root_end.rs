use opentelemetry::trace::{Status, TraceContextExt};
use tracing::span::Id;
use tracing::{Dispatch, Span, Subscriber, dispatcher};
use tracing_opentelemetry::get_otel_context;
use tracing_subscriber::layer::Context;
use tracing_subscriber::registry::{LookupSpan, SpanRef};
use tracing_subscriber::{Layer, Registry};

// Ends the root span of a trace no earlier than the spans under it. The work of an event outlives
// the core loop in tasks and queues, and tracing-opentelemetry takes the last exit of a span as
// its end. So the close of each span under a root enters and leaves the root. An exit is not enough,
// because a span that nothing entered, such as that of a held line that a new login drops, ends at
// its close. The registry keeps the root open until the last span under it closes.
pub(super) struct RootEnd;

impl<S: Subscriber + for<'a> LookupSpan<'a>> Layer<S> for RootEnd {
    fn on_close(&self, id: Id, ctx: Context<'_, S>) {
        let root = ctx.span_scope(&id).and_then(|scope| scope.last());
        if let Some(root) = root.map(|root| root.id()).filter(|root| *root != id) {
            // The registry's exit asks for the dispatcher again, and inside get_default it gets none.
            let dispatch = dispatcher::get_default(Dispatch::clone);
            dispatch.enter(&root);
            dispatch.exit(&root);
        }
    }
}

// Sets the status on the root of the current span's trace, for a view that reads only root spans. The
// root is looked up by its ID and not entered, because the registry passes over a span that is
// entered twice, and in the core loop the event's span is still entered. A span of a library has no
// OpenTelemetry context, because the trace export drops it.
pub(super) fn mark_root(status: Status) {
    Span::current().with_subscriber(|(id, dispatch)| {
        let span = dispatch.downcast_ref::<Registry>()?.span(id)?;
        let exported = |span: SpanRef<Registry>| get_otel_context(&span.id(), dispatch);
        let root = span.scope().filter_map(exported).last()?;
        root.span().set_status(status);
        Some(())
    });
}

#[cfg(test)]
mod tests {
    use std::time::SystemTime;

    use opentelemetry::trace::{SpanId, Status};
    use opentelemetry_sdk::trace::InMemorySpanExporter;
    use tokio::sync::{mpsc, oneshot};
    use tracing::{Instrument, info, info_span};

    use crate::effects::{PostJob, spawn_queue};
    use crate::instruments::Queue;
    use crate::telemetry::test_spans::{
        exporting, finished, in_a_queued_action, in_an_action, statuses,
    };
    use crate::telemetry::{HttpRequest, Outcome, Traced, warn_failed};

    fn ends(exporter: &InMemorySpanExporter) -> (SystemTime, SystemTime) {
        let spans = finished(exporter);
        assert_eq!(spans.len(), 2, "{spans:?}");
        let end = |root: bool| {
            spans
                .iter()
                .find(|span| (span.parent_span_id == SpanId::INVALID) == root)
                .expect("the event is the only root")
                .end_time
        };
        (end(true), end(false))
    }

    #[tokio::test]
    async fn an_event_ends_no_earlier_than_its_action_in_a_task() {
        let (exporter, _guard) = exporting();
        let (release, held) = oneshot::channel::<()>();
        let work = async move {
            let _ = held.await;
            info!("done");
        };
        let task = in_an_action(|| tokio::spawn(work.in_current_span()));
        let _ = release.send(());
        task.await.expect("the task ends");
        let (event, action) = ends(&exporter);
        assert!(event >= action, "{event:?} is before {action:?}");
    }

    #[tokio::test]
    async fn an_event_ends_no_earlier_than_its_job_in_the_post_queue() {
        let (exporter, _guard) = exporting();
        let (jobs, worker) = spawn_queue();
        let (release, held) = oneshot::channel::<()>();
        let ahead: PostJob = Box::pin(async {
            let _ = held.await;
        });
        assert!(jobs.try_send(ahead).is_ok());
        in_a_queued_action(async {
            let job = Traced::current(async { info!("done") }).run(Queue::Posts);
            assert!(jobs.try_send(Box::pin(job)).is_ok());
        })
        .await;
        let _ = release.send(());
        drop(jobs);
        worker.await.expect("the queue ends");
        let (event, action) = ends(&exporter);
        assert!(event >= action, "{event:?} is before {action:?}");
    }

    #[tokio::test]
    async fn an_event_ends_no_earlier_than_its_traced_job() {
        let (exporter, _guard) = exporting();
        let (jobs, mut queue) = mpsc::channel(1);
        in_a_queued_action(async {
            assert!(jobs.try_send(Traced::current("a line")).is_ok());
        })
        .await;
        let queued = queue.recv().await.expect("the job is in the queue");
        let (job, span) = queued.start(Queue::ToMinecraft);
        span.in_scope(|| info!(job, "done"));
        drop(span);
        let (event, action) = ends(&exporter);
        assert!(event >= action, "{event:?} is before {action:?}");
    }

    // The send loop holds a line that comes too early, and a new login drops it.
    #[tokio::test]
    async fn an_event_ends_no_earlier_than_its_job_that_is_lost_before_any_work() {
        let (exporter, _guard) = exporting();
        let (jobs, mut queue) = mpsc::channel(1);
        in_a_queued_action(async {
            assert!(jobs.try_send(Traced::current("a line")).is_ok());
        })
        .await;
        let queued = queue.recv().await.expect("the job is in the queue");
        drop(queued.start(Queue::ToMinecraft));
        let (event, action) = ends(&exporter);
        assert!(event >= action, "{event:?} is before {action:?}");
    }

    fn request(status: u16) {
        HttpRequest::start("discord.com", "POST", "/channels".into())
            .finish(Outcome::Status(status));
    }

    #[tokio::test]
    async fn a_final_failure_in_a_task_marks_its_action_and_the_event() {
        let (exporter, _guard) = exporting();
        let work = async {
            tokio::task::yield_now().await;
            warn_failed!("response error: status code 500", "cannot post to Discord");
        };
        let task = in_an_action(|| tokio::spawn(work.in_current_span()));
        task.await.expect("the task ends");
        let failed = Status::error("response error: status code 500");
        assert_eq!(
            statuses(&exporter),
            [
                ("prepare_webhook".into(), failed.clone()),
                ("tick".into(), failed)
            ]
        );
    }

    // The core loop still has both spans entered when a queue refuses a job.
    #[test]
    fn a_final_failure_in_the_core_loop_marks_the_event_and_a_later_success_keeps_the_mark() {
        let (exporter, _guard) = exporting();
        in_an_action(|| {
            warn_failed!("the queue of Discord posts is full", "a post is lost");
            request(200);
        });
        let failed = Status::error("the queue of Discord posts is full");
        assert_eq!(
            statuses(&exporter),
            [
                ("POST /channels".into(), Status::Unset),
                ("prepare_webhook".into(), failed.clone()),
                ("tick".into(), failed)
            ]
        );
    }

    #[test]
    fn a_final_failure_marks_a_root_that_is_no_event() {
        let (exporter, _guard) = exporting();
        info_span!("stop").in_scope(|| {
            info_span!("work").in_scope(|| warn_failed!("timed out", "cannot stop"));
        });
        let failed = Status::error("timed out");
        assert_eq!(
            statuses(&exporter),
            [("work".into(), failed.clone()), ("stop".into(), failed)]
        );
    }

    #[test]
    fn a_request_that_succeeds_on_a_retry_leaves_the_event_unset() {
        let (exporter, _guard) = exporting();
        in_an_action(|| {
            request(500);
            request(200);
        });
        assert_eq!(
            statuses(&exporter),
            [
                ("POST /channels".into(), Status::error("")),
                ("POST /channels".into(), Status::Unset),
                ("prepare_webhook".into(), Status::Unset),
                ("tick".into(), Status::Unset)
            ]
        );
    }

    #[test]
    fn an_expected_refusal_leaves_the_event_unset() {
        let (exporter, _guard) = exporting();
        in_an_action(|| {
            request(403);
            info!("Discord refuses to rename a member");
        });
        assert_eq!(
            statuses(&exporter),
            [
                ("POST /channels".into(), Status::error("")),
                ("prepare_webhook".into(), Status::Unset),
                ("tick".into(), Status::Unset)
            ]
        );
    }
}
