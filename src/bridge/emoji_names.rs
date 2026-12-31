use emojis::{Emoji, SkinTone};

// The longest emoji sequences, such as families with skin tones, have about ten characters.
const LONGEST_EMOJI: usize = 12;

// Minecraft has no glyphs for emoji, and Hypixel drops them.
pub(super) fn emoji_names(text: &str) -> String {
    replace_emoji(text, |emoji| format!(":{}:", emoji_name(emoji)))
}

// A word of only emoji goes with its space, so that it leaves no gap.
pub(super) fn without_emoji(text: &str) -> String {
    let words = text.split(' ').filter_map(|word| {
        let kept = replace_emoji(word, |_| String::new());
        if kept == word {
            return Some(kept);
        }
        let kept = kept.trim_matches(only_in_emoji);
        (!kept.is_empty()).then(|| kept.to_string())
    });
    words.collect::<Vec<_>>().join(" ")
}

// What stays of a sequence that the crate does not know as one emoji: the joiner, the mark of the
// emoji form, a skin tone, and the tags of a flag. None of them shows as a name.
fn only_in_emoji(letter: char) -> bool {
    matches!(
        letter,
        '\u{200d}' | '\u{fe0f}' | '\u{1f3fb}'..='\u{1f3ff}' | '\u{e0020}'..='\u{e007f}'
    )
}

fn replace_emoji(text: &str, replacement: impl Fn(&'static Emoji) -> String) -> String {
    let mut result = String::new();
    let mut rest = text;
    'outer: while let Some(first) = rest.chars().next() {
        let ends = rest
            .char_indices()
            .map(|(i, _)| i)
            .skip(1)
            .chain([rest.len()]);
        let ends: Vec<usize> = ends.take(LONGEST_EMOJI).collect();
        for &end in ends.iter().rev() {
            let candidate = &rest[..end];
            if let Some(emoji) = emojis::get(candidate).filter(|_| emoji_form(candidate)) {
                result.push_str(&replacement(emoji));
                rest = &rest[end..];
                continue 'outer;
            }
        }
        result.push(first);
        rest = &rest[first.len_utf8()..];
    }
    result
}

// The emoji without a marker that Hypixel removes from chat, found in a live test of all
// 60 of them. The others, such as ⭐ and ☕, appear in the game as they are.
const DROPPED_BY_HYPIXEL: &str =
    "⏩⏪⏫⏬⏰⏳⚽⚾⛄⛅⛎⛔⛪⛲⛳⛵⛺⛽✅✊✋✨❌❎❓❔❕❗➕➖➗➰➿⭕";

// Symbols such as © and ♥ also count as emoji, but Minecraft shows them as text.
fn emoji_form(candidate: &str) -> bool {
    candidate
        .chars()
        .any(|c| c > '\u{ffff}' || c == '\u{fe0f}' || c == '\u{20e3}')
        || (candidate.chars().count() == 1 && DROPPED_BY_HYPIXEL.contains(candidate))
}

// Emoji with a skin tone have no shortcode of their own, and the newest emoji have none at all.
fn emoji_name(emoji: &'static Emoji) -> String {
    let emoji = emoji.with_skin_tone(SkinTone::Default).unwrap_or(emoji);
    emoji.shortcode().map_or_else(
        || {
            let name = emoji.name().to_lowercase();
            name.replace([':', ','], "").replace(' ', "_")
        },
        String::from,
    )
}
