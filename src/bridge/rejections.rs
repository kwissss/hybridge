#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Rejection {
    // The account can speak, but Hypixel refuses the same message twice.
    Repeat,
    // A short-lived refusal of a line that came too soon after the last ones.
    TooFast,
    Message,
    Muted,
    OutsideGuild,
    // The bridge account turned guild chat off for itself, with /guild toggle.
    GuildChatOff,
}

// Hypixel's replies to a message that it does not deliver.
const REJECTIONS: [(&str, Rejection); 9] = [
    ("You cannot say the same message twice!", Rejection::Repeat),
    ("Advertising is against the rules.", Rejection::Message),
    ("We blocked your comment \"", Rejection::Message),
    ("You are sending commands too fast!", Rejection::TooFast),
    (
        "You don't have access to the officer chat!",
        Rejection::Message,
    ),
    ("Your mute will expire in ", Rejection::Muted),
    ("You're currently guild muted for ", Rejection::Muted),
    (
        "You must be in a guild to use this command!",
        Rejection::OutsideGuild,
    ),
    (
        "You cannot send guild chat with your guild chat disabled!",
        Rejection::GuildChatOff,
    ),
];

// Hypixel frames some replies in the same chat packet.
pub fn rejection(line: &str) -> Option<Rejection> {
    line.lines().find_map(|part| {
        REJECTIONS
            .iter()
            .find(|(start, _)| part.trim().starts_with(start))
            .map(|&(_, rejection)| rejection)
    })
}
