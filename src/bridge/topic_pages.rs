use std::num::NonZeroU64;

use super::{Core, Mark};

use super::commands::Level;
use super::components::{Parts, missing_list_line};
use super::member_list::ListWanted;
use super::panel_pages::{AREAS, Area, Blocks, Control, Page, Summary};
use super::panel_view::{Block, PanelButton, Style, button};

const OPEN: &str = "Open";

pub(super) static MEMBERS: Page = Page {
    summary: Some(Summary {
        text: |_, level| {
            let pages = match level {
                Level::Admin => "Joining, bans, purge, ranks, roles",
                _ => "Member list, joining, bans",
            };
            format!("Members\n{pages}")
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
        Mark::PageMembers,
        Blocks::Topic("Members\nThe guild's members, and what they get on Discord."),
    )
};

pub(super) static CHAT: Page = Page {
    summary: Some(Summary {
        text: |_, level| {
            let pages = match level {
                Level::Admin => "Channels, messages, chat look, MOTD, news",
                _ => "The guild's MOTD",
            };
            format!("Chat\n{pages}")
        },
        button: OPEN,
    }),
    ..Page::new(
        "chat_topic",
        Level::Officer,
        Mark::PageChat,
        Blocks::Topic("Chat\nWhat goes between the game and Discord, and where."),
    )
};

pub(super) static BRIDGE: Page = Page {
    summary: Some(Summary {
        text: |core, _| {
            format!(
                "Bridge\nAccount: {} · API key: {}",
                core.account_name(),
                core.key_status(),
            )
        },
        button: OPEN,
    }),
    ..Page::new(
        "bridge_topic",
        Level::Admin,
        Mark::PageBridge,
        Blocks::Own(|core, panel, _| core.bridge_page(panel)),
    )
};

pub(super) static STAFF: Page = Page {
    summary: Some(Summary {
        text: |_, _| "Staff\nOfficer and admin roles, command permissions, and limits".into(),
        button: OPEN,
    }),
    ..Page::new(
        "staff",
        Level::Admin,
        Mark::PageStaff,
        Blocks::Own(|core, panel, level| core.staff_page(panel, level).into()),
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
            .filter(|&sub| sub != area && sub.parent() == area)
            .filter(|&sub| self.opens(sub, level, self.panel_roles(panel)))
            .filter_map(|sub| Some((sub, sub.page().summary.as_ref()?)))
            .map(|(sub, summary)| {
                let text = subtext_under_heading(&format!(
                    "### {}",
                    self.with_page_mark(sub, &(summary.text)(self, level))
                ));
                self.section_opening(panel, sub, text, summary.button)
            })
            .collect()
    }

    // A section with the button that opens the page. Discord shows no tooltip on a disabled
    // button, so the section of a page that can't open now says why.
    pub(super) fn section_opening(
        &self,
        panel: NonZeroU64,
        area: Area,
        mut text: String,
        label: &str,
    ) -> Block {
        let closed = self.page_closed(area);
        if let Some(why) = closed {
            text.push('\n');
            text.push_str(&missing_list_line(why));
        }
        Block::Section {
            text,
            button: PanelButton {
                disabled: closed.is_some(),
                ..button(panel, Control::Area(area), label, Style::Secondary)
            },
        }
    }

    // The page's mark, then the text, as each section that opens the page and each topic page's
    // heading start.
    pub(super) fn with_page_mark(&self, area: Area, text: &str) -> String {
        format!("{}\u{2002}{text}", self.mark(area.page().mark))
    }

    pub(super) fn page_heading(&self, area: Area, title: &str) -> String {
        format!("## {}", self.with_page_mark(area, title))
    }

    // Why the page can't open now.
    pub(super) fn page_closed(&self, area: Area) -> Option<&'static str> {
        area.page()
            .needs_member_list
            .then(|| self.member_list_missing())
            .flatten()
    }

    fn account_name(&self) -> String {
        match self.bridge_account.name() {
            Some(name) => format!("**{name}**"),
            None => "not logged in".into(),
        }
    }

    fn staff_page(&self, panel: NonZeroU64, level: Level) -> Vec<Block> {
        let heading = "Staff\nWho can moderate, and how much.";
        let mut blocks = vec![
            Block::Text(self.page_heading(Area::Staff, heading)),
            Block::Divider { big: false },
            Block::Text(self.staff_summary()),
            Block::Divider { big: false },
        ];
        blocks.extend(self.sub_page_sections(panel, Area::Staff, level));
        blocks
    }

    fn bridge_page(&self, panel: NonZeroU64) -> Parts<'_> {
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
            Block::Text(format!(
                "{}\n{account}",
                self.page_heading(Area::BridgeTopic, "Bridge")
            )),
            Block::Divider { big: false },
            Block::Text(format!(
                "{}\u{2002}API key: **{}**\n-# Set it with `HYBRIDGE__HYPIXEL__API_KEY` on the host, then restart. It never goes through Discord.",
                self.mark(Mark::PageHypixel),
                self.key_status()
            )),
        ]);
        let moves = self.move_blocks(panel);
        if !moves.is_empty() {
            parts.push(Block::Divider { big: false });
            parts.extend(moves);
        }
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
