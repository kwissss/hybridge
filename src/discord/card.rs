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

pub fn components(card: &Card, head: &Head, enabled: bool) -> Vec<Component> {
    let url = match head {
        Head::File(_) => Some(format!("attachment://{FILE}")),
        Head::Url(url) => Some(url.clone()),
        Head::Missing => None,
    };
    let mut inner = Vec::new();
    if card.spaced {
        let texts: Vec<Component> = card.sections.iter().map(|section| text(section)).collect();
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
            inner.push(match url.clone().filter(|_| index == 0) {
                Some(url) => Component::Section(Section {
                    accessory: Box::new(thumbnail(url)),
                    components: vec![text(section)],
                    id: None,
                }),
                None => text(section),
            });
        }
    }
    if !card.buttons.is_empty() {
        inner.push(divider());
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
        accent_color: Some(Some(card.color)),
        components: inner,
        id: None,
        spoiler: None,
    })]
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
