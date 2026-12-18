use std::time::Instant;

use super::commands::{Level, works_in_game};
use super::{
    Action, Caller, Chat, ChatLine, Core, NO_RANK_COLOR, ONLINE_LINE, Rejection, RelayLine,
    Requester, YELLOW, alert, chat_line, commands::moderation::Credit,
};

impl Core {
    pub(super) fn chat_line(
        &mut self,
        line: String,
        colors: &[(usize, u32)],
        officer: Option<Credit>,
        now: Instant,
    ) -> Vec<Action> {
        match chat_line::parse(&line) {
            Some(ChatLine::Message { name, .. }) if self.bridge_account_named(&name) => {
                let relayed = self.send_queue.delivered().map(Action::RelayedToGame);
                let mut actions: Vec<Action> = relayed.into_iter().collect();
                actions.extend(self.bridge_account.spoke(now));
                actions
            }
            // Hypixel answers a send at once, so a rejection belongs to the last send.
            Some(ChatLine::Rejected(rejection)) => {
                let rejected = self.send_queue.rejected(rejection == Rejection::Repeat);
                let mut actions = rejected.reactions;
                actions.extend(self.bridge_account.rejected(
                    rejection,
                    rejected.online_line,
                    &line,
                    now,
                ));
                // The bridge reads and writes guild chat, so it turns guild chat on again, and
                // the online line after it shows whether it can speak.
                if rejection == Rejection::GuildChatOff {
                    for text in ["g toggle", ONLINE_LINE] {
                        self.send_queue.push(text);
                    }
                    actions.push(Action::alert(alert(
                        "Guild chat was turned off for the bridge account, so Hybridge turned it on again.".into(),
                        YELLOW,
                    )));
                }
                actions
            }
            Some(ChatLine::JoinRequest { player }) => self.join_requested(&player, now),
            Some(ChatLine::Invitation { inviter, guild }) => self.invited(&inviter, &guild),
            Some(ChatLine::GuildNotification {
                kind,
                text,
                player,
                good,
            }) => self.guild_notification(kind, text, player, good, officer, now),
            Some(ChatLine::List(list_line)) => {
                self.collect_online(list_line);
                vec![]
            }
            Some(ChatLine::Message {
                chat,
                rank,
                name,
                message,
            }) => {
                let seen = self.seen_in_chat(&name, now);
                let command = self.prefix_command(&message, works_in_game);
                let mut actions = self.relay_line(chat, rank, &name, message, colors, now);
                // A muted account cannot answer, and Discord must not show a reply the game never saw.
                if let Some((definition, arguments)) = command
                    && self.bridge_account.can_speak()
                {
                    actions.extend(self.run_command(
                        definition,
                        arguments,
                        Caller::Game(name),
                        Requester::Game(chat),
                        Level::Everyone,
                        now,
                    ));
                }
                actions.extend(seen);
                actions
            }
            None => vec![],
        }
    }

    pub(super) fn relay_line(
        &mut self,
        chat: Chat,
        rank: Option<(String, usize)>,
        name: &str,
        message: String,
        colors: &[(usize, u32)],
        now: Instant,
    ) -> Vec<Action> {
        let Some(channel) = self.bridge_channel(chat) else {
            return vec![];
        };
        let color = rank
            .and_then(|(_, offset)| {
                colors
                    .iter()
                    .rev()
                    .find(|&&(start, _)| start <= offset)
                    .map(|&(_, color)| color)
            })
            .unwrap_or(NO_RANK_COLOR);
        let line = RelayLine {
            name: name.into(),
            color,
            text: message,
        };
        self.add_to_batch(channel, line, Some(chat), now)
    }
}
