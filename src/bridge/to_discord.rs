use std::time::Instant;

use super::chat_authors::{Author, Typed};
use super::chat_line::ClassifiedLine;
use super::chat_look::{LineAuthor, NameColors};
use super::commands::{officer_prefix, works_in_game};
use super::invitation_cards::INVITATION_TIME;
use super::{
    Action, Chat, ChatLine, Core, Mark, NO_RANK_COLOR, RelayLine, commands::moderation::Credit,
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
            author,
            ..
        } = line;
        match chat {
            Some(ChatLine::Message {
                chat,
                name,
                message,
                ..
            }) if author.map_or_else(
                || self.bridge_account_named(&name),
                |uuid| self.bridge_account.is(uuid),
            ) =>
            {
                let mut actions = self.send_queue.delivered(chat, &message, now);
                actions.extend(self.after_lines(now));
                actions.extend(self.account_spoke(now));
                actions
            }
            // The next chat line waits for this answer, so a rejection belongs to the last send.
            Some(ChatLine::Rejected(rejection)) => {
                let error = self.mark_reaction(Mark::Error);
                let rejected = self.send_queue.rejected(rejection, error, now);
                let mut actions = rejected.actions;
                actions.extend(self.after_lines(now));
                actions.extend(self.account_rejected(rejection, &line, now));
                actions
            }
            Some(ChatLine::JoinRequest(player)) => self.join_requested(player, now),
            Some(ChatLine::Invitation(invitation)) => {
                self.account_invited(&[invitation], Some(now + INVITATION_TIME), now)
            }
            Some(ChatLine::OfflineInvitations(invitations)) => {
                self.account_invited(&invitations, None, now)
            }
            Some(ChatLine::GuildNotification {
                kind,
                text,
                player,
                tone,
            }) => self.guild_notification(kind, text, player, tone, officer, now),
            Some(ChatLine::AccountJoined { guild }) => {
                let ended = self.invitations_joined(&guild.as_str().into());
                self.account_joined(Some(guild));
                ended
            }
            Some(ChatLine::AccountLeft { text }) => self.account_left(text.into(), now),
            Some(ChatLine::MessagePrivacySet { value }) => self.message_privacy_set(&value, now),
            // A list line that no read took, such as one after its wait ran out.
            Some(ChatLine::List(_)) => vec![],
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
                self.note_prefix_command(&message);
                let command = self
                    .prefix_command(&message, |d| works_in_game(d) || officer_prefix(d))
                    .map(|(definition, arguments, profile)| Typed {
                        definition,
                        arguments,
                        profile,
                    });
                let number = self.next_chat_line();
                let line = RelayLine {
                    author: Box::new(LineAuthor {
                        name: name.clone(),
                        colors: name_colors(&rank, &tag, &colors),
                        rank: rank.map(|(rank, _)| rank),
                        tag: tag.map(|(tag, _)| tag),
                        // The post goes out before the lookup, so a known name's head
                        // must not wait for it.
                        lookup: author
                            .or_else(|| self.uuid_of(&name))
                            .map_or(Author::Finding(number), Author::Found),
                    }),
                    text: message,
                };
                let mut actions = self.relay_line(chat, line, now);
                actions.extend(self.find_author(&name, author, number, chat, command, now));
                actions
            }
            None => vec![],
        }
    }

    pub(super) fn relay_line(&mut self, chat: Chat, line: RelayLine, now: Instant) -> Vec<Action> {
        let Some(channel) = self.bridge_channel(chat) else {
            return vec![];
        };
        self.post_line(channel, line, Some(chat), now)
    }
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
