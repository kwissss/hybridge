// The Minecraft name that a linked member has in the game, while the setting is on.
use std::num::NonZeroU64;

use super::mentions::mention;
use super::{Core, DiscordMessage, DiscordUser, MentionNames, Reply};

impl Core {
    // None also for a player without a known name, because a UUID never goes into the game.
    fn minecraft_name(&self, member: NonZeroU64) -> Option<&str> {
        if !self.settings.minecraft_names() {
            return None;
        }
        self.name_of(self.links.of_discord(member)?.uuid)
    }

    // The member under the name that the game shows.
    pub(super) fn as_in_game(&self, member: NonZeroU64, user: DiscordUser) -> DiscordUser {
        match self.minecraft_name(member) {
            Some(name) => DiscordUser {
                display_name: name.into(),
                ..user
            },
            None => user,
        }
    }

    // The name of each linked member whom the text mentions, before the one that Discord gave.
    pub(super) fn mention_names(&self, text: &str, mut names: MentionNames) -> MentionNames {
        let tokens = text.split('<').filter_map(|rest| rest.split_once('>'));
        for member in tokens.filter_map(|(token, _)| mention(&format!("<{token}>"))) {
            if let Some(name) = self.minecraft_name(member) {
                names.users.insert(member.get(), name.into());
            }
        }
        names
    }

    pub(super) fn with_minecraft_names(&self, message: DiscordMessage) -> DiscordMessage {
        // A webhook posts as a player, whom its name gives already.
        let reply_to = message.reply_to.map(|reply| match reply.author.bot {
            true => reply,
            false => Reply {
                author: self.as_in_game(reply.user, reply.author),
                ..reply
            },
        });
        DiscordMessage {
            author: self.as_in_game(message.user, message.author),
            names: self.mention_names(&message.content, message.names),
            reply_to,
            ..message
        }
    }
}
