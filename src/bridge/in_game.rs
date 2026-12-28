use std::time::{Duration, UNIX_EPOCH};

use emojis::SkinTone;

use super::bold::without_bold;
use super::chat_line::Chat;
use super::chat_posts::{carded_player, webhook_player};
use super::{DiscordMessage, LinkEncoder, MentionNames, calendar, links};

// Hypixel disconnects the bridge account for a longer line, in bytes of UTF-8. ADR 0003 has
// the live tests.
const LINE_LIMIT: usize = 255;

// A line that may go into the game. Only its constructors make one, so whoever makes a line says
// what its text needs: the filter and the limit for free text, or neither for checked names.
#[derive(Debug, Clone, PartialEq)]
pub struct GameLine(String);

impl GameLine {
    // A line of guild chat or officer chat, cut to fit.
    pub fn chat(chat: Chat, text: &str, filtered_words: &[String]) -> Self {
        let text = chat_text(text, filtered_words);
        Self(cut_line(Self::in_chat(chat, &text)))
    }

    // The whole line of a text in guild chat or officer chat.
    pub fn in_chat(chat: Chat, text: &str) -> String {
        format!("{} {text}", chat.chat_prefix())
    }

    // A line with free text at its end, such as a kick's reason.
    pub fn free_text(start: &str, text: &str, filtered_words: &[String]) -> Result<Self, TooLong> {
        let (text, _) = censor(text, filtered_words);
        let line = format!("{start} {text}");
        if line.len() > LINE_LIMIT {
            return Err(TooLong(line));
        }
        Ok(Self(line))
    }

    // A line as an admin typed it with /raw. No filter changes it, because it can hold names.
    pub fn raw(text: &str) -> Result<Self, TooLong> {
        if text.len() > LINE_LIMIT {
            return Err(TooLong(text.into()));
        }
        Ok(Self(text.into()))
    }

    // A line without free text. The caller checked its names, which the filter must not rewrite,
    // and they are short enough for any line.
    pub fn checked(line: String) -> Self {
        Self(line)
    }

    pub fn fixed(line: &'static str) -> Self {
        Self(line.into())
    }

    // The bytes left for the text after the start of a line, such as `gc`, and its space.
    pub const fn room(start: &str) -> usize {
        LINE_LIMIT - start.len() - 1
    }

    // The bytes that a text takes in a chat line before the cut.
    pub fn chat_text_length(text: &str, filtered_words: &[String]) -> usize {
        chat_text(text, filtered_words).len()
    }

    // Whether guild chat shows the whole text, also when Hypixel refuses it as a repeat and it goes
    // again with an ending.
    pub fn fits_twice(text: &str, filtered_words: &[String]) -> bool {
        let text = chat_text(text, filtered_words);
        let ending = 1 + repeat_signs(text.chars().count());
        text.len() + ending <= Self::room(Chat::Guild.chat_prefix())
    }

    // The text after the start that the line was made with, as the game gets it.
    pub fn text_after(&self, start: &str) -> &str {
        &self.0[start.len() + 1..]
    }

    // The line with a mark at its end, cut so that the mark still fits.
    pub fn with_mark(&self, mark: &str) -> Self {
        let end = self.0.floor_char_boundary(LINE_LIMIT - mark.len());
        Self(format!("{}{mark}", self.0[..end].trim_end()))
    }

    // The line with an ending after its text, ahead of the marker that ends a part. None when
    // the ending does not fit.
    pub fn with_ending_in_part(&self, ending: &str) -> Option<Self> {
        if self.0.len() + ending.len() > LINE_LIMIT {
            return None;
        }
        let text = self.0.strip_suffix(SPLIT_MARKER).unwrap_or(&self.0);
        let (text, end) = self.0.split_at(text.trim_end().len());
        Some(Self(format!("{text}{ending}{end}")))
    }

    // A vanilla server disconnects a client whose chat command holds a section sign or a
    // control character. A line break becomes a space, so the words around it stay apart.
    pub fn sent(&self) -> String {
        self.0
            .chars()
            .filter_map(|c| match c {
                '§' => None,
                c if c.is_control() => c.is_whitespace().then_some(' '),
                c => Some(c),
            })
            .collect()
    }
}

// A line whose free text does not fit. The caller refuses it or cuts it.
#[derive(Debug, Clone)]
pub struct TooLong(String);

impl TooLong {
    pub fn cut(self) -> GameLine {
        GameLine(cut_line(self.0))
    }
}

// The signs in the ending of a refused line with this many characters. Hypixel refuses a line that
// is similar to one of the last lines, and a longer line needs a longer ending. In a live test, an
// ending of 0.18 of the line's length passed at each length, and half of that did not.
pub fn repeat_signs(length: usize) -> usize {
    (length * 18).div_ceil(100) + 1
}

fn chat_text(text: &str, filtered_words: &[String]) -> String {
    hypixel_safe(&censor(text, filtered_words).0)
}

fn cut_line(line: String) -> String {
    if line.len() <= LINE_LIMIT {
        return line;
    }
    let end = line.floor_char_boundary(LINE_LIMIT - '…'.len_utf8());
    format!("{}…", &line[..end])
}

pub struct Rendered {
    pub lines: Vec<GameLine>,
    pub censored: bool,
    // The message had more parts than the game gets.
    pub cut: bool,
}

// A long paste would flood guild chat from the bridge account, and Hypixel mutes for spam.
const MAX_PARTS: usize = 4;

pub fn render(
    chat: Chat,
    message: &DiscordMessage,
    encoder: LinkEncoder,
    filtered_words: &[String],
    // The player of the relayed post that the message replies to, when the bridge knows it by
    // the post's message ID.
    relayed: Option<&str>,
) -> Rendered {
    let mut censored = false;
    let mut censor = |text: &str| {
        let (text, hit) = censor(text, filtered_words);
        censored |= hit;
        text
    };
    let mut content = replace_tokens(&message.content, &message.names);
    if message.forwarded {
        content.insert_str(0, "[forwarded] ");
    }
    // A server names its stickers, so a name can hold an emoji or a link too.
    for name in &message.sticker_names {
        content.push_str(&format!(" [sticker: {name}]"));
    }
    let (text, links) = links::extract(&emoji_names(&content), &message.attachments);
    let text = censor(&text);
    if text.is_empty() && links.is_empty() {
        return Rendered {
            lines: vec![],
            censored: false,
            cut: false,
        };
    }
    // Censoring comes after cleaning, so separators cannot hide a word, and
    // the separators of the censor mark go again.
    let mut clean = |name: &str| without_separators(&censor(name));
    let author = &message.author;
    let mut speaker = clean(&in_game_name(&author.display_name, &author.username));
    if let Some(reply) = &message.reply_to {
        // Only the chat cards of the bridge's own posts name a player. A webhook's post as the
        // player can show the ranks around the name.
        let target = match &reply.bridge_post {
            _ if relayed.is_some() => relayed.map(&mut clean),
            None => {
                let name = &reply.author.display_name;
                let player = webhook_player(name).filter(|_| reply.author.bot);
                Some(clean(&player.map_or_else(
                    || in_game_name(name, &reply.author.username),
                    String::from,
                )))
            }
            Some(text) => carded_player(text).map(|name| clean(&name)),
        };
        if let Some(target) = target {
            speaker = format!("{speaker} [to] {target}");
        }
    }
    let room = GameLine::room(chat.chat_prefix());
    // Without room for its placeholder, a link would vanish without a trace.
    let reserve: usize = links
        .iter()
        .map(|link| 1 + links::placeholder(link).len())
        .sum::<usize>()
        .min(room / 2);
    let line = hypixel_safe(format!("{speaker}: {text}").trim_end());
    let mut parts = split(&line, room, reserve);
    let cut = parts.len() > MAX_PARTS;
    if cut {
        parts.truncate(MAX_PARTS);
    }
    let last = parts.last_mut().expect("split returns at least one part");
    if cut && let Some(kept) = last.strip_suffix(SPLIT_MARKER) {
        *last = format!("{kept}…");
    }
    for (i, link) in links.iter().enumerate() {
        let token = links::encode(link, encoder);
        let later: usize = links[i + 1..]
            .iter()
            .map(|link| 1 + links::placeholder(link).len())
            .sum();
        let free = (room - last.len()).saturating_sub(later);
        let fitting = [token.as_str(), links::placeholder(link)]
            .into_iter()
            .find(|item| item.len() < free);
        if let Some(item) = fitting {
            last.push(' ');
            last.push_str(item);
        }
    }
    Rendered {
        lines: parts
            .into_iter()
            .map(|part| GameLine(GameLine::in_chat(chat, &part)))
            .collect(),
        censored,
        cut,
    }
}

// Hypixel rewrites "ez" and mutes for a number that looks like an IP address, so such text
// goes into the game in a form that Hypixel lets through.
fn hypixel_safe(text: &str) -> String {
    break_number_groups(text)
        .split(' ')
        .map(|word| {
            let bare = word.trim_matches(|c: char| !c.is_ascii_alphanumeric());
            if bare.eq_ignore_ascii_case("ez") {
                word.replacen(bare, &format!("_{bare}"), 1)
            } else if let Some(at) = word.to_ascii_lowercase().find("ezpz") {
                format!("{}_{}", &word[..at + 3], &word[at + 3..])
            } else {
                word.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

// Hypixel treats four groups of digits, split by dots or spaces, as an IP address. Commas
// keep the number readable.
fn break_number_groups(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut result = String::with_capacity(text.len());
    let mut i = 0;
    while i < bytes.len() {
        if !bytes[i].is_ascii_digit() {
            let next = text[i..]
                .char_indices()
                .nth(1)
                .map_or(text.len(), |(offset, _)| i + offset);
            result.push_str(&text[i..next]);
            i = next;
            continue;
        }
        // The groups of digits from here, and the end of the last one.
        let mut groups = Vec::new();
        let mut end = i;
        loop {
            let start = end;
            while end < bytes.len() && bytes[end].is_ascii_digit() {
                end += 1;
            }
            groups.push((start, end));
            let joined = end + 1 < bytes.len()
                && matches!(bytes[end], b'.' | b' ')
                && bytes[end + 1].is_ascii_digit();
            if !joined {
                break;
            }
            end += 1;
        }
        let long_run = groups.len() == 1 && end - i >= 12;
        if groups.len() >= 4 {
            let parts: Vec<&str> = groups
                .iter()
                .map(|&(start, stop)| &text[start..stop])
                .collect();
            result.push_str(&parts.join(","));
        } else if long_run {
            let digits = &text[i..end];
            let first = digits.len() % 3;
            let mut pieces = Vec::new();
            if first > 0 {
                pieces.push(&digits[..first]);
            }
            pieces.extend(
                digits.as_bytes()[first..]
                    .chunks(3)
                    .map(|chunk| std::str::from_utf8(chunk).expect("digits are ASCII")),
            );
            result.push_str(&pieces.join(","));
        } else {
            result.push_str(&text[i..end]);
        }
        i = end;
    }
    result
}

// Replaces each filtered word or phrase, as whole words in any case, and says
// whether it replaced anything.
pub(super) fn censor(text: &str, filtered_words: &[String]) -> (String, bool) {
    let words = |text: &str| -> Vec<(usize, usize)> {
        let mut words = Vec::new();
        let mut start = None;
        for (i, c) in text.char_indices().chain([(text.len(), ' ')]) {
            match (start, c.is_alphanumeric()) {
                (None, true) => start = Some(i),
                (Some(begin), false) => {
                    words.push((begin, i));
                    start = None;
                }
                _ => {}
            }
        }
        words
    };
    let lower = |text: &str, spans: &[(usize, usize)]| -> Vec<String> {
        spans
            .iter()
            .map(|&(a, b)| text[a..b].to_lowercase())
            .collect()
    };
    let phrases: Vec<Vec<String>> = filtered_words
        .iter()
        .map(|phrase| lower(phrase, &words(phrase)))
        .filter(|phrase| !phrase.is_empty())
        .collect();
    let spans = words(text);
    let found = lower(text, &spans);
    let mut result = String::new();
    let mut copied = 0;
    let mut hit = false;
    let mut i = 0;
    while i < spans.len() {
        let matched = phrases
            .iter()
            .filter(|phrase| found[i..].starts_with(phrase))
            .map(Vec::len)
            .max();
        match matched {
            Some(length) => {
                result.push_str(&text[copied..spans[i].0]);
                result.push_str("[censored]");
                copied = spans[i + length - 1].1;
                i += length;
                hit = true;
            }
            None => i += 1,
        }
    }
    result.push_str(&text[copied..]);
    (result, hit)
}

const SPLIT_MARKER: &str = "➩";

// Pridge joins a part that ends with the marker to the next part, and it shows
// the joined message at a part that starts with the marker but does not end with
// it. Pridge trims each part, so a space next to a marker survives.
// The last part leaves `reserve` bytes free for the placeholders of the links.
fn split(line: &str, room: usize, reserve: usize) -> Vec<String> {
    let mut parts = Vec::new();
    let mut rest = line;
    let mut lead = "";
    loop {
        let room = room - lead.len();
        if rest.len() <= room - reserve {
            parts.push(format!("{lead}{rest}"));
            return parts;
        }
        // A rest that fits a line but not the reserve still leaves text for the last part.
        let longest = (room - SPLIT_MARKER.len()).min(rest.len() - 1);
        let window_end = rest.floor_char_boundary(longest);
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

// The name that the game shows before a member's messages.
pub fn speaker(display_name: &str, username: &str, filtered_words: &[String]) -> String {
    let (name, _) = censor(&in_game_name(display_name, username), filtered_words);
    without_separators(&name)
}

// Bridge mods split a relayed line at these characters to find the author.
fn in_game_name(display_name: &str, username: &str) -> String {
    match without_separators(display_name).trim() {
        "" => username.to_string(),
        name => name.to_string(),
    }
}

fn without_separators(name: &str) -> String {
    without_bold(name)
        .chars()
        .filter(|c| !matches!(c, ':' | '»' | '>' | '[' | ']'))
        .collect()
}

// Discord writes mentions and timestamps as tokens such as <@123>, which the game cannot
// resolve.
pub(super) fn replace_tokens(content: &str, names: &MentionNames) -> String {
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

// The last second of the year 9999. No plan of a guild is later, so such a number stays as typed.
const LAST_TIMESTAMP: u64 = 253_402_300_799;

fn token_replacement(inner: &str, names: &MentionNames) -> Option<String> {
    if let Some(emoji) = inner.strip_prefix("a:").or_else(|| inner.strip_prefix(':')) {
        let (name, id) = emoji.split_once(':')?;
        id.parse::<u64>().ok()?;
        return Some(format!(":{name}:"));
    }
    if let Some(command) = inner.strip_prefix('/') {
        let (name, id) = command.split_once(':')?;
        id.parse::<u64>().ok()?;
        return Some(format!("/{name}"));
    }
    if let Some(timestamp) = inner.strip_prefix("t:") {
        let seconds = timestamp.split(':').next()?.parse().ok()?;
        if seconds > LAST_TIMESTAMP {
            return None;
        }
        return Some(calendar::date_and_time(
            UNIX_EPOCH + Duration::from_secs(seconds),
        ));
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
