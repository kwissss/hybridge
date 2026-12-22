use tracing::span::Id;
use tracing::{Dispatch, Subscriber, dispatcher};
use tracing_subscriber::Layer;
use tracing_subscriber::layer::Context;
use tracing_subscriber::registry::LookupSpan;

// Ends the root span of a trace no earlier than the spans under it. The work of an event outlives
// the core loop in tasks and queues, and tracing-opentelemetry takes the last exit of a span as
// its end. So each exit of a span under a root also enters and leaves the root. The registry keeps
// the root open until the last span under it closes.
pub(super) struct RootEnd;

impl<S: Subscriber + for<'a> LookupSpan<'a>> Layer<S> for RootEnd {
    fn on_exit(&self, id: &Id, ctx: Context<'_, S>) {
        let root = ctx.span_scope(id).and_then(|scope| scope.last());
        if let Some(root) = root.map(|root| root.id()).filter(|root| root != id) {
            // The registry's exit asks for the dispatcher again, and inside get_default it gets none.
            let dispatch = dispatcher::get_default(Dispatch::clone);
            dispatch.enter(&root);
            dispatch.exit(&root);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::num::NonZeroU64;
    use std::time::{Instant, SystemTime};

    use opentelemetry::trace::{SpanContext, SpanId, TracerProvider};
    use opentelemetry_sdk::trace::{InMemorySpanExporter, SdkTracerProvider};
    use tokio::sync::{mpsc, oneshot};
    use tracing::subscriber::DefaultGuard;
    use tracing::{Instrument, info};
    use tracing_subscriber::layer::SubscriberExt;

    use crate::bridge::{Action, TraceNote};
    use crate::effects::{PostJob, spawn_queue};
    use crate::spans::Traces;
    use crate::telemetry::{Traced, traces};

    fn exporting() -> (InMemorySpanExporter, DefaultGuard) {
        let exporter = InMemorySpanExporter::default();
        let provider = SdkTracerProvider::builder()
            .with_simple_exporter(exporter.clone())
            .build();
        let subscriber = tracing_subscriber::registry().with(traces(provider.tracer("test")));
        (exporter, tracing::subscriber::set_default(subscriber))
    }

    // Hands an action out the way the core loop does. Both spans are left when it returns.
    fn hand_out<T>(hand: impl FnOnce() -> T) -> T {
        let (mut traces, note, now) = (Traces::default(), TraceNote::default(), Instant::now());
        let event = traces
            .event("tick", Vec::new(), 1, SpanContext::NONE, &note, now)
            .expect("an event with an action has a span");
        event.in_scope(|| {
            let action = Action::PrepareWebhook(NonZeroU64::MIN);
            let action = traces
                .action(&action, &note, now)
                .expect("the action has a span");
            action.in_scope(hand)
        })
    }

    // The end times of the event's span and of its action's span.
    fn ends(exporter: &InMemorySpanExporter) -> (SystemTime, SystemTime) {
        let spans = exporter
            .get_finished_spans()
            .expect("the exporter keeps the spans");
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
        let task = hand_out(|| tokio::spawn(work.in_current_span()));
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
        let queued = hand_out(|| {
            let job = async { info!("done") }.in_current_span();
            jobs.try_send(Box::pin(job))
        });
        assert!(queued.is_ok());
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
        let queued = hand_out(|| jobs.try_send(Traced::current("a line")));
        assert!(queued.is_ok());
        let Traced { job, span } = queue.recv().await.expect("the job is in the queue");
        span.in_scope(|| info!(job, "done"));
        drop(span);
        let (event, action) = ends(&exporter);
        assert!(event >= action, "{event:?} is before {action:?}");
    }
}
