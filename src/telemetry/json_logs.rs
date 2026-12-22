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
    // A span that the trace export leaves out, such as one of a library, has no context. A span that
    // the sampler drops has a valid context, but its trace is not exported.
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
            .find(SpanContext::is_sampled)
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
    use std::error::Error;
    use std::fmt;
    use std::io::{Read, pipe};
    use std::sync::Arc;

    use azalea::auth::RefreshMicrosoftAuthTokenError;
    use opentelemetry::Context;
    use opentelemetry::trace::TracerProvider;
    use opentelemetry_sdk::trace::{Sampler, SpanData};
    use serde_json::Value;
    use tracing::{info, info_span};
    use tracing_subscriber::EnvFilter;
    use twilight_gateway::error::ReceiveMessageErrorType;

    use crate::microsoft_login::parse_token_cache;
    use crate::telemetry::test_spans::{event_with_an_action, exporter, finished, in_an_action};
    use crate::telemetry::{HttpRequest, StatusText, subscriber, warn_failed};

    // The JSON lines on stdout and the exported spans of the work.
    fn logged(sampler: Option<Sampler>, work: impl FnOnce()) -> (Vec<Value>, Vec<SpanData>) {
        let (exporter, provider) = sampler.map(exporter).unzip();
        let (mut read, write) = pipe().expect("a pipe opens");
        let subscriber = subscriber(
            EnvFilter::new("info"),
            Arc::new(write),
            provider.as_ref().map(|provider| provider.tracer("test")),
            None,
        );
        tracing::subscriber::with_default(subscriber, work);
        let mut lines = String::new();
        read.read_to_string(&mut lines).expect("the lines are text");
        let lines = lines
            .lines()
            .map(|line| serde_json::from_str(line).expect("a line is JSON"))
            .collect();
        let spans = exporter.map(|exporter| finished(&exporter));
        (lines, spans.unwrap_or_default())
    }

    // A line in the span of an event, of its action, and of the action's request.
    fn log_an_event() {
        let (event, action) = event_with_an_action();
        event.in_scope(|| {
            info!("in the event");
            action.in_scope(|| {
                info!("in the action");
                HttpRequest::start("api.hypixel.net", "GET", "/v2/key".into())
                    .span()
                    .in_scope(|| info!("in the request"));
            });
        });
    }

    #[test]
    fn a_line_in_a_trace_has_the_ids_of_its_innermost_span() {
        let (lines, spans) = logged(Some(Sampler::AlwaysOn), log_an_event);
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
        assert_eq!(lines[2]["span"]["name"], "request");
        assert_eq!(lines[2]["spans"].as_array().map(Vec::len), Some(3));
        assert_eq!(lines[2]["level"], "INFO");
    }

    #[test]
    fn a_line_outside_a_trace_has_no_ids() {
        let (outside, _) = logged(Some(Sampler::AlwaysOn), || info!("outside a span"));
        let (no_export, _) = logged(None, log_an_event);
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
        let (lines, _) = logged(Some(Sampler::AlwaysOn), || {
            info_span!("one_too_many").in_scope(|| {})
        });
        assert_eq!(lines[0]["fields"]["name"], "Context.AttachFailed");
        assert_eq!(lines[0]["span"]["name"], "one_too_many");
        assert_eq!(lines[0].get("trace_id"), None);
        drop(attached);
    }

    #[test]
    fn a_line_in_a_dropped_trace_has_no_ids() {
        let (lines, spans) = logged(Some(Sampler::AlwaysOff), log_an_event);
        assert_eq!((lines.len(), spans.len()), (3, 0));
        for line in &lines {
            assert_eq!(line.get("trace_id"), None, "{line}");
            assert_eq!(line.get("span_id"), None, "{line}");
        }
    }

    #[test]
    fn a_library_span_gives_no_ids_and_the_filters_hold() {
        let (lines, spans) = logged(Some(Sampler::AlwaysOn), || {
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

    // The error and the IDs of each line that a failure of the action logs.
    fn failure_lines(fail: impl FnOnce()) -> Vec<(String, bool)> {
        let (lines, spans) = logged(Some(Sampler::AlwaysOn), || in_an_action(fail));
        let context = &spans[0].span_context;
        let ids = (
            context.trace_id().to_string(),
            context.span_id().to_string(),
        );
        lines
            .iter()
            .map(|line| {
                assert_eq!(line["fields"]["message"], "cannot do it", "{line}");
                assert_eq!(line["level"], "WARN", "{line}");
                let own = (line["trace_id"].as_str(), line["span_id"].as_str());
                (
                    line["fields"]["error"].as_str().expect("an error").into(),
                    own == (Some(&*ids.0), Some(&*ids.1)),
                )
            })
            .collect()
    }

    #[test]
    fn the_full_text_of_an_error_is_on_stdout_with_the_ids_of_its_trace() {
        let err: Box<dyn Error + Send + Sync> = "meet me at the hub".into();
        assert_eq!(
            failure_lines(|| warn_failed!(err, "cannot do it")),
            [
                (
                    "another error, whose full text only the logs on stdout hold".into(),
                    true
                ),
                ("meet me at the hub".into(), true),
            ]
        );
    }

    #[test]
    fn an_error_whose_full_text_says_no_more_logs_one_line() {
        assert_eq!(
            failure_lines(|| warn_failed!("the queue is full", "cannot do it")),
            [("the queue is full".into(), true)]
        );
    }

    // The Display of twilight's gateway error, which only twilight can make.
    struct Unreadable(ReceiveMessageErrorType);

    impl fmt::Display for Unreadable {
        fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
            write!(f, "gateway event could not be deserialized: {:?}", self.0)
        }
    }

    impl StatusText for Unreadable {
        fn status_text(&self) -> String {
            self.0.status_text()
        }

        fn quotes_a_secret(&self) -> bool {
            self.0.quotes_a_secret()
        }
    }

    // The event can hold the token of an interaction, or a message of a private channel.
    #[test]
    fn an_unreadable_gateway_event_is_not_on_stdout() {
        let event = r#"{"t":"INTERACTION_CREATE","d":{"token":"SECRET"}}"#.into();
        let err = Unreadable(ReceiveMessageErrorType::Deserializing { event });
        assert_eq!(
            failure_lines(|| warn_failed!(err, "cannot do it")),
            [("a gateway event is not the expected JSON".into(), true)]
        );
    }

    #[test]
    fn an_unreadable_answer_to_a_token_refresh_is_not_on_stdout() {
        let unreadable = serde_json::from_str::<u8>(r#""EwB4SECRET""#).expect_err("a string");
        let err = RefreshMicrosoftAuthTokenError::Json(unreadable);
        assert_eq!(
            failure_lines(|| warn_failed!(err, "cannot do it")),
            [("the answer is not the expected JSON".into(), true)]
        );
    }

    // An admin needs only to know that the stored token is unreadable, so stdout is no exception.
    #[test]
    fn an_unreadable_microsoft_token_is_on_no_output() {
        let stored = r#"{"expires_at":1,"data":"EwB4SECRET"}"#;
        let (lines, spans) = logged(Some(Sampler::AlwaysOn), || {
            in_an_action(|| assert!(parse_token_cache(stored).is_none()));
        });
        assert_eq!(lines.len(), 1, "{lines:?}");
        let message = &lines[0]["fields"]["message"];
        assert_eq!(message, "ignoring an unreadable Microsoft token");
        for output in [format!("{lines:?}"), format!("{spans:?}")] {
            assert!(!output.contains("EwB4SECRET"), "{output}");
        }
    }
}
