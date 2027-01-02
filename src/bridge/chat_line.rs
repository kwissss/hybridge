use super::PlayerUuid;
use super::directory::valid_player_name;
use super::discord_text::OutsideText;
use super::game_text::{self, Boundary, GameText};
use super::guild_ranks::Rank;
use super::line_parser::{account_joined, other_chat, parse};
use super::ranked_name::RankedName;
use super::rejections::Rejection;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Chat {
    Guild,
    Officer,
}

impl Chat {
    // The Hypixel command that writes into this chat.
    pub fn chat_prefix(self) -> &'static str {
        match self {
            Chat::Guild => "gc",
            Chat::Officer => "oc",
        }
    }
}

// The lines of Hypixel's reply to /g online.
#[derive(Debug, Clone, PartialEq)]
pub enum ListLine {
    Name(String),
    Rank(Rank),
    Members(Vec<String>),
    Total(u32),
    Online(u32),
    End,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Invitation {
    pub inviter: OutsideText,
    // The name in Hypixel's "/guild accept" hint, such as the Guild Master's, which can differ from the inviter's.
    pub accept_as: String,
    pub guild: OutsideText,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ChatLine {
    JoinRequest(RankedName),
    // Another guild invites the bridge account.
    Invitation(Invitation),
    Message {
        chat: Chat,
        // The Hypixel rank and the byte offset of its opening bracket in the line.
        rank: Option<(String, usize)>,
        name: String,
        // The guild rank's tag after the name and the byte offset of its opening bracket.
        tag: Option<(String, usize)>,
        message: String,
    },
    Rejected(Rejection),
    GuildNotification {
        kind: Notification,
        text: String,
        // None for news about the whole guild, such as a level-up.
        player: Option<String>,
        tone: Tone,
    },
    List(ListLine),
    // Hypixel's list at login of the invitations that came while the bridge account was
    // offline.
    OfflineInvitations(Vec<Invitation>),
    // What Hypixel shows only the bridge account when it joins or creates a guild.
    AccountJoined {
        guild: String,
    },
    // Hypixel's confirmation of a change of the account's Private Message Privacy, with the new
    // value.
    MessagePrivacySet {
        value: String,
    },
    // What Hypixel shows only the bridge account when it leaves its guild, is kicked, or its guild
    // is disbanded.
    AccountLeft {
        text: String,
    },
}

impl ChatLine {
    // Whether the line may be the answer to a guild command. Any other line takes its usual way,
    // so no guild command in flight swallows it, even when Hypixel frames it.
    fn may_answer(&self) -> bool {
        match self {
            ChatLine::Rejected(_) | ChatLine::List(_) => true,
            ChatLine::JoinRequest(_)
            | ChatLine::Invitation(_)
            | ChatLine::Message { .. }
            | ChatLine::GuildNotification { .. }
            | ChatLine::OfflineInvitations(_)
            | ChatLine::AccountJoined { .. }
            | ChatLine::MessagePrivacySet { .. }
            | ChatLine::AccountLeft { .. } => false,
        }
    }
}

// A chat line from the game, classified once where it comes in.
#[derive(Clone)]
pub struct ClassifiedLine {
    pub text: String,
    // The colors that start at byte offsets of the text.
    pub colors: Vec<(usize, u32)>,
    pub chat: Option<ChatLine>,
    // Where an answer starts or ends in the packet.
    pub boundaries: Vec<Boundary>,
    // The author of a guild or officer chat line, when Hypixel gave the UUID with it.
    pub author: Option<PlayerUuid>,
}

impl ClassifiedLine {
    // None for a packet that holds neither text nor a boundary.
    pub fn new(text: &str, colors: &[(usize, u32)], sender: Option<PlayerUuid>) -> Option<Self> {
        let GameText {
            text,
            colors,
            boundaries,
        } = game_text::read(text, colors)?;
        let chat = account_joined(&text, &colors).or_else(|| parse(&text));
        // Another line can hold a UUID too, such as that of the receiver of a private message.
        let author = match &chat {
            Some(ChatLine::Message { name, .. }) if valid_player_name(name) => sender,
            _ => None,
        };
        Some(Self {
            text,
            colors,
            chat,
            boundaries,
            author,
        })
    }

    // The packet starts with a boundary, so it opens an answer or closes one.
    pub fn starts_at_boundary(&self) -> bool {
        self.boundaries
            .first()
            .is_some_and(|start| start.after == 0)
    }

    // A private message or party chat is no answer either, as a player chooses its text.
    pub fn may_answer(&self) -> bool {
        match &self.chat {
            Some(chat) => chat.may_answer(),
            None => !other_chat(&self.text),
        }
    }

    pub fn parts(&self) -> impl Iterator<Item = &str> {
        self.text.lines().map(str::trim)
    }
}

// Whether a guild notification is good or bad news for the guild.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Tone {
    Good,
    Bad,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Notification {
    JoinedGuild,
    LeftGuild,
    Kicked,
    Promoted,
    Demoted,
    // The Guild Master gave the guild to the player.
    Transferred,
    GuildChatMuted,
    GuildChatUnmuted,
    // A player mute in guild chat.
    Muted,
    Unmuted,
    LoggedIn,
    LoggedOut,
    // Slow chat turned on or off.
    ChatThrottle,
    // A guild level-up, a completed guild quest tier, or a gift.
    News,
}
