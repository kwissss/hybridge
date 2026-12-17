use std::collections::{HashMap, HashSet};
use std::num::NonZeroU64;
use std::time::Instant;

use super::embeds::{escaped, unix};
use super::guild_api::ApiMembers;
use super::lookups::UuidUse;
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
    guild: Guild,
    // By lowercase name.
    uuids: HashMap<String, String>,
    // Lowercase names whose UUIDs Mojang has yet to give.
    naming: HashSet<String>,
}

// The guild as the Hypixel API shows it.
#[derive(Default)]
enum Guild {
    // No API key.
    #[default]
    Off,
    Reading,
    Read(Result<ApiMembers, String>),
}

impl Core {
    // Hypixel's API policy allows guild activity tracking only at a slow rate, so only an
    // opening reads the guild, never a timer.
    pub(super) fn members_opened(&mut self, panel: NonZeroU64, now: Instant) -> Vec<Action> {
        self.members.pages.insert(panel, 0);
        self.members.reading = true;
        self.query_roster();
        let account = self.bridge_account.name().map(String::from);
        let Some(account) = account.filter(|_| self.settings.lookups) else {
            self.members.guild = Guild::Off;
            return vec![];
        };
        self.members.guild = Guild::Reading;
        let outcomes = self.lookups.guild(account, now);
        self.lookup_outcomes(outcomes, now)
    }

    pub(super) fn members_guild_read(
        &mut self,
        members: Result<ApiMembers, String>,
    ) -> Vec<Action> {
        self.members.guild = Guild::Read(members);
        self.members_settled()
    }

    // On success, the player is Mojang's spelling of the name.
    pub(super) fn member_named(
        &mut self,
        player: &str,
        uuid: Result<String, String>,
    ) -> Vec<Action> {
        let key = player.to_ascii_lowercase();
        if !self.members.naming.remove(&key) {
            return vec![];
        }
        if let Ok(uuid) = uuid {
            self.members.uuids.insert(key, uuid);
        }
        self.members_settled()
    }

    // One redraw once the member list, the guild, and the UUIDs are all in.
    fn members_settled(&mut self) -> Vec<Action> {
        if self.members.reading
            || !self.members.naming.is_empty()
            || matches!(self.members.guild, Guild::Reading)
        {
            return vec![];
        }
        self.redraw_panels(|area| area == Area::Members)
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
    pub(super) fn members_listed(&mut self, now: Instant) -> Vec<Action> {
        let mut actions = Vec::new();
        if self.members.reading && !matches!(self.members.guild, Guild::Off) {
            let names: Vec<String> = self
                .roster_members()
                .map(|(name, _)| name.clone())
                .collect();
            self.members
                .naming
                .extend(names.iter().map(|name| name.to_ascii_lowercase()));
            for name in names {
                let outcomes = self.lookups.find_uuid(name, UuidUse::MembersPage, now);
                actions.extend(self.lookup_outcomes(outcomes, now));
            }
        }
        self.members.reading = false;
        actions.extend(self.redraw_panels(|area| area == Area::Members));
        actions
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
        match &self.members.guild {
            Guild::Reading => lines.push("-# Reading guild experience from the Hypixel API…".into()),
            Guild::Read(Err(_)) => lines.push(
                "-# The Hypixel API did not answer, so guild experience and join dates are missing."
                    .into(),
            ),
            _ => {}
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
        let shown = escaped(name);
        let mut row = if self.last_seen.online(name) {
            format!("🟢 **{shown}** · online now")
        } else {
            match self.last_seen.of_player(name) {
                Some(at) => format!("⚫ **{shown}** · seen <t:{}:R>", unix(at)),
                None => format!("⚫ **{shown}** · not seen yet"),
            }
        };
        if let Some(link) = self.links.of_player(name) {
            row.push_str(&format!(" · <@{}>", link.discord));
        }
        if let Guild::Read(Ok(members)) = &self.members.guild
            && let Some(member) = self
                .members
                .uuids
                .get(&name.to_ascii_lowercase())
                .and_then(|uuid| members.get(uuid))
        {
            row.push_str(&format!(
                " · {} guild experience in 7 days · joined <t:{}:D>",
                grouped(member.experience),
                unix(member.joined)
            ));
        }
        row
    }
}

// 12345 reads as 12,345.
fn grouped(number: u64) -> String {
    let digits = number.to_string();
    let mut out = String::new();
    for (at, digit) in digits.chars().enumerate() {
        if at > 0 && (digits.len() - at) % 3 == 0 {
            out.push(',');
        }
        out.push(digit);
    }
    out
}

fn page_button(panel: NonZeroU64, page: usize, label: &str) -> super::PanelButton {
    button(
        panel,
        Control::Page(Area::Members, page.to_string()),
        label,
        Style::Secondary,
    )
}
