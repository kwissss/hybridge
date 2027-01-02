use std::time::SystemTime;

use super::calendar::mail_date;
use super::discord_text::OutsideText;

const THREAD: &str = "urn:xenforo:thread:";

// A thread in the RSS feed of a section on Hypixel's forum.
pub(super) struct Thread {
    pub(super) title: OutsideText,
    // It follows no order: a later thread can have a lower one.
    pub(super) number: u64,
    pub(super) posted: SystemTime,
}

// The threads in a feed, without each one that lacks a title, a number, or a date.
pub(super) fn threads(feed: &str) -> Vec<Thread> {
    let feed = without_cdata(feed);
    (feed.split("<item>").skip(1))
        .filter_map(|item| thread(item.split_once("</item>")?.0))
        .collect()
}

fn thread(item: &str) -> Option<Thread> {
    let title = unescaped(element(item, "title")?);
    let title = title.split_whitespace().collect::<Vec<_>>().join(" ");
    let number = element(item, "guid")?.trim().strip_prefix(THREAD)?;
    Some(Thread {
        title: Some(title).filter(|title| !title.is_empty())?.into(),
        number: number.parse().ok()?,
        posted: mail_date(element(item, "pubDate")?)?,
    })
}

// The text of a thread is a CDATA section, whose markup must not read as elements of the feed. So
// each section becomes the escaped text that means the same.
fn without_cdata(feed: &str) -> String {
    let mut parts = feed.split("<![CDATA[");
    let mut text = parts.next().unwrap_or_default().to_string();
    for part in parts {
        let (raw, rest) = part.split_once("]]>").unwrap_or((part, ""));
        let raw = raw.replace('&', "&amp;").replace('<', "&lt;");
        text.push_str(&raw.replace('>', "&gt;"));
        text.push_str(rest);
    }
    text
}

// The escaped text of the first element with this name, which can have attributes.
fn element<'a>(item: &'a str, name: &str) -> Option<&'a str> {
    let (_, rest) = item.split_once(&format!("<{name}"))?;
    let (attributes, rest) = rest.split_once('>')?;
    let named = attributes.is_empty() || attributes.starts_with(char::is_whitespace);
    let (text, _) = rest.split_once(&format!("</{name}>"))?;
    named.then_some(text)
}

fn unescaped(text: &str) -> String {
    let mut plain = String::new();
    let mut rest = text;
    while let Some((before, after)) = rest.split_once('&') {
        plain.push_str(before);
        let entity =
            (after.split_once(';')).and_then(|(name, rest)| Some((character(name)?, rest)));
        match entity {
            Some((character, after)) => {
                plain.push(character);
                rest = after;
            }
            None => {
                plain.push('&');
                rest = after;
            }
        }
    }
    plain + rest
}

// XML itself names only these five.
fn character(entity: &str) -> Option<char> {
    Some(match entity {
        "amp" => '&',
        "lt" => '<',
        "gt" => '>',
        "quot" => '"',
        "apos" => '\'',
        _ => {
            let code = entity.strip_prefix('#')?;
            let code = match code.strip_prefix('x') {
                Some(hex) => u32::from_str_radix(hex, 16),
                None => code.parse(),
            };
            char::from_u32(code.ok()?)?
        }
    })
}
