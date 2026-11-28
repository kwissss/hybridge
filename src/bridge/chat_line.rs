use super::Author;

#[derive(Debug, PartialEq)]
pub enum ChatLine {
    Guild { author: Author, message: String },
}

pub fn parse(line: &str) -> Option<ChatLine> {
    let rest = line.strip_prefix("Guild > ")?;
    let (rank, rest) = bracketed(rest);
    let (name, rest) = rest.split_at(rest.find([' ', ':'])?);
    let rest = rest.strip_prefix(' ').unwrap_or(rest);
    let (guild_rank, rest) = bracketed(rest);
    let message = rest.strip_prefix(": ")?;
    if name.is_empty() || message.is_empty() {
        return None;
    }
    Some(ChatLine::Guild {
        author: Author {
            name: name.into(),
            rank,
            guild_rank,
        },
        message: message.into(),
    })
}

fn bracketed(text: &str) -> (Option<String>, &str) {
    text.strip_prefix('[')
        .and_then(|inner| inner.split_once(']'))
        .map(|(value, rest)| (Some(value.into()), rest.strip_prefix(' ').unwrap_or(rest)))
        .unwrap_or((None, text))
}
