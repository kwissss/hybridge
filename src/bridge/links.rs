use std::io::Write;

use flate2::Compression;
use flate2::write::ZlibEncoder;

use super::{Attachment, LinkEncoder};

#[derive(Debug, PartialEq)]
pub struct Link {
    pub url: String,
    pub image: bool,
}

// Hypixel treats a URL in chat as advertising, so links leave the text, also
// from Discord markup such as <url>, [text](url), and ||url||.
pub fn extract(text: &str, attachments: &[Attachment]) -> (String, Vec<Link>) {
    let mut words = Vec::new();
    let mut links = Vec::new();
    for word in text.split_whitespace() {
        let mut kept = String::new();
        let mut rest = word;
        while let Some(start) = ["https://", "http://"]
            .iter()
            .filter_map(|scheme| rest.find(scheme))
            .min()
        {
            kept.push_str(rest[..start].trim_end_matches(['<', '(', '|']));
            let end = url_end(&rest[start..]).map_or(rest.len(), |length| start + length);
            let url = &rest[start..end];
            links.push(Link {
                url: without_tracking(url),
                image: is_image(url),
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
// its `(` ends the URL.
fn url_end(text: &str) -> Option<usize> {
    let mut open = 0;
    for (i, c) in text.char_indices() {
        match c {
            '<' | '>' | '|' => return Some(i),
            '(' => open += 1,
            ')' if open == 0 => return Some(i),
            ')' => open -= 1,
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
