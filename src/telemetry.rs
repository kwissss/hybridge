use std::io;
use std::sync::LazyLock;
use std::time::{Duration, Instant};

use axum::Router;
use axum::http::header;
use axum::routing::get;
use opentelemetry::metrics::{Counter, Gauge, Histogram, Meter};
use opentelemetry::trace::{SpanContext, Status, TraceContextExt, TracerProvider};
use opentelemetry::{KeyValue, global};
use opentelemetry_appender_tracing::layer::OpenTelemetryTracingBridge;
use opentelemetry_otlp::{LogExporter, MetricExporter, SpanExporter};
use opentelemetry_sdk::Resource;
use opentelemetry_sdk::logs::SdkLoggerProvider;
use opentelemetry_sdk::metrics::{PeriodicReader, SdkMeterProvider};
use opentelemetry_sdk::resource::{EnvResourceDetector, TelemetryResourceDetector};
use opentelemetry_sdk::trace::{SdkTracer, SdkTracerProvider};
use prometheus::{Registry, TextEncoder};
use tokio::sync::mpsc;
use tracing::field::Empty;
use tracing::{Metadata, Span, Subscriber, info_span};
use tracing_opentelemetry::OpenTelemetrySpanExt;
use tracing_subscriber::filter::filter_fn;
use tracing_subscriber::fmt::MakeWriter;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::registry::LookupSpan;
use tracing_subscriber::util::SubscriberInitExt;
use tracing_subscriber::{EnvFilter, Layer};

use crate::config::Otlp;

mod json_logs;
mod root_end;

use root_end::{RootEnd, mark_root};

// The bucket boundaries that the OpenTelemetry conventions advise for HTTP durations.
pub(crate) const SECONDS: [f64; 14] = [
    0.005, 0.01, 0.025, 0.05, 0.075, 0.1, 0.25, 0.5, 0.75, 1.0, 2.5, 5.0, 7.5, 10.0,
];

// The target of a log line that holds the Microsoft login code, which logs in any account that
// uses it as the bridge account until it expires. The logs on stdout keep the line for the admin,
// and the trace and log exports drop it.
pub const LOGIN_CODE: &str = "hybridge::login_code";

// The flush at shutdown must fit in the time that Docker and Kubernetes give after SIGTERM.
const FLUSH: Duration = Duration::from_secs(3);

// The global meter gives no-op instruments before Telemetry::init, so these start on first use.
static HTTP_DURATION: LazyLock<Histogram<f64>> = LazyLock::new(|| {
    meter()
        .f64_histogram("http.client.request.duration")
        .with_description("Duration of requests to Discord, Hypixel, and Mojang")
        .with_unit("s")
        .with_boundaries(SECONDS.to_vec())
        .build()
});

static HYPIXEL_RATE_LIMIT: LazyLock<Gauge<u64>> = LazyLock::new(|| {
    meter()
        .u64_gauge("hybridge.hypixel.rate_limit.remaining")
        .with_description("Requests left for the Hypixel API key until the limit resets")
        .build()
});

static FAILED_WRITES: LazyLock<Counter<u64>> = LazyLock::new(|| {
    meter()
        .u64_counter("hybridge.database.failed_writes")
        .with_description("Writes to the database that failed, so their change is not kept")
        .build()
});

pub(crate) fn meter() -> Meter {
    global::meter("hybridge")
}

pub struct Telemetry {
    tracer: Option<SdkTracerProvider>,
    logger: Option<SdkLoggerProvider>,
    meter: SdkMeterProvider,
    registry: Registry,
}

// JSON logs on stdout only, for the time before the configuration says where else to export.
pub fn stdout() -> impl Subscriber + Send + Sync {
    subscriber(filter(), io::stdout, None, None)
}

fn subscriber<W: for<'a> MakeWriter<'a> + Send + Sync + 'static>(
    filter: EnvFilter,
    stdout: W,
    tracer: Option<SdkTracer>,
    logger: Option<&SdkLoggerProvider>,
) -> impl Subscriber + Send + Sync {
    tracing_subscriber::registry()
        .with(filter)
        .with(filter_fn(not_the_rate_limiter))
        .with(json_logs::layer(stdout).with_filter(filter_fn(not_twilight_span)))
        .with(tracer.map(traces))
        .with(logger.map(logs))
}

// At info the SDK only says that the log bridge has no logger name, which the bridge chooses.
fn filter() -> EnvFilter {
    EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new("info,opentelemetry_sdk=warn"))
}

// twilight's rate limiter logs the raw request path, which holds the webhook or interaction token,
// so this filter sits in front of every output and no RUST_LOG directive can turn it back on.
fn not_the_rate_limiter(metadata: &Metadata) -> bool {
    !metadata.target().starts_with("twilight_http_ratelimiting")
}

// The exporter's own logs and HTTP calls would export again with each batch, without end.
fn not_the_exporter(metadata: &Metadata) -> bool {
    !["opentelemetry", "reqwest", "hyper", "h2", "rustls"]
        .iter()
        .any(|target| metadata.target().starts_with(target))
}

// twilight's request span repeats the one from discord::http::send, without the status. Its
// path holds the webhook or interaction token, which must stay out of logs and traces.
fn not_twilight_span(metadata: &Metadata) -> bool {
    !(metadata.is_span() && metadata.target().starts_with("twilight_http"))
}

// A library's span can hold a secret, as twilight's request span holds the webhook or interaction
// token in its path. Each request to Discord, Hypixel, or Mojang has a client span of Hybridge's
// own, so the trace export keeps only Hybridge's spans, and a library's logs as their events.
fn own_span_or_event(metadata: &Metadata) -> bool {
    !metadata.is_span() || metadata.target().starts_with("hybridge")
}

// azalea's login crate logs the raw answers of Microsoft, Xbox Live, and Minecraft at trace,
// with the access and refresh tokens. Its events attach to the microsoft_login span, so the trace
// and log exports drop them whatever RUST_LOG says. They also drop the login code, which only
// the logs on stdout keep for the admin.
fn not_a_login_secret(metadata: &Metadata) -> bool {
    !metadata.target().starts_with("azalea_auth") && metadata.target() != LOGIN_CODE
}

// The default attributes say little: the code location and the target are those of the helper that
// makes the span, and the thread is any worker of tokio.
fn traces<S: Subscriber + for<'a> LookupSpan<'a>>(tracer: SdkTracer) -> impl Layer<S> {
    tracing_opentelemetry::layer()
        .with_tracer(tracer)
        .with_location(false)
        .with_threads(false)
        .with_target(false)
        .with_tracked_inactivity(false)
        .and_then(RootEnd)
        .with_filter(filter_fn(|metadata| {
            not_the_exporter(metadata)
                && own_span_or_event(metadata)
                && not_a_login_secret(metadata)
        }))
}

fn logs<S: Subscriber + for<'a> LookupSpan<'a>>(provider: &SdkLoggerProvider) -> impl Layer<S> {
    OpenTelemetryTracingBridge::new(provider).with_filter(filter_fn(|metadata| {
        not_the_exporter(metadata) && not_a_login_secret(metadata)
    }))
}

impl Telemetry {
    // Installs the global subscriber, so it runs once.
    pub fn init(otlp: &Otlp) -> Result<Self, Box<dyn std::error::Error + Send + Sync>> {
        let resource = Resource::builder_empty()
            .with_detectors(&[
                Box::new(TelemetryResourceDetector),
                Box::new(EnvResourceDetector::new()),
            ])
            .with_service_name(otlp.service_name.clone())
            .with_attribute(KeyValue::new("service.version", env!("CARGO_PKG_VERSION")))
            .build();
        let tracer = if otlp.traces() {
            let exporter = SpanExporter::builder().with_http().build()?;
            Some(
                SdkTracerProvider::builder()
                    .with_batch_exporter(exporter)
                    .with_resource(resource.clone())
                    .build(),
            )
        } else {
            None
        };
        let logger = if otlp.logs() {
            let exporter = LogExporter::builder().with_http().build()?;
            Some(
                SdkLoggerProvider::builder()
                    .with_batch_exporter(exporter)
                    .with_resource(resource.clone())
                    .build(),
            )
        } else {
            None
        };
        let registry = Registry::new();
        let prometheus = opentelemetry_prometheus::exporter()
            .with_registry(registry.clone())
            .build()?;
        let mut meter = SdkMeterProvider::builder()
            .with_reader(prometheus)
            .with_resource(resource);
        if otlp.metrics() {
            let exporter = MetricExporter::builder().with_http().build()?;
            meter = meter.with_reader(PeriodicReader::builder(exporter).build());
        }
        let meter = meter.build();
        global::set_meter_provider(meter.clone());
        let traces = tracer.as_ref().map(|provider| provider.tracer("hybridge"));
        subscriber(filter(), io::stdout, traces, logger.as_ref()).init();
        Ok(Self {
            tracer,
            logger,
            meter,
            registry,
        })
    }

    pub fn metrics_router(&self) -> Router {
        let registry = self.registry.clone();
        Router::new().route(
            "/metrics",
            get(move || async move {
                let body = TextEncoder::new()
                    .encode_to_string(&registry.gather())
                    .expect("the exporter makes a metric family only with a data point");
                ([(header::CONTENT_TYPE, prometheus::TEXT_FORMAT)], body)
            }),
        )
    }

    // The SDK logs a failed export itself. The meter goes last, because the log processor
    // can record metrics about itself while it shuts down.
    pub fn shutdown(self) {
        if let Some(tracer) = self.tracer {
            let _ = tracer.shutdown_with_timeout(FLUSH);
        }
        if let Some(logger) = self.logger {
            let _ = logger.shutdown_with_timeout(FLUSH);
        }
        let _ = self.meter.shutdown();
    }
}

// An HTTP request to Discord, Hypixel, or Mojang, with the span and the metric that the
// OpenTelemetry conventions give it.
pub struct HttpRequest {
    span: Span,
    started: Instant,
    attributes: Vec<KeyValue>,
}

impl HttpRequest {
    // The template is the path without IDs and names, so the metric has few series.
    pub fn start(host: &'static str, method: &'static str, template: String) -> Self {
        let span = info_span!(
            "request",
            otel.name = %format_args!("{method} {template}"),
            otel.kind = "client",
            otel.status_code = Empty,
            http.request.method = method,
            server.address = host,
            url.template = %template,
            http.request.body.size = Empty,
            hybridge.discord.components = Empty,
            http.response.status_code = Empty,
            error.type = Empty,
        );
        let attributes = vec![
            KeyValue::new("http.request.method", method),
            KeyValue::new("server.address", host),
            KeyValue::new("url.template", template),
        ];
        Self {
            span,
            started: Instant::now(),
            attributes,
        }
    }

    pub fn span(&self) -> Span {
        self.span.clone()
    }

    // On the span only, because a size would give the metric a series for each request.
    pub fn body_size(&self, bytes: usize) {
        self.span.record("http.request.body.size", bytes as i64);
    }

    // The components of a panel, which Discord limits to 40. An i64, because tracing-opentelemetry
    // exports an unsigned number as text.
    pub fn components(&self, count: usize) {
        self.span
            .record("hybridge.discord.components", count as i64);
    }

    // The request's duration, which the metric records.
    pub fn finish(mut self, outcome: Outcome) -> Duration {
        // The conventions give a failed status its code as the error type, on the span and the
        // metric alike.
        let failure = match outcome {
            Outcome::Status(status) => {
                self.span
                    .record("http.response.status_code", i64::from(status));
                self.attributes.push(KeyValue::new(
                    "http.response.status_code",
                    i64::from(status),
                ));
                (status >= 400).then(|| status.to_string())
            }
            Outcome::Timeout => Some("timeout".into()),
            Outcome::Invalid => Some("invalid_request".into()),
            Outcome::Failed => Some("_OTHER".into()),
        };
        if let Some(kind) = failure {
            self.span.record("error.type", kind.as_str());
            self.span.record("otel.status_code", "error");
            self.attributes.push(KeyValue::new("error.type", kind));
        }
        let duration = self.started.elapsed();
        HTTP_DURATION.record(duration.as_secs_f64(), &self.attributes);
        duration
    }
}

pub enum Outcome {
    Status(u16),
    Timeout,
    // The request was never sent, because twilight refused to build it.
    Invalid,
    // No response came, for example after a network error.
    Failed,
}

// tracing-opentelemetry sets a span's error status only for an ERROR event, and a final failure
// logs at warn. A retried or expected failure, such as a refused nickname, leaves the status.
// The root span of the trace, such as the event's, takes the same status.
pub fn failed(err: impl std::fmt::Display) {
    let status = Status::error(err.to_string());
    Span::current().set_status(status.clone());
    mark_root(status);
}

// A final failure: a warning, and the error status on the current span and the root. A macro, so
// the warning keeps the caller's module as its target.
macro_rules! warn_failed {
    ($err:expr, $($rest:tt)+) => {{
        let err = &$err;
        ::tracing::warn!(error = %err, $($rest)+);
        $crate::telemetry::failed(err);
    }};
}
pub(crate) use warn_failed;

// Rust's default hook prints a panic to stderr as plain text, which neither the JSON log nor the
// log export holds. The hook runs on the panicking thread, so the line keeps the current span.
pub fn log_panics() {
    let default = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |panic| {
        let location = panic.location().map(ToString::to_string);
        tracing::error!(
            panic = panic.payload_as_str().unwrap_or_default(),
            location,
            "a panic"
        );
        default(panic);
    }));
}

// A job on a work queue with the span of the action that queued it, so the work shows under
// that action.
pub struct Traced<T> {
    pub job: T,
    pub span: Span,
}

impl<T> Traced<T> {
    pub fn current(job: T) -> Self {
        Self {
            job,
            span: Span::current(),
        }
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

pub fn hypixel_rate_limit(remaining: u32) {
    HYPIXEL_RATE_LIMIT.record(u64::from(remaining), &[]);
}

// The data that each write names is one of a few fixed phrases, so the metric has few series.
pub fn failed_write(what: &'static str) {
    FAILED_WRITES.add(1, &[KeyValue::new("what", what)]);
}

#[cfg(test)]
mod tests {
    use opentelemetry::KeyValue;
    use opentelemetry::trace::TracerProvider;
    use opentelemetry_sdk::logs::{InMemoryLogExporter, SdkLoggerProvider};
    use opentelemetry_sdk::trace::{InMemorySpanExporter, SdkTracerProvider};
    use tracing::{info, info_span, trace};
    use tracing_subscriber::layer::SubscriberExt;

    use super::{HttpRequest, LOGIN_CODE, logs, traces};

    // What the login logs, with the code and a token that no export may hold.
    fn log_the_login() {
        info_span!("microsoft_login").in_scope(|| {
            info!(
                target: LOGIN_CODE,
                link = "https://www.microsoft.com/link?otc=ABCD1234",
                "open the link"
            );
            trace!(
                target: "azalea_auth::auth",
                "access token response: {{\"access_token\":\"EwB4SECRET\"}}"
            );
            info!("waiting for the login");
        });
    }

    #[test]
    fn the_login_code_and_the_tokens_stay_out_of_the_exported_traces() {
        let exporter = InMemorySpanExporter::default();
        let provider = SdkTracerProvider::builder()
            .with_simple_exporter(exporter.clone())
            .build();
        let subscriber = tracing_subscriber::registry().with(traces(provider.tracer("test")));
        tracing::subscriber::with_default(subscriber, log_the_login);
        let spans = exporter
            .get_finished_spans()
            .expect("the exporter keeps the spans");
        let events: Vec<&str> = spans
            .iter()
            .flat_map(|span| span.events.iter().map(|event| event.name.as_ref()))
            .collect();
        assert_eq!(events, ["waiting for the login"]);
        let exported = format!("{spans:?}");
        assert!(!exported.contains("ABCD1234"), "{exported}");
        assert!(!exported.contains("EwB4SECRET"), "{exported}");
    }

    #[test]
    fn an_exported_span_holds_only_its_own_attributes() {
        let exporter = InMemorySpanExporter::default();
        let provider = SdkTracerProvider::builder()
            .with_simple_exporter(exporter.clone())
            .build();
        let subscriber = tracing_subscriber::registry().with(traces(provider.tracer("test")));
        tracing::subscriber::with_default(subscriber, || {
            HttpRequest::start("discord.com", "GET", "/users/@me".into())
                .span()
                .in_scope(|| info!(attempt = 1, "sending"));
        });
        let spans = exporter
            .get_finished_spans()
            .expect("the exporter keeps the spans");
        let keys = |attributes: &[KeyValue]| -> Vec<String> {
            attributes.iter().map(|own| own.key.to_string()).collect()
        };
        assert_eq!(
            keys(&spans[0].attributes),
            ["http.request.method", "server.address", "url.template"]
        );
        // The target of a log line stays, because it names the module that logged it.
        assert_eq!(
            keys(&spans[0].events[0].attributes),
            ["level", "target", "attempt"]
        );
    }

    // The log export takes no level filter of its own, so whatever RUST_LOG enables reaches it.
    #[test]
    fn the_login_code_and_the_tokens_stay_out_of_the_exported_logs() {
        let exporter = InMemoryLogExporter::default();
        let provider = SdkLoggerProvider::builder()
            .with_simple_exporter(exporter.clone())
            .build();
        let subscriber = tracing_subscriber::registry().with(logs(&provider));
        tracing::subscriber::with_default(subscriber, log_the_login);
        let exported = exporter
            .get_emitted_logs()
            .expect("the exporter keeps the logs");
        let bodies: Vec<String> = exported
            .iter()
            .map(|log| format!("{:?}", log.record.body()))
            .collect();
        assert_eq!(bodies, [r#"Some(String(Owned("waiting for the login")))"#]);
        let exported = format!("{exported:?}");
        assert!(!exported.contains("ABCD1234"), "{exported}");
        assert!(!exported.contains("EwB4SECRET"), "{exported}");
    }
}
