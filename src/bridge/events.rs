use std::collections::HashMap;
use std::num::NonZeroU64;

use super::{
    BotAccess, Card, Change, Chat, ChatPost, Fetch, Fetched, HeadEmoji, Link, MessageRef, Panel,
    PanelInput, Part, PlayerUuid, Post, PostTag,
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
    ShuttingDown,
    // Something an admin needs to know, such as a kick reason or a login error.
    Problem(String),
    LoginPrompt(String),
    DiscordMessage(Box<DiscordMessage>),
    SlashCommand(SlashCommand),
    Autocomplete(Autocomplete),
    ButtonPress(ButtonPress),
    ModalSubmit(ModalSubmit),
    PanelInput(PanelInput),
    // What the bot may do on the Discord server, sent after each change there that can change
    // it, and before each panel input.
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
    // The message of the post with this tag, or None when Discord refused it.
    Posted {
        tag: PostTag,
        message: Option<MessageRef>,
    },
    // Discord refused the webhook of the post, which needs Manage Webhooks.
    WebhookRefused(PostTag),
    // The outcome of a write to the database: each failure, and the first success after one.
    Written(Result<(), String>),
    // The application's emojis at the start, or None when Discord did not list them.
    HeadEmojis(Option<Vec<HeadEmoji>>),
    // The new emoji of a player's head, or None when the upload failed.
    HeadEmojiUploaded {
        uuid: PlayerUuid,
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

#[derive(Debug, PartialEq)]
pub struct ButtonPress {
    pub interaction: Interaction,
    pub button: String,
    pub user: NonZeroU64,
    pub author: DiscordUser,
    pub roles: Vec<NonZeroU64>,
    // Discord's Manage Server permission, which makes the member an admin as on /config.
    pub manager: bool,
    // None in a DM, such as on a waitlist offer.
    pub server: Option<NonZeroU64>,
}

#[derive(Debug, PartialEq)]
pub struct ModalSubmit {
    pub interaction: Interaction,
    pub modal: String,
    // What the member typed into the modal's text fields, in order.
    pub values: Vec<String>,
    pub user: NonZeroU64,
    pub author: DiscordUser,
    pub roles: Vec<NonZeroU64>,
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

#[derive(Debug, PartialEq)]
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
    // A card that answers one Discord message, as a Discord reply to it.
    Reply {
        channel: NonZeroU64,
        message: NonZeroU64,
        card: Card,
    },
    AddReaction {
        channel: NonZeroU64,
        message: NonZeroU64,
        emoji: &'static str,
    },
    RemoveReaction {
        channel: NonZeroU64,
        message: NonZeroU64,
        emoji: &'static str,
    },
    // Posted in the log channel, and logged. Without a log channel, only logged.
    Alert {
        channel: Option<NonZeroU64>,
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
    // The guild channel finds the Discord server.
    SyncRoles {
        channel: Option<NonZeroU64>,
        member: NonZeroU64,
        add: Vec<NonZeroU64>,
        remove: Vec<NonZeroU64>,
        nickname: Option<String>,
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
    // Uploads the head of the player with this UUID as an application emoji, after it deletes
    // the emoji that it replaces. Event::HeadEmojiUploaded answers.
    UploadHeadEmoji {
        uuid: PlayerUuid,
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
    Respond {
        interaction: Interaction,
        response: Response,
    },
    // Replaces a deferred reply with a card.
    EditResponse {
        token: String,
        card: Card,
    },
    PanelRespond {
        interaction: Interaction,
        response: PanelResponse,
    },
    // The answer to an action from a member card on a panel. Core::handle turns it into a line on
    // the card, so it never leaves the core.
    ShowOnCard {
        panel: NonZeroU64,
        // The pick that opened the card, so that another card on the panel never shows it.
        card: NonZeroU64,
        answer: Card,
    },
    // Replaces a settings panel, such as with its summary when it closes.
    EditPanel {
        token: String,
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
// Discord takes the post. The guild and officer channel can be one channel, so a post can hold
// both chats.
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
    pub(super) fn alert(card: Card) -> Action {
        Action::Alert {
            channel: None,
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
