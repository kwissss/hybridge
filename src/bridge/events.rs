use std::collections::HashMap;
use std::num::NonZeroU64;

use super::link_suggestions::ServerMemberRead;
use super::{
    BotAccess, Card, Change, Chat, ChatPost, Fetch, Fetched, HeadEmoji, HeadUpload, Link, Mark,
    MessageRef, Panel, Part, PlayerUuid, Post, PostTag, ReactionEmoji,
};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Side {
    Minecraft,
    Discord,
}

#[derive(Debug, PartialEq)]
pub enum Event {
    ChatLine(ChatText),
    Connected(Side),
    Disconnected(Side),
    // Hypixel closed the connection, with the reason it gave.
    Closed(String),
    // The bridge account logged in, with its name and its UUID.
    BridgeAccount {
        name: String,
        uuid: PlayerUuid,
    },
    Tick,
    // Why the bridge stops, for its trace.
    ShuttingDown(StopReason),
    // Something an admin needs to know, such as a kick reason or a login error.
    Problem(String),
    LoginPrompt(String),
    // The login of the bridge account failed, with the problem. The next try brings a new code.
    LoginFailed(String),
    // Nobody logged in with the login code before it expired. A new code follows at once.
    LoginExpired,
    DiscordMessage(Box<DiscordMessage>),
    SlashCommand(SlashCommand),
    Autocomplete(Autocomplete),
    Press(Press),
    // What the bot may do on the Discord server, sent after each change there that can change
    // it, and before each slash command and press there.
    BotAccess {
        server: NonZeroU64,
        access: BotAccess,
    },
    // The bot is no longer in this Discord server, and not because of an outage there.
    RemovedFromServer(NonZeroU64),
    Fetched(Fetched),
    // Sent once at start, so the config panel knows whether Hypixel accepts the API key.
    CheckKey,
    // Discord took neither the DM nor the reply in the channel, for the notice about this link.
    DirectMessageFailed(Link),
    // The answer to a search for the Discord member with this username.
    MemberFound {
        username: String,
        search: MemberSearch,
    },
    // The answer to a read of the roles that this Discord member has now.
    MemberRoles {
        member: NonZeroU64,
        roles: MemberRoles,
    },
    // Discord refused to change this member's nickname, as it does for the server owner and
    // for a member whose highest role is above the bot's.
    NicknameRefused(NonZeroU64),
    // The answer to a read of the linked members' nicknames.
    Nicknames(NicknameRead),
    ServerMembers(ServerMemberRead),
    // What Discord did with the role sync of this member in a sync run.
    MemberSynced {
        member: NonZeroU64,
        outcome: SyncOutcome,
    },
    // The role worker finished a job, so the role sync queue has room for one more.
    RoleJobDone,
    // The message of the post with this tag, or None when Discord refused it.
    Posted {
        tag: PostTag,
        message: Option<MessageRef>,
    },
    // Discord refused the webhook of the post, which needs Manage Webhooks.
    WebhookRefused(PostTag),
    // Discord deleted these messages, or it no longer has the message of an edit.
    MessagesDeleted(Vec<NonZeroU64>),
    // The outcome of a write to the database: each failure, and the first success after one.
    Written(Result<(), String>),
    // The application's emojis at the start, or None when Discord did not list them.
    HeadEmojis(Option<Vec<HeadEmoji>>),
    HeadEmojiUploaded {
        uuid: PlayerUuid,
        upload: HeadUpload,
    },
    // The new emoji of a mark, or None when the upload failed.
    MarkUploaded {
        mark: Mark,
        emoji: Option<NonZeroU64>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MemberSearch {
    Member(NonZeroU64),
    NoMember,
    // Discord did not answer, so the search says nothing about the member.
    Failed,
}

#[derive(Debug, Clone, PartialEq)]
pub enum NicknameRead {
    // The linked members on the Discord server. A member who is not there is left out.
    Members(Vec<NamedMember>),
    // Discord did not answer, so the read says nothing about the nicknames.
    Failed,
}

#[derive(Debug, Clone, PartialEq)]
pub struct NamedMember {
    pub member: NonZeroU64,
    // The name that the server shows: the nickname, else the display name, else the username.
    pub name: String,
    pub roles: Vec<NonZeroU64>,
    pub owner: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SyncOutcome {
    Done,
    // Discord refused the nickname, as it does for the server owner and for a member whose
    // highest role is above the bot's.
    NicknameRefused,
    NotOnServer,
    // Discord refused or failed a role or the nickname for another reason.
    Failed,
}

#[derive(Debug, Clone, PartialEq)]
pub enum MemberRoles {
    Roles(Vec<NonZeroU64>),
    // Discord did not answer, so the read says nothing about the roles.
    Failed,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Interaction {
    pub id: NonZeroU64,
    pub token: String,
}

#[derive(Debug, PartialEq)]
pub struct SlashCommand {
    pub interaction: Interaction,
    pub name: String,
    // In the order of the command's definition.
    pub arguments: Vec<String>,
    pub channel: NonZeroU64,
    pub user: NonZeroU64,
    pub author: DiscordUser,
    pub roles: Vec<NonZeroU64>,
    // Discord's Manage Server permission, which opens /config before any role is set.
    pub manager: bool,
    // None in a DM.
    pub server: Option<NonZeroU64>,
}

// A member types into an option of a slash command, and Discord asks for suggestions.
#[derive(Debug, PartialEq)]
pub struct Autocomplete {
    pub interaction: Interaction,
    pub command: String,
    pub option: String,
    pub typed: String,
    pub server: Option<NonZeroU64>,
}

// A press of a button, a pick in a menu, or a sent form, on any message of the bridge. The core
// reads what it means from the control's ID.
#[derive(Debug, PartialEq)]
pub struct Press {
    pub interaction: Interaction,
    pub kind: PressKind,
    // The ID of the button, the menu, or the form, as the core wrote it.
    pub control: String,
    // The picked channels, roles, or options, or what the member typed into a form's text
    // fields, in order.
    pub values: Vec<String>,
    // The picked users of a member menu who are bots.
    pub bots: Vec<NonZeroU64>,
    pub user: NonZeroU64,
    // The member's name as the server shows it.
    pub name: String,
    // The URL of the member's avatar, for the picture of an audit entry.
    pub avatar: String,
    pub roles: Vec<NonZeroU64>,
    // Discord's Manage Server permission, which makes the member an admin as on /config.
    pub manager: bool,
    // None in a DM, such as on a waitlist offer.
    pub server: Option<NonZeroU64>,
}

// The kind of Discord interaction that brought a press, which its trace shows.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PressKind {
    // A button or a menu.
    Control,
    Form,
}

#[derive(Debug, PartialEq)]
pub enum Response {
    // Discord shows "thinking" until EditResponse replaces it.
    Deferred {
        ephemeral: bool,
    },
    // Replaces the card of a pressed button.
    UpdateCard(Card),
    // A card that only the member who pressed or picked sees.
    PrivateCard(Card),
    // A card that everyone in the channel sees.
    Card(Card),
    // A form with one text field, shown to the member who pressed a button.
    Modal {
        id: String,
        title: String,
        label: String,
        description: String,
    },
    // The names that Discord offers under an option while the member types.
    Suggestions(Vec<String>),
    // Ends Discord's wait on a pressed button, menu, or form, and leaves its message as it is.
    Unchanged,
}

#[derive(Debug, PartialEq)]
pub enum PanelResponse {
    // A settings panel that everyone in the channel sees.
    Open(Panel),
    // Replaces the panel of a pressed control.
    Update(Panel),
    // A form whose text fields hold the current values.
    Form {
        id: String,
        title: String,
        fields: Vec<FormField>,
    },
}

#[derive(Debug, PartialEq)]
pub struct FormField {
    pub label: String,
    pub value: String,
    pub long: bool,
    pub max_length: u16,
    pub required: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Button {
    pub id: String,
    pub label: &'static str,
    pub danger: bool,
    pub emoji: Option<&'static str>,
    // A grey button, which Discord shows but does not let anyone press.
    pub disabled: bool,
}

// A chat line as the game shows it: the text, and the colors that start at
// byte offsets in it.
#[derive(Debug, PartialEq)]
pub struct ChatText {
    pub text: String,
    pub colors: Vec<(usize, u32)>,
}

#[derive(Debug, PartialEq)]
pub struct DiscordMessage {
    pub id: NonZeroU64,
    pub channel: NonZeroU64,
    pub user: NonZeroU64,
    pub author: DiscordUser,
    pub roles: Vec<NonZeroU64>,
    pub content: String,
    pub reply_to: Option<Reply>,
    pub sticker: bool,
    pub attachments: Vec<Attachment>,
    pub names: MentionNames,
    // The Discord server, for a link to the message.
    pub server: Option<NonZeroU64>,
}

#[derive(Debug, PartialEq)]
pub struct Attachment {
    pub url: String,
    pub content_type: Option<String>,
}

#[derive(Debug, PartialEq)]
pub struct DiscordUser {
    pub display_name: String,
    pub username: String,
    pub bot: bool,
}

#[derive(Debug, PartialEq)]
pub struct Reply {
    pub author: DiscordUser,
    pub bridge_post: Option<BridgePost>,
    pub message: NonZeroU64,
}

// A post of the bridge itself.
#[derive(Debug, PartialEq)]
pub enum BridgePost {
    Embeds(Vec<PostedEmbed>),
    // The text of the card's first section.
    Card(String),
}

#[derive(Debug, PartialEq)]
pub struct PostedEmbed {
    pub author: String,
    pub icon_url: Option<String>,
}

#[derive(Debug, Default, Clone, PartialEq)]
pub struct MentionNames {
    pub users: HashMap<u64, String>,
    pub roles: HashMap<u64, String>,
    pub channels: HashMap<u64, String>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LinkEncoder {
    Pridge,
    Placeholder,
}

#[derive(Debug, PartialEq)]
pub enum Action {
    // Relayed lines in the card or embed look.
    PostChat(ChatPost),
    PostCard {
        channel: NonZeroU64,
        card: Card,
    },
    SetReadiness(bool),
    SendInGame(String),
    // Finds or makes the webhook of a bridge channel ahead of its first post as the player.
    PrepareWebhook(NonZeroU64),
    // A card that answers one Discord message, as a Discord reply to it.
    Reply {
        channel: NonZeroU64,
        message: NonZeroU64,
        card: Card,
    },
    AddReaction {
        channel: NonZeroU64,
        message: NonZeroU64,
        emoji: ReactionEmoji,
    },
    // Posted in the log channel, and logged. Without a log channel, only logged.
    Alert {
        channel: Option<NonZeroU64>,
        kind: AlertKind,
        card: Card,
    },
    Audit {
        channel: Option<NonZeroU64>,
        card: Card,
    },
    // A part of the kept state changed, so the store gets all of it.
    Save(Part),
    // The notice about an auto-link: a DM in the panel layout that makes no sound, with a line
    // under the box. Without DMs from the bot, the member gets the box as a reply to their
    // message, which everyone in the channel sees.
    LinkNotice {
        link: Link,
        panel: Panel,
        below: Option<String>,
        channel: NonZeroU64,
        message: NonZeroU64,
    },
    // Looks for the Discord member with this username. The guild channel finds the server.
    FindMember {
        channel: Option<NonZeroU64>,
        username: String,
    },
    // Gives a member the roles in `add`, takes the roles in `remove`, and sets the nickname.
    // The guild channel finds the Discord server. In a sync run, Event::MemberSynced answers.
    SyncRoles {
        channel: Option<NonZeroU64>,
        member: NonZeroU64,
        add: Vec<NonZeroU64>,
        remove: Vec<NonZeroU64>,
        nickname: Option<String>,
        in_run: bool,
    },
    // Reads the names and roles of these members on the Discord server, after the role syncs
    // before it. Event::Nicknames answers. The guild channel finds the Discord server.
    ReadNicknames {
        channel: Option<NonZeroU64>,
        members: Vec<NonZeroU64>,
    },
    // Reads every member of the Discord server. Event::ServerMembers answers. The guild channel
    // finds the Discord server.
    ReadServerMembers {
        channel: Option<NonZeroU64>,
    },
    // Reads the roles that a member has now, after the role syncs before it. Event::MemberRoles
    // answers. The guild channel finds the Discord server.
    ReadMemberRoles {
        channel: Option<NonZeroU64>,
        member: NonZeroU64,
    },
    // A post whose message ID the core needs. Event::Posted gives it back with the same tag.
    Post {
        tag: PostTag,
        post: Post,
    },
    // Uploads the face of the player with this UUID as an application emoji of this name, after
    // it deletes the emoji that it replaces. A face with the art of the player's current emoji
    // uploads and deletes nothing. Event::HeadEmojiUploaded answers.
    UploadHeadEmoji {
        uuid: PlayerUuid,
        name: String,
        replaces: Option<NonZeroU64>,
        current_art: Option<String>,
    },
    DeleteEmoji {
        emoji: NonZeroU64,
    },
    // Uploads the image of a mark as an application emoji, after it deletes the emoji that it
    // replaces. Event::MarkUploaded answers.
    UploadMark {
        mark: Mark,
        replaces: Option<NonZeroU64>,
    },
    // A DM with a card, whose message ID nobody needs.
    DirectMessage {
        member: NonZeroU64,
        card: Card,
    },
    // Replaces a card that the bot posted. Buttons that are not enabled show, but nobody can
    // press them.
    EditMessage {
        message: MessageRef,
        card: Card,
        enabled: bool,
    },
    DeleteMessage {
        message: MessageRef,
    },
    SetAccountState(AccountState),
    // The game showed a message from Discord, which counts for the metric of relayed messages.
    RelayedToGame(Chat),
    // An unhandled line, with the times it came since its last entry.
    LogUnhandled {
        line: String,
        count: u32,
    },
    // The lines of a member list whose names do not add up to its counts.
    LogCutList(Vec<String>),
    Respond {
        interaction: Interaction,
        response: Response,
    },
    // Replaces a deferred reply with a card.
    EditResponse {
        interaction: Interaction,
        card: Card,
    },
    PanelRespond {
        interaction: Interaction,
        response: PanelResponse,
    },
    // Replaces a settings panel, such as with its summary when it closes.
    EditPanel {
        interaction: Interaction,
        panel: Panel,
    },
    SaveSetting(Change),
    // Removes these settings from the store, with no row in the change history.
    ForgetSettings(Vec<&'static str>),
    // The change history's row of a change of kept state, which saves with Action::Save.
    RecordChange(Change),
    ReconnectMinecraft,
    // Log the bridge account out and start a new Microsoft login.
    Logout,
    Fetch(Fetch),
}

// The messages from one chat in a post. They count for the metric of relayed messages once
// Discord takes the post.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Relayed {
    pub chat: Chat,
    pub messages: u32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum AccountState {
    Speaking,
    Muted,
    OutsideGuild,
}

// Why the bridge stops: a signal, the part of the bridge that stopped, or a stuck core.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum StopReason {
    Sigterm,
    Sigint,
    Core,
    // The core finished no event for longer than the liveness probe allows.
    CoreStalled,
    DiscordGateway,
    MinecraftThread,
    TokenRefresh,
    DiscordPosts,
    DiscordEdits,
    RoleSync,
    DatabaseWriter,
    HealthServer,
    MetricsServer,
}

impl StopReason {
    pub fn name(self) -> &'static str {
        match self {
            StopReason::Sigterm => "sigterm",
            StopReason::Sigint => "sigint",
            StopReason::Core => "core",
            StopReason::CoreStalled => "core_stalled",
            StopReason::DiscordGateway => "discord_gateway",
            StopReason::MinecraftThread => "minecraft_thread",
            StopReason::TokenRefresh => "token_refresh",
            StopReason::DiscordPosts => "discord_posts",
            StopReason::DiscordEdits => "discord_edits",
            StopReason::RoleSync => "role_sync",
            StopReason::DatabaseWriter => "database_writer",
            StopReason::HealthServer => "health_server",
            StopReason::MetricsServer => "metrics_server",
        }
    }
}

// What an alert is about, which names it on its span.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum AlertKind {
    AccountJoined,
    ApiKeyRefused,
    AutoRanksSkipped,
    BackOnline,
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
    Invitation,
    InvitationAccepted,
    LoggingOut,
    LoginExpired,
    LoginPrompt,
    Muted,
    OfferDmFailed,
    OfferInviteFailed,
    OutsideGuild,
    Problem,
    Reconnecting,
    ReconnectsStopped,
    SignUpNotPosted,
    Speaking,
    Stopping,
    UnexpectedStop,
    WebhookRefused,
}

impl AlertKind {
    pub fn name(self) -> &'static str {
        match self {
            AlertKind::AccountJoined => "account_joined",
            AlertKind::ApiKeyRefused => "api_key_refused",
            AlertKind::AutoRanksSkipped => "auto_ranks_skipped",
            AlertKind::BackOnline => "back_online",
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
            AlertKind::Invitation => "invitation",
            AlertKind::InvitationAccepted => "invitation_accepted",
            AlertKind::LoggingOut => "logging_out",
            AlertKind::LoginExpired => "login_expired",
            AlertKind::LoginPrompt => "login_prompt",
            AlertKind::Muted => "muted",
            AlertKind::OfferDmFailed => "offer_dm_failed",
            AlertKind::OfferInviteFailed => "offer_invite_failed",
            AlertKind::OutsideGuild => "outside_guild",
            AlertKind::Problem => "problem",
            AlertKind::Reconnecting => "reconnecting",
            AlertKind::ReconnectsStopped => "reconnects_stopped",
            AlertKind::SignUpNotPosted => "sign_up_not_posted",
            AlertKind::Speaking => "speaking",
            AlertKind::Stopping => "stopping",
            AlertKind::UnexpectedStop => "unexpected_stop",
            AlertKind::WebhookRefused => "webhook_refused",
        }
    }
}

impl Action {
    // Core::handle addresses it to the log channel.
    pub(super) fn alert(kind: AlertKind, card: Card) -> Action {
        Action::Alert {
            channel: None,
            kind,
            card,
        }
    }

    // Core::handle addresses it to the log channel.
    pub(super) fn audit(card: Card) -> Action {
        Action::Audit {
            channel: None,
            card,
        }
    }
}
