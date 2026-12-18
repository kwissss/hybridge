use std::sync::LazyLock;
use std::time::{Duration, Instant};

use axum::Router;
use axum::http::header;
use axum::routing::get;
use opentelemetry::metrics::{Counter, Gauge, Histogram, Meter};
use opentelemetry::trace::TracerProvider;
use opentelemetry::{KeyValue, global};
use opentelemetry_appender_tracing::layer::OpenTelemetryTracingBridge;
use opentelemetry_otlp::{LogExporter, MetricExporter, SpanExporter};
use opentelemetry_sdk::Resource;
use opentelemetry_sdk::logs::SdkLoggerProvider;
use opentelemetry_sdk::metrics::{PeriodicReader, SdkMeterProvider};
use opentelemetry_sdk::resource::{EnvResourceDetector, TelemetryResourceDetector};
use opentelemetry_sdk::trace::SdkTracerProvider;
use prometheus::{Registry, TextEncoder};
use tracing::field::Empty;
use tracing::{Metadata, Span, Subscriber, info_span};
use tracing_subscriber::filter::filter_fn;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::registry::LookupSpan;
use tracing_subscriber::util::SubscriberInitExt;
use tracing_subscriber::{EnvFilter, Layer};

use crate::bridge::{AccountState, Action, Chat, Event, Side};
use crate::config::Otlp;

// The bucket boundaries that the OpenTelemetry conventions advise for HTTP durations.
const SECONDS: [f64; 14] = [
    0.005, 0.01, 0.025, 0.05, 0.075, 0.1, 0.25, 0.5, 0.75, 1.0, 2.5, 5.0, 7.5, 10.0,
];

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

fn meter() -> Meter {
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
    tracing_subscriber::registry().with(filter()).with(json())
}

// At info the SDK only says that the log bridge has no logger name, which the bridge chooses.
fn filter() -> EnvFilter {
    EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new("info,opentelemetry_sdk=warn"))
}

fn json<S: Subscriber + for<'a> LookupSpan<'a>>() -> impl Layer<S> {
    tracing_subscriber::fmt::layer().json()
}

// The exporter's own logs and HTTP calls would export again with each batch, without end.
fn not_the_exporter(metadata: &Metadata) -> bool {
    !["opentelemetry", "reqwest", "hyper", "h2", "rustls"]
        .iter()
        .any(|target| metadata.target().starts_with(target))
}

// twilight's request span repeats the one from discord::http::send, without the status.
fn not_twilight_span(metadata: &Metadata) -> bool {
    !(metadata.is_span() && metadata.target().starts_with("twilight_http"))
}

impl Telemetry {
    // Installs the global subscriber, so it runs once.
    pub fn init(otlp: &Otlp) -> Result<Self, String> {
        let resource = Resource::builder_empty()
            .with_detectors(&[
                Box::new(TelemetryResourceDetector),
                Box::new(EnvResourceDetector::new()),
            ])
            .with_service_name(otlp.service_name.clone())
            .with_attribute(KeyValue::new("service.version", env!("CARGO_PKG_VERSION")))
            .build();
        let tracer = if otlp.traces() {
            let exporter = SpanExporter::builder()
                .with_http()
                .build()
                .map_err(|e| e.to_string())?;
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
            let exporter = LogExporter::builder()
                .with_http()
                .build()
                .map_err(|e| e.to_string())?;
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
            .build()
            .map_err(|e| e.to_string())?;
        let mut meter = SdkMeterProvider::builder()
            .with_reader(prometheus)
            .with_resource(resource);
        if otlp.metrics() {
            let exporter = MetricExporter::builder()
                .with_http()
                .build()
                .map_err(|e| e.to_string())?;
            meter = meter.with_reader(PeriodicReader::builder(exporter).build());
        }
        let traces = tracer.as_ref().map(|provider| {
            tracing_opentelemetry::layer()
                .with_tracer(provider.tracer("hybridge"))
                .with_filter(filter_fn(|metadata| {
                    not_the_exporter(metadata) && not_twilight_span(metadata)
                }))
        });
        let logs = logger.as_ref().map(|provider| {
            OpenTelemetryTracingBridge::new(provider).with_filter(filter_fn(not_the_exporter))
        });
        let meter = meter.build();
        global::set_meter_provider(meter.clone());
        tracing_subscriber::registry()
            .with(filter())
            .with(json())
            .with(traces)
            .with(logs)
            .init();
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

    // The SDK logs a failed export itself.
    pub fn shutdown(self) {
        if let Some(tracer) = self.tracer {
            let _ = tracer.shutdown_with_timeout(FLUSH);
        }
        let _ = self.meter.shutdown();
        if let Some(logger) = self.logger {
            let _ = logger.shutdown_with_timeout(FLUSH);
        }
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

    pub fn finish(mut self, outcome: Outcome) {
        let failure = match outcome {
            Outcome::Status(status) => {
                self.span.record("http.response.status_code", status);
                if status >= 400 {
                    self.span.record("otel.status_code", "error");
                }
                self.attributes.push(KeyValue::new(
                    "http.response.status_code",
                    i64::from(status),
                ));
                None
            }
            Outcome::Timeout => Some("timeout"),
            Outcome::Invalid => Some("invalid_request"),
            Outcome::Failed => Some("_OTHER"),
        };
        if let Some(kind) = failure {
            self.span.record("error.type", kind);
            self.span.record("otel.status_code", "error");
            self.attributes.push(KeyValue::new("error.type", kind));
        }
        HTTP_DURATION.record(self.started.elapsed().as_secs_f64(), &self.attributes);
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

pub fn hypixel_rate_limit(remaining: u32) {
    HYPIXEL_RATE_LIMIT.record(u64::from(remaining), &[]);
}

pub struct Instruments {
    account_muted: Gauge<u64>,
    account_in_guild: Gauge<u64>,
    connected: Gauge<u64>,
    relayed: Counter<u64>,
    event_duration: Histogram<f64>,
}

impl Instruments {
    pub fn new() -> Self {
        let meter = meter();
        meter
            .u64_gauge("hybridge.build.info")
            .with_description("Build information")
            .build()
            .record(1, &[KeyValue::new("version", env!("CARGO_PKG_VERSION"))]);
        let instruments = Self {
            account_muted: meter
                .u64_gauge("hybridge.bridge_account.muted")
                .with_description("1 while Hypixel reports the bridge account as muted")
                .build(),
            account_in_guild: meter
                .u64_gauge("hybridge.bridge_account.in_guild")
                .with_description("0 while Hypixel reports the bridge account outside a guild")
                .build(),
            connected: meter
                .u64_gauge("hybridge.connected")
                .with_description("1 while the bridge is connected to the side")
                .build(),
            relayed: meter
                .u64_counter("hybridge.messages.relayed")
                .with_description("Messages that the bridge passed to the other side")
                .build(),
            event_duration: meter
                .f64_histogram("hybridge.event.duration")
                .with_description("Time to handle an event and apply its actions")
                .with_unit("s")
                .with_boundaries(SECONDS.to_vec())
                .build(),
        };
        // The account gauges stay absent until Hypixel shows how the bridge account stands.
        instruments.connection(Side::Minecraft, false);
        instruments.connection(Side::Discord, false);
        instruments
    }

    pub fn account_state(&self, state: AccountState) {
        self.account_muted
            .record(u64::from(state == AccountState::Muted), &[]);
        self.account_in_guild
            .record(u64::from(state != AccountState::OutsideGuild), &[]);
    }

    pub fn connection(&self, side: Side, connected: bool) {
        self.connected.record(
            u64::from(connected),
            &[KeyValue::new("side", side_name(side))],
        );
    }

    pub fn relayed(&self, to: Side, chat: Chat, messages: u32) {
        let chat = match chat {
            Chat::Guild => "guild",
            Chat::Officer => "officer",
        };
        self.relayed.add(
            u64::from(messages),
            &[
                KeyValue::new("to", side_name(to)),
                KeyValue::new("chat", chat),
            ],
        );
    }

    pub fn event(&self, name: &'static str, duration: Duration) {
        self.event_duration
            .record(duration.as_secs_f64(), &[KeyValue::new("event", name)]);
    }
}

fn side_name(side: Side) -> &'static str {
    match side {
        Side::Minecraft => "minecraft",
        Side::Discord => "discord",
    }
}

// The names label metrics and spans, so a new name breaks dashboards and alerts.
pub fn event_name(event: &Event) -> &'static str {
    match event {
        Event::ChatLine(_) => "chat_line",
        Event::Connected(_) => "connected",
        Event::Disconnected(_) => "disconnected",
        Event::Closed(_) => "closed",
        Event::BridgeAccount(_) => "bridge_account",
        Event::Tick => "tick",
        Event::ShuttingDown => "shutting_down",
        Event::Problem(_) => "problem",
        Event::LoginPrompt(_) => "login_prompt",
        Event::DiscordMessage(_) => "discord_message",
        Event::SlashCommand(_) => "slash_command",
        Event::Autocomplete(_) => "autocomplete",
        Event::ButtonPress(_) => "button_press",
        Event::ModalSubmit(_) => "modal_submit",
        Event::PanelInput(_) => "panel_input",
        Event::BotAccess(_) => "bot_access",
        Event::Fetched(_) => "fetched",
        Event::CheckKey => "check_key",
        Event::DirectMessageFailed(_) => "direct_message_failed",
        Event::MemberFound { .. } => "member_found",
        Event::SignUpPosted { .. } => "sign_up_posted",
        Event::JoinRequestPosted { .. } => "join_request_posted",
        Event::ApprovalRequestPosted { .. } => "approval_request_posted",
        Event::DirectMessageSent { .. } => "direct_message_sent",
    }
}

pub fn action_name(action: &Action) -> &'static str {
    match action {
        Action::PostEmbeds { .. } => "post_embeds",
        Action::PostCard { .. } => "post_card",
        Action::SetReadiness(_) => "set_readiness",
        Action::SendInGame(_) => "send_in_game",
        Action::Reply { .. } => "reply",
        Action::AddReaction { .. } => "add_reaction",
        Action::RemoveReaction { .. } => "remove_reaction",
        Action::Alert { .. } => "alert",
        Action::Audit { .. } => "audit",
        Action::SaveLinks(_) => "save_links",
        Action::SaveLinkNotices(_) => "save_link_notices",
        Action::SaveRefusals(_) => "save_refusals",
        Action::ForgetOldRows(_) => "forget_old_rows",
        Action::LinkNotice { .. } => "link_notice",
        Action::FindMember { .. } => "find_member",
        Action::SaveBans(_) => "save_bans",
        Action::SaveLimitUses(_) => "save_limit_uses",
        Action::SavePendingApprovals(_) => "save_pending_approvals",
        Action::SaveWaitlist(_) => "save_waitlist",
        Action::SaveInactivityNotices(_) => "save_inactivity_notices",
        Action::SaveMotdSchedule(_) => "save_motd_schedule",
        Action::SaveMutes(_) => "save_mutes",
        Action::SaveSeen(_) => "save_seen",
        Action::ForgetSeen(_) => "forget_seen",
        Action::SaveJoinDate(_) => "save_join_date",
        Action::SavePlayerName(_) => "save_player_name",
        Action::SaveDeparture(_) => "save_departure",
        Action::SyncRoles { .. } => "sync_roles",
        Action::PostApprovalRequest { .. } => "post_approval_request",
        Action::PostJoinRequest { .. } => "post_join_request",
        Action::PostSignUp { .. } => "post_sign_up",
        Action::DirectMessage { .. } => "direct_message",
        Action::EditMessage { .. } => "edit_message",
        Action::EditPost { .. } => "edit_post",
        Action::SetAccountState(_) => "set_account_state",
        Action::RelayedToGame(_) => "relayed_to_game",
        Action::LogUnhandled { .. } => "log_unhandled",
        Action::Respond { .. } => "respond",
        Action::EditResponse { .. } => "edit_response",
        Action::EditButtons { .. } => "edit_buttons",
        Action::FollowUp { .. } => "follow_up",
        Action::PanelRespond { .. } => "panel_respond",
        Action::EditPanel { .. } => "edit_panel",
        Action::SaveSetting(_) => "save_setting",
        Action::ReconnectMinecraft => "reconnect_minecraft",
        Action::Logout => "logout",
        Action::Fetch(_) => "fetch",
    }
}
