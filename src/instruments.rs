use std::time::{Duration, SystemTime, UNIX_EPOCH};

use opentelemetry::KeyValue;
use opentelemetry::metrics::{Counter, Gauge, Histogram};

use crate::bridge::{
    AccountState, Action, Chat, Event, LostReason, ReactionLineOutcome, ReactionResult, Side,
};
use crate::telemetry::{SECONDS, meter};

// A reaction line waits 3 seconds for more reactions, then for its turn in the send queue, and is
// lost after 15 seconds there.
const REACTION_LINE_SECONDS: [f64; 14] = [
    3.1, 3.2, 3.3, 3.4, 3.5, 3.75, 4.0, 4.5, 5.0, 6.0, 8.0, 10.0, 15.0, 20.0,
];

#[derive(Clone)]
pub struct Instruments {
    account_muted: Gauge<u64>,
    account_in_guild: Gauge<u64>,
    connected: Gauge<u64>,
    relayed: Counter<u64>,
    lost: Counter<u64>,
    reactions: Counter<u64>,
    reaction_lines: Counter<u64>,
    reaction_line_duration: Histogram<f64>,
    dropped: Counter<u64>,
    last_game_line: Gauge<u64>,
    last_keepalive: Gauge<u64>,
    event_duration: Histogram<f64>,
}

impl Instruments {
    pub fn new() -> Self {
        let meter = meter();
        meter
            .u64_gauge("hybridge.build.info")
            .with_description("Build information")
            .build()
            .record(1, &[KeyValue::new("version", env!("CARGO_PKG_VERSION"))]);
        let instruments = Self {
            account_muted: meter
                .u64_gauge("hybridge.bridge_account.muted")
                .with_description("1 while Hypixel reports the bridge account as muted")
                .build(),
            account_in_guild: meter
                .u64_gauge("hybridge.bridge_account.in_guild")
                .with_description("0 while Hypixel reports the bridge account outside a guild")
                .build(),
            connected: meter
                .u64_gauge("hybridge.connected")
                .with_description("1 while the bridge is connected to the side")
                .build(),
            relayed: meter
                .u64_counter("hybridge.messages.relayed")
                .with_description("Messages that the bridge passed to the other side")
                .build(),
            lost: meter
                .u64_counter("hybridge.messages.lost")
                .with_description("Discord messages for the game that the bridge gave up on")
                .build(),
            reactions: meter
                .u64_counter("hybridge.reactions")
                .with_description("Reactions of members to players' lines")
                .build(),
            reaction_lines: meter
                .u64_counter("hybridge.reaction_lines")
                .with_description("Lines about reactions that the game showed or that were lost")
                .build(),
            reaction_line_duration: meter
                .f64_histogram("hybridge.reaction_line.duration")
                .with_description(
                    "Time from the first reaction of a line until the game shows the line",
                )
                .with_unit("s")
                .with_boundaries(REACTION_LINE_SECONDS.to_vec())
                .build(),
            dropped: meter
                .u64_counter("hybridge.queue.dropped")
                .with_description("Jobs that the bridge lost because their queue was full")
                .build(),
            last_game_line: meter
                .u64_gauge("hybridge.minecraft.last_line.timestamp")
                .with_description("Unix time of the last line from the game")
                .with_unit("s")
                .build(),
            last_keepalive: meter
                .u64_gauge("hybridge.minecraft.last_keepalive.timestamp")
                .with_description("Unix time of the last keepalive from Hypixel, or of the connect")
                .with_unit("s")
                .build(),
            event_duration: meter
                .f64_histogram("hybridge.event.duration")
                .with_description(
                    "Time to handle an event and apply its actions, without the Discord posts",
                )
                .with_unit("s")
                .with_boundaries(SECONDS.to_vec())
                .build(),
        };
        // The account gauges stay absent until Hypixel shows how the bridge account stands.
        instruments.connection(Side::Minecraft, false);
        instruments.connection(Side::Discord, false);
        instruments
    }

    pub fn account_state(&self, state: AccountState) {
        self.account_muted
            .record(u64::from(state == AccountState::Muted), &[]);
        self.account_in_guild
            .record(u64::from(state != AccountState::OutsideGuild), &[]);
    }

    pub fn connection(&self, side: Side, connected: bool) {
        self.connected.record(
            u64::from(connected),
            &[KeyValue::new("side", side_name(side))],
        );
    }

    pub fn relayed(&self, to: Side, chat: Chat, messages: u32) {
        self.relayed.add(
            u64::from(messages),
            &[
                KeyValue::new("to", side_name(to)),
                KeyValue::new("chat", chat_name(chat)),
            ],
        );
    }

    pub fn lost(&self, chat: Chat, reason: LostReason) {
        self.lost.add(
            1,
            &[
                KeyValue::new("chat", chat_name(chat)),
                KeyValue::new("reason", reason.name()),
            ],
        );
    }

    pub fn reaction(&self, chat: Chat, result: ReactionResult) {
        self.reactions.add(
            1,
            &[
                KeyValue::new("chat", chat_name(chat)),
                KeyValue::new("result", result.name()),
            ],
        );
    }

    pub fn reaction_line(&self, done: &ReactionLineOutcome) {
        let chat = KeyValue::new("chat", chat_name(done.chat));
        self.reaction_lines.add(
            1,
            &[
                chat.clone(),
                KeyValue::new("outcome", reaction_outcome(done.lost)),
                KeyValue::new("second_try", done.second_try),
            ],
        );
        if done.lost.is_none() {
            self.reaction_line_duration
                .record(done.since_first.as_secs_f64(), &[chat]);
        }
    }

    pub fn dropped(&self, queue: Queue) {
        self.dropped.add(1, &[KeyValue::new("queue", queue.name())]);
    }

    pub fn game_line(&self, at: SystemTime) {
        let unix = at.duration_since(UNIX_EPOCH).unwrap_or_default();
        self.last_game_line.record(unix.as_secs(), &[]);
    }

    pub fn keepalive(&self, at: SystemTime) {
        let unix = at.duration_since(UNIX_EPOCH).unwrap_or_default();
        self.last_keepalive.record(unix.as_secs(), &[]);
    }

    pub fn event(&self, name: &'static str, duration: Duration) {
        self.event_duration
            .record(duration.as_secs_f64(), &[KeyValue::new("event", name)]);
    }
}

pub enum Queue {
    CoreEvents,
    Posts,
    Edits,
    SlashCommands,
    ToMinecraft,
    RoleSync,
    Store,
    PlayerHistory,
}

impl Queue {
    pub fn name(self) -> &'static str {
        match self {
            Queue::CoreEvents => "core_events",
            Queue::Posts => "posts",
            Queue::Edits => "edits",
            Queue::SlashCommands => "slash_commands",
            Queue::ToMinecraft => "to_minecraft",
            Queue::RoleSync => "role_sync",
            Queue::Store => "store",
            Queue::PlayerHistory => "player_history",
        }
    }
}

pub fn reaction_outcome(lost: Option<LostReason>) -> &'static str {
    lost.map_or("shown", LostReason::name)
}

pub fn chat_name(chat: Chat) -> &'static str {
    match chat {
        Chat::Guild => "guild",
        Chat::Officer => "officer",
    }
}

pub fn side_name(side: Side) -> &'static str {
    match side {
        Side::Minecraft => "minecraft",
        Side::Discord => "discord",
    }
}

// The names label metrics and spans, so a new name breaks dashboards and alerts.
pub fn event_name(event: &Event) -> &'static str {
    match event {
        Event::ChatLine(_) => "chat_line",
        Event::Connected(_) => "connected",
        Event::Disconnected(_) => "disconnected",
        Event::WaitStarted => "wait_started",
        Event::TryStarted => "try_started",
        Event::ConnectFailed(_) => "connect_failed",
        Event::Closed(_) => "closed",
        Event::BridgeAccount { .. } => "bridge_account",
        Event::Tick => "tick",
        Event::KeepAlive => "keep_alive",
        Event::InLimbo(_) => "in_limbo",
        Event::TabHeader(_) => "tab_header",
        Event::GameMenuOpened(_) => "game_menu_opened",
        Event::GameMenuClosed => "game_menu_closed",
        Event::GameMenuNotOpen => "game_menu_not_open",
        Event::ShuttingDown(_) => "shutting_down",
        Event::Problem(_) | Event::SavedLoginRefused => "problem",
        Event::LoginPrompt(_) => "login_prompt",
        Event::LoginFailed { .. } | Event::TokenUnread(_) => "login_failed",
        Event::LoginExpired => "login_expired",
        Event::DiscordMessage(_) => "discord_message",
        Event::OtherMessage(_) => "other_message",
        Event::Reacted(_) => "reacted",
        Event::SlashCommand(_) => "slash_command",
        Event::Autocomplete(_) => "autocomplete",
        Event::Press(_) => "press",
        Event::BotAccess { .. } => "bot_access",
        Event::RemovedFromServer(_) => "removed_from_server",
        Event::Servers(_) => "servers",
        Event::MembersIntent(_) => "members_intent",
        Event::JoinedServer { .. } => "joined_server",
        Event::Fetched(_) => "fetched",
        Event::CheckKey => "check_key",
        Event::DirectMessageFailed { .. } => "direct_message_failed",
        Event::MemberFound { .. } => "member_found",
        Event::MembersSearched { .. } => "members_searched",
        Event::MemberSynced { .. } => "member_synced",
        Event::RoleJobDone => "role_job_done",
        Event::Nicknames { .. } => "nicknames",
        Event::ServerMembers { .. } => "server_members",
        Event::Posted { .. } => "posted",
        Event::PostedWithoutId(_) => "posted_without_id",
        Event::AlertLost(_) => "alert_lost",
        Event::CommandsFailed { .. } => "commands_failed",
        Event::WebhookRefused(_) => "webhook_refused",
        Event::WebhooksFull(_) => "webhooks_full",
        Event::MessagesDeleted(_) => "messages_deleted",
        Event::Written(_) => "written",
        Event::BackedUp(_) => "backed_up",
        Event::PlayerHistory(_) => "player_history",
        Event::PlayerHistoryRead { .. } => "player_history_read",
        Event::HeadEmojis(_) => "head_emojis",
        Event::HeadEmojiUploaded { .. } => "head_emoji_uploaded",
        Event::NetworthCalculated { .. } => "networth_calculated",
        Event::MarkUploaded { .. } => "mark_uploaded",
        Event::MayorHeadUploaded { .. } => "mayor_head_uploaded",
    }
}

pub fn action_name(action: &Action) -> &'static str {
    match action {
        Action::PostChat(_) => "post_chat",
        Action::PostCard { .. } => "post_card",
        Action::SetReadiness(_) => "set_readiness",
        Action::SendInGame(_) => "send_in_game",
        Action::PrepareWebhook(_) => "prepare_webhook",
        Action::SetCommands { .. } => "set_commands",
        Action::Reply { .. } => "reply",
        Action::AddReaction { .. } => "add_reaction",
        Action::RemoveReaction { .. } => "remove_reaction",
        Action::Alert { .. } => "alert",
        Action::Audit { .. } => "audit",
        Action::Save(part) => part.name(),
        Action::LinkNotice { .. } => "link_notice",
        Action::FindMember { .. } => "find_member",
        Action::SearchMembers { .. } => "search_members",
        Action::SyncRoles { .. } => "sync_roles",
        Action::ReadLinkedMembers { .. } => "read_linked_members",
        Action::ReadNicknames { .. } => "read_nicknames",
        Action::ReadServerMembers { .. } => "read_server_members",
        Action::Post { .. } => "post",
        Action::DirectMessage { .. } => "direct_message",
        Action::UploadHeadEmoji { .. } => "upload_head_emoji",
        Action::DeleteEmoji { .. } => "delete_emoji",
        Action::UploadMark { .. } => "upload_mark",
        Action::UploadMayorHead(_) => "upload_mayor_head",
        Action::EditMessage { .. } => "edit_message",
        Action::DeleteMessage { .. } => "delete_message",
        Action::SetAccountState(_) => "set_account_state",
        Action::RelayedToGame(_) => "relayed_to_game",
        Action::MessageLost(_) => "message_lost",
        Action::AnsweredLate { .. } => "answered_late",
        Action::LineUnanswered { .. } => "line_unanswered",
        Action::ReactionSeen(_) => "reaction_seen",
        Action::ReactionLineDone(_) => "reaction_line_done",
        Action::LogUnhandled { .. } => "log_unhandled",
        Action::LogCutList(_) => "log_cut_list",
        Action::LogNotificationsOff => "log_notifications_off",
        Action::LogRefusedFetch { .. } => "log_refused_fetch",
        Action::LogUnreadRelease { .. } => "log_unread_release",
        Action::LogUnreadPatchNotes { .. } => "log_unread_patch_notes",
        Action::LogKeyRequest(_) => "log_key_request",
        Action::LogPlayer(_) => "log_player",
        Action::Respond { .. } => "respond",
        Action::EditResponse { .. } => "edit_response",
        Action::PanelRespond { .. } => "panel_respond",
        Action::EditPanel { .. } => "edit_panel",
        Action::SaveSetting(_) => "save_setting",
        Action::ForgetSettings(_) => "forget_settings",
        Action::RecordChange(_) => "record_change",
        Action::BackUp { .. } => "back_up",
        Action::KeepPlayerHistory(_) => "keep_player_history",
        Action::ReadPlayerHistory(_) => "read_player_history",
        Action::ClickInGameMenu { .. } => "click_in_game_menu",
        Action::CloseGameMenu(_) => "close_game_menu",
        Action::ReconnectMinecraft => "reconnect_minecraft",
        Action::TryNow => "try_now",
        Action::StartMinecraft => "start_minecraft",
        Action::Stop(_) => "stop",
        Action::Logout(_) => "logout",
        Action::Fetch(_) | Action::FetchWithGuildKey(_) => "fetch",
        Action::CalculateNetworth { .. } => "calculate_networth",
    }
}
