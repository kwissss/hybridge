use std::io::Write;

use flate2::Compression;
use flate2::write::ZlibEncoder;

use super::{Attachment, LinkEncoder};

#[derive(Debug, PartialEq)]
pub struct Link {
    pub url: String,
    pub image: bool,
}

const SCHEMES: [&str; 2] = ["https://", "http://"];
// What a link without a scheme starts with in a message from Discord. Any other name with a period
// can be a word, such as "lol.ok".
const BARE_STARTS: [&str; 3] = ["www.", "discord.gg/", "discord.com/invite/"];

// The links in the text of an answer. One without a scheme stays, because a guild can write an
// invite link in an answer of its own.
pub fn extract(text: &str, attachments: &[Attachment]) -> (String, Vec<Link>) {
    extracted(text, attachments, scheme_start)
}

pub fn extract_from_message(text: &str, attachments: &[Attachment]) -> (String, Vec<Link>) {
    extracted(text, attachments, |word| {
        let word = word.to_ascii_lowercase();
        scheme_start(&word)
            .into_iter()
            .chain(bare_start(&word))
            .min()
    })
}

fn scheme_start(word: &str) -> Option<usize> {
    SCHEMES.iter().filter_map(|scheme| word.find(scheme)).min()
}

fn bare_start(word: &str) -> Option<usize> {
    let starts = BARE_STARTS
        .iter()
        .flat_map(|start| word.match_indices(start));
    starts
        .filter(|&(at, start)| {
            let named =
                start != "www." || word[at + start.len()..].starts_with(char::is_alphanumeric);
            named && !word[..at].ends_with(char::is_alphanumeric)
        })
        .map(|(at, _)| at)
        .min()
}

// Hypixel treats a URL in chat as advertising, so links leave the text, also
// from Discord markup such as <url>, [text](url), and ||url||.
fn extracted(
    text: &str,
    attachments: &[Attachment],
    first_link: impl Fn(&str) -> Option<usize>,
) -> (String, Vec<Link>) {
    let mut words = Vec::new();
    let mut links = Vec::new();
    for word in text.split_whitespace() {
        let mut kept = String::new();
        let mut rest = word;
        while let Some(start) = first_link(rest) {
            kept.push_str(rest[..start].trim_end_matches(['<', '(', '|']));
            let bare = scheme_start(&rest[start..].to_ascii_lowercase()) != Some(0);
            let end = url_end(&rest[start..], bare).map_or(rest.len(), |length| start + length);
            // The text of a masked link whose target is a link too.
            if kept.ends_with('[')
                && let Some(target) = rest[end..].strip_prefix("](")
                && first_link(target) == Some(0)
            {
                kept.pop();
                rest = target;
                continue;
            }
            let scheme = if bare { "https://" } else { "" };
            let url = format!("{scheme}{}", &rest[start..end]);
            links.push(Link {
                url: without_tracking(&url),
                image: is_image(&url),
            });
            rest = rest[end..].trim_start_matches(['>', ')', '|']);
        }
        kept.push_str(rest);
        if !kept.is_empty() {
            words.push(kept);
        }
    }
    links.extend(attachments.iter().map(|attachment| {
        Link {
            url: attachment.url.clone(),
            image: attachment
                .content_type
                .as_deref()
                .is_some_and(|kind| kind.starts_with("image/")),
        }
    }));
    (words.join(" "), links)
}

// A path can hold parentheses, as Wikipedia titles do, so only a `)` without
// its `(` ends the URL. A link can be the text of a masked link, so the `]` of
// one ends it too, and any `]` without its `[` ends a bare link.
fn url_end(text: &str, bare: bool) -> Option<usize> {
    let mut open = 0;
    let mut open_square = 0;
    for (i, c) in text.char_indices() {
        match c {
            '<' | '>' | '|' => return Some(i),
            '(' => open += 1,
            ')' if open == 0 => return Some(i),
            ')' => open -= 1,
            '[' => open_square += 1,
            ']' if open_square > 0 => open_square -= 1,
            ']' if bare || text[i..].starts_with("](") => return Some(i),
            _ => {}
        }
    }
    None
}

fn is_image(url: &str) -> bool {
    let path = url.split(['?', '#']).next().unwrap_or_default();
    let host = path.split('/').nth(2).unwrap_or_default();
    let extension = path
        .rsplit_once('.')
        .map(|(_, extension)| extension.to_lowercase());
    matches!(
        host,
        "tenor.com"
            | "www.tenor.com"
            | "media.tenor.com"
            | "giphy.com"
            | "www.giphy.com"
            | "media.giphy.com"
            | "klipy.com"
            | "www.klipy.com"
    ) || matches!(
        extension.as_deref(),
        Some("png" | "jpg" | "jpeg" | "gif" | "webp")
    )
}

// Tracking parameters make encoded links longer and carry nothing for the reader.
fn without_tracking(url: &str) -> String {
    let (url, fragment) = match url.split_once('#') {
        Some((url, fragment)) => (url, Some(fragment)),
        None => (url, None),
    };
    let mut cleaned = match url.split_once('?') {
        Some((base, query)) => {
            let kept: Vec<&str> = query
                .split('&')
                .filter(|parameter| !is_tracking(parameter.split('=').next().unwrap_or_default()))
                .collect();
            if kept.is_empty() {
                base.to_string()
            } else {
                format!("{base}?{}", kept.join("&"))
            }
        }
        None => url.to_string(),
    };
    if let Some(fragment) = fragment {
        cleaned.push('#');
        cleaned.push_str(fragment);
    }
    cleaned
}

fn is_tracking(key: &str) -> bool {
    key.starts_with("utm_")
        || matches!(
            key,
            "si" | "fbclid" | "gclid" | "igsh" | "igshid" | "mc_cid" | "mc_eid" | "msclkid"
        )
}

pub fn encode(link: &Link, encoder: LinkEncoder) -> String {
    match encoder {
        LinkEncoder::Pridge => format!("[LINK]({})", pridge(&link.url)),
        LinkEncoder::Placeholder => placeholder(link).into(),
    }
}

pub fn placeholder(link: &Link) -> &'static str {
    if link.image { "[image]" } else { "[link]" }
}

// The alphabet of UrlFormatter in the Pridge mod, which decodes these tokens.
const PRIDGE_ALPHABET: &str = "abcdefghijklmnopqrstuvwxyzABCDEFGHJKLMNOPQRSTUVWXYZ0123456789áàäãâóòôöõÖÕúùûüÚÙÛÜñÑœŒÿŸἰἱἲἳἴἵἶἷÍÌÎÏąćĉċçéèêëбвгдёжзийклмнтуфцчшщъыьэюя:?&=+#%-{}|[]";

// Pridge reads the zlib stream behind a 0x01 byte as one big-endian number.
fn pridge(url: &str) -> String {
    let mut zlib = ZlibEncoder::new(vec![1], Compression::best());
    zlib.write_all(url.as_bytes())
        .expect("writing to a Vec does not fail");
    let mut number = zlib.finish().expect("writing to a Vec does not fail");
    let alphabet: Vec<char> = PRIDGE_ALPHABET.chars().collect();
    let base = alphabet.len() as u32;
    let mut digits = Vec::new();
    while number.iter().any(|&byte| byte != 0) {
        let mut remainder = 0;
        for byte in &mut number {
            let value = remainder * 256 + u32::from(*byte);
            *byte = (value / base) as u8;
            remainder = value % base;
        }
        digits.push(alphabet[remainder as usize]);
    }
    digits.iter().rev().collect()
}
