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
        tag: None,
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

// The space after the icon of a log entry.
pub(super) const GAP: &str = "\u{2002}";

// A card of the log channel: the header with its icon or head, the facts, and the small line with
// the player's UUID and the time, `at` seconds after the tests' wall start. Without the list of
// head emojis, an entry about a player has its icon.
pub(super) fn log_card(
    icon: &str,
    header: &str,
    color: u32,
    player: Option<PlayerUuid>,
    facts: &[(&str, &str)],
    at: u64,
) -> Card {
    let time = format!("<t:{}:f>", 1_700_000_000 + at);
    let small = match player {
        Some(uuid) => format!("-# {uuid} · {time}"),
        None => format!("-# {time}"),
    };
    Card::new(
        color,
        None,
        vec![
            format!("{icon}{GAP}**{header}**"),
            facts_section(facts),
            small,
        ],
        Vec::new(),
    )
}

pub(super) fn log_entry(
    icon: &str,
    header: &str,
    color: u32,
    player: Option<PlayerUuid>,
    facts: &[(&str, &str)],
    at: u64,
) -> Action {
    audited(log_card(icon, header, color, player, facts, at))
}

pub(super) fn log_alert(kind: AlertKind, card: Card) -> Action {
    Action::Alert {
        tag: None,
        channel: Some(LOG_CHANNEL),
        kind,
        role: None,
        card,
    }
}

// The entry about a command of the officer with the ID 7 that Hypixel or Hybridge refused.
pub(super) fn refusal_at(
    command: &str,
    reason: &str,
    player: Option<PlayerUuid>,
    at: u64,
) -> Action {
    let facts = [("Command", command), ("By", "<@7>"), ("Reason", reason)];
    log_entry("❌", "Command refused", RED, player, &facts, at)
}

// The alert about the officer with the ID 7, such as for a limit of `3 kicks`.
pub(super) fn limit_alert(
    command: &str,
    limit: &str,
    player: Option<PlayerUuid>,
    at: u64,
) -> Action {
    let limit = format!("{limit} in 24 hours");
    let facts = [
        ("Command", command),
        ("By", "<@7>"),
        ("Limit", limit.as_str()),
    ];
    let card = log_card("❌", "Daily limit reached", RED, player, &facts, at);
    log_alert(AlertKind::DailyLimit, card)
}

// The alert about the banned player with Steve's UUID.
pub(super) fn banned_alert(kind: AlertKind, player: &str, reason: &str, at: u64) -> Action {
    let to_do = "Ask the Guild Master to add the Kick Members permission to the bridge account's rank. Or ask a member with Change ranks to move the bridge account to a rank that has it.";
    let mut facts = vec![("Player", player), ("Reason of the ban", reason)];
    if kind == AlertKind::BannedJoinNotKicked {
        facts.push(("What to do", to_do));
    }
    let card = log_card(
        "🚫",
        "Banned player in the guild",
        RED,
        Some(STEVE),
        &facts,
        at,
    );
    log_alert(kind, card)
}

pub(super) fn unchecked_alert(player: &str, error: &str) -> Action {
    let to_do = "Look for the player under Bans in /config. If they are banned, kick them.";
    let facts = [("Player", player), ("Error", error), ("What to do", to_do)];
    let card = log_card("❌", "Ban check failed", RED, None, &facts, 2);
    log_alert(AlertKind::BanCheckFailed, card)
}

// The link message or the sign-up message that Discord did not take.
pub(super) fn not_posted(kind: AlertKind, header: &str, channel: u64, at: u64) -> Action {
    let channel = format!("<#{channel}>");
    let to_do = "Check that the bot can view and post in that channel.";
    let facts = [("Channel", channel.as_str()), ("What to do", to_do)];
    log_alert(kind, log_card("❌", header, RED, None, &facts, at))
}

// The same message once it is up without an ID.
pub(super) fn not_updatable(
    kind: AlertKind,
    icon: &str,
    header: &str,
    channel: u64,
    at: u64,
) -> Action {
    let channel = format!("<#{channel}>");
    let to_do = "Delete the message. Hybridge posts a new one at the next restart.";
    let facts = [("Channel", channel.as_str()), ("What to do", to_do)];
    log_alert(kind, log_card(icon, header, YELLOW, None, &facts, at))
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

// The command and the reason of each entry, for tables of refusals.
pub(super) fn entry_refusals(actions: &[Action]) -> Vec<(String, String)> {
    (actions.iter())
        .filter_map(|action| match action {
            Action::Audit { card, .. } => Some(facts_of(card)),
            _ => None,
        })
        .map(|facts| match &facts[..] {
            [(_, command), _, (_, reason)] => (command.clone(), reason.clone()),
            _ => panic!("{facts:?}"),
        })
        .collect()
}

// The header and the facts of each entry, without its small line.
pub(super) fn entry_texts(actions: &[Action]) -> Vec<String> {
    (actions.iter())
        .filter_map(|action| match action {
            Action::Audit { card, .. } => Some(card.sections[..2].join("\n")),
            _ => None,
        })
        .collect()
}

// The text under the title of a card from `titled`, or the first section of a card without one.
pub(super) fn card_text(card: &Card) -> String {
    let first = card.sections.first().map_or("", String::as_str);
    match first.split_once('\n') {
        Some((title, text)) if title.starts_with("**") && title.ends_with("**") => text.into(),
        _ if first.starts_with("**") && first.ends_with("**") => String::new(),
        _ => first.into(),
    }
}

// The text of a card without a title, where a line of dashes stands for a divider.
pub(super) fn whole_text(card: &Card) -> String {
    card.sections.join("\n---\n")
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

pub(super) fn untitled(text: &str, color: u32) -> Card {
    Card::new(color, None, vec![text.into()], Vec::new())
}

// A card with these sections, each after a divider.
pub(super) fn sectioned(sections: &[&str], color: u32) -> Card {
    Card {
        sections: sections.iter().map(ToString::to_string).collect(),
        ..notification("", color)
    }
}

// The card of /status with both sides connected.
pub(super) fn status_card(uptime: &str, waiting: &str) -> Card {
    let facts = format!(
        "**Hypixel** · connected\n**Discord** · connected\n**Uptime** · {uptime}\n**Version** · {VERSION}{waiting}"
    );
    sectioned(&["### Status", &facts], GREEN)
}

pub(super) fn answer(title: &str, text: &str, color: u32) -> Card {
    titled(title, text, color, &[])
}

// An answer without a title, one text for each section.
pub(super) fn refused_card(text: &str) -> Card {
    sectioned(&[&format!("❌\u{2002}{text}")], RED)
}

pub(super) fn too_soon(command: &str) -> Card {
    let text = format!("⏳\u{2002}Wait a few seconds before you use `/{command}` again.");
    sectioned(&[&text], YELLOW)
}

pub(super) fn not_connected(command: &str) -> Card {
    let text =
        format!("❌\u{2002}Hybridge isn't connected to Hypixel, so `/{command}` didn't run.");
    let again = "-# Run it again once the bridge is back online.";
    sectioned(&[&text, again], RED)
}

// The text of a card without its dividers.
pub(super) fn shown_text(card: &Card) -> String {
    card.sections.join("\n")
}
