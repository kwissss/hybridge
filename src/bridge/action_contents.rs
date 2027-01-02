use std::num::NonZeroU64;

use super::{Action, Card, ChatPost, Post, RelayedLines, Response};

// Where a post goes, so posts to one place keep their order.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Place {
    Channel(NonZeroU64),
    Dm(NonZeroU64),
}

impl Action {
    // Every card that leaves the core passes here, so a new action names its card or says it has none.
    // The two cards of a link notice stay out, so neither can have the head of a player.
    pub(super) fn card_mut(&mut self) -> Option<&mut Card> {
        match self {
            Action::PostCard { card, .. }
            | Action::Reply { card, .. }
            | Action::Alert { card, .. }
            | Action::Audit { card, .. }
            | Action::DirectMessage { card, .. }
            | Action::EditMessage { card, .. }
            | Action::EditResponse { card, .. }
            | Action::Post {
                post: Post::Card { card, .. } | Post::Dm { card, .. },
                ..
            } => Some(card),
            Action::PostChat(ChatPost { lines, .. })
            | Action::Post {
                post: Post::Chat(ChatPost { lines, .. }),
                ..
            } => match lines {
                RelayedLines::Card(card) | RelayedLines::PlayerCard { card, .. } => Some(card),
                RelayedLines::Player { .. } => None,
            },
            Action::Respond { response, .. } => match response {
                Response::Card(card) | Response::UpdateCard(card) | Response::PrivateCard(card) => {
                    Some(card)
                }
                Response::Deferred { .. }
                | Response::Modal { .. }
                | Response::Suggestions(_)
                | Response::Unchanged => None,
            },
            Action::SetReadiness(_)
            | Action::SendInGame(_)
            | Action::PrepareWebhook(_)
            | Action::SetCommands { .. }
            | Action::AddReaction { .. }
            | Action::RemoveReaction { .. }
            | Action::Save(_)
            | Action::LinkNotice { .. }
            | Action::FindMember { .. }
            | Action::SearchMembers { .. }
            | Action::SyncRoles { .. }
            | Action::ReadLinkedMembers { .. }
            | Action::ReadNicknames { .. }
            | Action::ReadServerMembers { .. }
            | Action::UploadHeadEmoji { .. }
            | Action::DeleteEmoji { .. }
            | Action::UploadMark { .. }
            | Action::UploadMayorHead(_)
            | Action::DeleteMessage { .. }
            | Action::SetAccountState(_)
            | Action::RelayedToGame(_)
            | Action::MessageLost(_)
            | Action::AnsweredLate { .. }
            | Action::LineUnanswered { .. }
            | Action::ReactionSeen(_)
            | Action::ReactionLineDone(_)
            | Action::LogUnhandled { .. }
            | Action::LogCutList(_)
            | Action::LogNotificationsOff
            | Action::LogRefusedFetch { .. }
            | Action::LogUnreadRelease { .. }
            | Action::LogUnreadPatchNotes { .. }
            | Action::LogKeyRequest(_)
            | Action::LogPlayer(_)
            | Action::PanelRespond { .. }
            | Action::EditPanel { .. }
            | Action::SaveSetting(_)
            | Action::ForgetSettings(_)
            | Action::RecordChange(_)
            | Action::BackUp { .. }
            | Action::KeepPlayerHistory(_)
            | Action::ReadPlayerHistory(_)
            | Action::ClickInGameMenu { .. }
            | Action::CloseGameMenu(_)
            | Action::ReconnectMinecraft
            | Action::TryNow
            | Action::StartMinecraft
            | Action::Stop(_)
            | Action::Logout(_)
            | Action::Fetch(_)
            | Action::FetchWithGuildKey(_)
            | Action::CalculateNetworth { .. } => None,
        }
    }

    // Whether Discord refuses the action after the bot was removed from the bridge's server. A DM
    // needs the server too, because most members share no other server with the bot. A
    // removal ends the tokens of the interactions there, so Discord refuses the edit of a panel. An
    // answer can belong to a DM or another server. Every action answers here, so a new one says
    // which it is.
    pub(super) fn needs_server(&self) -> bool {
        match self {
            Action::PostChat(_)
            | Action::PostCard { .. }
            | Action::Post { .. }
            | Action::PrepareWebhook(_)
            | Action::Reply { .. }
            | Action::AddReaction { .. }
            | Action::RemoveReaction { .. }
            | Action::LinkNotice { .. }
            | Action::DirectMessage { .. }
            | Action::EditMessage { .. }
            | Action::DeleteMessage { .. }
            | Action::FindMember { .. }
            | Action::SearchMembers { .. }
            | Action::SyncRoles { .. }
            | Action::ReadLinkedMembers { .. }
            | Action::ReadNicknames { .. }
            | Action::ReadServerMembers { .. }
            | Action::EditPanel { .. } => true,
            // Without a channel, it goes to the log only.
            Action::Alert { channel, .. } | Action::Audit { channel, .. } => channel.is_some(),
            // It names its own server, and `place_commands` picks only servers that the bot is in.
            Action::SetCommands { .. }
            | Action::SetReadiness(_)
            | Action::SendInGame(_)
            | Action::Save(_)
            | Action::UploadHeadEmoji { .. }
            | Action::DeleteEmoji { .. }
            | Action::UploadMark { .. }
            | Action::UploadMayorHead(_)
            | Action::SetAccountState(_)
            | Action::RelayedToGame(_)
            | Action::MessageLost(_)
            | Action::AnsweredLate { .. }
            | Action::LineUnanswered { .. }
            | Action::ReactionSeen(_)
            | Action::ReactionLineDone(_)
            | Action::LogUnhandled { .. }
            | Action::LogCutList(_)
            | Action::LogNotificationsOff
            | Action::LogRefusedFetch { .. }
            | Action::LogUnreadRelease { .. }
            | Action::LogUnreadPatchNotes { .. }
            | Action::LogKeyRequest(_)
            | Action::LogPlayer(_)
            | Action::Respond { .. }
            | Action::EditResponse { .. }
            | Action::PanelRespond { .. }
            | Action::SaveSetting(_)
            | Action::ForgetSettings(_)
            | Action::RecordChange(_)
            | Action::BackUp { .. }
            | Action::KeepPlayerHistory(_)
            | Action::ReadPlayerHistory(_)
            | Action::ClickInGameMenu { .. }
            | Action::CloseGameMenu(_)
            | Action::ReconnectMinecraft
            | Action::TryNow
            | Action::StartMinecraft
            | Action::Stop(_)
            | Action::Logout(_)
            | Action::Fetch(_)
            | Action::FetchWithGuildKey(_)
            | Action::CalculateNetworth { .. } => false,
        }
    }

    pub(super) fn place(&self) -> Option<Place> {
        match self {
            Action::PostCard { channel, .. }
            | Action::Reply { channel, .. }
            | Action::PostChat(ChatPost { channel, .. })
            | Action::Post {
                post: Post::Card { channel, .. } | Post::Chat(ChatPost { channel, .. }),
                ..
            }
            | Action::Alert {
                channel: Some(channel),
                ..
            }
            | Action::Audit {
                channel: Some(channel),
                ..
            } => Some(Place::Channel(*channel)),
            Action::Post {
                post: Post::Dm { member, .. },
                ..
            }
            | Action::DirectMessage { member, .. } => Some(Place::Dm(*member)),
            _ => None,
        }
    }

    // The channel that the action's card goes to or is in. A DM is no channel of the server.
    pub(super) fn card_channel(&self) -> Option<NonZeroU64> {
        match self {
            Action::EditMessage { message, .. } => Some(message.channel),
            action => match action.place()? {
                Place::Channel(channel) => Some(channel),
                Place::Dm(_) => None,
            },
        }
    }
}
