use super::{MentionNames, in_game, links};

// What a member typed, as an answer of the bridge repeats it.
pub(super) struct RepeatedText {
    // For Discord, still without an escape.
    pub(super) shown: String,
    // For the game: the words, without a link and without a colon that a space or the end follows.
    // Pridge takes a colon and a space for the name before a Discord message.
    pub(super) words: String,
    pub(super) links: Vec<String>,
}

impl RepeatedText {
    pub(super) fn new(text: &str, names: &MentionNames, filtered_words: &[String]) -> Self {
        let named = cleaned(&in_game::replace_tokens(text, names));
        let (shown, _) = in_game::censor(&named, filtered_words);
        let mut words = in_game::emoji_names(&shown);
        let mut found = Vec::new();
        // The parts around a link can make a new link once it is gone.
        loop {
            let (rest, links) = links::extract(&words.replace(": ", ":"), &[]);
            words = rest;
            if links.is_empty() {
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
}

// The text without what a game line loses on its way out, which could hide a filtered word, a
// link, or a colon and a space.
pub(super) fn cleaned(text: &str) -> String {
    let kept: String = (text.chars())
        .filter(|&c| c != '§' && (c.is_whitespace() || !c.is_control()))
        .collect();
    kept.split_whitespace().collect::<Vec<_>>().join(" ")
}
