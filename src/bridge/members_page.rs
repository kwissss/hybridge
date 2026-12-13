use std::collections::HashMap;
use std::num::NonZeroU64;
use std::time::UNIX_EPOCH;

use super::panel_pages::{Area, Control};
use super::panel_view::{Block, Style, button};
use super::{Action, Core};

const PAGE_SIZE: usize = 25;

#[derive(Default)]
pub(super) struct Members {
    // The page that each panel shows, counted from 0.
    pages: HashMap<NonZeroU64, usize>,
    // A page opened, and the member list is on its way.
    reading: bool,
}

impl Core {
    pub(super) fn members_opened(&mut self, panel: NonZeroU64) {
        self.members.pages.insert(panel, 0);
        self.members.reading = true;
        self.query_roster();
    }

    pub(super) fn members_closed(&mut self, panel: NonZeroU64) {
        self.members.pages.remove(&panel);
    }

    pub(super) fn members_control(&mut self, panel: NonZeroU64, action: &str) -> Vec<Action> {
        if let Ok(page) = action.parse() {
            self.members.pages.insert(panel, page);
        }
        vec![]
    }

    // The member list came, or Hypixel did not show it.
    pub(super) fn members_listed(&mut self) -> Vec<Action> {
        self.members.reading = false;
        self.redraw_panels(|area| area == Area::Members)
    }

    pub(super) fn members_page(&self, panel: NonZeroU64) -> Vec<Block> {
        if self.members.reading {
            return vec![Block::Text(
                "## 👥 Members\n-# Reading the member list from Hypixel…".into(),
            )];
        }
        if !self.roster_known() {
            return vec![Block::Text(
                "## 👥 Members\nHypixel did not show the member list. Open the page again.".into(),
            )];
        }
        let ranks = self.roster_ranks();
        // A member who joined after the list has no known rank, so they come last.
        let order = |rank: &Option<String>| {
            rank.as_ref()
                .and_then(|rank| ranks.iter().position(|known| known == rank))
                .unwrap_or(ranks.len())
        };
        let mut members: Vec<&(String, Option<String>)> = self.roster_members().collect();
        members.sort_by_key(|(name, rank)| (order(rank), name.to_ascii_lowercase()));
        let online = members
            .iter()
            .filter(|(name, _)| self.last_seen.online(name))
            .count();
        let pages = members.len().div_ceil(PAGE_SIZE).max(1);
        let page = self
            .members
            .pages
            .get(&panel)
            .copied()
            .unwrap_or(0)
            .min(pages - 1);
        let mut lines = vec![
            "## 👥 Members".to_string(),
            format!("{} members · {online} online now", members.len()),
        ];
        let mut heading = None;
        for (name, rank) in members.iter().skip(page * PAGE_SIZE).take(PAGE_SIZE) {
            if heading != Some(rank) {
                heading = Some(rank);
                lines.push(format!(
                    "**{}**",
                    rank.as_deref().unwrap_or("Rank not known yet")
                ));
            }
            lines.push(self.member_row(name));
        }
        if pages > 1 {
            lines.push(format!("-# Page {} of {pages}", page + 1));
        }
        let mut blocks = vec![Block::Text(lines.join("\n"))];
        let mut row = Vec::new();
        if page > 0 {
            row.push(page_button(panel, page - 1, "Previous"));
        }
        if page + 1 < pages {
            row.push(page_button(panel, page + 1, "Next"));
        }
        if !row.is_empty() {
            blocks.push(Block::Buttons(row));
        }
        blocks
    }

    fn member_row(&self, name: &str) -> String {
        let shown = name.replace('_', "\\_");
        let mut row = if self.last_seen.online(name) {
            format!("🟢 **{shown}** · online now")
        } else {
            match self.last_seen.of_player(name) {
                Some(at) => {
                    let unix = at
                        .duration_since(UNIX_EPOCH)
                        .map_or(0, |since| since.as_secs());
                    format!("⚫ **{shown}** · seen <t:{unix}:R>")
                }
                None => format!("⚫ **{shown}** · not seen yet"),
            }
        };
        if let Some(link) = self.links.of_player(name) {
            row.push_str(&format!(" · <@{}>", link.discord));
        }
        row
    }
}

fn page_button(panel: NonZeroU64, page: usize, label: &str) -> super::PanelButton {
    button(
        panel,
        Control::Page(Area::Members, page.to_string()),
        label,
        Style::Secondary,
    )
}
