use super::bold::without_bold;
use super::emoji_names::emoji_names;
use super::{MentionNames, in_game, links};

// What a member typed, as an answer of the bridge repeats it.
pub(super) struct RepeatedText {
    // For Discord, still without an escape.
    pub(super) shown: String,
    // For the game: the words, without a link, without a colon that a space or the end follows, and
    // without the signs that an answer never has. Pridge takes a colon and a space for the name
    // before a Discord message.
    pub(super) words: String,
    pub(super) links: Vec<String>,
}

impl RepeatedText {
    pub(super) fn new(text: &str, names: &MentionNames, filtered_words: &[String]) -> Self {
        let named = cleaned(&in_game::replace_tokens(text, names));
        let (shown, _) = in_game::censor(&named, filtered_words);
        let mut words = emoji_names(&shown);
        let mut found = Vec::new();
        // The parts around a link or a sign can make a new link once it is gone. The signs go after
        // the links, because an address can hold one. A space takes the place of each, so that the
        // parts of a word around it make no filtered word.
        loop {
            let (rest, links) = links::extract(&words.replace(": ", ":"), &[]);
            words = cleaned(&rest.replace(['|', '·'], " "));
            if links.is_empty() && words == rest {
                break;
            }
            found.extend(links.into_iter().map(|link| link.url));
        }
        if !found.is_empty() {
            words.truncate(words.trim_end_matches([':', ' ']).len());
        }
        Self {
            shown,
            words,
            links: found,
        }
    }

    // The game would get nothing of it.
    pub(super) fn is_empty(&self) -> bool {
        self.words.is_empty() && self.links.is_empty()
    }
}

// The text without what a game line loses on its way out, which could hide a filtered word, a
// link, or a colon and a space.
fn cleaned(text: &str) -> String {
    let kept: String = (without_bold(text).chars())
        .filter(|&c| c != '§' && (c.is_whitespace() || !c.is_control()))
        .collect();
    kept.split_whitespace().collect::<Vec<_>>().join(" ")
}
