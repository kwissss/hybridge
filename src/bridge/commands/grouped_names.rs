// The look that /online, /list, and /help share: groups of names, each under its heading.
use crate::bridge::Card;
use crate::bridge::cards::GREEN;
use crate::bridge::components::TEXT;
use crate::bridge::discord_text::OutsideText;

pub(super) struct Group {
    heading: String,
    names: Vec<String>,
}

impl Group {
    pub(super) fn new(title: &str, names: Vec<String>) -> Self {
        Self {
            heading: format!("**{title}**"),
            names,
        }
    }

    pub(super) fn counted(title: &str, names: Vec<String>) -> Self {
        Self {
            heading: format!("**{title}** · {}", names.len()),
            names,
        }
    }
}

fn first(groups: &[Group], count: usize) -> String {
    let mut left = count;
    let mut texts = Vec::new();
    for group in groups {
        let shown = &group.names[..group.names.len().min(left)];
        left -= shown.len();
        if !shown.is_empty() {
            texts.push(format!("{}\n{}", group.heading, shown.join(" · ")));
        }
    }
    texts.join("\n\n")
}

pub(super) fn all_names(groups: &[Group]) -> String {
    first(groups, usize::MAX)
}

fn fits(text: &str, room: usize) -> bool {
    text.chars().count() <= room
}

fn names_within(groups: &[Group], room: usize) -> String {
    let whole = all_names(groups);
    if fits(&whole, room) {
        return whole;
    }
    let total = groups.iter().map(|group| group.names.len()).sum();
    (0..total)
        .rev()
        .map(|shown| format!("{}\nand {} more.", first(groups, shown), total - shown))
        .find(|text| fits(text, room))
        .unwrap_or_default()
}

// The guild's members by rank. `unmarked` has the names without the dot and the bold, for a card
// that has no room for them.
pub(super) fn members_card(
    title: String,
    groups: &[Group],
    unmarked: Option<&[Group]>,
    guild: Option<&OutsideText>,
    number: &str,
) -> Card {
    let small = match guild {
        Some(guild) => format!("-# {guild} · {number}"),
        None => format!("-# {number}"),
    };
    let room = TEXT.saturating_sub(title.chars().count() + small.chars().count());
    let names = match unmarked {
        Some(unmarked) if !fits(&all_names(groups), room) => names_within(unmarked, room),
        _ => names_within(groups, room),
    };
    let sections = [title, names, small];
    let sections = sections.into_iter().filter(|text| !text.is_empty());
    Card::new(GREEN, None, sections.collect(), Vec::new())
}
