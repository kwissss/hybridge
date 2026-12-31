// A test of every kind needs their list, which a new kind joins by itself.
macro_rules! alert_kinds {
    ($($kind:ident,)*) => {
        // What an alert is about, which names it on its span.
        #[derive(Debug, Clone, Copy, PartialEq)]
        pub enum AlertKind {
            $($kind,)*
        }

        #[cfg(test)]
        impl AlertKind {
            pub const ALL: [AlertKind; [$(AlertKind::$kind),*].len()] = [$(AlertKind::$kind),*];
        }
    };
}

alert_kinds! {
    AccountJoined,
    ApiKeyRefused,
    AutoRankUnknown,
    AutoRanksLeftOut,
    AutoRanksSkipped,
    AutoRanksUnchecked,
    BackOnline,
    BackupFailed,
    BackupWorks,
    BanCheckFailed,
    BannedJoinKicked,
    BannedJoinNotKicked,
    BridgeStatus,
    Connected,
    ConnectionClosed,
    DailyLimit,
    DatabaseFailing,
    DatabaseWorks,
    Disconnected,
    GuildChatTurnedOn,
    GuildMaster,
    Invitation,
    InvitationAccepted,
    LinkMessageNotPosted,
    LinkMessageWithoutId,
    LoggingOut,
    LoginExpired,
    LoginPrompt,
    MinecraftSilent,
    Muted,
    NewRelease,
    OfferDmFailed,
    OfferInviteFailed,
    OtherGuild,
    OutsideGuild,
    PlayerHistoryFailing,
    PlayerHistoryGrows,
    PlayerHistoryOff,
    PlayerHistoryShort,
    Problem,
    Reconnecting,
    ReconnectsStopped,
    RoleNotTaken,
    SignUpNotPosted,
    SignUpWithoutId,
    Speaking,
    Stopping,
    UnexpectedStop,
    WebhookRefused,
}

// The level an alert logs at. Logs that page on errors page only when a person must act.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum AlertLevel {
    Info,
    Warn,
    Error,
}

impl AlertKind {
    pub fn level(self) -> AlertLevel {
        match self {
            AlertKind::AccountJoined
            | AlertKind::BackOnline
            | AlertKind::BackupWorks
            | AlertKind::BannedJoinKicked
            | AlertKind::BridgeStatus
            | AlertKind::Connected
            | AlertKind::DatabaseWorks
            | AlertKind::GuildChatTurnedOn
            | AlertKind::Invitation
            | AlertKind::InvitationAccepted
            | AlertKind::LoggingOut
            | AlertKind::LoginExpired
            | AlertKind::NewRelease
            | AlertKind::Reconnecting
            | AlertKind::Speaking
            | AlertKind::Stopping => AlertLevel::Info,
            AlertKind::AutoRankUnknown
            | AlertKind::AutoRanksLeftOut
            | AlertKind::AutoRanksSkipped
            | AlertKind::AutoRanksUnchecked
            | AlertKind::BanCheckFailed
            | AlertKind::ConnectionClosed
            | AlertKind::DailyLimit
            | AlertKind::Disconnected
            | AlertKind::LinkMessageWithoutId
            | AlertKind::LoginPrompt
            | AlertKind::MinecraftSilent
            | AlertKind::Muted
            | AlertKind::OfferDmFailed
            | AlertKind::OfferInviteFailed
            | AlertKind::RoleNotTaken
            | AlertKind::SignUpWithoutId => AlertLevel::Warn,
            AlertKind::ApiKeyRefused
            | AlertKind::BackupFailed
            | AlertKind::BannedJoinNotKicked
            | AlertKind::DatabaseFailing
            | AlertKind::GuildMaster
            | AlertKind::LinkMessageNotPosted
            | AlertKind::OtherGuild
            | AlertKind::OutsideGuild
            | AlertKind::PlayerHistoryFailing
            | AlertKind::PlayerHistoryGrows
            | AlertKind::PlayerHistoryOff
            | AlertKind::PlayerHistoryShort
            | AlertKind::Problem
            | AlertKind::ReconnectsStopped
            | AlertKind::SignUpNotPosted
            | AlertKind::UnexpectedStop
            | AlertKind::WebhookRefused => AlertLevel::Error,
        }
    }

    // Whether the alert pings the alert role, because somebody must act.
    pub(super) fn pings_role(self) -> bool {
        match self {
            AlertKind::ApiKeyRefused
            | AlertKind::BackupFailed
            | AlertKind::BannedJoinNotKicked
            | AlertKind::DatabaseFailing
            | AlertKind::GuildMaster
            | AlertKind::LoginPrompt
            | AlertKind::Muted
            | AlertKind::OutsideGuild
            | AlertKind::ReconnectsStopped => true,
            AlertKind::AccountJoined
            | AlertKind::AutoRankUnknown
            | AlertKind::AutoRanksLeftOut
            | AlertKind::AutoRanksSkipped
            | AlertKind::AutoRanksUnchecked
            | AlertKind::BackOnline
            | AlertKind::BackupWorks
            | AlertKind::BanCheckFailed
            | AlertKind::BannedJoinKicked
            | AlertKind::BridgeStatus
            | AlertKind::Connected
            | AlertKind::ConnectionClosed
            | AlertKind::DailyLimit
            | AlertKind::DatabaseWorks
            | AlertKind::Disconnected
            | AlertKind::GuildChatTurnedOn
            | AlertKind::Invitation
            | AlertKind::InvitationAccepted
            | AlertKind::LinkMessageNotPosted
            | AlertKind::LinkMessageWithoutId
            | AlertKind::LoggingOut
            | AlertKind::LoginExpired
            | AlertKind::MinecraftSilent
            | AlertKind::NewRelease
            | AlertKind::OfferDmFailed
            | AlertKind::OfferInviteFailed
            | AlertKind::OtherGuild
            | AlertKind::PlayerHistoryFailing
            | AlertKind::PlayerHistoryGrows
            | AlertKind::PlayerHistoryOff
            | AlertKind::PlayerHistoryShort
            | AlertKind::Problem
            | AlertKind::Reconnecting
            | AlertKind::RoleNotTaken
            | AlertKind::SignUpNotPosted
            | AlertKind::SignUpWithoutId
            | AlertKind::Speaking
            | AlertKind::Stopping
            | AlertKind::UnexpectedStop
            | AlertKind::WebhookRefused => false,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            AlertKind::AccountJoined => "account_joined",
            AlertKind::ApiKeyRefused => "api_key_refused",
            AlertKind::AutoRankUnknown => "auto_rank_unknown",
            AlertKind::AutoRanksLeftOut => "auto_ranks_left_out",
            AlertKind::AutoRanksSkipped => "auto_ranks_skipped",
            AlertKind::AutoRanksUnchecked => "auto_ranks_unchecked",
            AlertKind::BackOnline => "back_online",
            AlertKind::BackupFailed => "backup_failed",
            AlertKind::BackupWorks => "backup_works",
            AlertKind::BanCheckFailed => "ban_check_failed",
            AlertKind::BannedJoinKicked => "banned_join_kicked",
            AlertKind::BannedJoinNotKicked => "banned_join_not_kicked",
            AlertKind::BridgeStatus => "bridge_status",
            AlertKind::Connected => "connected",
            AlertKind::ConnectionClosed => "connection_closed",
            AlertKind::DailyLimit => "daily_limit",
            AlertKind::DatabaseFailing => "database_failing",
            AlertKind::DatabaseWorks => "database_works",
            AlertKind::Disconnected => "disconnected",
            AlertKind::GuildChatTurnedOn => "guild_chat_turned_on",
            AlertKind::GuildMaster => "guild_master",
            AlertKind::Invitation => "invitation",
            AlertKind::InvitationAccepted => "invitation_accepted",
            AlertKind::LinkMessageNotPosted => "link_message_not_posted",
            AlertKind::LinkMessageWithoutId => "link_message_without_id",
            AlertKind::LoggingOut => "logging_out",
            AlertKind::LoginExpired => "login_expired",
            AlertKind::LoginPrompt => "login_prompt",
            AlertKind::MinecraftSilent => "minecraft_silent",
            AlertKind::Muted => "muted",
            AlertKind::NewRelease => "new_release",
            AlertKind::OfferDmFailed => "offer_dm_failed",
            AlertKind::OfferInviteFailed => "offer_invite_failed",
            AlertKind::OtherGuild => "other_guild",
            AlertKind::OutsideGuild => "outside_guild",
            AlertKind::PlayerHistoryFailing => "player_history_failing",
            AlertKind::PlayerHistoryGrows => "player_history_grows",
            AlertKind::PlayerHistoryOff => "player_history_off",
            AlertKind::PlayerHistoryShort => "player_history_short",
            AlertKind::Problem => "problem",
            AlertKind::Reconnecting => "reconnecting",
            AlertKind::ReconnectsStopped => "reconnects_stopped",
            AlertKind::RoleNotTaken => "role_not_taken",
            AlertKind::SignUpNotPosted => "sign_up_not_posted",
            AlertKind::SignUpWithoutId => "sign_up_without_id",
            AlertKind::Speaking => "speaking",
            AlertKind::Stopping => "stopping",
            AlertKind::UnexpectedStop => "unexpected_stop",
            AlertKind::WebhookRefused => "webhook_refused",
        }
    }
}
