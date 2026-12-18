use std::num::NonZeroU64;

use super::Core;
use super::cards::escaped;
use super::commands::Level;
use super::panel_pages::{AREAS, Area, Blocks, Control, Page, Summary};
use super::panel_view::{Block, Style, button};
use super::setting::Key;

const OPEN: &str = "Open";

pub(super) static MEMBERS: Page = Page {
    summary: Some(Summary {
        text: |_, level| match level {
            Level::Admin => "### 👥 Members\nThe member list, joining, bans, purge, \
                automatic ranks, roles, and staff"
                .into(),
            _ => "### 👥 Members\nThe member list, joining, and bans".into(),
        },
        button: OPEN,
    }),
    ..Page::new(
        "members_topic",
        Level::Officer,
        Blocks::Topic("## 👥 Members\nThe guild's members, and what they get on Discord."),
    )
};

pub(super) static CHAT: Page = Page {
    summary: Some(Summary {
        text: |_, level| match level {
            Level::Admin => {
                "### 🗨️ Chat\nChannels, relay, notifications, MOTD, and Hypixel news".into()
            }
            _ => "### 🗨️ Chat\nThe guild's MOTD".into(),
        },
        button: OPEN,
    }),
    ..Page::new(
        "chat_topic",
        Level::Officer,
        Blocks::Topic("## 🗨️ Chat\nWhat crosses between the game and Discord, and where."),
    )
};

pub(super) static BRIDGE: Page = Page {
    summary: Some(Summary {
        text: |core, _| {
            format!(
                "### 🌉 Bridge\nAccount {} · API key {} · Log {}",
                core.account_name(),
                core.key_status(),
                core.shown(Key::LogChannel),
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
        Blocks::Topic("## 👮 Staff\nWho uses officer and admin commands, and how much."),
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
                text: (summary.text)(self, level),
                button: button(panel, Control::Area(sub), summary.button, Style::Secondary),
            })
            .collect()
    }

    fn account_name(&self) -> String {
        match self.bridge_account.name() {
            Some(name) => format!("**{}**", escaped(name)),
            None => "not logged in".into(),
        }
    }

    fn bridge_page(&self, panel: NonZeroU64, level: Level) -> Vec<Block> {
        let account = match self.bridge_account.name() {
            None => "The bridge account is not logged in.".to_string(),
            Some(_) => {
                let connected = if self.connections.minecraft() {
                    "connected to Hypixel"
                } else {
                    "not connected to Hypixel"
                };
                let guild = self
                    .bridge_account
                    .guild()
                    .map(|guild| format!(" · guild **{}**", escaped(guild)))
                    .unwrap_or_default();
                format!(
                    "Bridge account {} · {connected}{guild}",
                    self.account_name()
                )
            }
        };
        let mut blocks = vec![
            Block::Text(format!("## 🌉 Bridge\n{account}")),
            Block::Divider { big: false },
        ];
        blocks.extend(self.sub_page_sections(panel, Area::BridgeTopic, level));
        blocks.push(Block::Divider { big: false });
        blocks.extend(self.setting_fields(panel, Area::BridgeTopic));
        blocks
    }
}
