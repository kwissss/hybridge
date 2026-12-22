use std::fmt;
use std::sync::{Arc, OnceLock};

use opentelemetry::trace::{SpanContext, TraceContextExt};
use tracing::dispatcher::WeakDispatch;
use tracing::{Dispatch, Event, Subscriber};
use tracing_opentelemetry::get_otel_context;
use tracing_subscriber::Layer;
use tracing_subscriber::fmt::format::Writer;
use tracing_subscriber::fmt::{FmtContext, FormatEvent, FormatFields, MakeWriter};
use tracing_subscriber::registry::LookupSpan;

// The JSON lines with `trace_id` and `span_id` as top-level fields, where the OpenTelemetry
// specification puts them for a log format other than OTLP.
pub(super) fn layer<S, W>(writer: W) -> impl Layer<S>
where
    S: Subscriber + for<'a> LookupSpan<'a>,
    W: for<'a> MakeWriter<'a> + 'static,
{
    let dispatch = OwnDispatch::default();
    tracing_subscriber::fmt::layer()
        .json()
        .with_writer(writer)
        .map_event_format(|json| WithIds {
            json,
            dispatch: dispatch.clone(),
        })
        .and_then(dispatch)
}

// The dispatch that the layer is part of. While a line is logged, tracing can give the none
// dispatch as the default one, so the formatter cannot ask for it.
#[derive(Clone, Default)]
struct OwnDispatch(Arc<OnceLock<WeakDispatch>>);

impl<S: Subscriber> Layer<S> for OwnDispatch {
    fn on_register_dispatch(&self, dispatch: &Dispatch) {
        let _ = self.0.set(dispatch.downgrade());
    }
}

struct WithIds<F> {
    json: F,
    dispatch: OwnDispatch,
}

impl<F> WithIds<F> {
    // The SDK can log while tracing-opentelemetry holds the lock on the current span's data. The
    // lookup takes the same lock, so it would never return, and a line of the SDK gets no IDs.
    // A span that the trace export leaves out, such as one of a library, has no context.
    fn innermost<S, N>(&self, ctx: &FmtContext<'_, S, N>, event: &Event<'_>) -> Option<SpanContext>
    where
        S: Subscriber + for<'a> LookupSpan<'a>,
        N: for<'a> FormatFields<'a> + 'static,
    {
        if event.metadata().target().starts_with("opentelemetry") {
            return None;
        }
        let dispatch = self.dispatch.0.get()?.upgrade()?;
        ctx.event_scope()?
            .filter_map(|span| get_otel_context(&span.id(), &dispatch))
            .map(|context| context.span().span_context().clone())
            .find(SpanContext::is_valid)
    }
}

impl<S, N, F> FormatEvent<S, N> for WithIds<F>
where
    S: Subscriber + for<'a> LookupSpan<'a>,
    N: for<'a> FormatFields<'a> + 'static,
    F: FormatEvent<S, N>,
{
    fn format_event(
        &self,
        ctx: &FmtContext<'_, S, N>,
        mut writer: Writer<'_>,
        event: &Event<'_>,
    ) -> fmt::Result {
        let Some(context) = self.innermost(ctx, event) else {
            return self.json.format_event(ctx, writer, event);
        };
        // The JSON formatter has no setting for more fields, so they go before the closing brace.
        let mut line = String::new();
        self.json.format_event(ctx, Writer::new(&mut line), event)?;
        let fields = line.strip_suffix("}\n").ok_or(fmt::Error)?;
        writeln!(
            writer,
            r#"{fields},"trace_id":"{}","span_id":"{}"}}"#,
            context.trace_id(),
            context.span_id()
        )
    }
}

#[cfg(test)]
mod tests {
    use std::io::{Read, pipe};
    use std::sync::Arc;
    use std::time::Instant;

    use opentelemetry::Context;
    use opentelemetry::trace::{SpanContext, TracerProvider};
    use opentelemetry_sdk::trace::{InMemorySpanExporter, SdkTracerProvider, SpanData};
    use serde_json::Value;
    use tracing::{info, info_span};
    use tracing_subscriber::EnvFilter;

    use super::super::{HttpRequest, subscriber};
    use crate::bridge::{Action, Fetch, TraceNote};
    use crate::spans::Traces;

    // The JSON lines on stdout and the exported spans of the work.
    fn logged(export: bool, work: impl FnOnce()) -> (Vec<Value>, Vec<SpanData>) {
        let exporter = InMemorySpanExporter::default();
        let provider = SdkTracerProvider::builder()
            .with_simple_exporter(exporter.clone())
            .build();
        let (mut read, write) = pipe().expect("a pipe opens");
        let subscriber = subscriber(
            EnvFilter::new("info"),
            Arc::new(write),
            export.then(|| provider.tracer("test")),
            None,
        );
        tracing::subscriber::with_default(subscriber, work);
        let mut lines = String::new();
        read.read_to_string(&mut lines).expect("the lines are text");
        let lines = lines
            .lines()
            .map(|line| serde_json::from_str(line).expect("a line is JSON"))
            .collect();
        let spans = exporter
            .get_finished_spans()
            .expect("the exporter keeps the spans");
        (lines, spans)
    }

    // A line in the span of an event, of its action, and of the action's request.
    fn log_an_event() {
        let (now, note) = (Instant::now(), TraceNote::default());
        let mut traces = Traces::default();
        let event = traces.event("chat_line", Vec::new(), 1, SpanContext::NONE, &note, now);
        event
            .expect("an event with an action has a span")
            .in_scope(|| {
                info!("in the event");
                let action = traces.action(&Action::Fetch(Fetch::KeyCheck), &note, now);
                action.expect("a fetch has a span").in_scope(|| {
                    info!("in the action");
                    HttpRequest::start("api.hypixel.net", "GET", "/v2/key".into())
                        .span()
                        .in_scope(|| info!("in the request"));
                });
            });
    }

    #[test]
    fn a_line_in_a_trace_has_the_ids_of_its_innermost_span() {
        let (lines, spans) = logged(true, log_an_event);
        // A span ends before the span around it.
        let [request, action, event] = &spans[..] else {
            panic!("{spans:?}");
        };
        let trace = event.span_context.trace_id().to_string();
        let ids: Vec<_> = lines
            .iter()
            .map(|line| {
                let message = line["fields"]["message"].as_str();
                (message, line["trace_id"].as_str(), line["span_id"].as_str())
            })
            .collect();
        let [in_event, in_action, in_request] =
            [event, action, request].map(|span| span.span_context.span_id().to_string());
        assert_eq!(
            ids,
            [
                (Some("in the event"), Some(&*trace), Some(&*in_event)),
                (Some("in the action"), Some(&*trace), Some(&*in_action)),
                (Some("in the request"), Some(&*trace), Some(&*in_request)),
            ]
        );
        // The other fields stay.
        assert_eq!(lines[2]["span"]["name"], "request");
        assert_eq!(lines[2]["spans"].as_array().map(Vec::len), Some(3));
        assert_eq!(lines[2]["level"], "INFO");
    }

    #[test]
    fn a_line_outside_a_trace_has_no_ids() {
        let (outside, _) = logged(true, || info!("outside a span"));
        let (no_export, _) = logged(false, log_an_event);
        assert_eq!((outside.len(), no_export.len()), (1, 3));
        for line in outside.iter().chain(&no_export) {
            assert_eq!(line.get("trace_id"), None, "{line}");
            assert_eq!(line.get("span_id"), None, "{line}");
        }
    }

    #[test]
    fn a_line_of_the_sdk_about_the_entered_span_does_not_deadlock() {
        // The stack of attached contexts holds 65,535.
        let attached: Vec<_> = (0..65_535).map(|_| Context::new().attach()).collect();
        let (lines, _) = logged(true, || info_span!("one_too_many").in_scope(|| {}));
        assert_eq!(lines[0]["fields"]["name"], "Context.AttachFailed");
        assert_eq!(lines[0]["span"]["name"], "one_too_many");
        assert_eq!(lines[0].get("trace_id"), None);
        drop(attached);
    }

    #[test]
    fn an_exported_event_span_does_not_repeat_its_trace_id() {
        let (_, spans) = logged(true, log_an_event);
        let event = spans.last().expect("the event span ends last");
        let keys: Vec<_> = event
            .attributes
            .iter()
            .map(|own| own.key.as_str())
            .collect();
        assert_eq!(keys, ["hybridge.actions"]);
    }

    #[test]
    fn a_library_span_gives_no_ids_and_the_filters_hold() {
        let (lines, spans) = logged(true, || {
            info_span!("own").in_scope(|| {
                info_span!(target: "azalea_client", "library").in_scope(|| info!("in a library"));
                info_span!(target: "twilight_http::client", "request", path = "webhooks/1/TOKEN")
                    .in_scope(|| {
                        info!("in twilight");
                        info!(target: "twilight_http_ratelimiting::actor", "webhooks/1/TOKEN");
                    });
            });
        });
        let own = spans[0].span_context.span_id().to_string();
        let ids: Vec<_> = lines
            .iter()
            .map(|line| (line["fields"]["message"].as_str(), line["span_id"].as_str()))
            .collect();
        assert_eq!(
            ids,
            [
                (Some("in a library"), Some(&*own)),
                (Some("in twilight"), Some(&*own)),
            ]
        );
        assert!(!format!("{lines:?}").contains("TOKEN"), "{lines:?}");
    }
}
