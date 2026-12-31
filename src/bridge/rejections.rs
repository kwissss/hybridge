#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Rejection {
    // The account can speak, but Hypixel refuses the same message twice.
    Repeat,
    // Refusals for speed of a line that came too soon after the last ones: more than about 8
    // commands in a second, about 20 commands in 3 seconds, or about 10 chat lines in 2.5 seconds.
    TooFast,
    TooMany,
    Spam,
    Advertising,
    // Hypixel's chat filter blocked the text.
    Blocked,
    NoOfficerChat,
    Muted,
    OutsideGuild,
    // The bridge account turned guild chat off for itself, with /guild toggle.
    GuildChatOff,
}

// Hypixel's replies to a message that it does not deliver.
const REJECTIONS: [(&str, Rejection); 11] = [
    ("You cannot say the same message twice!", Rejection::Repeat),
    ("Advertising is against the rules.", Rejection::Advertising),
    ("We blocked your comment \"", Rejection::Blocked),
    ("You are sending commands too fast!", Rejection::TooFast),
    ("You are sending too many commands!", Rejection::TooMany),
    ("Blocked excessive spam!", Rejection::Spam),
    (
        "You don't have access to the officer chat!",
        Rejection::NoOfficerChat,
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

impl Rejection {
    pub fn for_speed(self) -> bool {
        matches!(
            self,
            Rejection::TooFast | Rejection::TooMany | Rejection::Spam
        )
    }
}

// Hypixel frames some replies in the same chat packet.
pub fn rejection(line: &str) -> Option<Rejection> {
    line.lines().find_map(|part| {
        REJECTIONS
            .iter()
            .find(|(start, _)| part.trim().starts_with(start))
            .map(|&(_, rejection)| rejection)
    })
}
