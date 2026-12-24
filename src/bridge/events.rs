use std::collections::HashMap;
use std::num::NonZeroU64;
use std::time::Duration;

use super::link_suggestions::{ServerMember, ServerMemberRead};
use super::{
    AlertKind, Art, BotAccess, Card, Change, Chat, ChatPost, Fetch, Fetched, HeadEmoji, HeadUpload,
    Link, LostMessage, Mark, MessageRef, Panel, Part, PlayerUuid, Post, PostTag, ReactionEmoji,
    StopReason,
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
    // Hypixel sent a keepalive, which it does every second, so the connection still works.
    KeepAlive,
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
    // A message that relays nothing, such as the answer to a slash command or the notice of a
    // pinned message.
    OtherMessage(MessageRef),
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
    // Every Discord server that the bot is in, also one with an outage, sent before each new
    // connection.
    Servers(Vec<NonZeroU64>),
    // Whether the gateway login has the Server Members intent, sent before each new connection.
    MembersIntent(bool),
    // A user joined this Discord server. Discord sends it only with the Server Members intent.
    JoinedServer {
        server: NonZeroU64,
        member: NonZeroU64,
    },
    Fetched(Fetched),
    // Sent once at start, so the config panel knows whether Hypixel accepts the API key.
    CheckKey,
    // Discord did not take the DM of the notice about this link. `refused` says that Discord
    // refused it, so the member takes no DMs from the bot, and `reply` is the message in the
    // channel that went instead.
    DirectMessageFailed {
        link: Link,
        refused: bool,
        reply: Option<MessageRef>,
    },
    // The answer to a search for the Discord member with this username. The server is the one that
    // was searched, or None when the core knew none, and the search then failed.
    MemberFound {
        server: Option<NonZeroU64>,
        username: String,
        search: MemberSearch,
    },
    // The answer to a read of the linked members' nicknames. As in the answers below, `server` is
    // the one of its action.
    Nicknames {
        server: Option<NonZeroU64>,
        read: NicknameRead,
    },
    ServerMembers {
        server: Option<NonZeroU64>,
        read: ServerMemberRead,
    },
    // What Discord did with a role sync of this member. `in_run` is the one of its action.
    MemberSynced {
        server: Option<NonZeroU64>,
        member: NonZeroU64,
        in_run: bool,
        outcome: SyncOutcome,
    },
    // The role worker finished a job, so the role sync queue has room for one more.
    RoleJobDone,
    // The message of the post with this tag, or None when Discord refused it.
    Posted {
        tag: PostTag,
        message: Option<MessageRef>,
    },
    // A call that set the slash commands of a server failed, or its job was lost, but Discord
    // did not refuse it.
    CommandsFailed {
        server: NonZeroU64,
        shown: bool,
    },
    // Discord refused the webhook of the post, which needs Manage Webhooks.
    WebhookRefused(PostTag),
    // The channel of the post has as many webhooks as Discord allows, and none is the bot's.
    WebhooksFull(PostTag),
    // Discord deleted these messages, or it no longer has the message of an edit.
    MessagesDeleted(Vec<NonZeroU64>),
    // The outcome of a write to the database: each failure, and the first success after one.
    Written(Result<(), String>),
    // The outcome of each Action::BackUp.
    BackedUp(Result<(), String>),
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

#[derive(Debug, Clone, PartialEq)]
pub enum MemberSearch {
    Member(ServerMember),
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
}

#[derive(Debug, Clone, PartialEq)]
pub enum SyncOutcome {
    NotOnServer,
    // Each role of the action's `add` and `remove`, with what Discord did.
    Answered {
        given: Vec<(NonZeroU64, RoleResult)>,
        taken: Vec<(NonZeroU64, RoleResult)>,
        nickname: NicknameResult,
    },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum RoleResult {
    // Discord changed the role, or the member was already as the sync wants.
    Done,
    // Discord answered with a 403.
    Refused,
    Failed,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum NicknameResult {
    // Also for a sync without a nickname.
    Done,
    // Discord refused the nickname, as it does for the server owner and for a member whose
    // highest role is above the bot's.
    Refused,
    // The member has a role in `roles_keeping_name`, so the sync left the nickname as it is.
    Kept,
    Failed,
}

impl SyncOutcome {
    // The answer to a sync that ended before Discord answered any of its changes.
    pub fn failed(add: &[NonZeroU64], remove: &[NonZeroU64], renames: bool) -> SyncOutcome {
        let failed = |roles: &[NonZeroU64]| {
            (roles.iter())
                .map(|&role| (role, RoleResult::Failed))
                .collect()
        };
        SyncOutcome::Answered {
            given: failed(add),
            taken: failed(remove),
            nickname: if renames {
                NicknameResult::Failed
            } else {
                NicknameResult::Done
            },
        }
    }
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
    // The message that the control is on. A form can come without one.
    pub message: Option<MessageRef>,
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
    // A panel that only the member who pressed sees.
    Private(Panel),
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
    // The text, stickers, attachments, and names are those of a message from elsewhere.
    pub forwarded: bool,
    pub reply_to: Option<Reply>,
    pub sticker_names: Vec<String>,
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
    // Sets the slash commands on a Discord server, or takes them all away.
    SetCommands {
        server: NonZeroU64,
        shown: bool,
        // Whether /raw is among them.
        raw: bool,
    },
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
    // Takes back a reaction of the bot.
    RemoveReaction {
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
    // under the box. Without DMs from the bot, or without `dm`, the channel gets the
    // `channel_panel` box, which everyone there sees and which pings the member: as a reply to
    // `message`, or else as a post.
    LinkNotice {
        link: Link,
        panel: Panel,
        channel_panel: Panel,
        below: Option<String>,
        dm: bool,
        channel: NonZeroU64,
        message: Option<NonZeroU64>,
    },
    // Looks for the Discord member with this username on the bridge's Discord server.
    FindMember {
        server: Option<NonZeroU64>,
        username: String,
    },
    // Gives a member the roles in `add`, takes the roles in `remove`, and sets the nickname,
    // unless the member has a role in `roles_keeping_name` after the role changes. Those are the
    // roles at or above the bot's highest role, whose holders Discord refuses to rename, and the
    // nickname exempt roles.
    // Event::MemberSynced answers. Discord's audit log shows `reason` beside each change.
    SyncRoles {
        server: Option<NonZeroU64>,
        member: NonZeroU64,
        add: Vec<NonZeroU64>,
        remove: Vec<NonZeroU64>,
        nickname: Option<String>,
        roles_keeping_name: Vec<NonZeroU64>,
        in_run: bool,
        reason: String,
    },
    // Reads the names and roles of these members on the Discord server, after the role syncs
    // before it. Event::Nicknames answers.
    ReadNicknames {
        server: Option<NonZeroU64>,
        members: Vec<NonZeroU64>,
    },
    // Reads every member of the bridge's Discord server. Event::ServerMembers answers.
    ReadServerMembers {
        server: Option<NonZeroU64>,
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
        current_art: Option<Art>,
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
    // Logged, and counted for the metric of lost messages.
    MessageLost(LostMessage),
    // Logged. The game showed a line of the message this long after its send, when the bridge had
    // given up on it.
    AnsweredLate {
        message: MessageRef,
        after: Duration,
    },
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
    // Writes the scheduled backup of this day, such as 2026-12-24, unless the day has one, and
    // then deletes others until this many are left. Event::BackedUp answers.
    BackUp {
        day: String,
        keep: u32,
    },
    ReconnectMinecraft,
    // Start a session after a stop reason, when no session runs that could reconnect.
    StartMinecraft,
    // The process exits, so the container runtime starts it again.
    Stop(StopReason),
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
