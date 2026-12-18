use std::num::NonZeroU64;

use super::panel_pages::{Area, Control};
use super::panel_view::{Block, Style, button};

// Discord allows 5 buttons in a row.
pub const BUTTONS_IN_A_ROW: usize = 5;
// Discord allows 25 options in a select menu, and 25 picks in a menu of roles.
pub(super) const MENU_OPTIONS: usize = 25;
// Discord allows 40 components in a message, and a section with its button takes 3.
const SECTIONS: usize = 8;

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

// A section for each row that fits in the message, and a line about the rest.
pub(super) fn sections<T>(
    rows: &[T],
    section: impl Fn(usize, &T) -> Block,
    rest: impl FnOnce(&[T]) -> String,
) -> Vec<Block> {
    let mut blocks: Vec<Block> = rows
        .iter()
        .take(SECTIONS)
        .enumerate()
        .map(|(index, row)| section(index, row))
        .collect();
    if rows.len() > SECTIONS {
        blocks.push(Block::Text(rest(&rows[SECTIONS..])));
    }
    blocks
}
