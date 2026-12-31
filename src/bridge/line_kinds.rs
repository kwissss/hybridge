use super::chat_line::{Chat, ChatLine, ClassifiedLine, Notification};

// A fixed name for what a line from the game is, for the span of its event. It never holds the
// line's text or a name. A packet without a kind of its own that holds a boundary, such as a line
// of a guild read's answer, is `boundary`, and a packet with no line in it is `empty`.
pub(super) fn line_kind(line: Option<&ClassifiedLine>) -> &'static str {
    let Some(line) = line else {
        return "empty";
    };
    match line.chat {
        Some(ChatLine::Message {
            chat: Chat::Guild, ..
        }) => "guild_chat",
        Some(ChatLine::Message {
            chat: Chat::Officer,
            ..
        }) => "officer_chat",
        Some(ChatLine::GuildNotification { kind, .. }) => notification_kind(kind),
        Some(ChatLine::JoinRequest { .. }) => "join_request",
        Some(ChatLine::Invitation(_)) => "invitation",
        Some(ChatLine::OfflineInvitations(_)) => "offline_invitations",
        Some(ChatLine::Rejected(_)) => "rejected",
        Some(ChatLine::List(_)) => "list",
        Some(ChatLine::AccountJoined { .. }) => "account_joined",
        Some(ChatLine::MessagePrivacySet { .. }) => "message_privacy_set",
        Some(ChatLine::AccountLeft { .. }) => "account_left",
        None if !line.boundaries.is_empty() => "boundary",
        None => "other",
    }
}

fn notification_kind(kind: Notification) -> &'static str {
    match kind {
        Notification::JoinedGuild => "joined",
        Notification::LeftGuild => "left",
        Notification::Kicked => "kicked",
        Notification::Promoted => "promoted",
        Notification::Demoted => "demoted",
        Notification::Transferred => "transferred",
        Notification::GuildChatMuted => "guild_chat_muted",
        Notification::GuildChatUnmuted => "guild_chat_unmuted",
        Notification::Muted => "muted",
        Notification::Unmuted => "unmuted",
        Notification::LoggedIn => "logged_in",
        Notification::LoggedOut => "logged_out",
        Notification::ChatThrottle => "slow_chat",
        Notification::News => "news",
    }
}
