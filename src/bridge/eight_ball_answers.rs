use super::MentionNames;
use super::discord_text::OutsideText;
use super::in_game::{GameLine, censor};
use super::repeated_text::RepeatedText;

const MOST: usize = 25;

// With the longest Discord name, 32 characters of 4 bytes, the line still fits in the game, also
// with the ending that a repeat gets.
const ROOM: usize = 90;

// The start of a refused answer that its refusal quotes, so that the refusal fits in a message.
const QUOTED: usize = 90;

// What a variable with the answers must hold, for the error at start.
pub(super) const EXPECTED: &str = "at most 25 answers with | between them, each without a link, \
     with something that shows in the game, and with at most 90 letters, where letters such as é, and emojis, count \
     as more than one";

// The guild's own answers of the 8ball from the text of a variable, the store, or the form, or why
// the 8ball cannot give one of them. No answer in the game holds a |, so it can end one.
pub(super) fn parse(text: &str) -> Result<Vec<String>, String> {
    let mut answers: Vec<String> = Vec::new();
    for answer in text.split(['|', '\n']).map(str::trim) {
        if !answer.is_empty() && !answers.iter().any(|other| other == answer) {
            answers.push(answer.into());
        }
    }
    if answers.len() > MOST {
        return Err(format!(
            "That's {} answers, but only {MOST} fit. Take some out.",
            answers.len()
        ));
    }
    for answer in &answers {
        fits(answer)?;
    }
    Ok(answers)
}

fn fits(answer: &str) -> Result<(), String> {
    let repeated = said(answer, &[]);
    let quote = quoted(answer);
    if !repeated.links.is_empty() {
        return Err(format!(
            "{quote} has a link, and Hypixel blocks links. Take the link out."
        ));
    }
    if repeated.is_empty() {
        return Err(format!(
            "{quote} shows nothing in the game. Write at least one word."
        ));
    }
    let length = GameLine::chat_text_length(&repeated.words, &[]);
    if length > ROOM {
        return Err(format!(
            "{quote} has {length} letters in the game, but only {ROOM} fit. Shorten it: letters such as é, and emojis, count as more than one letter."
        ));
    }
    Ok(())
}

// The words of an answer as the game gets them can hold a filtered word that the typed text hides,
// such as the name of an emoji.
pub(super) fn without_filtered(
    answers: Vec<String>,
    filtered_words: &[String],
) -> Result<Vec<String>, String> {
    let filtered = |answer: &&String| censor(&said(answer, &[]).words, filtered_words).1;
    match answers.iter().find(filtered) {
        Some(answer) => Err(format!(
            "{} has a filtered word. Take the word out.",
            quoted(answer)
        )),
        None => Ok(answers),
    }
}

// An answer as the 8ball gives it. A mention never takes a name from the question, because the
// name could be longer than the room of an answer.
pub(super) fn said(answer: &str, filtered_words: &[String]) -> RepeatedText {
    RepeatedText::new(answer, &MentionNames::default(), filtered_words)
}

fn quoted(answer: &str) -> String {
    let start: String = answer.chars().take(QUOTED).collect();
    let cut = if start.len() < answer.len() {
        "…"
    } else {
        ""
    };
    format!("\"{}{cut}\"", OutsideText::from(start))
}
