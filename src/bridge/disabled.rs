use std::num::NonZeroU64;

use super::Core;
use super::panel_pages::Area;
use super::panel_view::Block;

// A feature that the bridge does not run until it has a permission that the feature needs.
// Admins can still set it up.
pub(super) struct Disabled {
    pub(super) feature: &'static str,
    // The page that sets the feature up.
    pub(super) area: Area,
    pub(super) until: String,
}

impl Disabled {
    fn line(&self) -> String {
        format!("⏸️ **{}** · {}", self.feature, self.until)
    }
}

impl Core {
    pub(super) fn disabled(&self) -> Vec<Disabled> {
        self.discord_disabled()
    }

    // For the overview and the status card.
    pub(super) fn disabled_lines(&self) -> Vec<String> {
        self.disabled().iter().map(Disabled::line).collect()
    }

    // The disabled features of a page, over its bottom row.
    pub(super) fn disabled_blocks(&self, _panel: NonZeroU64, area: Area) -> Vec<Block> {
        let lines: Vec<String> = self
            .disabled()
            .iter()
            .filter(|disabled| disabled.area == area)
            .map(Disabled::line)
            .collect();
        if lines.is_empty() {
            return Vec::new();
        }
        vec![Block::Divider { big: false }, Block::Text(lines.join("\n"))]
    }
}
