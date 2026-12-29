use emojis::SkinTone;

// The longest emoji sequences, such as families with skin tones, have about ten characters.
const LONGEST_EMOJI: usize = 12;

// Minecraft has no glyphs for emoji, and Hypixel drops them.
pub(super) fn emoji_names(text: &str) -> String {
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
            if let Some(name) = emojis::get(candidate)
                .filter(|_| emoji_form(candidate))
                .map(emoji_name)
            {
                result.push_str(&format!(":{name}:"));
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
fn emoji_name(emoji: &'static emojis::Emoji) -> String {
    let emoji = emoji.with_skin_tone(SkinTone::Default).unwrap_or(emoji);
    emoji.shortcode().map_or_else(
        || {
            let name = emoji.name().to_lowercase();
            name.replace([':', ','], "").replace(' ', "_")
        },
        String::from,
    )
}
