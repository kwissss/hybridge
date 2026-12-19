use std::time::Instant;

use super::cards::unformatted;
use super::chat_authors::Author;
use super::chat_line::{ClassifiedLine, frame};
use super::chat_look::{LineAuthor, NameColors};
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
                let reply = shown(&line);
                actions.extend(self.account_rejected(rejection, rejected.online_line, &reply, now));
                actions
            }
            Some(ChatLine::JoinRequest { player }) => self.join_requested(&player, now),
            Some(ChatLine::Invitation(invitation)) => self.account_invited(&[invitation]),
            Some(ChatLine::OfflineInvitations(invitations)) => self.account_invited(&invitations),
            Some(ChatLine::GuildNotification {
                kind,
                text,
                player,
                tone,
            }) => self.guild_notification(kind, shown(&text), player, tone, officer, now),
            Some(ChatLine::AccountJoined { guild }) => {
                self.account_joined(Some(guild));
                vec![]
            }
            Some(ChatLine::AccountLeft { text }) => self.account_left(&unformatted(&text), now),
            Some(ChatLine::List(list_line)) => {
                self.collect_online(list_line);
                vec![]
            }
            Some(ChatLine::Message {
                chat,
                rank,
                name,
                tag,
                message,
            }) => {
                // Discord takes no post without text.
                if message.is_empty() {
                    return vec![];
                }
                let command =
                    self.prefix_command(&message, |d| works_in_game(d) || officer_prefix(d));
                let number = self.next_chat_line();
                let line = RelayLine {
                    author: Box::new(LineAuthor {
                        name: name.clone(),
                        colors: name_colors(&rank, &tag, &colors),
                        rank: rank.map(|(rank, _)| rank),
                        tag: tag.map(|(tag, _)| tag),
                        lookup: Author::Finding(number),
                    }),
                    text: message,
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

// Hypixel's text as Discord shows it. Hypixel spaces and frames its output with empty and dashed
// lines, which the readers need to find where an answer starts and ends, but which say nothing.
// A frame's title stays. Hypixel at times glues the frame to the end of a line.
pub(super) fn shown(text: &str) -> String {
    text.lines()
        .map(|line| {
            let line = frame(line).unwrap_or(line).trim_end();
            line.strip_suffix("----------")
                .map_or(line, |rest| rest.trim_end_matches('-'))
        })
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

// The colors start at byte offsets of the line, and the rank and the tag at their brackets. The +
// of MVP+ and MVP++ has a color of its own.
fn name_colors(
    rank: &Option<(String, usize)>,
    tag: &Option<(String, usize)>,
    colors: &[(usize, u32)],
) -> NameColors {
    let at = |offset: usize| {
        colors
            .iter()
            .rev()
            .find(|&&(start, _)| start <= offset)
            .map(|&(_, color)| color)
    };
    let plus = rank
        .as_ref()
        .filter(|(rank, _)| rank.starts_with("MVP+"))
        .and_then(|(rank, offset)| at(offset + 1 + rank.find('+')?));
    NameColors {
        rank: (rank.as_ref())
            .and_then(|(_, offset)| at(*offset))
            .unwrap_or(NO_RANK_COLOR),
        plus,
        tag: tag.as_ref().and_then(|(_, offset)| at(*offset)),
    }
}
