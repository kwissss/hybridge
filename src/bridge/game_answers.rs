use std::time::Instant;

use super::bold::{on_discord, without_bold};
use super::chat_authors::Author;
use super::chat_look::{LineAuthor, NameColors};
use super::in_game::{GameLine, censor};
use super::links;
use super::{Action, Chat, Core, LinkEncoder, NO_RANK_COLOR, RelayLine, Stage};

// What Discord shows of an answer's line in the game. It waits in the send queue with the line.
pub(super) struct AnswerPost {
    chat: Chat,
    // Discord text, escaped already.
    text: String,
    card: Option<Action>,
}

// What follows a line of the bridge once the send queue is done with it.
pub(super) enum AfterLine {
    Answer(Box<AnswerPost>),
    // The line of a competition's stage, by the ID of the competition.
    Competition(u64, Stage),
    // The same line, which never went out. It goes into the queue again.
    CompetitionUnsent(u64),
}

impl Core {
    pub(super) fn say_in_game(&mut self, chat: Chat, text: &str, after: AfterLine) {
        let line = GameLine::chat(chat, text, self.settings.filtered_words());
        self.send_queue.push_reply(chat, line, Some(after));
    }

    // The slash reply already shows the answer on Discord, so it goes to the game only.
    pub(super) fn answer_in_game(&mut self, chat: Option<Chat>, text: String) {
        if let Some(chat) = chat {
            let line = GameLine::chat(chat, &text, self.settings.filtered_words());
            self.send_queue.push_reply(chat, line, None);
        }
    }

    // The line of an answer, where outside text gets its links encoded, or their placeholders when
    // the encoded links do not fit.
    pub(super) fn answer_game_line(&self, chat: Chat, text: &str, outside: bool) -> GameLine {
        let filtered = self.settings.filtered_words();
        let (words, found) = links::extract(text, &[]);
        if !outside || found.is_empty() {
            return GameLine::chat(chat, text, filtered);
        }
        let with_links = |encoder| {
            let encoded = found.iter().map(|link| links::encode(link, encoder));
            let words: Vec<String> = std::iter::once(words.clone()).chain(encoded).collect();
            words.join(" ")
        };
        let mut line = with_links(self.settings.link_encoder());
        if GameLine::chat_text_length(&line, filtered) > GameLine::room(chat.chat_prefix()) {
            line = with_links(LinkEncoder::Placeholder);
        }
        GameLine::chat(chat, &line, filtered)
    }

    // The echo of the reply never reaches Discord, so the core posts it there itself, when the
    // send queue is done with the line. A reply can repeat a member's words, so it passes the
    // filtered words too. The card of the answer goes with the line. While the account cannot speak,
    // or without `in_game`, only the bridge channel gets the answer.
    pub(super) fn reply_in_game(
        &mut self,
        chat: Chat,
        answer: &str,
        post: Option<String>,
        outside: bool,
        card: Option<Action>,
        in_game: bool,
    ) {
        let text = without_bold(answer);
        // The bridge channel shows the answer as the game got it, but a link stays a link there.
        let plain = GameLine::chat(chat, &text, self.settings.filtered_words());
        let plain = plain.text_after(chat.chat_prefix());
        // The filter, a rewrite, or the cut could split a bold part, so a line that one of them
        // changed shows without bold.
        let shown = match post {
            _ if plain != text => on_discord(plain),
            // The text can hold words that the line lacks.
            Some(post) if !censor(&post, self.settings.filtered_words()).1 => post,
            _ => on_discord(answer),
        };
        let line = self.answer_game_line(chat, &text, outside);
        let post = AnswerPost {
            chat,
            text: shown,
            card,
        };
        let after = AfterLine::Answer(Box::new(post));
        if in_game && self.bridge_account.can_speak() {
            self.send_queue.push_reply(chat, line, Some(after));
        } else {
            self.send_queue.skip_line(after);
        }
    }

    pub(super) fn after_lines(&mut self, now: Instant) -> Vec<Action> {
        let after = self.send_queue.after_lines();
        (after.into_iter())
            .flat_map(|after| match after {
                AfterLine::Answer(post) => self.answer_post(*post, now),
                AfterLine::Competition(id, stage) => {
                    self.competition_line_done(id, stage).into_iter().collect()
                }
                AfterLine::CompetitionUnsent(id) => {
                    self.competition_line_unsent(id);
                    vec![]
                }
            })
            .collect()
    }

    fn answer_post(&mut self, post: AnswerPost, now: Instant) -> Vec<Action> {
        let AnswerPost { chat, text, card } = post;
        let mut actions = Vec::new();
        if let Some(channel) = self.bridge_channel(chat) {
            let account = self
                .bridge_account
                .name()
                .map(|name| name.plain().to_string())
                .unwrap_or_default();
            let lookup = self
                .bridge_account
                .uuid()
                .map_or(Author::Unknown, Author::Found);
            let line = RelayLine {
                author: Box::new(LineAuthor {
                    name: account,
                    rank: None,
                    tag: None,
                    colors: NameColors {
                        rank: NO_RANK_COLOR,
                        plus: None,
                        tag: None,
                    },
                    lookup,
                }),
                text,
            };
            actions.extend(self.post_line(channel, line, None, now));
        }
        actions.extend(card);
        actions
    }
}
