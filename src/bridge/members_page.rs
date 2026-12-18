use std::collections::HashMap;
use std::num::NonZeroU64;
use std::time::Instant;

use super::answer_style::thousands;
use super::cards::{escaped, unix};
use super::commands::{Level, valid_player_name};
use super::components::{Paging, turned};
use super::last_seen::Presence;
use super::member_list::Member;
use super::panel::PanelInput;
use super::panel_pages::{Answer, Area, Blocks, Control, Page, Summary};
use super::panel_view::{Block, Select, Style, button};
use super::{Action, Core, PlayerUuid};

pub(super) static PAGE: Page = Page {
    summary: Some(Summary {
        text: |_| {
            "### 👥 Members\nThe guild's members, when each was last seen, and their links".into()
        },
        button: "Edit",
    }),
    opened: |core, panel, now| core.members_opened(panel, now),
    control: |core, click| core.members_control(click.panel, click.action, click.input),
    closed: |core, panel| core.members_closed(panel),
    ..Page::new("members", Level::Officer, Blocks::Own(Core::members_page))
};

#[derive(Default)]
pub(super) struct Members {
    // The page that each panel shows, counted from 0.
    pages: HashMap<NonZeroU64, usize>,
}

impl Core {
    fn members_opened(&mut self, panel: NonZeroU64, now: Instant) -> Vec<Action> {
        self.members.pages.insert(panel, 0);
        self.read_guild_data(now)
    }

    pub(super) fn members_closed(&mut self, panel: NonZeroU64) {
        self.members.pages.remove(&panel);
    }

    pub(super) fn members_control(
        &mut self,
        panel: NonZeroU64,
        action: &str,
        input: &PanelInput,
    ) -> Answer {
        if action == "card" {
            let value = input.values.first().map(String::as_str).unwrap_or_default();
            let interaction = input.interaction.clone();
            return match PlayerUuid::parse(value) {
                Some(uuid) => {
                    let player = self.shown_name(&uuid).to_string();
                    Answer::Reply(self.member_picked(Some(uuid), &player, interaction))
                }
                None if valid_player_name(value) => {
                    Answer::Reply(self.member_picked(None, value, interaction))
                }
                None => Answer::Redraw(vec![]),
            };
        }
        if let Some(page) = turned(action) {
            self.members.pages.insert(panel, page);
        }
        Answer::Redraw(vec![])
    }

    fn members_page(&self, panel: NonZeroU64, level: Level) -> Vec<Block> {
        let mut blocks = self.member_list(panel);
        if level == Level::Admin {
            blocks.push(Block::Divider { big: false });
            blocks.extend(self.setting_fields(panel, Area::Members));
            blocks.push(Block::Buttons(vec![
                button(
                    panel,
                    Control::Area(Area::AutoRanks),
                    "Automatic ranks",
                    Style::Secondary,
                ),
                button(
                    panel,
                    Control::Area(Area::Purge),
                    "Purge members",
                    Style::Danger,
                ),
            ]));
        }
        blocks
    }

    fn member_list(&self, panel: NonZeroU64) -> Vec<Block> {
        if self.guild_data.listing() {
            return vec![Block::Text(
                "## 👥 Members\n-# Reading the member list from Hypixel…".into(),
            )];
        }
        if !self.member_list_known() {
            return vec![Block::Text(
                "## 👥 Members\nHypixel did not show the member list. Open the page again.".into(),
            )];
        }
        let members = self.members_by_rank();
        let online = members
            .iter()
            .filter_map(|member| member.uuid)
            .filter(|uuid| matches!(self.presence(*uuid), Presence::Online))
            .count();
        let paging = Paging::new(
            members.len(),
            self.members.pages.get(&panel).copied().unwrap_or(0),
        );
        let mut lines = vec![
            "## 👥 Members".to_string(),
            format!("{} members · {online} online now", members.len()),
        ];
        let mut heading = None;
        let shown = paging.shown(&members);
        for member in shown {
            if heading != Some(member.rank) {
                heading = Some(member.rank);
                lines.push(format!(
                    "**{}**",
                    member.rank.unwrap_or("Rank not known yet")
                ));
            }
            lines.push(self.member_row(member));
        }
        match self.guild_data.guild() {
            Some(Ok(_)) => {}
            _ if self.guild_data.asking() => {
                lines.push("-# Reading guild experience from the Hypixel API…".into())
            }
            Some(Err(_)) => lines.push(
                "-# The Hypixel API did not answer, so guild experience and join dates are missing."
                    .into(),
            ),
            None => {}
        }
        lines.extend(paging.line());
        let mut blocks = vec![Block::Text(lines.join("\n"))];
        if !shown.is_empty() {
            blocks.push(Block::Select(Select::Choice {
                id: Control::Page(Area::Members, "card".into()).id(panel),
                placeholder: "Pick a member".into(),
                options: shown
                    .iter()
                    .map(|member| {
                        let value = member
                            .uuid
                            .map_or(member.name.to_string(), |uuid| uuid.to_string());
                        (member.name.to_string(), value)
                    })
                    .collect(),
                selected: String::new(),
            }));
        }
        blocks.extend(paging.buttons(panel, Area::Members));
        blocks
    }

    // A pending member has no UUID yet, so nothing shows their last seen time or link.
    fn member_row(&self, member: &Member) -> String {
        let shown = escaped(member.name);
        let Some(uuid) = member.uuid else {
            return format!("⚫ **{shown}** · not seen yet");
        };
        let mut row = match self.presence(uuid) {
            Presence::Online => format!("🟢 **{shown}** · online now"),
            Presence::Seen(at) => format!("⚫ **{shown}** · seen <t:{}:R>", unix(at)),
            Presence::NotSeen => format!("⚫ **{shown}** · not seen yet"),
        };
        if let Some(link) = self.link_of_uuid(uuid) {
            row.push_str(&format!(" · <@{}>", link.discord));
            if let Some(notice) = self.inactivity_notice(link.discord) {
                row.push_str(&format!(" · away until <t:{}:f>", unix(notice.until)));
            }
        }
        if let Some(member) = self.guild_data.member(uuid) {
            row.push_str(&format!(
                " · {} guild experience in 7 days · joined <t:{}:D>",
                thousands(member.experience),
                unix(member.joined)
            ));
        }
        row
    }
}
