use emojis::SkinTone;

use super::chat_line::Chat;
use super::{DiscordMessage, DiscordUser, LinkEncoder, MentionNames, links, relayed_player};

pub fn render(chat: Chat, message: &DiscordMessage, encoder: LinkEncoder) -> Vec<String> {
    let prefix = match chat {
        Chat::Guild => "gc",
        Chat::Officer => "oc",
    };
    let content = emoji_names(&replace_tokens(&message.content, &message.names));
    let (mut text, links) = links::extract(&content, &message.attachments);
    if message.sticker {
        text.push_str(" [sticker]");
    }
    let text = text.trim();
    if text.is_empty() && links.is_empty() {
        return vec![];
    }
    let mut speaker = message.author.in_game_name();
    if let Some(reply) = &message.reply_to {
        let target = reply
            .author
            .bot
            .then(|| relayed_player(&reply.content))
            .flatten()
            .unwrap_or_else(|| reply.author.in_game_name());
        speaker = format!("{speaker} [to] {target}");
    }
    let room = LINE_LIMIT - prefix.len() - 1;
    let mut parts = split(format!("{speaker}: {text}").trim_end(), room);
    let last = parts.last_mut().expect("split returns at least one part");
    for link in &links {
        let token = links::encode(link, encoder);
        let free = room - last.len();
        let fitting = [token.as_str(), links::placeholder(link)]
            .into_iter()
            .find(|item| item.len() < free);
        if let Some(item) = fitting {
            last.push(' ');
            last.push_str(item);
        }
    }
    parts
        .into_iter()
        .map(|part| format!("{prefix} {part}"))
        .collect()
}

// Hypixel disconnects the bridge account for a longer line, in bytes of UTF-8.
const LINE_LIMIT: usize = 256;

const SPLIT_MARKER: &str = "➩";

// Pridge joins a part that ends with the marker to the next part, and it shows
// the joined message at a part that starts with the marker but does not end with
// it. Pridge trims each part, so a space next to a marker survives.
fn split(line: &str, room: usize) -> Vec<String> {
    let mut parts = Vec::new();
    let mut rest = line;
    let mut lead = "";
    loop {
        let room = room - lead.len();
        if rest.len() <= room {
            parts.push(format!("{lead}{rest}"));
            return parts;
        }
        let window_end = rest.floor_char_boundary(room - SPLIT_MARKER.len());
        let window = &rest[..window_end];
        let cut = window
            .rfind(' ')
            .map(|space| space + 1)
            .filter(|&cut| cut > window.len() / 2)
            .unwrap_or(window_end);
        parts.push(format!("{lead}{}{SPLIT_MARKER}", &rest[..cut]));
        rest = &rest[cut..];
        lead = SPLIT_MARKER;
    }
}

impl DiscordUser {
    // Bridge mods split a relayed line at these characters to find the author.
    fn in_game_name(&self) -> String {
        let name: String = self
            .display_name
            .chars()
            .filter(|c| !matches!(c, ':' | '»' | '>' | '[' | ']'))
            .collect();
        match name.trim() {
            "" => self.username.clone(),
            name => name.to_string(),
        }
    }
}

// Discord writes mentions as tokens such as <@123>, which the game cannot resolve.
fn replace_tokens(content: &str, names: &MentionNames) -> String {
    let mut text = String::new();
    let mut rest = content;
    while let Some(start) = rest.find('<') {
        text.push_str(&rest[..start]);
        rest = &rest[start..];
        let replacement = rest
            .find('>')
            .and_then(|end| Some((token_replacement(&rest[1..end], names)?, end)));
        match replacement {
            Some((replacement, end)) => {
                text.push_str(&replacement);
                rest = &rest[end + 1..];
            }
            None => {
                text.push('<');
                rest = &rest[1..];
            }
        }
    }
    text.push_str(rest);
    text
}

fn token_replacement(inner: &str, names: &MentionNames) -> Option<String> {
    if let Some(emoji) = inner.strip_prefix("a:").or_else(|| inner.strip_prefix(':')) {
        let (name, id) = emoji.split_once(':')?;
        id.parse::<u64>().ok()?;
        return Some(format!(":{name}:"));
    }
    let (prefix, map, id) = if let Some(id) = inner.strip_prefix("@&") {
        ("@", &names.roles, id)
    } else if let Some(id) = inner.strip_prefix("@!").or_else(|| inner.strip_prefix('@')) {
        ("@", &names.users, id)
    } else {
        ("#", &names.channels, inner.strip_prefix('#')?)
    };
    let name = map.get(&id.parse().ok()?).map_or("unknown", String::as_str);
    Some(format!("{prefix}{name}"))
}

// The longest emoji sequences, such as families with skin tones, have about ten characters.
const LONGEST_EMOJI: usize = 12;

// Minecraft has no glyphs for emoji, and Hypixel drops them.
fn emoji_names(text: &str) -> String {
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
                .and_then(shortcode)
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

// Symbols such as © and ♥ also count as emoji, but Minecraft shows them as text.
fn emoji_form(candidate: &str) -> bool {
    candidate
        .chars()
        .any(|c| c > '\u{ffff}' || c == '\u{fe0f}' || c == '\u{20e3}')
}

// Emoji with a skin tone have no shortcode of their own.
fn shortcode(emoji: &'static emojis::Emoji) -> Option<&'static str> {
    emoji
        .with_skin_tone(SkinTone::Default)
        .unwrap_or(emoji)
        .shortcode()
}
