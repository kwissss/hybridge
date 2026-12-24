use std::time::Instant;

// What one event did, for its trace: fixed names and the times of earlier events, never the text
// of a line or a name. The time that the core handled an event names that event, because each
// event takes a new time and sends at most one line.
#[derive(Debug, Default, PartialEq)]
pub struct TraceNote {
    // The kind of the line from the game that the event handled, such as `guild_chat`.
    pub received: Option<&'static str>,
    pub sent: Option<SentLine>,
    // The events that sent the lines of the guild commands in flight that ended in this event.
    pub ended: Vec<Instant>,
    // The event started a role sync of every linked member, which gets a trace of its own.
    pub full_sync: bool,
}

// The line that the event sent to the game.
#[derive(Debug, PartialEq)]
pub struct SentLine {
    // What the line is, such as `gc` or `g kick`, fixed where the core queued it.
    pub kind: &'static str,
    // The earlier event that queued the line.
    pub queued: Option<Instant>,
}
