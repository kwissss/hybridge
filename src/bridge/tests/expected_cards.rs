// The cards that the tests expect, and readers of the cards that come back.
use super::*;

// A line at this many seconds after the wall clock of settings().
pub(super) fn notice_line(seconds: u64, text: &str) -> String {
    let time = 1_700_000_000 + seconds;
    format!("-# <t:{time}:t>\u{2002}{text}")
}

pub(super) fn notice_card(lines: &[String]) -> Card {
    Card {
        color: None,
        ..Card::new(GREEN, None, vec![lines.join("\n")], Vec::new())
    }
}

pub(super) fn notice(seconds: u64, text: &str) -> Action {
    card_to(GUILD_CHANNEL, notice_card(&[notice_line(seconds, text)]))
}

pub(super) fn offline(seconds: u64) -> Action {
    notice(seconds, "⚫\u{2002}Bridge is offline.")
}

pub(super) fn read_newest() -> Action {
    Action::ReadNewestMessage {
        channel: GUILD_CHANNEL,
    }
}

pub(super) fn alert(kind: AlertKind, text: &str, color: u32) -> Action {
    Action::Alert {
        channel: Some(LOG_CHANNEL),
        kind,
        card: Card {
            footnote: None,
            spaced: false,
            color: Some(color),
            head: None,
            waits: None,
            sections: vec![text.into()],
            buttons: Vec::new(),
        },
    }
}

pub(super) fn audited(card: Card) -> Action {
    Action::Audit {
        channel: Some(LOG_CHANNEL),
        card,
    }
}

// An audit entry in one section beside the player's head: the title, the text, a labeled line
// for each fact, and the footer with the player's UUID and the time, `at` seconds after the
// tests' wall start.
pub(super) fn entry_at(
    title: &str,
    text: &str,
    color: u32,
    player: Option<PlayerUuid>,
    facts: &[(&str, &str)],
    at: u64,
) -> Action {
    let mut lines = vec![format!("**{title}**")];
    if !text.is_empty() {
        lines.push(text.into());
    }
    lines.extend(
        facts
            .iter()
            .map(|(label, value)| format!("**{label}:** {value}")),
    );
    let time = format!("<t:{}:f>", 1_700_000_000 + at);
    lines.push(match player {
        Some(uuid) => format!("-# {uuid} · {time}"),
        None => format!("-# {time}"),
    });
    audited(Card {
        footnote: None,
        spaced: false,
        color: Some(color),
        head: player.map(CardHead::Thumbnail),
        waits: None,
        sections: vec![lines.join("\n")],
        buttons: Vec::new(),
    })
}

// An audit entry 2 seconds after the start, when the ready core takes its first command.
pub(super) fn entry(
    title: &str,
    text: &str,
    color: u32,
    player: Option<PlayerUuid>,
    facts: &[(&str, &str)],
) -> Action {
    entry_at(title, text, color, player, facts, 2)
}

pub(super) fn card_to(channel: NonZeroU64, card: Card) -> Action {
    Action::PostCard { channel, card }
}

// A note, answer, or audit entry of the bridge: the title in bold over the text, and below it
// one line for each fact.
pub(super) fn titled(title: &str, text: &str, color: u32, facts: &[(&str, &str)]) -> Card {
    let mut sections = vec![if text.is_empty() {
        format!("**{title}**")
    } else {
        format!("**{title}**\n{text}")
    }];
    if !facts.is_empty() {
        sections.push(facts_section(facts));
    }
    Card {
        footnote: None,
        spaced: false,
        color: Some(color),
        head: None,
        waits: None,
        sections,
        buttons: Vec::new(),
    }
}

pub(super) fn facts_section(facts: &[(&str, &str)]) -> String {
    let lines: Vec<String> = facts
        .iter()
        .map(|(name, value)| {
            if value.contains('\n') {
                format!("**{name}**\n{value}")
            } else {
                format!("**{name}** · {value}")
            }
        })
        .collect();
    lines.join("\n")
}

// The title and the first line under it of each audit entry, for tables of refusals.
pub(super) fn entry_refusals(actions: &[Action]) -> Vec<(String, String)> {
    actions
        .iter()
        .filter_map(|action| match action {
            Action::Audit { card, .. } => {
                let mut lines = card.sections.first()?.lines();
                let title = lines.next()?.trim_matches('*').to_string();
                Some((title, lines.next().unwrap_or_default().to_string()))
            }
            _ => None,
        })
        .collect()
}

// The text under the title of a card from `titled`.
pub(super) fn card_text(card: &Card) -> String {
    let first = card.sections.first().map_or("", String::as_str);
    first.split_once('\n').map_or("", |(_, text)| text).into()
}

// The facts of a card from `titled`, read back from their lines.
pub(super) fn facts_of(card: &Card) -> Vec<(String, String)> {
    let mut facts: Vec<(String, String)> = Vec::new();
    for line in card.sections.get(1).map_or("", String::as_str).lines() {
        let named = line
            .strip_prefix("**")
            .and_then(|rest| rest.split_once("**"));
        match (named, facts.last_mut()) {
            (Some((name, value)), _) => {
                let value = value.strip_prefix(" · ").unwrap_or_default();
                facts.push((name.into(), value.into()));
            }
            (None, Some((_, value))) => {
                if !value.is_empty() {
                    value.push('\n');
                }
                value.push_str(line);
            }
            (None, None) => {}
        }
    }
    facts
}

// Without the list of head emojis, a notification shows no head.
pub(super) fn notification(text: &str, color: u32) -> Card {
    Card {
        footnote: None,
        spaced: false,
        color: Some(color),
        head: None,
        waits: None,
        sections: vec![format!("**{}**", text.replace('_', "\\_"))],
        buttons: Vec::new(),
    }
}

// A login notice in small text, such as "Steve joined.", with the name in bold.
pub(super) fn login_card(head: &str, player: &str, event: &str, color: u32) -> Card {
    Card {
        sections: vec![format!("-# {head}**{player}** {event}")],
        ..notification("", color)
    }
}
