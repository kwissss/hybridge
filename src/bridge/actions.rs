use std::num::NonZeroU64;
use std::time::Duration;

use super::{
    AlertKind, Art, Card, Change, Chat, ChatPost, FailedTry, Fetch, GainQuestion, Interaction,
    KeyRequest, Link, LostMessage, Mark, Mayor, MemberSync, MessageRef, NetworthQuestion, Panel,
    Part, PlayerHistoryEntry, PlayerLog, PlayerUuid, Post, PostTag, ReactionEmoji,
    ReactionLineOutcome, SeenReaction, StopReason,
};

// What a /logout is for.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Logout {
    // The account that the bridge knows by name.
    Account,
    // A saved login that failed. It must not end a login that worked in the meantime.
    SavedLogin,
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
pub enum Action {
    // An answer of the bridge in the card look.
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
    // Posted in the log channel, and logged. Without a log channel, only logged. Discord pings the
    // role, which the card names. With a tag, Event::Posted carries it back, without a message when
    // nothing was posted. With a failed try, Event::AlertLost carries that back when the post is lost.
    Alert {
        tag: Option<PostTag>,
        failed_try: Option<FailedTry>,
        channel: Option<NonZeroU64>,
        kind: AlertKind,
        role: Option<NonZeroU64>,
        card: Card,
    },
    Audit {
        channel: Option<NonZeroU64>,
        card: Card,
    },
    // A part of the kept state changed, so the store gets all of it.
    Save(Part),
    // The notice about a link that the member did not ask for: a DM that makes no sound. Without
    // DMs from the bot, or without `dm`, the channel gets the `channel_card`, which everyone there
    // sees and which pings the member: as a reply to `message`, or else as a post.
    LinkNotice {
        link: Link,
        card: Card,
        channel_card: Card,
        dm: bool,
        channel: NonZeroU64,
        message: Option<NonZeroU64>,
    },
    // Looks for the Discord member with this username on the bridge's Discord server.
    FindMember {
        server: Option<NonZeroU64>,
        username: String,
    },
    // Looks for the Discord members whose username or nickname on the bridge's Discord server starts
    // with this name. Event::MembersSearched answers.
    SearchMembers {
        server: Option<NonZeroU64>,
        name: String,
    },
    // Event::MemberSynced answers.
    SyncRoles(MemberSync),
    // Reads the roles and nicknames of these members with one request, ahead of their role syncs.
    // Only Event::RoleJobDone answers.
    ReadLinkedMembers {
        server: Option<NonZeroU64>,
        members: Vec<NonZeroU64>,
    },
    // Reads the names and roles of these members on the Discord server, after the role syncs
    // before it. Event::Nicknames answers.
    ReadNicknames {
        server: Option<NonZeroU64>,
        members: Vec<NonZeroU64>,
    },
    // Reads every member of the bridge's Discord server, unless the server is too large.
    // Event::ServerMembers answers.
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
    // Uploads the head of a mayor as an application emoji. Event::MayorHeadUploaded answers.
    UploadMayorHead(Mayor),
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
        // The members whom the post pinged. An edit pings nobody again, but Discord takes the
        // mention of a member out of the message when the edit does not allow it.
        pings: Vec<NonZeroU64>,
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
    // Logged with the kind of the line, such as `gc`, and without its text. A line that belongs to
    // no message, such as the online line or one whose message was deleted, got no answer from
    // Hypixel in time.
    LineUnanswered {
        kind: &'static str,
    },
    // Logged and counted: a member's reaction to a player's line, also one that is ignored.
    ReactionSeen(SeenReaction),
    // Logged and counted, once the send queue is done with a reaction line.
    ReactionLineDone(ReactionLineOutcome),
    // An unhandled line, with the times it came since its last entry.
    LogUnhandled {
        line: String,
        count: u32,
    },
    // The lines of a member list whose names do not add up to its counts.
    LogCutList(Vec<String>),
    // Hypixel refused the fetch with the Guild key, but not the key itself.
    LogRefusedFetch {
        fetch: Fetch,
        cause: String,
    },
    // Hypixel did not turn on the guild join and leave notifications of the bridge account.
    LogNotificationsOff,
    // GitHub answered the read of the latest release with this status and no plain version.
    LogUnreadRelease {
        status: u16,
    },
    // Hypixel's forum gave no patch notes, with the status of its answer, if it gave one.
    LogUnreadPatchNotes {
        status: Option<u16>,
        warns: bool,
    },
    // Logged: a request that carries a Hypixel key goes out.
    LogKeyRequest(KeyRequest),
    // Logged, with the player in fields of the line.
    LogPlayer(PlayerLog),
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
    // For the file of the player history. Event::PlayerHistory answers when that fails.
    KeepPlayerHistory(PlayerHistoryEntry),
    // Event::PlayerHistoryRead answers.
    ReadPlayerHistory(GainQuestion),
    // One left click. Event::GameMenuNotOpen answers when that menu is not open, or its item is
    // another one than in Event::GameMenuOpened.
    ClickInGameMenu {
        container: i32,
        slot: u16,
    },
    // Closes the menu with this container ID, if it is open.
    CloseGameMenu(i32),
    ReconnectMinecraft,
    // End the wait before the next try. Without a wait it does nothing.
    TryNow,
    // Start a session after a stop reason, when no session runs that could reconnect.
    StartMinecraft,
    // The process exits, so the container runtime starts it again.
    Stop(StopReason),
    // Remove the saved login and start a new Microsoft login.
    Logout(Logout),
    // Without a key, or with the application key where Hypixel asks for one.
    Fetch(Fetch),
    FetchWithGuildKey(Fetch),
    CalculateNetworth {
        player: PlayerUuid,
        // The name of the profile, because a player can have two calculations at once.
        profile: String,
        question: Box<NetworthQuestion>,
    },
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
    pub(super) fn alert(kind: AlertKind, card: impl Into<Card>) -> Action {
        Self::alert_with(None, None, kind, card)
    }

    // The owner of the tag gets the message of the alert.
    pub(super) fn tagged_alert(tag: PostTag, kind: AlertKind, card: impl Into<Card>) -> Action {
        Self::alert_with(Some(tag), None, kind, card)
    }

    pub(super) fn try_alert(failed: FailedTry, kind: AlertKind, card: impl Into<Card>) -> Action {
        Self::alert_with(None, Some(failed), kind, card)
    }

    fn alert_with(
        tag: Option<PostTag>,
        failed_try: Option<FailedTry>,
        kind: AlertKind,
        card: impl Into<Card>,
    ) -> Action {
        Action::Alert {
            tag,
            failed_try,
            channel: None,
            kind,
            role: None,
            card: card.into(),
        }
    }

    // Core::handle addresses it to the log channel.
    pub(super) fn audit(card: impl Into<Card>) -> Action {
        Action::Audit {
            channel: None,
            card: card.into(),
        }
    }
}
