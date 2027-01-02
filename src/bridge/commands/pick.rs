use std::time::Instant;

use super::fun::{AfterName, MAX_TEXT, answer, fun, refused, sentence};
use super::{Argument, Definition, Invocation, Kind};
use crate::bridge::bold::bold;
use crate::bridge::cards::GREEN;
use crate::bridge::repeated_text::RepeatedText;
use crate::bridge::{Action, Core};

pub const PICK: Definition = fun(
    "pick",
    &["choose"],
    "Pick",
    "Let the bridge pick one of your options",
    &[Argument {
        name: "options",
        description: "Two or more, with commas or spaces between them",
        max_length: MAX_TEXT,
        required: true,
        kind: Kind::Rest,
    }],
    pick,
);

fn pick(core: &mut Core, invocation: Invocation, _: Instant) -> Vec<Action> {
    let typed = invocation.argument().unwrap_or_default();
    let options: Vec<&str> = if typed.contains(',') {
        typed.split(',').map(str::trim).collect()
    } else {
        typed.split_whitespace().collect()
    };
    let filtered = core.settings.filtered_words();
    let mut options: Vec<RepeatedText> = (options.into_iter())
        .map(|option| RepeatedText::new(option, &invocation.names, filtered))
        .filter(|option| !option.is_empty())
        .collect();
    if options.len() < 2 {
        let hint = |prefix: &str| {
            format!(
                ", give me at least two things to pick from, like {prefix}pick Dungeons, Slayer."
            )
        };
        return refused(core, invocation, hint);
    }
    let picked = options.swap_remove((core.random)(options.len() as u32) as usize);
    // The period and a link stay outside the bold.
    let words = sentence(&picked.words);
    let end = &words[picked.words.len()..];
    let words = match picked.words.as_str() {
        "" => String::new(),
        picked => format!("{}{end}", bold(picked)),
    };
    let line: String = std::iter::once(words)
        .filter(|words| !words.is_empty())
        .chain(picked.links.iter().cloned())
        .map(|part| format!(" {part}"))
        .collect();
    let card = format!(", I pick {}", shown_option(&picked));
    let rest = AfterName {
        line: format!(", I pick{line}"),
        card,
        has_result: true,
        small: None,
    };
    answer(core, invocation, rest, GREEN)
}

// The option as typed. Discord could take the signs after a link for a part of it, so only the
// words before the first link are bold, and only when a space parts them from it.
fn shown_option(picked: &RepeatedText) -> String {
    let shown = &picked.shown;
    let end = (picked.links.first()).map_or(Some(shown.len()), |link| shown.find(link));
    let words = end.and_then(|end| {
        let words = shown[..end].trim_end();
        let apart = words.len() < end || end == shown.len();
        (apart && !words.is_empty()).then_some(words)
    });
    let sentence = sentence(shown);
    match words {
        Some(words) => format!("{}{}", bold(words), &sentence[words.len()..]),
        None => sentence,
    }
}
