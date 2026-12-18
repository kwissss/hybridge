use std::collections::HashMap;
use std::num::NonZeroU64;
use std::time::{Duration, Instant};

use super::answer_style::thousands;
use super::cards::{escaped, unix};
use super::commands::{Level, valid_player_name};
use super::components::{Paging, turned};
use super::directory::Player;
use super::guild_api::{ApiGuild, ApiMember};
use super::last_seen::Presence;
use super::lookups::{Ask, Purpose};
use super::member_list::{ListWanted, Member};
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

// As long as the lookups keep the guild data, so a fresh read would ask Hypixel nothing new.
const GUILD_FRESH: Duration = Duration::from_secs(3600);

#[derive(Default)]
pub(super) struct Members {
    // The page that each panel shows, counted from 0.
    pages: HashMap<NonZeroU64, usize>,
    // A page opened, and the member list is on its way.
    reading: bool,
    // The guild as the Hypixel API last showed it. None without a key.
    guild: Option<Result<ApiGuild, String>>,
    // When the guild data came.
    guild_at: Option<Instant>,
    // A new read of the guild is on its way.
    guild_reading: bool,
}

impl Core {
    // Hypixel's API policy allows guild activity tracking only at a slow rate, so only an
    // opening or the daily run of automatic ranks reads the guild, never another timer.
    pub(super) fn members_opened(&mut self, panel: NonZeroU64, now: Instant) -> Vec<Action> {
        self.members.pages.insert(panel, 0);
        self.read_guild(now)
    }

    // The member list, and with a key the guild from the Hypixel API.
    pub(super) fn read_guild(&mut self, now: Instant) -> Vec<Action> {
        self.members.reading = true;
        self.want_member_list(ListWanted::Fresh);
        let account = self.bridge_account.uuid();
        let Some(uuid) = account.filter(|_| self.settings.lookups()) else {
            self.members.guild = None;
            self.members.guild_reading = false;
            return vec![];
        };
        self.members.guild_reading = true;
        let name = self.shown_name(&uuid).to_string();
        let ask = Ask {
            requester: None,
            player: name.clone(),
            purpose: Purpose::Guild,
        };
        let outcomes = self.lookups.uuid_found(ask, Ok(Player { uuid, name }), now);
        self.lookup_outcomes(outcomes, now)
    }

    // The guild data names no member, so the player directory names the members whom the
    // bridge never saw.
    pub(super) fn members_guild_read(
        &mut self,
        guild: Result<ApiGuild, String>,
        now: Instant,
    ) -> Vec<Action> {
        let mut actions = Vec::new();
        if let Ok(guild) = &guild {
            for (uuid, member) in &guild.members {
                actions.extend(self.joined_on(*uuid, member.joined));
                actions.extend(self.find_name(*uuid, now));
            }
        }
        self.members.guild = Some(guild);
        self.members.guild_at = Some(now);
        self.members.guild_reading = false;
        if !self.members.reading {
            actions.extend(self.redraw_panels(|area| {
                matches!(area, Area::Members | Area::Purge | Area::AutoRanks)
            }));
        }
        actions
    }

    pub(super) fn guild_reading(&self) -> bool {
        self.members.reading || self.members.guild_reading
    }

    // Guild data that the daily run of automatic ranks uses without a new read.
    pub(super) fn guild_fresh(&self, now: Instant) -> bool {
        let read = matches!(self.members.guild, Some(Ok(_)));
        read && (self.members.guild_at).is_some_and(|at| now.duration_since(at) < GUILD_FRESH)
    }

    // None before the first read of the guild, and without a key.
    pub(super) fn api_guild(&self) -> Option<Result<&ApiGuild, &str>> {
        let guild = self.members.guild.as_ref()?;
        Some(guild.as_ref().map_err(String::as_str))
    }

    // The guild data stays until the next read, so a leave or kick since then removes the member.
    pub(super) fn api_member_left(&mut self, uuid: PlayerUuid) {
        if let Some(Ok(guild)) = &mut self.members.guild {
            guild.members.remove(&uuid);
        }
    }

    pub(super) fn api_member(&self, uuid: PlayerUuid) -> Option<&ApiMember> {
        let Some(Ok(guild)) = self.api_guild() else {
            return None;
        };
        guild.members.get(&uuid)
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
            return match input.values.first().filter(|name| valid_player_name(name)) {
                Some(player) => {
                    Answer::Reply(self.member_picked(player, input.interaction.clone()))
                }
                None => Answer::Redraw(vec![]),
            };
        }
        if let Some(page) = turned(action) {
            self.members.pages.insert(panel, page);
        }
        Answer::Redraw(vec![])
    }

    // The member list came, or Hypixel did not show it.
    pub(super) fn members_listed(&mut self) -> Vec<Action> {
        self.members.reading = false;
        self.redraw_panels(|area| matches!(area, Area::Members | Area::Purge | Area::AutoRanks))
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
        if self.members.reading {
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
        match self.api_guild() {
            Some(Ok(_)) => {}
            _ if self.members.guild_reading => {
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
                    .map(|member| (member.name.to_string(), member.name.to_string()))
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
        if let Some(member) = self.api_member(uuid) {
            row.push_str(&format!(
                " · {} guild experience in 7 days · joined <t:{}:D>",
                thousands(member.experience),
                unix(member.joined)
            ));
        }
        row
    }
}
