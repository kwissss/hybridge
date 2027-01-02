// The cards that the tests expect, and readers of the cards that come back.
use super::*;

pub(super) fn notice(text: &str) -> Action {
    let card = Card {
        color: None,
        ..Card::new(GREEN, None, vec![text.into()], Vec::new())
    };
    card_to(GUILD_CHANNEL, card)
}

pub(super) fn alert(kind: AlertKind, text: &str, color: u32) -> Action {
    Action::Alert {
        channel: Some(LOG_CHANNEL),
        kind,
        role: None,
        card: Card {
            footnote: None,
            spaced: false,
            undivided_buttons: false,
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
        undivided_buttons: false,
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
        undivided_buttons: false,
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
    if let Some(refusal) = first.strip_prefix("❌\u{2002}") {
        return refusal.into();
    }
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
        undivided_buttons: false,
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

// A relayed line in the look of the tests' settings: the name without the rank or the head.
pub(super) fn said_card(name: &str, color: u32, lines: &[&str]) -> Card {
    Card {
        color: Some(color),
        head: None,
        waits: None,
        sections: vec![
            format!("**{}**", name.replace('_', "\\_")),
            lines.join("\n"),
        ],
        buttons: Vec::new(),
        footnote: None,
        spaced: true,
        undivided_buttons: false,
    }
}

pub(super) fn line_card_to(channel: NonZeroU64, card: Card) -> Action {
    Action::PostChat(ChatPost {
        channel,
        lines: RelayedLines::Card(card),
        pings: Vec::new(),
        relayed: Vec::new(),
    })
}

// A post of chat lines from the game, which count for the metric of relayed messages.
pub(super) fn chat_post(channel: NonZeroU64, card: Card, chat: Chat, messages: u32) -> Action {
    untagged_post(Post::Chat(ChatPost {
        channel,
        lines: RelayedLines::Card(card),
        pings: Vec::new(),
        relayed: vec![Relayed { chat, messages }],
    }))
}

pub(super) fn join_card(section: &str) -> Action {
    Action::PostCard {
        channel: GUILD_CHANNEL,
        card: Card {
            footnote: None,
            spaced: false,
            undivided_buttons: false,
            color: Some(GREEN),
            head: None,
            waits: None,
            sections: vec![section.into()],
            buttons: Vec::new(),
        },
    }
}

// A card whose player the player directory knows, so it shows the player's head large.
pub(super) fn known(mut action: Action, uuid: PlayerUuid) -> Action {
    match &mut action {
        Action::PostCard { card, .. }
        | Action::Post {
            post: Post::Card { card, .. },
            ..
        }
        | Action::EditMessage { card, .. }
        | Action::DirectMessage { card, .. }
        | Action::Respond {
            response: Response::UpdateCard(card) | Response::PrivateCard(card),
            ..
        } => card.head = Some(CardHead::Thumbnail(uuid)),
        _ => panic!("{action:?} has no card"),
    }
    action
}

// The card for the line "[VIP] Steve joined the guild!".
pub(super) fn steve_joined() -> Action {
    join_card("### 👋 [VIP] Steve joined the guild!")
}

pub(super) fn reply(token: &str, card: Card, ephemeral: bool) -> Action {
    Action::Respond {
        interaction: interaction(token),
        response: if ephemeral {
            Response::PrivateCard(card)
        } else {
            Response::Card(card)
        },
    }
}

pub(super) fn answer(title: &str, text: &str, color: u32) -> Card {
    titled(title, text, color, &[])
}

// An answer without a title, one text for each section.
pub(super) fn untitled(color: u32, sections: &[&str]) -> Card {
    Card {
        sections: sections.iter().map(|&section| section.into()).collect(),
        ..notification("", color)
    }
}

pub(super) fn refused_card(text: &str) -> Card {
    untitled(RED, &[&format!("❌\u{2002}{text}")])
}

pub(super) fn too_soon(command: &str) -> Card {
    let text = format!("⏳\u{2002}Wait a few seconds before you use `/{command}` again.");
    untitled(YELLOW, &[&text])
}

pub(super) fn not_connected(command: &str) -> Card {
    let text =
        format!("❌\u{2002}Hybridge isn't connected to Hypixel, so `/{command}` didn't run.");
    let again = "-# Run it again once the bridge is back online.";
    untitled(RED, &[&text, again])
}

// The text of a card without its dividers.
pub(super) fn shown_text(card: &Card) -> String {
    card.sections.join("\n")
}
