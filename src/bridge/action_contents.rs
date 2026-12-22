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
                RelayedLines::Embeds(_) | RelayedLines::Player { .. } => None,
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
            | Action::Save(_)
            | Action::LinkNotice { .. }
            | Action::FindMember { .. }
            | Action::SyncRoles { .. }
            | Action::ReadMemberRoles { .. }
            | Action::ReadNicknames { .. }
            | Action::ReadServerMembers { .. }
            | Action::UploadHeadEmoji { .. }
            | Action::DeleteEmoji { .. }
            | Action::UploadMark { .. }
            | Action::DeleteMessage { .. }
            | Action::ReadNewestMessage { .. }
            | Action::SetAccountState(_)
            | Action::RelayedToGame(_)
            | Action::LogUnhandled { .. }
            | Action::LogCutList(_)
            | Action::PanelRespond { .. }
            | Action::EditPanel { .. }
            | Action::SaveSetting(_)
            | Action::ForgetSettings(_)
            | Action::RecordChange(_)
            | Action::ReconnectMinecraft
            | Action::Stop(_)
            | Action::Logout
            | Action::Fetch(_) => None,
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
