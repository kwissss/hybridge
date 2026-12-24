use std::time::Instant;

use super::chat_authors::Author;
use super::chat_look::{LineAuthor, NameColors};
use super::in_game::GameLine;
use super::links;
use super::{Action, Chat, Core, LinkEncoder, NO_RANK_COLOR, RelayLine};

impl Core {
    // The slash reply already shows the answer on Discord, so it goes to the game only.
    pub(super) fn answer_in_game(&mut self, chat: Option<Chat>, text: String) {
        if let Some(chat) = chat {
            let line = GameLine::chat(chat, &text, self.settings.filtered_words());
            self.send_queue.push_reply(chat, line);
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

    // The echo of the reply never reaches Discord, so the core posts it there itself.
    // A reply can repeat a member's words, so it passes the filtered words too.
    pub(super) fn reply_in_game(
        &mut self,
        chat: Chat,
        text: String,
        outside: bool,
        now: Instant,
    ) -> Vec<Action> {
        // The bridge channel shows the answer as the game got it, but a link stays a link there.
        let shown = GameLine::chat(chat, &text, self.settings.filtered_words())
            .text_after(chat.chat_prefix())
            .to_string();
        let line = self.answer_game_line(chat, &text, outside);
        self.send_queue.push_reply(chat, line);
        let Some(channel) = self.bridge_channel(chat) else {
            return vec![];
        };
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
            text: shown,
            outside,
        };
        self.post_line(channel, line, None, now)
    }
}
