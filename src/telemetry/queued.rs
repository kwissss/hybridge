use std::cell::Cell;
use std::sync::LazyLock;
use std::time::{Duration, Instant};

use opentelemetry::KeyValue;
use opentelemetry::metrics::Histogram;
use opentelemetry::trace::{SpanContext, TraceContextExt};
use tokio::sync::mpsc;
use tracing::{Instrument, Span};
use tracing_opentelemetry::OpenTelemetrySpanExt;

use super::meter;
use crate::instruments::Queue;
use crate::spans::ActionSpan;

// A role job can wait behind a whole sync, and a line to the game through a disconnect, so the
// boundaries go on where those of the other durations end.
const WAITS: [f64; 14] = [
    0.005, 0.025, 0.1, 0.25, 0.5, 1.0, 2.5, 5.0, 10.0, 30.0, 60.0, 120.0, 300.0, 600.0,
];

static QUEUE_WAIT: LazyLock<Histogram<f64>> = LazyLock::new(|| {
    meter()
        .f64_histogram("hybridge.queue.wait")
        .with_description("Time that a job waited in its queue before its work started")
        .with_unit("s")
        .with_boundaries(WAITS.to_vec())
        .build()
});

pub fn queue_waited(queue: Queue, wait: Duration) {
    QUEUE_WAIT.record(wait.as_secs_f64(), &[KeyValue::new("queue", queue.name())]);
}

tokio::task_local! {
    static WAITING: Cell<Option<ActionSpan>>;
}

// Runs the work of an action with its span, which has not started. The code that puts a job in a
// queue gives the span to the job, and the code that runs work at once starts it. What comes
// before that goes under the span of the event.
pub async fn with_action_span(span: ActionSpan, work: impl Future<Output = ()>) {
    let work = async {
        work.await;
        // Otherwise the trace misses the span, and nothing else says so.
        debug_assert!(
            take_action_span().is_none(),
            "the work of an action neither started its span nor gave it to a job"
        );
    };
    WAITING.scope(Cell::new(Some(span)), work).await;
}

fn take_action_span() -> Option<ActionSpan> {
    WAITING.try_with(Cell::take).ok().flatten()
}

// For work that waits in no queue. An action without a span gives Span::none, which leaves the
// span of the event as the current one.
pub fn start_action_span() -> Span {
    take_action_span().map_or_else(Span::none, ActionSpan::start)
}

// A job on a work queue with the span of the action that queued it. The span starts when the
// worker takes the job, so it lasts as long as the work, and until then it keeps the root
// span above it open, which is the event's or that of a full sync.
pub struct Traced<T> {
    job: T,
    span: Option<ActionSpan>,
    entered: Instant,
}

impl<T> Traced<T> {
    // A job gets no span when the action's span has started already, such as the wait of the queue
    // of edits for the first answer to an interaction, which has the span itself.
    pub fn current(job: T) -> Self {
        Self {
            job,
            span: take_action_span(),
            entered: Instant::now(),
        }
    }

    // The root span that the job's own span would go under, for a job that its queue loses.
    pub fn root(&self) -> Span {
        (self.span.as_ref()).map_or_else(Span::none, |span| span.root().clone())
    }

    // For the worker, at the moment that it takes the job from the queue.
    pub fn start(self, queue: Queue) -> (T, Span) {
        queue_waited(queue, self.entered.elapsed());
        let span = self.span.map_or_else(Span::none, ActionSpan::start);
        (self.job, span)
    }
}

impl<T: Future<Output = ()>> Traced<T> {
    // For a queue whose worker only runs its jobs, so the first poll is the job's turn.
    pub async fn run(self, queue: Queue) {
        let (job, span) = self.start(queue);
        job.instrument(span).await;
    }
}

// The priority queue carries the span context of each event's sender, such as the post whose
// message ID comes back, so the event's span links to its cause while the core stays pure.
pub struct Linked<T>(mpsc::UnboundedSender<(T, SpanContext)>);

impl<T> Clone for Linked<T> {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}

impl<T> Linked<T> {
    // False once the receiver is gone.
    pub fn send(&self, item: T) -> bool {
        let cause = Span::current().context().span().span_context().clone();
        self.0.send((item, cause)).is_ok()
    }
}

pub fn linked<T>() -> (Linked<T>, mpsc::UnboundedReceiver<(T, SpanContext)>) {
    let (sender, receiver) = mpsc::unbounded_channel();
    (Linked(sender), receiver)
}
