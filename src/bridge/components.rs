use std::num::NonZeroU64;

use super::panel_pages::{Area, Control};
use super::panel_view::{Block, Style, button};

// Discord allows 5 buttons in a row.
pub const BUTTONS_IN_A_ROW: usize = 5;
// Discord allows 25 options in a select menu, and 25 picks in a menu of roles.
pub(super) const MENU_OPTIONS: usize = 25;
// Discord allows 40 components in a message, and a section with its button takes 3.
pub(super) const SECTIONS: usize = 8;
#[cfg(test)]
pub(super) const COMPONENTS: usize = 40;
// Discord allows 4000 characters of text in a message with layout components. A byte count is
// never below the character count.
const TEXT: usize = 4000;

// The components that the adapter in src/discord/panel_components.rs draws for the panel. Discord counts
// each one toward COMPONENTS, also those inside a container or a section, so this count must
// change with the adapter's mapping.
#[cfg(test)]
pub(super) fn component_count(panel: &super::Panel) -> usize {
    let blocks: usize = panel
        .blocks
        .iter()
        .map(|block| match block {
            // A section with the text and the avatar's thumbnail.
            Block::Header {
                avatar: Some(_), ..
            } => 3,
            Block::Header { avatar: None, .. } | Block::Text(_) | Block::Divider { .. } => 1,
            // A section with the text and the button.
            Block::Section { .. } => 3,
            // An action row with its buttons, or with its menu.
            Block::Buttons(buttons) => 1 + buttons.len(),
            Block::Select(_) => 2,
        })
        .sum();
    // The container around the blocks.
    1 + blocks
}

// A list over pages as long as a select menu, so a page can offer its rows in one menu.
pub(super) struct Paging {
    page: usize,
    pages: usize,
}

impl Paging {
    // The asked page, or the last one when the list became shorter.
    pub(super) fn new(rows: usize, page: usize) -> Paging {
        let pages = rows.div_ceil(MENU_OPTIONS).max(1);
        Paging {
            page: page.min(pages - 1),
            pages,
        }
    }

    pub(super) fn shown<'a, T>(&self, rows: &'a [T]) -> &'a [T] {
        let start = (self.page * MENU_OPTIONS).min(rows.len());
        &rows[start..(start + MENU_OPTIONS).min(rows.len())]
    }

    pub(super) fn line(&self) -> Option<String> {
        (self.pages > 1).then(|| format!("-# Page {} of {}", self.page + 1, self.pages))
    }

    // Previous and Next, which the area's control reads back with turned.
    pub(super) fn buttons(&self, panel: NonZeroU64, area: Area) -> Option<Block> {
        let turn = |page: usize, label: &str| {
            button(
                panel,
                Control::Page(area, format!("page:{page}")),
                label,
                Style::Secondary,
            )
        };
        let mut row = Vec::new();
        if self.page > 0 {
            row.push(turn(self.page - 1, "Previous"));
        }
        if self.page + 1 < self.pages {
            row.push(turn(self.page + 1, "Next"));
        }
        (!row.is_empty()).then_some(Block::Buttons(row))
    }
}

// The page that a Previous or Next button asks for.
pub(super) fn turned(action: &str) -> Option<usize> {
    action.strip_prefix("page:")?.parse().ok()
}

// A section for each of the first `shown` rows, and a line about the rest.
pub(super) fn sections<T>(
    rows: &[T],
    shown: usize,
    section: impl Fn(usize, &T) -> Block,
    rest: impl FnOnce(&[T]) -> String,
) -> Vec<Block> {
    let mut blocks: Vec<Block> = rows
        .iter()
        .take(shown)
        .enumerate()
        .map(|(index, row)| section(index, row))
        .collect();
    if rows.len() > shown {
        blocks.push(Block::Text(rest(&rows[shown..])));
    }
    blocks
}

// Each group's items under its heading, as many as fit in one message after the `used`
// characters of text, and a line about the rest.
pub(super) fn grouped(groups: &[(String, Vec<String>)], used: usize) -> String {
    let total: usize = groups.iter().map(|(_, items)| items.len()).sum();
    let room = TEXT.saturating_sub(used + format!("\nand {total} more.").len());
    let mut text = String::new();
    let mut shown = 0;
    'groups: for (heading, items) in groups {
        let start = if text.is_empty() { "" } else { "\n" };
        if text.len() + start.len() + heading.len() > room {
            break;
        }
        text.push_str(start);
        text.push_str(heading);
        for (index, item) in items.iter().enumerate() {
            let before = if index == 0 { "\n" } else { ", " };
            if text.len() + before.len() + item.len() > room {
                break 'groups;
            }
            text.push_str(before);
            text.push_str(item);
            shown += 1;
        }
    }
    if shown < total {
        text.push_str(&format!("\nand {} more.", total - shown));
    }
    text
}
