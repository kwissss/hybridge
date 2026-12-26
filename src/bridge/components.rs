use std::num::NonZeroU64;

use super::disabled::Feature;
use super::panel_pages::{Area, Control};
use super::panel_view::{Block, Panel, PanelButton, Style, button};
use super::setting_fields::SettingRows;

// Discord allows 5 buttons in a row.
pub const BUTTONS_IN_A_ROW: usize = 5;
// Discord allows 25 options in a select menu, and 25 picks in a menu of roles.
pub(super) const MENU_OPTIONS: usize = 25;
// Discord allows 40 components in a message.
pub(super) const COMPONENTS: usize = 40;
// Discord allows 4000 characters of text in a message with layout components. A byte count is
// never below the character count.
pub(super) const TEXT: usize = 4000;

// The components that the adapter in src/discord/panel_components.rs draws for the blocks.
// Discord counts each one toward COMPONENTS, also those inside a container or a section, so this
// count must change with the adapter's mapping.
fn block_count(blocks: &[Block]) -> usize {
    blocks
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
        .sum()
}

pub fn component_count(panel: &Panel) -> usize {
    // The container around the blocks.
    1 + block_count(&panel.blocks)
}

// What a page draws, in order: its heading first, then blocks, setting rows, and at most one list
// that the panel frame shortens to the room that Discord's limit leaves.
pub(super) struct Parts<'a> {
    blocks: Vec<Block>,
    // The features whose disabled lines the setting rows show.
    disabled: Vec<Feature>,
    // Whether the page's own content shows a problem.
    problem: bool,
    // The list, and its place among the blocks.
    list: Option<(usize, List<'a>)>,
}

// Rows that the page shows as many of as fit, and a line about the rest.
pub(super) struct List<'a> {
    rows: Vec<Block>,
    // The line about the rows from this index on.
    rest: Box<dyn Fn(usize) -> String + 'a>,
}

impl<'a> List<'a> {
    pub(super) fn new(rows: Vec<Block>, rest: impl Fn(usize) -> String + 'a) -> List<'a> {
        List {
            rows,
            rest: Box::new(rest),
        }
    }
}

impl From<Vec<Block>> for Parts<'_> {
    fn from(blocks: Vec<Block>) -> Self {
        Parts {
            blocks,
            disabled: Vec::new(),
            problem: false,
            list: None,
        }
    }
}

impl Extend<Block> for Parts<'_> {
    fn extend<T: IntoIterator<Item = Block>>(&mut self, blocks: T) {
        self.blocks.extend(blocks);
    }
}

impl<'a> Parts<'a> {
    pub(super) fn push(&mut self, block: Block) {
        self.blocks.push(block);
    }

    pub(super) fn settings(&mut self, rows: SettingRows) {
        self.blocks.extend(rows.blocks);
        self.disabled.extend(rows.disabled);
    }

    pub(super) fn list(&mut self, list: List<'a>) {
        debug_assert!(self.list.is_none(), "a page has one list");
        self.list = Some((self.blocks.len(), list));
    }

    // The quote of a problem that the page shows in its own content, which turns the page yellow.
    pub(super) fn mark_problem_and_quote(&mut self, problem: &str) -> String {
        self.problem = true;
        format!("> {problem}")
    }

    pub(super) fn has_problem(&self) -> bool {
        self.problem
    }

    pub(super) fn disabled(&self) -> &[Feature] {
        &self.disabled
    }

    // The blocks with `top` under the heading and `bottom` at the end, and as many of the list's
    // rows as fit while the bottom keeps room for `largest`, its largest form.
    pub(super) fn laid_out(
        self,
        top: Option<Block>,
        bottom: Vec<Block>,
        largest: &[Block],
    ) -> Vec<Block> {
        let mut blocks = self.blocks;
        if let Some((at, list)) = self.list {
            let fixed = Panel {
                color: 0,
                blocks: [&blocks, top.as_slice(), largest].concat(),
            };
            let room = COMPONENTS.saturating_sub(component_count(&fixed));
            let mut rows = list.rows;
            // The line about the rest is one text block.
            let fits = |shown: usize| {
                block_count(&rows[..shown]) + usize::from(shown < rows.len()) <= room
            };
            let shown = (0..=rows.len())
                .rev()
                .find(|&shown| fits(shown))
                .unwrap_or(0);
            if shown < rows.len() {
                rows.truncate(shown);
                rows.push(Block::Text((list.rest)(shown)));
            }
            blocks.splice(at..at, rows);
        }
        if let Some(top) = top {
            blocks.insert(blocks.len().min(1), top);
        }
        blocks.extend(bottom);
        blocks
    }
}

// The text that a page's list rows can take, so the rest of the page, such as its settings, the
// question of a pressed Reset to defaults, and a rank heading that a page repeats, fits beside
// them in Discord's TEXT.
const LIST_TEXT: usize = 3000;

// Short enough to read on a phone, and within a select menu, so a page can offer its rows in one
// menu.
pub(super) const PAGE_ROWS: usize = 20;
const _: () = assert!(PAGE_ROWS <= MENU_OPTIONS);

// A list over pages of at most PAGE_ROWS rows and LIST_TEXT of text.
pub(super) struct Paging {
    page: usize,
    // Where each page starts in the rows, and the end of the last page.
    bounds: Vec<usize>,
}

impl Paging {
    // The pages of rows of these lengths in bytes, and the asked page, or the last one when the
    // list became shorter.
    pub(super) fn new(lengths: impl IntoIterator<Item = usize>, page: usize) -> Paging {
        let mut bounds = vec![0];
        let (mut rows, mut text, mut end) = (0, 0, 0);
        for length in lengths {
            if rows == PAGE_ROWS || (rows > 0 && text + length > LIST_TEXT) {
                bounds.push(end);
                (rows, text) = (0, 0);
            }
            (rows, text, end) = (rows + 1, text + length, end + 1);
        }
        bounds.push(end);
        let pages = bounds.len() - 1;
        Paging {
            page: page.min(pages - 1),
            bounds,
        }
    }

    // The pages of these rows, each with its line break.
    pub(super) fn of_rows(rows: impl IntoIterator<Item = impl AsRef<str>>, page: usize) -> Paging {
        Paging::new(rows.into_iter().map(|row| row.as_ref().len() + 1), page)
    }

    // The number of the shown page, counted from 1.
    pub(super) fn number(&self) -> usize {
        self.page + 1
    }

    pub(super) fn pages(&self) -> usize {
        self.bounds.len() - 1
    }

    pub(super) fn shown<'a, T>(&self, rows: &'a [T]) -> &'a [T] {
        let end = self.bounds[self.page + 1].min(rows.len());
        &rows[self.bounds[self.page].min(end)..end]
    }

    pub(super) fn line(&self) -> Option<String> {
        let pages = self.pages();
        (pages > 1).then(|| format!("-# Page {} of {pages}", self.number()))
    }

    // Previous and Next, which the area's control reads back with turned. Both show on every
    // page of a list longer than one page, so they keep their places, and the one that leads
    // past the list's end is disabled. Their IDs name no page, because Discord fails a press on a
    // button that the message no longer has, such as a second quick press of Next.
    pub(super) fn buttons(&self, panel: NonZeroU64, area: Area) -> Option<Block> {
        let turn = |action: &str, label: &str, disabled: bool| PanelButton {
            disabled,
            ..button(
                panel,
                Control::Page(area, action.into()),
                label,
                Style::Secondary,
            )
        };
        let pages = self.pages();
        (pages > 1).then(|| {
            Block::Buttons(vec![
                turn("prev", "Previous", self.page == 0),
                turn("next", "Next", self.page == pages - 1),
            ])
        })
    }

    // The page that a press of Previous or Next leads to from the shown page.
    pub(super) fn turned(&self, action: &str) -> Option<usize> {
        match action {
            "prev" => Some(self.page.saturating_sub(1)),
            "next" => Some((self.page + 1).min(self.pages() - 1)),
            _ => None,
        }
    }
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

// The grey line that says why a page that needs the member list can't show it.
pub(super) fn missing_list_line(why: &str) -> String {
    format!("-# {why}")
}
