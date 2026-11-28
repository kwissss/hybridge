#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Chat {
    Guild,
    Officer,
}

#[derive(Debug, PartialEq)]
pub enum ChatLine {
    Message {
        chat: Chat,
        name: String,
        message: String,
    },
}

pub fn parse(line: &str) -> Option<ChatLine> {
    let (chat, rest) = if let Some(rest) = line.strip_prefix("Guild > ") {
        (Chat::Guild, rest)
    } else {
        (Chat::Officer, line.strip_prefix("Officer > ")?)
    };
    let rest = skip_bracketed(rest);
    let (name, rest) = rest.split_at(rest.find([' ', ':'])?);
    let rest = skip_bracketed(rest.strip_prefix(' ').unwrap_or(rest));
    let message = rest.strip_prefix(": ")?;
    if name.is_empty() || message.is_empty() {
        return None;
    }
    Some(ChatLine::Message {
        chat,
        name: name.into(),
        message: message.into(),
    })
}

fn skip_bracketed(text: &str) -> &str {
    text.strip_prefix('[')
        .and_then(|inner| inner.split_once(']'))
        .map(|(_, rest)| rest.strip_prefix(' ').unwrap_or(rest))
        .unwrap_or(text)
}
