use std::time::Instant;

use super::fun::{AfterName, MAX_TEXT, answer, fun, refused, sentence};
use super::{Argument, Definition, Invocation, Kind};
use crate::bridge::cards::GREEN;
use crate::bridge::eight_ball_answers::said;
use crate::bridge::{Action, Core};

pub const EIGHT_BALL: Definition = Definition {
    other_names: &["eightball"],
    ..fun(
        "8ball",
        &["8b"],
        "8ball",
        "Ask the magic 8ball a question",
        &[Argument {
            name: "question",
            description: "A yes or no question",
            max_length: MAX_TEXT,
            required: true,
            kind: Kind::Rest,
        }],
        eight_ball,
    )
};

const ANSWERS: [&str; 12] = [
    "RNGesus says yes",
    "yep, easy",
    "I'd bet my purse on it",
    "it's basically guaranteed",
    "signs point to yes",
    "RNGesus says no",
    "not with your luck",
    "you'll drop a Handle first",
    "not a chance",
    "RNGesus left you on read",
    "ask me after one more run",
    "I was AFK, ask again",
];

fn eight_ball(core: &mut Core, invocation: Invocation, _: Instant) -> Vec<Action> {
    if invocation
        .argument()
        .is_none_or(|text| text.trim().is_empty())
    {
        let hint = |prefix: &str| {
            format!(", ask me something first, like {prefix}8ball Will I drop a Handle today?")
        };
        return refused(core, invocation, hint);
    }
    let own = core.settings.eight_ball_answers();
    let picked = (core.random)((ANSWERS.len() + own.len()) as u32) as usize;
    let answer = match ANSWERS.get(picked) {
        Some(standard) => standard,
        None => own[picked - ANSWERS.len()].as_str(),
    };
    let answer = said(answer, core.settings.filtered_words());
    let rest = AfterName {
        line: format!(", {}", sentence(&answer.words)),
        card: format!(", {}", sentence(&answer.shown)),
        has_result: false,
        small: None,
    };
    self::answer(core, invocation, rest, GREEN)
}
