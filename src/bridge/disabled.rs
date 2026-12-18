use std::num::NonZeroU64;

use super::Core;
use super::game_permissions::GamePermission;
use super::panel_pages::{Area, Control};
use super::panel_view::{Block, Style, button};

// A feature that the bridge does not run until it has a permission that the feature needs.
// Admins can still set it up.
pub(super) struct Disabled {
    // The page that sets the feature up.
    pub(super) area: Area,
    // What is off, or what to grant to turn it on.
    pub(super) line: String,
    // A permission in the game, which Check again tries at once.
    pub(super) permission: Option<GamePermission>,
}

impl Core {
    pub(super) fn disabled(&self) -> Vec<Disabled> {
        let mut disabled = self.discord_disabled();
        disabled.extend(self.game_disabled());
        disabled
    }

    // For the overview and the status card.
    pub(super) fn disabled_lines(&self) -> Vec<String> {
        self.disabled()
            .into_iter()
            .map(|disabled| disabled.line)
            .collect()
    }

    // The disabled features of a page, over its bottom row.
    pub(super) fn disabled_blocks(&self, panel: NonZeroU64, area: Area) -> Vec<Block> {
        let disabled: Vec<Disabled> = self
            .disabled()
            .into_iter()
            .filter(|disabled| disabled.area == area)
            .collect();
        if disabled.is_empty() {
            return Vec::new();
        }
        let lines: Vec<&str> = disabled
            .iter()
            .map(|disabled| disabled.line.as_str())
            .collect();
        let mut blocks = vec![Block::Divider { big: false }, Block::Text(lines.join("\n"))];
        if disabled
            .iter()
            .any(|disabled| disabled.permission.is_some())
        {
            let check = Control::CheckAgain(area);
            blocks.push(Block::Buttons(vec![button(
                panel,
                check,
                "Check again",
                Style::Secondary,
            )]));
        }
        blocks
    }
}
