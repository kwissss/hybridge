use std::num::NonZeroU64;
use std::time::{Duration, Instant, UNIX_EPOCH};

use super::commands::{Invocation, officer_prefix, works_in_game};
use super::discord_text::OutsideText;
use super::lost_messages::Origin;
use super::queued_line::LINE_AGE_LIMIT;
use super::shown_name::ShownName;
use super::{
    Action, Caller, Card, Core, DiscordMessage, Mark, MessageRef, ReactionEmoji, Requester, in_game,
};

// The game got only the start of a long message.
const CUT: &str = "✂️";
// Playful feedback that part of a message was censored. The message ID picks one,
// so the core stays deterministic.
const CENSORED: [&str; 9] = ["🫢", "🤐", "😳", "🧼", "👀", "🚨", "🤬", "🙅", "🪤"];

// Discord counts the time in its IDs from the start of 2015.
const DISCORD_EPOCH: Duration = Duration::from_millis(1_420_070_400_000);

impl Core {
    pub(super) fn discord_message(&mut self, message: DiscordMessage, now: Instant) -> Vec<Action> {
        match self.chat_of(message.channel) {
            Some(chat) if !message.author.bot => {
                if let Some(actions) = self.test_webhook_raw(&message, chat, now) {
                    return actions;
                }
                // Someone else may have written a forwarded command, so it does not run.
                let typed = if message.forwarded {
                    ""
                } else {
                    &message.content
                };
                let origin = MessageRef {
                    channel: message.channel,
                    message: message.id,
                };
                let queued = Origin {
                    message: origin,
                    member: message.user,
                    chat,
                };
                let age = self.age(&message, now);
                let too_old = age >= LINE_AGE_LIMIT;
                let display = OutsideText::from(&message.author.display_name);
                // A ban also stops officer commands with the prefix, so it goes before them.
                if let Some(refusal) = self.banned_reply(message.user, &display, now) {
                    return self.keep_out(&message, origin, Some(refusal), too_old, now);
                }
                // Like its slash command, an officer command never shows in the game.
                let officer_command = self.prefix_command(typed, officer_prefix);
                if let Some((definition, arguments, _)) = officer_command {
                    if too_old {
                        return self.came_too_late(queued, now);
                    }
                    return self.officer_prefix_command(definition, arguments, &message, now);
                }
                // A mute in guild chat holds for the player's Discord account too.
                if let Some((name, left)) = self.muted_for(message.user, now) {
                    let refusal = Self::muted_reply(&name, &display, left);
                    return self.keep_out(&message, origin, Some(refusal), too_old, now);
                }
                let command = self.prefix_command(typed, works_in_game);
                let message = self.with_minecraft_names(message);
                let in_game = !self.lacks_link(message.user);
                if in_game && too_old {
                    return self.came_too_late(queued, now);
                }
                // No command of an old message runs or gets a hint.
                let command = command.filter(|_| !too_old);
                let link_hint = (command.as_ref()).is_some_and(|(command, ..)| command.link_hint);
                let mut actions = if in_game {
                    self.relay_to_game(&message, queued, age, now)
                } else {
                    let first = format!(
                        "{display}, link your Minecraft account first. This message didn't reach \
                         the game.\n"
                    );
                    // The hint of the command says how to link already.
                    let refusal = (!link_hint).then(|| self.how_to_link(&first));
                    self.keep_out(&message, origin, refusal, too_old, now)
                };
                // The command runs after the relayed message, as if it came from the game.
                // Only a line from the game proves who owns the account, so a link or
                // unlink attempt on Discord gets a hint, whose buttons do it instead.
                if link_hint {
                    actions.push(origin.reply(self.link_hint(message.user)));
                } else if let Some((definition, arguments, profile)) = command {
                    let caller = Caller::Discord(message.user);
                    let invocation = Invocation {
                        requester: Requester::prefix(chat, origin, in_game),
                        username: message.author.username.clone(),
                        display_name: message.author.display_name.clone(),
                        names: message.names,
                        profile,
                        ..Invocation::in_game(definition, arguments, caller, chat)
                    };
                    actions.extend(self.run_command(invocation, now));
                }
                actions
            }
            _ => vec![],
        }
    }

    // How long ago a resent message was written. The age of any other message counts as zero, so a
    // wrong clock on the host can't hold up the chat in normal times.
    fn age(&self, message: &DiscordMessage, now: Instant) -> Duration {
        if !message.resent {
            return Duration::ZERO;
        }
        let since_epoch = DISCORD_EPOCH + Duration::from_millis(message.id.get() >> 22);
        (self.wall_time(now))
            .duration_since(UNIX_EPOCH + since_epoch)
            .unwrap_or_default()
    }

    fn came_too_late(&mut self, message: Origin, now: Instant) -> Vec<Action> {
        let error = self.mark_reaction(Mark::Error);
        self.send_queue.came_too_late(message, error, now)
    }

    // Without a link, no message, answer, or reaction of the member goes into the game. A former
    // member of the guild who has one can still write.
    pub(super) fn lacks_link(&self, member: NonZeroU64) -> bool {
        self.settings.only_linked() && self.links.of_discord(member).is_none()
    }

    fn relay_to_game(
        &mut self,
        message: &DiscordMessage,
        queued: Origin,
        age: Duration,
        now: Instant,
    ) -> Vec<Action> {
        let Origin {
            message: origin,
            chat,
            ..
        } = queued;
        let relayed = (message.reply_to.as_ref())
            .and_then(|reply| self.chat_posts.player_of(reply.message))
            .map(|uuid| self.shown_name(uuid));
        let rendered = in_game::render(
            chat,
            message,
            self.settings.link_encoder(),
            self.settings.filtered_words(),
            relayed.as_ref().map(ShownName::plain),
        );
        if !rendered.lines.is_empty() {
            self.reactions.count_line(chat);
        }
        self.send_queue.push_message(queued, rendered.lines, age);
        let mut actions = Vec::new();
        if rendered.censored {
            let pick = message.id.get() % CENSORED.len() as u64;
            actions.push(origin.react(ReactionEmoji::Unicode(CENSORED[pick as usize])));
        }
        if rendered.cut {
            actions.push(origin.react(ReactionEmoji::Unicode(CUT)));
        }
        actions.extend(self.link_notice(message.user, message.server, origin, now));
        actions
    }

    // The answer to a message that a ban, a mute, or the missing link of its author keeps out of the
    // game. The refusal is None when the answer to the message's command says why already.
    fn keep_out(
        &mut self,
        message: &DiscordMessage,
        origin: MessageRef,
        refusal: Option<Card>,
        too_old: bool,
        now: Instant,
    ) -> Vec<Action> {
        let mut actions = vec![origin.react(self.mark_reaction(Mark::Error))];
        if let Some(refusal) = refusal
            && self.mute_reply_due(message.user, now)
        {
            actions.push(origin.reply(refusal));
        }
        if too_old {
            return actions;
        }
        // The ban or mute can belong to a link that the member has not heard about.
        actions.extend(self.link_notice(message.user, message.server, origin, now));
        actions
    }
}
