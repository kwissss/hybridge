use twilight_model::channel::message::EmojiReactionType;
use twilight_model::gateway::payload::incoming::ReactionAdd;

use super::shown_name;
use crate::bridge::{DiscordUser, ReactedEmoji, Reaction};

// None for a reaction whose event has no member, or with a custom emoji without a name, which
// Discord no longer has.
pub(super) fn reaction(added: ReactionAdd) -> Option<Reaction> {
    let added = added.0;
    let member = added.member?;
    Some(Reaction {
        channel: added.channel_id.into_nonzero(),
        message: added.message_id.into_nonzero(),
        user: added.user_id.into_nonzero(),
        author: DiscordUser {
            display_name: shown_name(&member.user, member.nick),
            username: member.user.name,
            bot: member.user.bot,
        },
        emoji: match added.emoji {
            EmojiReactionType::Custom { name, .. } => ReactedEmoji::Custom(name?),
            EmojiReactionType::Unicode { name } => ReactedEmoji::Unicode(name),
        },
    })
}
