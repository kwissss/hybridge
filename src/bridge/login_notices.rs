use super::discord_text::OutsideText;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LoginNotices {
    On,
    // One post takes the notices by edits, which do not mark the channel unread.
    Grouped,
    Off,
}

pub(super) fn login_text(player: &str, text: &str) -> String {
    let rest = text.strip_prefix(player).unwrap_or(text);
    format!("**{}**{rest}", OutsideText::from(player))
}
