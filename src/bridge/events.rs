use std::collections::HashMap;
use std::num::NonZeroU64;
use std::time::Duration;

use super::link_suggestions::{ServerMember, ServerMemberRead};
use super::{
    BotAccess, CalculatedNetworth, FailedTry, Fetched, HeadEmoji, HeadUpload, Link, Mark, Mayor,
    MessageRef, NetworthFailure, Numbers, PlayerHistoryNews, PlayerUuid, PostOutcome, PostTag,
    Reaction, StopReason, SyncOutcome,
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
    // The bridge waits before its next try to get into the game. It comes after the event of the
    // failure or the disconnect.
    WaitStarted,
    // A try to get into the game starts: a login, with the connection after it, or a connection
    // with the held login. It can come without a wait before it.
    TryStarted,
    // A try did not reach Hypixel, with the error.
    ConnectFailed(String),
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
    // Whether the bridge account is in Limbo. Nothing comes when Hypixel sends no location events.
    InLimbo(bool),
    // The header of the tab list, as plain text. Hypixel writes it in the language of the account.
    TabHeader(String),
    // Hypixel opened this menu for the bridge account.
    GameMenuOpened(GameMenu),
    // The menu of the bridge account closed, and not by Action::CloseGameMenu.
    GameMenuClosed,
    // Action::ClickInGameMenu named a menu that is no longer open, or an item that changed since
    // the menu opened, so no click went out.
    GameMenuNotOpen,
    // Why the bridge stops, for its trace.
    ShuttingDown(StopReason),
    // Something an admin needs to know, such as a failed refresh of the saved login.
    Problem(String),
    // Microsoft no longer accepts the saved login, and no login runs because of that yet.
    SavedLoginRefused,
    LoginPrompt(String),
    // The login of the bridge account failed.
    LoginFailed {
        problem: String,
        // The next try uses the saved token again. Otherwise it can bring a new code.
        saved_login: bool,
    },
    // The login failed, because the database did not give the saved login. The next try reads it
    // again.
    TokenUnread(String),
    // Nobody logged in with the login code before it expired. A new code follows at once.
    LoginExpired,
    DiscordMessage(Box<DiscordMessage>),
    // A message that relays nothing, such as the answer to a slash command or the notice of a
    // pinned message.
    OtherMessage(MessageRef),
    // Sent only for a new reaction, not for one that a member takes off.
    Reacted(Box<Reaction>),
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
        username: String,
        bot: bool,
    },
    Fetched(Fetched),
    // Sent once at start, so the config panel knows whether Hypixel accepts each key that is set.
    CheckKey,
    // Discord did not take the DM of the notice about this link. `refused` says that Discord
    // refused it, so the member takes no DMs from the bot, and `reply` is what came of the
    // message in the channel that went instead.
    DirectMessageFailed {
        link: Link,
        refused: bool,
        reply: PostOutcome,
    },
    // The answer to a search for the Discord member with this username. The server is the one that
    // was searched, or None when the core knew none, and the search then failed.
    MemberFound {
        server: Option<NonZeroU64>,
        username: String,
        search: MemberSearch,
    },
    // The answer to a search for the Discord members with this name. The server is the one that
    // was searched, also after a failure.
    MembersSearched {
        server: Option<NonZeroU64>,
        name: String,
        search: NameSearch,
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
    // Discord took the post with this tag, but its answer cannot be read.
    PostedWithoutId(PostTag),
    // The post of the alert about this failed try failed, or its job was lost.
    AlertLost(FailedTry),
    // A call that read or set the slash commands of a server failed, or its job was lost, but
    // Discord did not refuse it.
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
    PlayerHistory(PlayerHistoryNews),
    // The earlier numbers for the question with this ID, or None when the read failed.
    PlayerHistoryRead {
        question: u64,
        earlier: Option<Numbers>,
    },
    // The application's emojis at the start, or None when Discord did not list them.
    HeadEmojis(Option<Vec<HeadEmoji>>),
    HeadEmojiUploaded {
        uuid: PlayerUuid,
        upload: HeadUpload,
    },
    // The networth on one profile, which answers Action::CalculateNetworth.
    NetworthCalculated {
        player: PlayerUuid,
        profile: String,
        total: Result<CalculatedNetworth, NetworthFailure>,
    },
    // The new emoji of a mark, or None when the upload failed.
    MarkUploaded {
        mark: Mark,
        emoji: Option<NonZeroU64>,
    },
    // The new emoji of a mayor's head, or None when the upload failed.
    MayorHeadUploaded {
        mayor: Mayor,
        emoji: Option<NonZeroU64>,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct GameMenu {
    // Hypixel's number of this opening of the menu, which a click and a close name.
    pub container: i32,
    pub title: String,
    // In the order of the slots, without the items that have no name of their own.
    pub items: Vec<GameMenuItem>,
}

// The texts are plain, without colors.
#[derive(Debug, Clone, PartialEq)]
pub struct GameMenuItem {
    pub slot: u16,
    pub name: String,
    pub lines: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum MemberSearch {
    Member(ServerMember),
    NoMember,
    // Discord did not answer, so the search says nothing about the member.
    Failed,
}

#[derive(Debug, Clone, PartialEq)]
pub enum NameSearch {
    // The members that Discord found, without the bots.
    Members(Vec<ServerMember>),
    // Discord did not answer, so the search says nothing about the members.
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
    pub username: String,
    // The member's name as the server shows it.
    pub name: String,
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

#[derive(Debug, Clone, PartialEq)]
pub struct Button {
    // What the core reads a press by, or the address of a link button.
    pub id: String,
    pub label: &'static str,
    pub kind: ButtonKind,
    pub emoji: Option<&'static str>,
    // A grey button, which Discord shows but does not let anyone press.
    pub disabled: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ButtonKind {
    Grey,
    // Says yes to a request.
    Green,
    // Refuses, or takes something away.
    Red,
    // Opens its address in the browser, and the bridge hears nothing of it. So it still works on a
    // card that ended.
    Link,
}

impl Button {
    pub(super) fn link(label: &'static str, address: String) -> Self {
        Self {
            id: address,
            label,
            kind: ButtonKind::Link,
            emoji: None,
            disabled: false,
        }
    }
}

// A chat line as the game shows it: the text, and the colors that start at
// byte offsets in it.
#[derive(Debug, PartialEq)]
pub struct ChatText {
    pub text: String,
    pub colors: Vec<(usize, u32)>,
    // The player whose profile a click on the start of the line opens. Only a guild or officer
    // chat line has its author there.
    pub sender: Option<PlayerUuid>,
}

#[derive(Debug, PartialEq)]
pub struct DiscordMessage {
    pub id: NonZeroU64,
    pub channel: NonZeroU64,
    pub user: NonZeroU64,
    pub author: DiscordUser,
    pub roles: Vec<NonZeroU64>,
    pub content: String,
    // The text, stickers, attachments, voice message, and names are those of a message from elsewhere.
    pub forwarded: bool,
    pub reply_to: Option<Reply>,
    pub sticker_names: Vec<String>,
    pub attachments: Vec<Attachment>,
    pub voice_message: Option<VoiceMessage>,
    // The question of the message's poll, empty when the poll has none.
    pub poll: Option<String>,
    pub names: MentionNames,
    // The Discord server, for a link to the message.
    pub server: Option<NonZeroU64>,
    // It came while Discord resumed a lost connection, so it can be old.
    pub resent: bool,
}

#[derive(Debug, PartialEq)]
pub struct Attachment {
    pub url: String,
    pub content_type: Option<String>,
}

#[derive(Debug, PartialEq)]
pub struct VoiceMessage {
    // None when Discord gives no length that can be one.
    pub length: Option<Duration>,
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
    // For a post of a webhook, the ID of the webhook.
    pub user: NonZeroU64,
    // The text of the first section of a post of the bridge itself, empty when it is no card.
    pub bridge_post: Option<String>,
    pub message: NonZeroU64,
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
