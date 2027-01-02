use twilight_model::channel::message::component::{
    Component, Container, Section, Separator, SeparatorSpacingSize, Thumbnail, UnfurledMediaItem,
};
use twilight_model::channel::message::{AllowedMentions, MessageFlags};
use twilight_model::http::attachment::Attachment;
use twilight_model::http::interaction::InteractionResponseData;

use super::panel_components::text;
use super::post::row_of;
use crate::bridge::{BUTTONS_IN_A_ROW, Card};
use crate::heads::Head;

const FILE: &str = "head.png";
// twilight refuses a post with a longer text component, although Discord allows 4000 characters in
// a message.
const TEXT: usize = 2000;
// Stands between two names of a list, such as the one of /online.
const DOT: &str = " · ";

pub fn components(card: &Card, head: &Head, enabled: bool) -> Vec<Component> {
    let url = match head {
        Head::File(_) => Some(format!("attachment://{FILE}")),
        Head::Url(url) => Some(url.clone()),
        Head::Missing => None,
    };
    let mut inner = Vec::new();
    if card.spaced {
        let texts: Vec<Component> = card.sections.iter().flat_map(|part| texts(part)).collect();
        // A section holds at most three texts beside its thumbnail.
        match url.filter(|_| texts.len() <= 3) {
            Some(url) => inner.push(Component::Section(Section {
                accessory: Box::new(thumbnail(url)),
                components: texts,
                id: None,
            })),
            None => inner.extend(texts),
        }
    } else {
        for (index, section) in card.sections.iter().enumerate() {
            if index > 0 {
                inner.push(divider());
            }
            match url.clone().filter(|_| index == 0) {
                Some(url) => inner.push(Component::Section(Section {
                    accessory: Box::new(thumbnail(url)),
                    components: texts(section),
                    id: None,
                })),
                None => inner.extend(texts(section)),
            }
        }
    }
    if !card.buttons.is_empty() {
        if !card.undivided_buttons && !ends_in_small_part(card) {
            inner.push(divider());
        }
        inner.extend(
            card.buttons
                .chunks(BUTTONS_IN_A_ROW)
                .map(|buttons| row_of(buttons, enabled)),
        );
    }
    if let Some(footnote) = &card.footnote {
        inner.push(text(footnote));
    }
    vec![Component::Container(Container {
        accent_color: card.color.map(Some),
        components: inner,
        id: None,
        spoiler: None,
    })]
}

// Small text below a divider parts the buttons from the rest without a divider of their own.
fn ends_in_small_part(card: &Card) -> bool {
    match card.sections.as_slice() {
        [_, .., last] if !card.spaced => last.split('\n').all(|line| line.starts_with("-# ")),
        _ => false,
    }
}

const FENCE: &str = "```";

// A long text goes out in several components. It ends each one at the end of a line, or else of an
// item of a list. A code block stays whole and under its label, because a cut would part its fences.
fn texts(content: &str) -> Vec<Component> {
    let mut texts = Vec::new();
    let mut rest = content;
    while let Some((most, _)) = rest.char_indices().nth(TEXT) {
        let fits = &rest[..most];
        let in_block = |at: usize| rest[..at].matches(FENCE).count() % 2 == 1;
        let ends_line =
            |at: &usize| *at > 0 && !in_block(*at) && !rest[at + 1..].starts_with(FENCE);
        let mut lines = fits.rmatch_indices('\n').map(|(at, _)| at);
        let last = |mark: &str| {
            let mut found = fits.rmatch_indices(mark).map(|(at, _)| at);
            found.find(|at| !in_block(*at))
        };
        let comma = last(", ").map(|end| (end + 1, end + 2));
        let dot = last(DOT).map(|end| (end, end + DOT.len()));
        let (end, next) = (lines.find(ends_line).map(|end| (end, end + 1)))
            .or_else(|| comma.max(dot).filter(|(end, _)| *end > 0))
            .unwrap_or_else(|| match in_block(most) {
                true => {
                    let mut lines = rest[most..].match_indices('\n').map(|(at, _)| most + at);
                    let end = lines.find(ends_line).unwrap_or(rest.len());
                    (end, rest.len().min(end + 1))
                }
                false => (most, most),
            });
        texts.push(text(&rest[..end]));
        rest = &rest[next..];
    }
    if !rest.is_empty() || texts.is_empty() {
        texts.push(text(rest));
    }
    texts
}

pub fn attachments(head: Head) -> Vec<Attachment> {
    match head {
        Head::File(bytes) => vec![Attachment::from_bytes(FILE.into(), bytes, 0)],
        Head::Url(_) | Head::Missing => Vec::new(),
    }
}

// The answer to a button on a card, which replaces the card.
pub fn response_data(card: &Card, head: Head) -> InteractionResponseData {
    InteractionResponseData {
        allowed_mentions: Some(AllowedMentions::default()),
        components: Some(components(card, &head, true)),
        flags: Some(MessageFlags::IS_COMPONENTS_V2),
        attachments: Some(attachments(head)),
        ..InteractionResponseData::default()
    }
}

fn divider() -> Component {
    Component::Separator(Separator {
        divider: Some(true),
        id: None,
        spacing: Some(SeparatorSpacingSize::Small),
    })
}

fn thumbnail(url: String) -> Component {
    Component::Thumbnail(Thumbnail {
        description: None,
        id: None,
        media: UnfurledMediaItem {
            content_type: None,
            height: None,
            proxy_url: None,
            url,
            width: None,
        },
        spoiler: None,
    })
}
