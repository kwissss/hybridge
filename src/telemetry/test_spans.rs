use std::io::PipeWriter;
use std::num::NonZeroU64;
use std::sync::Arc;
use std::time::Instant;

use opentelemetry::trace::{SpanContext, Status, TracerProvider};
use opentelemetry_sdk::trace::{InMemorySpanExporter, Sampler, SdkTracerProvider, SpanData};
use tracing::subscriber::DefaultGuard;
use tracing::{Instrument, Span};
use tracing_subscriber::EnvFilter;
use tracing_subscriber::layer::SubscriberExt;

use super::{subscriber, traces, with_action_span};
use crate::bridge::{Action, TraceNote};
use crate::spans::{ActionSpan, Traces};

// The exporter forgets its spans once the provider and its tracers are gone.
pub(crate) fn exporter(sampler: Sampler) -> (InMemorySpanExporter, SdkTracerProvider) {
    let exporter = InMemorySpanExporter::default();
    let provider = SdkTracerProvider::builder()
        .with_simple_exporter(exporter.clone())
        .with_sampler(sampler)
        .build();
    (exporter, provider)
}

pub(crate) fn exporting() -> (InMemorySpanExporter, DefaultGuard) {
    let (exporter, provider) = exporter(Sampler::AlwaysOn);
    let subscriber = tracing_subscriber::registry().with(traces(provider.tracer("test")));
    (exporter, tracing::subscriber::set_default(subscriber))
}

// The JSON lines go to this writer as they go to stdout, with the export of the traces on.
pub(crate) fn logging_to(stdout: PipeWriter) -> DefaultGuard {
    let (_, provider) = exporter(Sampler::AlwaysOn);
    let tracer = Some(provider.tracer("test"));
    let subscriber = subscriber(EnvFilter::new("info"), Arc::new(stdout), tracer, None);
    tracing::subscriber::set_default(subscriber)
}

fn event_and_its_action() -> (Span, ActionSpan) {
    let (mut traces, note, now) = (Traces::default(), TraceNote::default(), Instant::now());
    let actions = [Action::PrepareWebhook(NonZeroU64::MIN)];
    let event = traces
        .event("tick", Vec::new(), &actions, SpanContext::NONE, &note, now)
        .expect("an event with an action has a span");
    let action = event
        .in_scope(|| traces.action(&actions[0], &note, now))
        .expect("the action has a span");
    (event, action)
}

// The spans of an event and of its action, as the core loop makes them.
pub(crate) fn event_with_an_action() -> (Span, Span) {
    let (event, action) = event_and_its_action();
    (event, action.start())
}

// Runs the work the way the core loop does. Both spans are left when it returns.
pub(crate) fn in_an_action<T>(work: impl FnOnce() -> T) -> T {
    let (event, action) = event_with_an_action();
    event.in_scope(|| action.in_scope(work))
}

// Runs work that queues the job of an action, whose span starts with the job.
pub(crate) async fn in_a_queued_action(work: impl Future<Output = ()>) {
    let (event, action) = event_and_its_action();
    with_action_span(action, work).instrument(event).await;
}

// In the order in which the spans closed.
pub(crate) fn finished(exporter: &InMemorySpanExporter) -> Vec<SpanData> {
    exporter
        .get_finished_spans()
        .expect("the exporter keeps the spans")
}

pub(crate) fn statuses(exporter: &InMemorySpanExporter) -> Vec<(String, Status)> {
    finished(exporter)
        .into_iter()
        .map(|span| (span.name.into_owned(), span.status))
        .collect()
}
