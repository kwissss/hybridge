use tracing::field::Empty;
use tracing::{Span, info_span};

use crate::bridge::{Action, Event};
use crate::instruments::action_name;

// The attributes of an event or action span. They hold IDs and fixed names, never an interaction
// token, a message, a command argument, or a form value. No field takes the Debug of an event or
// an action, because it holds the token.
pub type Fields = Vec<(&'static str, String)>;

pub fn event_fields(event: &Event) -> Fields {
    let mut fields = Fields::new();
    crate::discord::interaction_fields(event, &mut fields);
    fields
}

// The span must declare each field that it records.
pub fn event(name: &'static str, fields: &Fields) -> Span {
    let span = info_span!(
        "event",
        otel.name = name,
        hybridge.discord.interaction.id = Empty,
        hybridge.discord.interaction.kind = Empty,
        hybridge.discord.interaction.control = Empty,
    );
    record(&span, fields);
    span
}

pub fn action(action: &Action) -> Span {
    info_span!("action", otel.name = action_name(action))
}

fn record(span: &Span, fields: &Fields) {
    for (field, value) in fields {
        span.record(*field, value.as_str());
    }
}
