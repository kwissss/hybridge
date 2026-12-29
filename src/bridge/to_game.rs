use std::time::Instant;

use super::commands::{Invocation, officer_prefix, works_in_game};
use super::discord_text::OutsideText;
use super::lost_messages::Origin;
use super::shown_name::ShownName;
use super::{
    Action, Caller, Card, Core, DiscordMessage, Mark, MessageRef, ReactionEmoji, Requester, in_game,
};

// The game got only the start of a long message.
const CUT: &str = "✂️";
// Playful feedback that part of a message was censored. The message ID picks one,
// so the core stays deterministic.
const CENSORED: [&str; 9] = ["🫢", "🤐", "😳", "🧼", "👀", "🚨", "🤬", "🙅", "🪤"];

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
                let display = OutsideText::from(&message.author.display_name);
                // A ban also stops officer commands with the prefix, so it goes before them.
                if let Some(refusal) = self.banned_reply(message.user, &display, now) {
                    return self.keep_out(&message, origin, refusal, now);
                }
                // Like its slash command, an officer command never shows in the game.
                let officer_command = self.prefix_command(typed, officer_prefix);
                if let Some((definition, arguments, _)) = officer_command {
                    return self.officer_prefix_command(definition, arguments, &message, now);
                }
                // A mute in guild chat holds for the player's Discord account too.
                if let Some((name, left)) = self.muted_for(message.user, now) {
                    let refusal = Self::muted_reply(&name, &display, left);
                    return self.keep_out(&message, origin, refusal, now);
                }
                let relayed = (message.reply_to.as_ref())
                    .and_then(|reply| self.chat_posts.player_of(reply.message))
                    .map(|uuid| self.shown_name(uuid));
                let rendered = in_game::render(
                    chat,
                    &message,
                    self.settings.link_encoder(),
                    self.settings.filtered_words(),
                    relayed.as_ref().map(ShownName::plain),
                );
                let queued = Origin {
                    message: origin,
                    member: message.user,
                    chat,
                };
                if !rendered.lines.is_empty() {
                    self.reactions.count_line(chat);
                }
                self.send_queue.push_message(queued, rendered.lines);
                let mut actions = Vec::new();
                if rendered.censored {
                    let pick = message.id.get() % CENSORED.len() as u64;
                    actions.push(origin.react(ReactionEmoji::Unicode(CENSORED[pick as usize])));
                }
                if rendered.cut {
                    actions.push(origin.react(ReactionEmoji::Unicode(CUT)));
                }
                actions.extend(self.link_notice(message.user, message.server, origin, now));
                // The command runs after the relayed message, as if it came from the game.
                let command = self.prefix_command(typed, works_in_game);
                // Only a line from the game proves who owns the account, so a link or
                // unlink attempt on Discord gets a hint, whose buttons do it instead.
                if let Some((definition, ..)) = &command
                    && definition.link_hint
                {
                    actions.push(origin.reply(self.link_hint(message.user)));
                } else if let Some((definition, arguments, profile)) = command {
                    let caller = Caller::Discord(message.user);
                    let invocation = Invocation {
                        requester: Requester::prefix(chat, origin),
                        username: message.author.username.clone(),
                        display_name: message.author.display_name.clone(),
                        names: message.names,
                        profile,
                        ..Invocation::in_game(definition, arguments, caller, chat)
                    };
                    actions.extend(self.run_command(invocation, now));
                } else if let Some(command) = self.soopy_command(typed)
                    && self.bridge_account.can_speak()
                {
                    let caller = Caller::Discord(message.user);
                    let requester = Requester::prefix(chat, origin);
                    actions.extend(self.ask_soopy(command, &caller, requester, now));
                }
                actions
            }
            _ => vec![],
        }
    }

    // The answer to a message that a ban or a mute of its author keeps out of the game.
    fn keep_out(
        &mut self,
        message: &DiscordMessage,
        origin: MessageRef,
        refusal: Card,
        now: Instant,
    ) -> Vec<Action> {
        let mut actions = vec![origin.react(self.mark_reaction(Mark::Error))];
        if self.mute_reply_due(message.user, now) {
            actions.push(origin.reply(refusal));
        }
        // The ban or mute can belong to a link that the member has not heard about.
        actions.extend(self.link_notice(message.user, message.server, origin, now));
        actions
    }
}
