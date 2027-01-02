use super::chat_line::Notification;
use super::commands::moderation::Credit;
use super::directory::valid_player_name;
use super::discord_text::OutsideText;
use super::head_places::{awaited_head_place, head_place};
use super::held_posts::HeadWait;
use super::line_parser::skip_bracketed;
use super::mute_sync::length;
use super::{Card, Core};

// A player has the Hypixel rank before the name, as in "[VIP] Steve", when they have one.
#[derive(Clone, Copy)]
enum Part<'a> {
    // The player whom the notification is about.
    About(&'a str),
    // The player who did it.
    By(&'a str),
    Plain(&'a str),
    Bold(&'a str),
}

use Part::{About, Bold, By, Plain};

impl Core {
    // The notification with its heads and its bold part. None for a kind that keeps Hypixel's words,
    // and for a line in a form that the bridge cannot take apart.
    pub(super) fn notification_in_parts(
        &self,
        kind: Notification,
        line: &str,
        officer: Option<&Credit>,
        waits: Option<&HeadWait>,
        color: u32,
    ) -> Option<Card> {
        let parts = parts(kind, line)?;
        let about = parts.iter().position(|part| matches!(part, About(_)));
        // The bridge looks up the player whom the line is about, or else the one who did it. Only
        // at the start of the card can the post wait for the head of that player.
        let first = about.is_none_or(|at| at == 0);
        let mut text = String::new();
        for part in &parts {
            text += &match *part {
                About(player) => {
                    let head = match waits {
                        _ if first => String::new(),
                        Some(HeadWait::Notification(_)) => awaited_head_place(),
                        Some(HeadWait::Emoji(uuid)) => head_place(Some(*uuid)),
                        _ => String::new(),
                    };
                    format!("{head}**{}**", OutsideText::from(player))
                }
                By(player) => self.actor(player, officer, about.is_some())?,
                Plain(text) => OutsideText::from(text).to_string(),
                Bold(text) => format!("**{}**", OutsideText::from(text)),
            };
        }
        // Hypixel names nobody who promoted or demoted the player.
        if let Some(officer) = officer
            && !parts.iter().any(|part| matches!(part, By(_)))
        {
            text += &format!(" by {}", OutsideText::from(&officer.label));
        }
        Some(Card {
            waits: (waits.cloned())
                .filter(|waits| first || matches!(waits, HeadWait::Notification(_))),
            ..Card::new(color, None, vec![text], Vec::new())
        })
    }

    // An officer on Discord stands in place of the bridge account and its rank.
    fn actor(&self, player: &str, officer: Option<&Credit>, with_head: bool) -> Option<String> {
        let name = skip_bracketed(player);
        let Some(officer) = officer else {
            let head = head_place(with_head.then(|| self.uuid_of(name)).flatten());
            return Some(format!("{head}{}", OutsideText::from(player)));
        };
        (self.bridge_account.name()?.plain() == name)
            .then(|| OutsideText::from(&officer.label).to_string())
    }
}

fn parts(kind: Notification, line: &str) -> Option<Vec<Part<'_>>> {
    // Hypixel can send more lines in one packet.
    if line.contains('\n') {
        return None;
    }
    let parts = match kind {
        Notification::Promoted => rank_change(line, " was promoted from ")?,
        Notification::Demoted => rank_change(line, " was demoted from ")?,
        Notification::LeftGuild => {
            let player = line.strip_suffix(" left the guild!")?;
            vec![About(player), Plain(" left the guild!")]
        }
        Notification::Kicked => {
            let (player, by) = line.split_once(" was kicked from the guild by ")?;
            vec![
                About(player),
                Plain(" was kicked from the guild by "),
                By(by.strip_suffix('!')?),
                Plain("!"),
            ]
        }
        Notification::Muted => {
            let (by, rest) = line.split_once(" has muted ")?;
            let (player, time) = rest.split_once(" for ")?;
            length(time)?;
            vec![
                By(by),
                Plain(" muted "),
                About(player),
                Plain(" for "),
                Plain(time),
            ]
        }
        Notification::Unmuted => {
            let (by, player) = line.split_once(" has unmuted ")?;
            vec![By(by), Plain(" unmuted "), About(player)]
        }
        Notification::GuildChatMuted => {
            let (by, time) = line.split_once(" has muted the guild chat for ")?;
            length(time)?;
            vec![By(by), Plain(" muted the guild chat for "), Bold(time)]
        }
        Notification::GuildChatUnmuted => {
            let by = line.strip_suffix(" has unmuted the guild chat!")?;
            vec![By(by), Plain(" unmuted the guild chat")]
        }
        Notification::Transferred => {
            let (by, player) = line.split_once(" transferred Guild Master rank to ")?;
            vec![
                By(by),
                Plain(" transferred Guild Master rank to "),
                About(player),
            ]
        }
        Notification::ChatThrottle => slow_chat(line)?,
        Notification::News => news(line)?,
        Notification::LoggedIn | Notification::LoggedOut | Notification::JoinedGuild => {
            return None;
        }
    };
    (parts.iter())
        .all(|part| match part {
            About(player) | By(player) => valid_player_name(skip_bracketed(player)),
            Plain(_) | Bold(_) => true,
        })
        .then_some(parts)
}

fn rank_change<'a>(line: &'a str, marker: &str) -> Option<Vec<Part<'a>>> {
    let (player, ranks) = line.split_once(marker)?;
    ranks.split_once(" to ")?;
    Some(vec![About(player), Plain(&line[player.len()..])])
}

fn slow_chat(line: &str) -> Option<Vec<Part<'_>>> {
    if let Some(by) = line.strip_suffix(" disabled the chat throttle!") {
        return Some(vec![By(by), Plain(" turned off slow chat")]);
    }
    let (by, time) =
        line.split_once(" enabled the chat throttle! You can only send messages every ")?;
    let (number, unit) = time.split_once(' ')?;
    let known = is_number(number) && ["second", "seconds", "minute", "minutes"].contains(&unit);
    known.then(|| {
        vec![
            By(by),
            Plain(" turned on slow chat: one message every "),
            Bold(time),
        ]
    })
}

fn news(line: &str) -> Option<Vec<Part<'_>>> {
    let number = |start, end| {
        (line.strip_prefix(start)?.strip_suffix(end)).filter(|number| is_number(number))
    };
    if let Some(level) = number("The Guild has reached Level ", "!") {
        return Some(vec![
            Plain("The guild has reached level "),
            Bold(level),
            Plain("!"),
        ]);
    }
    if let Some(tier) = number("GUILD QUEST TIER ", " COMPLETED!") {
        return Some(vec![
            Plain("Guild quest tier "),
            Bold(tier),
            Plain(" completed!"),
        ]);
    }
    let (by, _) = line.split_once(" gifted ")?;
    let (gift, player) = line.strip_suffix('!')?.rsplit_once(" to ")?;
    Some(vec![
        By(by),
        Plain(gift.get(by.len()..)?),
        Plain(" to "),
        About(player),
        Plain("!"),
    ])
}

fn is_number(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit())
}
