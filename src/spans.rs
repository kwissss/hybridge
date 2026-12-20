use std::collections::VecDeque;
use std::time::Instant;

use opentelemetry::trace::{SpanContext, TraceContextExt, TraceId};
use tracing::field::Empty;
use tracing::{Span, info_span};
use tracing_opentelemetry::OpenTelemetrySpanExt;

use crate::bridge::{Action, Event, Fetch, Post, line_kind};
use crate::instruments::{action_name, side_name};
use crate::minecraft::kind_and_player;

// The attributes of an event or action span. They hold IDs, counts, and fixed names, never an
// interaction token, a message, a command argument, or a form value. No field takes the Debug of
// an event or an action, because it holds the token. A Discord ID is text, because a trace viewer
// in a browser rounds a number above 2^53. A count is an i64, because tracing-opentelemetry exports
// an unsigned number as text.
pub type Fields = Vec<(&'static str, String)>;

pub fn event_fields(event: &Event) -> Fields {
    let mut fields = Fields::new();
    crate::discord::interaction_fields(event, &mut fields);
    match event {
        Event::Connected(side) | Event::Disconnected(side) => {
            fields.push(("hybridge.side", side_name(*side).into()));
        }
        // Only Hypixel closes a connection with a reason.
        Event::Closed(_) => fields.push(("hybridge.side", "minecraft".into())),
        Event::SlashCommand(command) => {
            fields.push(("hybridge.discord.channel.id", command.channel.to_string()));
        }
        Event::DiscordMessage(message) => {
            fields.push(("hybridge.discord.channel.id", message.channel.to_string()));
        }
        Event::Fetched(fetched) => fields.extend(fetch_fields(&fetched.fetch)),
        Event::ChatLine(line) => {
            fields.push(("hybridge.minecraft.line.kind", line_kind(line).into()))
        }
        _ => {}
    }
    fields
}

// The span must declare each field that it records. The cause is the span that sent a follow-up
// event, such as a post whose message ID comes back.
pub fn event(name: &'static str, fields: &Fields, actions: usize, cause: SpanContext) -> Span {
    let span = info_span!(
        "event",
        otel.name = name,
        trace_id = Empty,
        hybridge.actions = actions as i64,
        hybridge.side = Empty,
        hybridge.discord.channel.id = Empty,
        hybridge.discord.interaction.id = Empty,
        hybridge.discord.interaction.kind = Empty,
        hybridge.discord.interaction.control = Empty,
        hybridge.fetch = Empty,
        hybridge.player.uuid = Empty,
        hybridge.minecraft.line.kind = Empty,
    );
    record(&span, fields);
    span.add_link(cause);
    // The JSON logs on stdout show the fields of the spans around a line, so a line leads to its
    // trace.
    let trace = span.context().span().span_context().trace_id();
    if trace != TraceId::INVALID {
        span.record("trace_id", trace.to_string());
    }
    span
}

// A line can wait in the send queue through a disconnect, but the record stays small. A line
// that waited longer than this many events with a span goes without a link.
const KEPT_EVENT_SPANS: usize = 1024;

// The spans of recent events, or of the lines that they sent, by the time that the core handled
// each event. A line that the core sends from its send queue links to the event that queued it,
// and the end of a guild command in flight links to the send of its line. Each event takes a new
// time and sends at most one line, so the time names one span, and the times come in order.
#[derive(Default)]
pub struct EventSpans(VecDeque<(Instant, SpanContext)>);

impl EventSpans {
    pub fn record(&mut self, at: Instant, span: &Span) {
        if self.0.len() == KEPT_EVENT_SPANS {
            self.0.pop_front();
        }
        let context = span.context().span().span_context().clone();
        self.0.push_back((at, context));
    }

    // The link goes on the current span, which is the span of the event that sends the line or
    // ends the guild command.
    pub fn link(&self, queued: Instant) {
        if let Ok(index) = self.0.binary_search_by_key(&queued, |(at, _)| *at) {
            Span::current().add_link(self.0[index].1.clone());
        }
    }
}

// An action that only records a metric or writes a log line gets no span, and its line goes
// under the event's span.
pub fn action(action: &Action) -> Option<Span> {
    if matches!(
        action,
        Action::SetAccountState(_)
            | Action::RelayedToGame(_)
            | Action::SentFromQueue { .. }
            | Action::InFlightEnded { .. }
            | Action::LogUnhandled { .. }
            | Action::SetReadiness(_)
    ) {
        return None;
    }
    let span = info_span!(
        "action",
        otel.name = action_name(action),
        hybridge.discord.channel.id = Empty,
        hybridge.messages = Empty,
        hybridge.fetch = Empty,
        hybridge.player.uuid = Empty,
        hybridge.minecraft.line.kind = Empty,
        hybridge.alert = Empty,
    );
    match action {
        Action::PostChat(post)
        | Action::Post {
            post: Post::Chat(post),
            ..
        } => {
            span.record("hybridge.discord.channel.id", post.channel.to_string());
            let messages: u32 = post.relayed.iter().map(|relayed| relayed.messages).sum();
            span.record("hybridge.messages", i64::from(messages));
        }
        Action::PostCard { channel, .. }
        | Action::PrepareWebhook(channel)
        | Action::Reply { channel, .. }
        | Action::Post {
            post: Post::Card { channel, .. },
            ..
        } => {
            span.record("hybridge.discord.channel.id", channel.to_string());
        }
        Action::Fetch(fetch) => record(&span, &fetch_fields(fetch)),
        Action::SendInGame(line) => {
            span.record("hybridge.minecraft.line.kind", kind_and_player(line).0);
        }
        Action::Alert { kind, .. } => {
            span.record("hybridge.alert", *kind);
        }
        _ => {}
    }
    Some(span)
}

// A name stays out, so only a fetch about a UUID names the player.
fn fetch_fields(fetch: &Fetch) -> Fields {
    let (kind, player) = match fetch {
        Fetch::UuidOfName(_) => ("uuid_of_name", None),
        Fetch::NameOfUuid(uuid) => ("name_of_uuid", Some(uuid)),
        Fetch::Profiles(uuid) => ("profiles", Some(uuid)),
        Fetch::Player(uuid) => ("player", Some(uuid)),
        Fetch::KeyCheck => ("key_check", None),
        Fetch::Guild(uuid) => ("guild", Some(uuid)),
        Fetch::HypixelStatus => ("hypixel_status", None),
        Fetch::SkyBlockVersion => ("skyblock_version", None),
    };
    let mut fields = vec![("hybridge.fetch", kind.into())];
    fields.extend(player.map(|uuid| ("hybridge.player.uuid", uuid.as_str().to_string())));
    fields
}

fn record(span: &Span, fields: &Fields) {
    for (field, value) in fields {
        span.record(*field, value.as_str());
    }
}
