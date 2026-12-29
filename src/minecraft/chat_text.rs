use azalea::FormattedText;
use azalea::chat::click_event::ClickEvent;

use crate::bridge::{ChatText, PlayerUuid};

const WHITE: u32 = 0xFFFFFF;

pub(super) fn chat_text(component: &FormattedText) -> ChatText {
    let mut line = ChatText {
        text: String::new(),
        colors: Vec::new(),
        sender: None,
    };
    flatten_chat(component, None, &mut line);
    line
}

// Walks the components in the order that azalea's own text conversion uses.
// A translation's text component already holds the translation's siblings.
fn flatten_chat(component: &FormattedText, parent_color: Option<u32>, line: &mut ChatText) {
    let text = match component.clone() {
        FormattedText::Text(text) => text,
        FormattedText::Translatable(c) => c.into_text_component().unwrap_or_default(),
        FormattedText::Keybind(c) => c.into_text_component(),
        FormattedText::Score(c) => c.into_text_component(),
        FormattedText::Selector(c) => c.into_text_component(),
        FormattedText::Nbt(c) => c.into_text_component(),
        FormattedText::Object(c) => c.into_text_component(),
    };
    // A player's words come after the name, so a link in them names nobody.
    if line.text.is_empty() && line.sender.is_none() {
        line.sender = text.base.style.click_event.as_ref().and_then(profile_of);
    }
    let color = text
        .base
        .style
        .color
        .as_ref()
        .map(|color| color.value)
        .or(parent_color);
    // Minecraft shows text without a color in white, so a run starts there too.
    let shown = color.unwrap_or(WHITE);
    if !text.text.is_empty() {
        line.colors.push((line.text.len(), shown));
        line.text.push_str(&text.text);
    }
    for sibling in &text.base.siblings {
        flatten_chat(sibling, color, line);
    }
}

// Hypixel writes the UUID with dashes.
fn profile_of(click: &ClickEvent) -> Option<PlayerUuid> {
    let ClickEvent::RunCommand { command } = click else {
        return None;
    };
    let uuid = command.strip_prefix("/viewprofile ")?;
    PlayerUuid::parse(&uuid.replace('-', "").to_ascii_lowercase())
}

#[cfg(test)]
#[path = "chat_text_tests.rs"]
mod tests;
