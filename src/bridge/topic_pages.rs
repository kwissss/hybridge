use std::num::NonZeroU64;

use super::{Core, Mark};

use super::commands::Level;
use super::components::Parts;
use super::member_list::ListWanted;
use super::panel_pages::{AREAS, Area, Blocks, Control, Page, Summary};
use super::panel_view::{Block, PanelButton, Style, button};

const OPEN: &str = "Open";

pub(super) static MEMBERS: Page = Page {
    summary: Some(Summary {
        text: |core, level| {
            let pages = match level {
                Level::Admin => "Joining, bans, purge, ranks, roles",
                _ => "Member list, joining, bans",
            };
            format!(
                "### {}\u{2002}Members\n{pages}",
                core.mark(Mark::PageMembers)
            )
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
        Blocks::Topic(|core| {
            format!(
                "## {}\u{2002}Members\nThe guild's members, and what they get on Discord.",
                core.mark(Mark::PageMembers)
            )
        }),
    )
};

pub(super) static CHAT: Page = Page {
    summary: Some(Summary {
        text: |core, level| {
            let pages = match level {
                Level::Admin => "Channels, messages, chat look, MOTD, news",
                _ => "The guild's MOTD",
            };
            format!("### {}\u{2002}Chat\n{pages}", core.mark(Mark::PageChat))
        },
        button: OPEN,
    }),
    ..Page::new(
        "chat_topic",
        Level::Officer,
        Blocks::Topic(|core| {
            format!(
                "## {}\u{2002}Chat\nWhat goes between the game and Discord, and where.",
                core.mark(Mark::PageChat)
            )
        }),
    )
};

pub(super) static BRIDGE: Page = Page {
    summary: Some(Summary {
        text: |core, _| {
            format!(
                "### {}\u{2002}Bridge\nAccount: {} · API key: {}",
                core.mark(Mark::PageBridge),
                core.account_name(),
                core.key_status(),
            )
        },
        button: OPEN,
    }),
    ..Page::new(
        "bridge_topic",
        Level::Admin,
        Blocks::Own(|core, panel, _| core.bridge_page(panel)),
    )
};

pub(super) static STAFF: Page = Page {
    summary: Some(Summary {
        text: |core, _| {
            format!(
                "### {}\u{2002}Staff\nOfficer and admin roles, command permissions, and limits",
                core.mark(Mark::PageStaff)
            )
        },
        button: OPEN,
    }),
    ..Page::new(
        "staff",
        Level::Admin,
        Blocks::Topic(|core| {
            format!(
                "## {}\u{2002}Staff\nWho can moderate, and how much.",
                core.mark(Mark::PageStaff)
            )
        }),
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
                let mut text = (summary.text)(self, level);
                let closed = self.page_closed(sub);
                if let Some(why) = closed {
                    text.push('\n');
                    text.push_str(why);
                }
                Block::Section {
                    text: subtext_under_heading(&text),
                    button: PanelButton {
                        disabled: closed.is_some(),
                        ..button(panel, Control::Area(sub), summary.button, Style::Secondary)
                    },
                }
            })
            .collect()
    }

    // Why the page can't open now. Discord shows no tooltip on a disabled button, so its
    // section says why.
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
                "## {}\u{2002}Bridge\n{account}",
                self.mark(Mark::PageBridge)
            )),
            Block::Divider { big: false },
            Block::Text(format!(
                "{} API key: **{}**\n-# Set it with `HYBRIDGE__HYPIXEL__API_KEY` on the host, then restart. It never goes through Discord.",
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
