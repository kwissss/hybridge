#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Chat {
    Guild,
    Officer,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Rejection {
    Message,
    Muted,
    OutsideGuild,
}

// Hypixel's replies to a message that it does not deliver.
const REJECTIONS: [(&str, Rejection); 8] = [
    ("You cannot say the same message twice!", Rejection::Message),
    ("Advertising is against the rules.", Rejection::Message),
    ("We blocked your comment \"", Rejection::Message),
    ("You are sending commands too fast!", Rejection::Message),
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
];

#[derive(Debug, PartialEq)]
pub enum ChatLine {
    Message {
        chat: Chat,
        // The Hypixel rank and the byte offset of its opening bracket in the line.
        rank: Option<(String, usize)>,
        name: String,
        message: String,
    },
    Rejected(Rejection),
}

pub fn parse(line: &str) -> Option<ChatLine> {
    // Hypixel frames some replies with dashed lines in the same chat packet.
    let rejection = line.lines().find_map(|part| {
        REJECTIONS
            .iter()
            .find(|(start, _)| part.trim().starts_with(start))
    });
    if let Some(&(_, rejection)) = rejection {
        return Some(ChatLine::Rejected(rejection));
    }
    let (chat, rest) = if let Some(rest) = line.strip_prefix("Guild > ") {
        (Chat::Guild, rest)
    } else {
        (Chat::Officer, line.strip_prefix("Officer > ")?)
    };
    let rank = rest
        .strip_prefix('[')
        .and_then(|inner| inner.split_once(']'))
        .map(|(rank, _)| (rank.to_string(), line.len() - rest.len()));
    let rest = skip_bracketed(rest);
    let (name, rest) = rest.split_at(rest.find([' ', ':'])?);
    let rest = skip_bracketed(rest.strip_prefix(' ').unwrap_or(rest));
    let message = rest.strip_prefix(": ")?;
    if name.is_empty() || message.is_empty() {
        return None;
    }
    Some(ChatLine::Message {
        chat,
        rank,
        name: name.into(),
        message: message.into(),
    })
}

fn skip_bracketed(text: &str) -> &str {
    text.strip_prefix('[')
        .and_then(|inner| inner.split_once(']'))
        .map(|(_, rest)| rest.strip_prefix(' ').unwrap_or(rest))
        .unwrap_or(text)
}
