use std::time::Instant;

use super::cards::escaped;
use super::chat_authors::Author;
use super::chat_line::ClassifiedLine;
use super::commands::{officer_prefix, works_in_game};
use super::{
    Action, Chat, ChatLine, Core, NO_RANK_COLOR, Rejection, RelayLine, commands::moderation::Credit,
};

impl Core {
    pub(super) fn chat_line(
        &mut self,
        line: ClassifiedLine,
        officer: Option<Credit>,
        now: Instant,
    ) -> Vec<Action> {
        let ClassifiedLine {
            text: line,
            colors,
            chat,
            ..
        } = line;
        match chat {
            Some(ChatLine::Message { name, .. }) if self.bridge_account_named(&name) => {
                let relayed = self.send_queue.delivered().map(Action::RelayedToGame);
                let mut actions: Vec<Action> = relayed.into_iter().collect();
                actions.extend(self.account_spoke(now));
                actions
            }
            // Hypixel answers a send at once, so a rejection belongs to the last send.
            Some(ChatLine::Rejected(rejection)) => {
                let rejected = self.send_queue.rejected(rejection == Rejection::Repeat);
                let mut actions = rejected.reactions;
                actions.extend(self.account_rejected(rejection, rejected.online_line, &line, now));
                actions
            }
            Some(ChatLine::JoinRequest { player }) => self.join_requested(&player, now),
            Some(ChatLine::Invitation { inviter, guild }) => {
                self.account_invited(&[(inviter, guild)])
            }
            Some(ChatLine::OfflineInvitations(invitations)) => self.account_invited(&invitations),
            Some(ChatLine::GuildNotification {
                kind,
                text,
                player,
                tone,
            }) => self.guild_notification(kind, text, player, tone, officer, now),
            Some(ChatLine::AccountJoined { guild }) => {
                self.account_joined(Some(guild));
                vec![]
            }
            Some(ChatLine::AccountLeft { text }) => self.account_left(&escaped(&text), now),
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
                let command =
                    self.prefix_command(&message, |d| works_in_game(d) || officer_prefix(d));
                let number = self.next_chat_line();
                let line = RelayLine {
                    name: name.clone(),
                    color: rank_color(rank, &colors),
                    text: message,
                    author: Author::Finding(number),
                };
                let mut actions = self.relay_line(chat, line, now);
                actions.extend(self.find_author(&name, number, chat, command, now));
                actions
            }
            None => vec![],
        }
    }

    pub(super) fn relay_line(&mut self, chat: Chat, line: RelayLine, now: Instant) -> Vec<Action> {
        let Some(channel) = self.bridge_channel(chat) else {
            return vec![];
        };
        self.add_to_batch(channel, line, Some(chat), now)
    }
}

fn rank_color(rank: Option<(String, usize)>, colors: &[(usize, u32)]) -> u32 {
    rank.and_then(|(_, offset)| {
        colors
            .iter()
            .rev()
            .find(|&&(start, _)| start <= offset)
            .map(|&(_, color)| color)
    })
    .unwrap_or(NO_RANK_COLOR)
}
