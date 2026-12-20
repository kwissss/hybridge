use std::num::NonZeroU64;

use super::Core;

use super::commands::Level;
use super::components::Parts;
use super::member_list::ListWanted;
use super::panel_pages::{AREAS, Area, Blocks, Control, Page, Summary};
use super::panel_view::{Block, Style, button};

const OPEN: &str = "Open";

pub(super) static MEMBERS: Page = Page {
    summary: Some(Summary {
        text: |_, level| match level {
            Level::Admin => {
                "### 👥\u{2002}Members\nJoining, bans, purge, ranks, roles, staff".into()
            }
            _ => "### 👥\u{2002}Members\nMember list, joining, bans".into(),
        },
        button: OPEN,
    }),
    // The Member list is one press away, so its list is fresh by the time it opens.
    opened: |core, _, now| {
        core.want_member_list(ListWanted::Recent, now);
        Vec::new()
    },
    ..Page::new(
        "members_topic",
        Level::Officer,
        Blocks::Topic("## 👥\u{2002}Members\nThe guild's members, and what they get on Discord."),
    )
};

pub(super) static CHAT: Page = Page {
    summary: Some(Summary {
        text: |_, level| match level {
            Level::Admin => "### 🗨️\u{2002}Chat\nChannels, messages, chat look, MOTD, news".into(),
            _ => "### 🗨️\u{2002}Chat\nThe guild's MOTD".into(),
        },
        button: OPEN,
    }),
    ..Page::new(
        "chat_topic",
        Level::Officer,
        Blocks::Topic("## 🗨️\u{2002}Chat\nWhat goes between the game and Discord, and where."),
    )
};

pub(super) static BRIDGE: Page = Page {
    summary: Some(Summary {
        text: |core, _| {
            let log = match core.settings.log_channel() {
                Some(channel) => format!("<#{channel}>"),
                None => "not set".into(),
            };
            format!(
                "### 🌉\u{2002}Bridge\nAPI key: {} · Log channel: {log}",
                core.key_status(),
            )
        },
        button: OPEN,
    }),
    ..Page::new(
        "bridge_topic",
        Level::Admin,
        Blocks::Own(|core, panel, level| core.bridge_page(panel, level)),
    )
};

pub(super) static STAFF: Page = Page {
    summary: Some(Summary {
        text: |_, _| {
            "### 👮 Staff\nOfficer and admin roles, command permissions, and limits".into()
        },
        button: OPEN,
    }),
    ..Page::new(
        "staff",
        Level::Admin,
        Blocks::Topic("## Staff\nWho can moderate, and how much."),
    )
};

impl Core {
    // A section for each page below this one that the member can open.
    pub(super) fn sub_page_sections(
        &self,
        panel: NonZeroU64,
        area: Area,
        level: Level,
    ) -> Vec<Block> {
        AREAS
            .into_iter()
            .filter(|&sub| sub != area && sub.parent() == area && level >= sub.page().level)
            .filter_map(|sub| Some((sub, sub.page().summary.as_ref()?)))
            .map(|(sub, summary)| Block::Section {
                text: subtext_under_heading(&(summary.text)(self, level)),
                button: button(panel, Control::Area(sub), summary.button, Style::Secondary),
            })
            .collect()
    }

    fn account_name(&self) -> String {
        match self.bridge_account.name() {
            Some(name) => format!("**{name}**"),
            None => "not logged in".into(),
        }
    }

    fn bridge_page(&self, panel: NonZeroU64, level: Level) -> Parts<'_> {
        let account = match self.bridge_account.name() {
            None => "The bridge account isn't logged in.".to_string(),
            Some(_) => {
                let connected = if self.connections.minecraft() {
                    "Connected to Hypixel"
                } else {
                    "Not connected to Hypixel"
                };
                let guild = self
                    .current_guild()
                    .map(|guild| format!("\nGuild **{guild}**"))
                    .unwrap_or_default();
                format!("Bridge account {}\n{connected}{guild}", self.account_name())
            }
        };
        let mut parts = Parts::from(vec![
            Block::Text(format!("## 🌉\u{2002}Bridge\n{account}")),
            Block::Divider { big: false },
        ]);
        parts.extend(self.sub_page_sections(panel, Area::BridgeTopic, level));
        parts.push(Block::Divider { big: false });
        parts.settings(self.setting_fields(panel, Area::BridgeTopic));
        parts.extend(self.move_blocks(panel));
        parts.extend([
            Block::Divider { big: false },
            Block::Text(self.history_text()),
        ]);
        parts
    }
}

fn subtext_under_heading(summary: &str) -> String {
    let mut lines = summary.lines();
    let heading = lines.next().unwrap_or_default();
    lines.fold(heading.to_string(), |text, line| {
        format!("{text}\n-# {line}")
    })
}
