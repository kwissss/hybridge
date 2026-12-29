use std::collections::VecDeque;
use std::sync::{Arc, OnceLock};
use std::time::Instant;

use opentelemetry::trace::{SpanContext, TraceContextExt};
use tracing::field::Empty;
use tracing::{Span, info_span};
use tracing_opentelemetry::OpenTelemetrySpanExt;
use twilight_model::application::interaction::InteractionType;

use crate::bridge::{Action, Event, Fetch, NamedPlayer, Post, PressKind, TraceNote};
use crate::instruments::{action_name, side_name};

// The attributes of an event or action span. They hold IDs, counts, fixed names, and the UUID and
// the name of the player whom the trace note names, never an interaction token, a message, a
// command argument, or a form value. No field takes the Debug of an event or an action, because it
// holds the token. A Discord ID is text, because a trace viewer in a browser rounds a number above
// 2^53. A count is an i64, because tracing-opentelemetry exports an unsigned number as text.
pub type Fields = Vec<(&'static str, String)>;

pub fn event_fields(event: &Event) -> Fields {
    let mut fields = Fields::new();
    interaction_fields(event, &mut fields);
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
        Event::Reacted(reaction) => {
            fields.push(("hybridge.discord.channel.id", reaction.channel.to_string()));
        }
        Event::Fetched(fetched) => fields.extend(fetch_fields(&fetched.fetch)),
        Event::ShuttingDown(reason) => {
            fields.push(("hybridge.shutdown.reason", reason.name().into()))
        }
        _ => {}
    }
    fields
}

// The ID is text, because a trace viewer in a browser rounds a number above 2^53.
fn interaction_fields(event: &Event, fields: &mut Fields) {
    let (interaction, kind, control) = match event {
        Event::SlashCommand(command) => (
            &command.interaction,
            InteractionType::ApplicationCommand,
            command.name.as_str(),
        ),
        Event::Autocomplete(autocomplete) => (
            &autocomplete.interaction,
            InteractionType::ApplicationCommandAutocomplete,
            autocomplete.command.as_str(),
        ),
        Event::Press(press) => (
            &press.interaction,
            match press.kind {
                PressKind::Control => InteractionType::MessageComponent,
                PressKind::Form => InteractionType::ModalSubmit,
            },
            press.control.as_str(),
        ),
        _ => return,
    };
    fields.push((
        "hybridge.discord.interaction.id",
        interaction.id.to_string(),
    ));
    fields.push(("hybridge.discord.interaction.kind", kind.kind().into()));
    fields.push(("hybridge.discord.interaction.control", control.into()));
}

// The span must declare each field that it records. The cause is the span that sent a follow-up
// event, such as a post whose message ID comes back.
fn event(name: &'static str, fields: &Fields, actions: usize, cause: SpanContext) -> Span {
    let span = info_span!(
        "event",
        otel.name = name,
        hybridge.actions = actions as i64,
        hybridge.side = Empty,
        hybridge.discord.channel.id = Empty,
        hybridge.discord.interaction.id = Empty,
        hybridge.discord.interaction.kind = Empty,
        hybridge.discord.interaction.control = Empty,
        hybridge.fetch = Empty,
        hybridge.player.uuid = Empty,
        hybridge.player.name = Empty,
        hybridge.minecraft.line.kind = Empty,
        hybridge.shutdown.reason = Empty,
    );
    record(&span, fields);
    span.add_link(cause);
    span
}

// A line can wait in the send queue through a disconnect, but the record stays small. A line
// that waited longer than this many events with a span goes without a link.
const KEPT_EVENT_SPANS: usize = 1024;

// The spans of recent events and of the lines that they sent, by the time that the core handled
// each event, which the trace note of a later event names. A line that the core sends from its
// send queue links to the event that queued it, and the end of a guild command in flight links to
// the send of its line.
#[derive(Default)]
pub struct Traces {
    events: EventSpans,
    sends: EventSpans,
    // The root span of the full sync that the event at hand started.
    full_sync: Option<Span>,
}

impl Traces {
    // The core does not log, so an event without actions would be an empty span, unless it ends a
    // guild command, whose send it links to.
    pub fn event(
        &mut self,
        name: &'static str,
        mut fields: Fields,
        actions: &[Action],
        cause: SpanContext,
        note: &TraceNote,
        now: Instant,
    ) -> Option<Span> {
        self.full_sync = None;
        if actions.is_empty() && note.ended.is_empty() {
            return None;
        }
        if let Some(kind) = note.received {
            fields.push(("hybridge.minecraft.line.kind", kind.into()));
        }
        if let Some(NamedPlayer { uuid, name }) = &note.player {
            fields.extend(uuid.map(|uuid| ("hybridge.player.uuid", uuid.to_string())));
            fields.extend(name.clone().map(|name| ("hybridge.player.name", name)));
        }
        let span = event(name, &fields, actions.len(), cause);
        if note.full_sync {
            self.full_sync = full_sync(actions, &span);
        }
        self.events
            .record(now, Arc::new(OnceLock::from(context(&span))));
        for &sent in &note.ended {
            self.sends.link(&span, sent);
        }
        if let Some(queued) = note.sent.as_ref().and_then(|sent| sent.queued) {
            self.events.link(&span, queued);
        }
        Some(span)
    }

    // An event sends at most one line, so the note's line is the line of a send. Call it inside the
    // span of the event, which the span of the action goes under unless it is a job of a full sync.
    pub fn action(
        &mut self,
        action: &Action,
        note: &TraceNote,
        now: Instant,
    ) -> Option<ActionSpan> {
        let mut span = action_span(action)?;
        if let Some(root) = &self.full_sync
            && syncs_members(action)
        {
            span.root = root.clone();
        }
        if let (Action::SendInGame(_), Some(sent)) = (action, &note.sent) {
            span.fields
                .push(("hybridge.minecraft.command", sent.kind.into()));
            self.sends.record(now, span.context.clone());
        }
        Some(span)
    }
}

// A full sync outlives its event by far, so it has a trace of its own. Role jobs that wait in the
// core go out with later events, and stay under those.
fn full_sync(actions: &[Action], event: &Span) -> Option<Span> {
    let jobs = (actions.iter())
        .filter(|action| syncs_members(action))
        .count();
    (jobs > 0).then(|| {
        let span = info_span!(
            parent: None,
            "sync_all_links",
            hybridge.actions = jobs as i64,
        );
        span.add_link(context(event));
        span
    })
}

fn syncs_members(action: &Action) -> bool {
    matches!(
        action,
        Action::SyncRoles(_) | Action::ReadLinkedMembers { .. }
    )
}

// The context of a span that may start later, on another thread.
type LaterContext = Arc<OnceLock<SpanContext>>;

// Each event takes a new time and sends at most one line, so the time names one span, and the
// times come in order.
#[derive(Default)]
struct EventSpans(VecDeque<(Instant, LaterContext)>);

impl EventSpans {
    fn record(&mut self, at: Instant, context: LaterContext) {
        if self.0.len() == KEPT_EVENT_SPANS {
            self.0.pop_front();
        }
        self.0.push_back((at, context));
    }

    // A line that never left its queue has no span to link to.
    fn link(&self, span: &Span, at: Instant) {
        if let Ok(index) = self.0.binary_search_by_key(&at, |(recorded, _)| *recorded)
            && let Some(context) = self.0[index].1.get()
        {
            span.add_link(context.clone());
        }
    }
}

fn context(span: &Span) -> SpanContext {
    span.context().span().span_context().clone()
}

// The span of an action before it starts. It holds the root span above it, the event's or that of a
// full sync, which so stays open while the action waits in a queue.
pub struct ActionSpan {
    root: Span,
    name: &'static str,
    fields: Fields,
    messages: Option<u32>,
    context: LaterContext,
}

impl ActionSpan {
    pub fn root(&self) -> &Span {
        &self.root
    }

    pub fn start(self) -> Span {
        let span = info_span!(
            parent: &self.root,
            "action",
            otel.name = self.name,
            hybridge.discord.channel.id = Empty,
            hybridge.messages = self.messages.map(i64::from),
            hybridge.fetch = Empty,
            hybridge.player.uuid = Empty,
            hybridge.minecraft.command = Empty,
            hybridge.alert = Empty,
        );
        record(&span, &self.fields);
        let _ = self.context.set(context(&span));
        span
    }
}

// An action that only records a metric or writes a log line gets no span, and its line goes
// under the event's span.
fn action_span(action: &Action) -> Option<ActionSpan> {
    if matches!(
        action,
        Action::SetAccountState(_)
            | Action::RelayedToGame(_)
            | Action::MessageLost(_)
            | Action::AnsweredLate { .. }
            | Action::LineUnanswered { .. }
            | Action::ReactionSeen(_)
            | Action::ReactionLineDone(_)
            | Action::LogUnhandled { .. }
            | Action::LogCutList(_)
            | Action::LogRefusedFetch { .. }
            | Action::LogPlayer(_)
            | Action::SetReadiness(_)
    ) {
        return None;
    }
    let mut fields = Fields::new();
    let mut messages = None;
    match action {
        Action::PostChat(post)
        | Action::Post {
            post: Post::Chat(post),
            ..
        } => {
            fields.push(("hybridge.discord.channel.id", post.channel.to_string()));
            messages = Some(post.relayed.iter().map(|relayed| relayed.messages).sum());
        }
        Action::PostCard { channel, .. }
        | Action::PrepareWebhook(channel)
        | Action::Reply { channel, .. }
        | Action::Post {
            post: Post::Card { channel, .. },
            ..
        } => {
            fields.push(("hybridge.discord.channel.id", channel.to_string()));
        }
        Action::Fetch(fetch) | Action::FetchWithGuildKey(fetch) => fields = fetch_fields(fetch),
        Action::CalculateNetworth { player, .. } => {
            fields.push(("hybridge.player.uuid", player.to_string()));
        }
        Action::Alert { kind, .. } => {
            fields.push(("hybridge.alert", kind.name().into()));
        }
        _ => {}
    }
    Some(ActionSpan {
        root: Span::current(),
        name: action_name(action),
        fields,
        messages,
        context: LaterContext::default(),
    })
}

// The name of a lookup can be any word that a member typed, so it stays out, and only a fetch about
// a UUID names the player. The trace note names the player whom the answer to a lookup found.
fn fetch_fields(fetch: &Fetch) -> Fields {
    let (kind, player) = match fetch {
        Fetch::UuidOfName(_) => ("uuid_of_name", None),
        Fetch::UuidsOfNames(_) => ("uuids_of_names", None),
        Fetch::NameOfUuid(uuid) => ("name_of_uuid", Some(uuid)),
        Fetch::Profiles(uuid) => ("profiles", Some(uuid)),
        Fetch::Player(uuid) => ("player", Some(uuid)),
        Fetch::OnlineStatus(uuid) => ("online_status", Some(uuid)),
        Fetch::KeyCheck => ("key_check", None),
        Fetch::GuildKeyCheck => ("guild_key_check", None),
        Fetch::Guild(uuid) => ("guild", Some(uuid)),
        Fetch::HypixelStatus => ("hypixel_status", None),
        Fetch::HypixelMaintenance => ("hypixel_maintenance", None),
        Fetch::SkyBlockVersion => ("skyblock_version", None),
        Fetch::Election => ("election", None),
        Fetch::Soopy { .. } => ("soopy", None),
        Fetch::ItemNames => ("item_names", None),
        Fetch::Bazaar => ("bazaar", None),
        Fetch::LowestBins => ("lowest_bins", None),
        Fetch::Museum(_) => ("museum", None),
        Fetch::NetworthPrices => ("networth_prices", None),
        Fetch::NetworthItems => ("networth_items", None),
        Fetch::BestiaryFamilies => ("bestiary_families", None),
        Fetch::Collections => ("collections", None),
        Fetch::Coleweight(uuid) => ("coleweight", Some(uuid)),
        Fetch::ColeweightLeaderboard => ("coleweight_leaderboard", None),
        Fetch::ColeweightCosts => ("coleweight_costs", None),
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
