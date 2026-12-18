// The cards that the tests expect, and readers of the cards that come back.
use super::*;

pub(super) fn notice(text: &str, color: u32) -> Action {
    card_to(GUILD_CHANNEL, titled(text, "", color, &[]))
}

pub(super) fn alert(text: &str, color: u32) -> Action {
    Action::Alert {
        channel: Some(LOG_CHANNEL),
        card: Card {
            color,
            head: None,
            head_uuid: None,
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
        color,
        head: None,
        head_uuid: None,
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

// A card whose head the player directory can find by UUID.
pub(super) fn with_uuid(card: Card, uuid: &str) -> Card {
    Card {
        head_uuid: Some(uuid.into()),
        ..card
    }
}

pub(super) fn notification(text: &str, player: &str, color: u32) -> Card {
    Card {
        color,
        head: (!player.is_empty()).then(|| player.into()),
        head_uuid: None,
        sections: vec![format!("**{}**", text.replace('_', "\\_"))],
        buttons: Vec::new(),
    }
}
