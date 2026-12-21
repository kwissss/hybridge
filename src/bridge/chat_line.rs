use super::discord_text::OutsideText;
use super::game_text::{self, Boundary, GameText};
use super::guild_ranks::Rank;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Chat {
    Guild,
    Officer,
}

impl Chat {
    // The Hypixel command that writes into this chat.
    pub fn chat_prefix(self) -> &'static str {
        match self {
            Chat::Guild => "gc",
            Chat::Officer => "oc",
        }
    }
}

// The lines of Hypixel's reply to /g online.
#[derive(Debug, Clone, PartialEq)]
pub enum ListLine {
    Name(String),
    Rank(Rank),
    Members(Vec<String>),
    Total(u32),
    Online(u32),
    End,
}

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

#[derive(Debug, Clone, PartialEq)]
pub struct Invitation {
    pub inviter: OutsideText,
    // The name in Hypixel's "/guild accept" hint, such as the Guild Master's, which can differ from the inviter's.
    pub accept_as: String,
    pub guild: OutsideText,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ChatLine {
    JoinRequest {
        player: String,
    },
    // Another guild invites the bridge account.
    Invitation(Invitation),
    Message {
        chat: Chat,
        // The Hypixel rank and the byte offset of its opening bracket in the line.
        rank: Option<(String, usize)>,
        name: String,
        // The guild rank's tag after the name and the byte offset of its opening bracket.
        tag: Option<(String, usize)>,
        message: String,
    },
    Rejected(Rejection),
    GuildNotification {
        kind: Notification,
        text: String,
        // None for news about the whole guild, such as a level-up.
        player: Option<String>,
        tone: Tone,
    },
    List(ListLine),
    // Hypixel's list at login of the invitations that came while the bridge account was
    // offline.
    OfflineInvitations(Vec<Invitation>),
    // What Hypixel shows only the bridge account when it joins a guild.
    AccountJoined {
        guild: String,
    },
    // What Hypixel shows only the bridge account when it leaves its guild, is kicked, or its guild
    // is disbanded.
    AccountLeft {
        text: String,
    },
}

impl ChatLine {
    // Whether the line may be the answer to a guild command. Any other line takes its usual way,
    // so no guild command in flight swallows it, even when Hypixel frames it.
    fn may_answer(&self) -> bool {
        match self {
            ChatLine::Rejected(_) | ChatLine::List(_) => true,
            ChatLine::JoinRequest { .. }
            | ChatLine::Invitation(_)
            | ChatLine::Message { .. }
            | ChatLine::GuildNotification { .. }
            | ChatLine::OfflineInvitations(_)
            | ChatLine::AccountJoined { .. }
            | ChatLine::AccountLeft { .. } => false,
        }
    }
}

// A chat line from the game, classified once where it comes in.
#[derive(Clone)]
pub struct ClassifiedLine {
    pub text: String,
    // The colors that start at byte offsets of the text.
    pub colors: Vec<(usize, u32)>,
    pub chat: Option<ChatLine>,
    // Where an answer starts or ends in the packet.
    pub boundaries: Vec<Boundary>,
}

impl ClassifiedLine {
    // None for a packet that holds neither text nor a boundary.
    pub fn new(text: &str, colors: &[(usize, u32)]) -> Option<Self> {
        let GameText {
            text,
            colors,
            boundaries,
        } = game_text::read(text, colors)?;
        let chat = account_joined(&text, &colors).or_else(|| parse(&text));
        Some(Self {
            text,
            colors,
            chat,
            boundaries,
        })
    }

    // The packet starts with a boundary, so it opens an answer or closes one.
    pub fn starts_at_boundary(&self) -> bool {
        self.boundaries
            .first()
            .is_some_and(|start| start.after == 0)
    }

    // A private message or party chat is no answer either, as a player chooses its text.
    pub fn may_answer(&self) -> bool {
        match &self.chat {
            Some(chat) => chat.may_answer(),
            None => !other_chat(&self.text),
        }
    }

    pub fn parts(&self) -> impl Iterator<Item = &str> {
        self.text.lines().map(str::trim)
    }
}

// Whether a guild notification is good or bad news for the guild.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Tone {
    Good,
    Bad,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Notification {
    JoinedGuild,
    LeftGuild,
    Kicked,
    Promoted,
    Demoted,
    GuildChatMuted,
    GuildChatUnmuted,
    // A player mute in guild chat.
    Muted,
    Unmuted,
    LoggedIn,
    LoggedOut,
    // Slow chat turned on or off.
    ChatThrottle,
    // A guild level-up, a completed guild quest tier, or a gift.
    News,
}

fn parse_list(line: &str) -> Option<ListLine> {
    let line = line.trim();
    if let Some(name) = line.strip_prefix("Guild Name: ") {
        return Some(ListLine::Name(name.into()));
    }
    if let Some(rank) = line
        .strip_prefix("-- ")
        .and_then(|rest| rest.strip_suffix(" --"))
    {
        return Some(ListLine::Rank(rank.into()));
    }
    if line.contains('●') {
        let members = line
            .split('●')
            .map(str::trim)
            .filter(|member| !member.is_empty())
            .map(String::from)
            .collect();
        return Some(ListLine::Members(members));
    }
    let count = |prefix: &str| line.strip_prefix(prefix)?.parse().ok();
    if let Some(total) = count("Total Members: ") {
        return Some(ListLine::Total(total));
    }
    if let Some(online) = count("Online Members: ") {
        return Some(ListLine::Online(online));
    }
    line.starts_with("Offline Members: ")
        .then_some(ListLine::End)
}

// Minecraft's green, which Hypixel gives the dot after an online member in its member list,
// and the joiner's own join line.
const GREEN: u32 = 0x55FF55;

// Minecraft's gold, which Hypixel gives the guild's name in the line that it shows the joiner.
const GOLD: u32 = 0xFFAA00;

// A player's line cannot have these colors, so the words alone do not make the account's join.
fn account_joined(line: &str, colors: &[(usize, u32)]) -> Option<ChatLine> {
    const START: &str = "You joined ";
    let guild = line.strip_prefix(START)?.strip_suffix('!')?;
    let runs = [(0, GREEN), (START.len(), GOLD), (line.len() - 1, GREEN)];
    (!guild.is_empty() && colors == runs).then(|| ChatLine::AccountJoined {
        guild: guild.into(),
    })
}

// The members with a green dot in lines of the member list. The colors start at byte offsets
// of the text, which can hold more than one line.
pub fn online_members(text: &str, colors: &[(usize, u32)]) -> Vec<String> {
    let mut online = Vec::new();
    let mut start = 0;
    for (at, dot) in text.match_indices('●') {
        let color = colors
            .iter()
            .take_while(|(offset, _)| *offset <= at)
            .last()
            .map(|(_, color)| *color);
        if color == Some(GREEN)
            && let Some(name) = text[start..at].split_whitespace().last()
        {
            online.push(name.to_string());
        }
        start = at + dot.len();
    }
    online
}

const MOTD_TITLE: &str = "Guild: Message Of The Day (Preview)";

// Hypixel lists the MOTD as "| 1. text" under a framed title. Any other output is the reply
// that listed no MOTD.
pub fn motd_lines(output: &[&str]) -> Result<Vec<String>, String> {
    match output {
        // Hypixel adds a hint after it, as in "You do not have a MOTD! Use /guild motd add to add one!".
        [reply] if reply.starts_with("You do not have a MOTD!") => Ok(Vec::new()),
        [title, lines @ ..] if *title == MOTD_TITLE => Ok(lines
            .iter()
            .filter_map(|line| {
                let (number, text) = line.strip_prefix("| ")?.split_once(". ")?;
                number
                    .bytes()
                    .all(|byte| byte.is_ascii_digit())
                    .then(|| text.to_string())
            })
            .collect()),
        _ => Err(output.join(" ")),
    }
}

// Hypixel's confirmations of a change of the MOTD.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MotdReply {
    Cleared,
    LineSet,
}

// The parts of a reply to a MOTD change, each with the change that it confirms.
pub fn motd_replies(line: &ClassifiedLine) -> impl Iterator<Item = (&str, Option<MotdReply>)> {
    line.parts().map(|part| {
        let reply = if part == "Cleared Guild MOTD" {
            Some(MotdReply::Cleared)
        } else if part.starts_with("Set line #") {
            Some(MotdReply::LineSet)
        } else {
            None
        };
        (part, reply)
    })
}

// Hypixel's guild info has a line such as "Members: 124/125".
pub fn free_slots(lines: &[&str]) -> Option<usize> {
    lines.iter().find_map(|line| {
        let (members, most) = line.strip_prefix("Members: ")?.split_once('/')?;
        let most: usize = most.trim().parse().ok()?;
        Some(most.saturating_sub(members.trim().parse().ok()?))
    })
}

enum Subject {
    First,
    AfterMarker,
}

// Guild chat mutes come before player mutes, because both contain "has muted".
const NOTIFICATIONS: [(&str, Notification, Tone, Subject); 9] = [
    (
        " joined the guild!",
        Notification::JoinedGuild,
        Tone::Good,
        Subject::First,
    ),
    (
        " left the guild!",
        Notification::LeftGuild,
        Tone::Bad,
        Subject::First,
    ),
    (
        " was kicked from the guild by ",
        Notification::Kicked,
        Tone::Bad,
        Subject::First,
    ),
    (
        " was promoted from ",
        Notification::Promoted,
        Tone::Good,
        Subject::First,
    ),
    (
        " was demoted from ",
        Notification::Demoted,
        Tone::Bad,
        Subject::First,
    ),
    (
        " has muted the guild chat for ",
        Notification::GuildChatMuted,
        Tone::Bad,
        Subject::First,
    ),
    (
        " has unmuted the guild chat!",
        Notification::GuildChatUnmuted,
        Tone::Good,
        Subject::First,
    ),
    (
        " has muted ",
        Notification::Muted,
        Tone::Bad,
        Subject::AfterMarker,
    ),
    (
        " has unmuted ",
        Notification::Unmuted,
        Tone::Good,
        Subject::AfterMarker,
    ),
];

// Hypixel writes player names without colons, so a line with one is chat.
fn parse_notification(line: &str) -> Option<ChatLine> {
    if line.contains(':') {
        return None;
    }
    let event = |kind, text: &str, player: &str, tone| {
        Some(ChatLine::GuildNotification {
            kind,
            text: text.into(),
            player: Some(player.into()),
            tone,
        })
    };
    if let Some(news) = guild_news(line) {
        return Some(news);
    }
    if let Some(rest) = line.strip_prefix("Guild > ") {
        if let Some(player) = rest.strip_suffix(" joined.") {
            return event(Notification::LoggedIn, rest, player, Tone::Good);
        }
        // Slow chat, which /guild slow turns on and off.
        let throttle = [
            (" enabled the chat throttle!", Tone::Bad),
            (" disabled the chat throttle!", Tone::Good),
        ]
        .into_iter()
        .find_map(|(marker, tone)| Some((rest.split_once(marker)?.0, tone)));
        if let Some((named, tone)) = throttle {
            let player = skip_bracketed(named).trim();
            return event(Notification::ChatThrottle, rest, player, tone);
        }
        let player = rest.strip_suffix(" left.")?;
        return event(Notification::LoggedOut, rest, player, Tone::Bad);
    }
    let (marker, kind, tone, subject) = NOTIFICATIONS
        .iter()
        .find(|(marker, ..)| line.contains(marker))?;
    let named = match subject {
        Subject::First => line,
        Subject::AfterMarker => &line[line.find(marker)? + marker.len()..],
    };
    let player = skip_bracketed(named).split(' ').next()?;
    event(*kind, line, player, *tone)
}

// Hypixel frames guild news, sometimes in the same chat packet.
fn guild_news(line: &str) -> Option<ChatLine> {
    let news = |text: &str, player: Option<&str>| {
        Some(ChatLine::GuildNotification {
            kind: Notification::News,
            text: text.into(),
            player: player.map(String::from),
            tone: Tone::Good,
        })
    };
    for part in line.lines().map(str::trim) {
        if part.starts_with("The Guild has reached Level ")
            || (part.starts_with("GUILD QUEST TIER ") && part.ends_with(" COMPLETED!"))
        {
            return news(part, None);
        }
        let text = part.strip_prefix("Guild > ").unwrap_or(part);
        if text.contains(" gifted ") && (text.contains(" rank to ") || text.contains(" Days of ")) {
            let giftee = text.rsplit(" to ").next()?.trim_end_matches(['!', ' ']);
            return news(text, Some(giftee));
        }
    }
    None
}

// A private message or party chat, whose text a player chooses.
fn other_chat(line: &str) -> bool {
    ["From ", "To ", "Party > ", "Co-op > "]
        .iter()
        .any(|prefix| {
            line.strip_prefix(prefix)
                .is_some_and(|rest| rest.contains(": "))
        })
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

pub fn parse(line: &str) -> Option<ChatLine> {
    if other_chat(line) {
        return None;
    }
    if let Some(rejection) = rejection(line) {
        return Some(ChatLine::Rejected(rejection));
    }
    if let Some(left) = account_left(line) {
        return Some(left);
    }
    // Hypixel frames a join request with a hint to accept it.
    let request = line
        .lines()
        .map(str::trim)
        .find_map(|part| part.strip_suffix(" has requested to join the Guild!"))
        .filter(|_| !line.contains(':'));
    if let Some(player) = request.and_then(|named| skip_bracketed(named).split(' ').next()) {
        return Some(ChatLine::JoinRequest {
            player: player.into(),
        });
    }
    let invitation = line
        .lines()
        .map(str::trim)
        .find_map(|part| part.split_once(" has invited you to join their guild, "))
        .filter(|_| !line.contains(':'));
    if let Some((inviter, guild)) = invitation {
        let inviter = skip_bracketed(inviter).trim();
        let accept_as = line
            .lines()
            .find_map(|part| {
                part.trim()
                    .strip_prefix("Click here to accept or type /guild accept ")
            })
            .map_or(inviter, |name| name.trim_end_matches('!'));
        return Some(ChatLine::Invitation(Invitation {
            inviter: inviter.into(),
            accept_as: accept_as.into(),
            guild: guild.trim_end_matches('!').into(),
        }));
    }
    if let Some(invitations) = offline_invitations(line) {
        return Some(ChatLine::OfflineInvitations(invitations));
    }
    if let Some(notification) = parse_notification(line) {
        return Some(notification);
    }
    // A player's chat line can contain anything, so it goes before the list lines.
    parse_message(line).or_else(|| parse_list(line).map(ChatLine::List))
}

// As in "...while offline: MyGuild (/guild accept Steve), Other Guild (/guild accept Alex)".
// Guild names and player names hold no parentheses or commas.
fn offline_invitations(line: &str) -> Option<Vec<Invitation>> {
    let list = line.lines().map(str::trim).find_map(|part| {
        part.strip_prefix("You have been invited to these guilds while offline: ")
    })?;
    list.split("), ")
        .map(|entry| {
            let (guild, inviter) = entry.trim_end_matches(')').split_once(" (/guild accept ")?;
            Some(Invitation {
                inviter: inviter.trim().into(),
                accept_as: inviter.trim().into(),
                guild: guild.trim().into(),
            })
        })
        .collect()
}

// What Hypixel shows the bridge account after it leaves its guild.
pub(super) const LEFT_GUILD: &str = "You left the guild!";

// Hypixel writes player names without colons, so a line with one is chat. "You left the
// guild!" would otherwise read as the leave of a player named You. A kick's reason can hold a
// colon, and chat cannot start with the kick's words.
fn account_left(line: &str) -> Option<ChatLine> {
    let chat = line.contains(':');
    line.lines()
        .map(str::trim)
        .find(|part| {
            !chat && *part == LEFT_GUILD
                || part
                    .strip_prefix("You were kicked from the guild by ")
                    .is_some_and(|kicker| !kicker.is_empty())
                // Only the Guild Master's view of a disband is captured. A member's view is
                // assumed to be the same line.
                || !chat
                    && part
                        .strip_suffix(" disbanded the guild.")
                        .is_some_and(|master| !master.is_empty())
        })
        .map(|text| ChatLine::AccountLeft { text: text.into() })
}

fn parse_message(line: &str) -> Option<ChatLine> {
    let (chat, rest) = if let Some(rest) = line.strip_prefix("Guild > ") {
        (Chat::Guild, rest)
    } else {
        (Chat::Officer, line.strip_prefix("Officer > ")?)
    };
    let bracketed = |rest: &str| {
        let (inner, _) = rest.strip_prefix('[')?.split_once(']')?;
        Some((inner.to_string(), line.len() - rest.len()))
    };
    let rank = bracketed(rest);
    let rest = skip_bracketed(rest);
    let (name, rest) = rest.split_at(rest.find([' ', ':'])?);
    let rest = rest.strip_prefix(' ').unwrap_or(rest);
    let tag = bracketed(rest);
    let rest = skip_bracketed(rest);
    // A player cannot type a line break, so a later line is Hypixel's, such as its warning after
    // a message that mentions Discord.
    let message = rest.strip_prefix(": ")?.lines().next().unwrap_or_default();
    if name.is_empty() {
        return None;
    }
    Some(ChatLine::Message {
        chat,
        rank,
        name: name.into(),
        tag,
        message: message.into(),
    })
}

fn skip_bracketed(text: &str) -> &str {
    text.strip_prefix('[')
        .and_then(|inner| inner.split_once(']'))
        .map(|(_, rest)| rest.strip_prefix(' ').unwrap_or(rest))
        .unwrap_or(text)
}
