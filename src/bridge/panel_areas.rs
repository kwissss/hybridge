use std::num::NonZeroU64;

use super::Core;
use super::commands::Level;
use super::panel_pages::{Area, Control};
use super::panel_view::{Block, Style, button};

impl Core {
    pub(super) fn area_page(&self, panel: NonZeroU64, area: Area, level: Level) -> Vec<Block> {
        let settings = |heading: &str| {
            let mut blocks = vec![Block::Text(heading.into()), Block::Divider { big: false }];
            blocks.extend(self.setting_fields(panel, area));
            blocks
        };
        match area {
            Area::Channels => settings(
                "## 💬 Channels\nPick a channel, or clear the menu for none. Changes apply at once.",
            ),
            Area::Access => {
                settings("## 🛡️ Access\nMembers with these roles use officer or admin commands.")
            }
            Area::Roles => {
                settings("## 🎭 Role sync\nRoles and nicknames follow the linked accounts.")
            }
            Area::Relay => {
                settings("## 📨 Relay\nHow messages cross between the game and Discord.")
            }
            Area::Notifications => settings(
                "## 📣 Guild notifications\nJoins, leaves, promotions, and other guild notifications on Discord.",
            ),
            Area::Hypixel => vec![Block::Text(format!(
                "## 🔑 Hypixel\nAPI key: **{}**\n-# The key stays on the host and never passes through Discord. To set or change it, set `HYBRIDGE__HYPIXEL__API_KEY` and restart Hybridge.",
                self.key_status()
            ))],
            Area::Motd => self.motd_page(panel),
            Area::Members => {
                let mut blocks = self.members_page(panel);
                if level == Level::Admin {
                    blocks.push(Block::Divider { big: false });
                    blocks.extend(self.setting_fields(panel, area));
                    blocks.push(Block::Buttons(vec![button(
                        panel,
                        Control::Area(Area::Purge),
                        "Purge members",
                        Style::Danger,
                    )]));
                }
                blocks
            }
            Area::Bans => self.bans_page(panel),
            Area::Purge => self.purge_page(panel),
            Area::Joining => {
                let mut blocks = vec![Block::Text(
                    "## 🚪 Joining\nHow players get into the guild without an officer.".into(),
                )];
                // Officers see the queue, and only admins see the settings.
                if level == Level::Admin {
                    blocks.push(Block::Divider { big: false });
                    blocks.extend(self.setting_fields(panel, area));
                }
                blocks.extend(self.queue_blocks(panel));
                blocks
            }
            Area::Overview => vec![],
        }
    }
}
