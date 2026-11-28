mod chat_line;

use std::num::NonZeroU64;
use std::time::Instant;

use chat_line::ChatLine;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Side {
    Minecraft,
    Discord,
}

#[derive(Debug, PartialEq)]
pub enum Event {
    ChatLine(String),
    Connected(Side),
    Disconnected(Side),
}

#[derive(Debug, PartialEq)]
pub enum Action {
    Post {
        channel: NonZeroU64,
        content: String,
    },
    SetReadiness(bool),
}

pub struct Core {
    guild_channel: NonZeroU64,
    minecraft_up: bool,
    discord_up: bool,
}

impl Core {
    pub fn new(guild_channel: NonZeroU64) -> Self {
        Self {
            guild_channel,
            minecraft_up: false,
            discord_up: false,
        }
    }

    pub fn handle(&mut self, event: Event, _now: Instant) -> Vec<Action> {
        match event {
            Event::ChatLine(line) => match chat_line::parse(&line) {
                Some(ChatLine::Guild { name, message }) => vec![Action::Post {
                    channel: self.guild_channel,
                    content: relay_text(&name, &message),
                }],
                None => vec![],
            },
            Event::Connected(side) => self.set_connection(side, true),
            Event::Disconnected(side) => self.set_connection(side, false),
        }
    }

    fn set_connection(&mut self, side: Side, up: bool) -> Vec<Action> {
        let was_ready = self.minecraft_up && self.discord_up;
        match side {
            Side::Minecraft => self.minecraft_up = up,
            Side::Discord => self.discord_up = up,
        }
        let ready = self.minecraft_up && self.discord_up;
        if ready == was_ready {
            vec![]
        } else {
            vec![Action::SetReadiness(ready)]
        }
    }
}

// Minecraft names may contain "_", which Discord would read as italics.
fn relay_text(name: &str, message: &str) -> String {
    format!("**{}**: {message}", name.replace('_', "\\_"))
}

#[cfg(test)]
mod tests {
    use super::*;

    const GUILD_CHANNEL: NonZeroU64 = NonZeroU64::new(42).unwrap();

    fn guild(content: &str) -> Action {
        Action::Post {
            channel: GUILD_CHANNEL,
            content: content.into(),
        }
    }

    fn line(text: &str) -> Event {
        Event::ChatLine(text.into())
    }

    #[test]
    fn chat_lines() {
        let cases = [
            (
                "captured: own guild chat line",
                "Guild > [VIP+] KRISTIAAAAAAAAAN [GM]: hybridge test 1795900973: guild chat at 10:30",
                vec![guild(
                    "**KRISTIAAAAAAAAAN**: hybridge test 1795900973: guild chat at 10:30",
                )],
            ),
            (
                "captured: repeated message rejection",
                "You cannot say the same message twice!",
                vec![],
            ),
            (
                "captured: lobby join",
                "[MVP+] KnightBoxer joined the lobby!",
                vec![],
            ),
            ("captured: busy status", "You are currently BUSY", vec![]),
            (
                "captured: status reminder",
                "REMINDER: Your Online Status is currently set to Busy",
                vec![],
            ),
            (
                "rank and guild rank",
                "Guild > [MVP+] Steve [Officer]: hello there",
                vec![guild("**Steve**: hello there")],
            ),
            (
                "no Hypixel rank",
                "Guild > Alex_99 [Member]: hi",
                vec![guild("**Alex\\_99**: hi")],
            ),
            (
                "no guild rank",
                "Guild > [VIP] Steve: hi",
                vec![guild("**Steve**: hi")],
            ),
            (
                "colon in the message",
                "Guild > [MVP++] Steve [GM]: time: 10:30",
                vec![guild("**Steve**: time: 10:30")],
            ),
            (
                "officer chat waits for #9",
                "Officer > [VIP] Steve [Officer]: hi",
                vec![],
            ),
            ("guild event", "Guild > Steve joined.", vec![]),
            ("party chat", "Party > [VIP] Steve: hi", vec![]),
            ("private message", "From [VIP] Steve: hi", vec![]),
            (
                "lobby line",
                "You are currently connected to server mini123A",
                vec![],
            ),
            ("empty message", "Guild > [VIP] Steve [Member]: ", vec![]),
        ];
        for (name, text, expected) in cases {
            let mut core = Core::new(GUILD_CHANNEL);
            assert_eq!(core.handle(line(text), Instant::now()), expected, "{name}");
        }
    }

    #[test]
    fn readiness_needs_both_connections() {
        let mut core = Core::new(GUILD_CHANNEL);
        let now = Instant::now();
        let steps = [
            (Event::Connected(Side::Minecraft), vec![]),
            (
                Event::Connected(Side::Discord),
                vec![Action::SetReadiness(true)],
            ),
            (Event::Connected(Side::Discord), vec![]),
            (
                Event::Disconnected(Side::Minecraft),
                vec![Action::SetReadiness(false)],
            ),
            (Event::Disconnected(Side::Discord), vec![]),
            (Event::Connected(Side::Minecraft), vec![]),
        ];
        for (step, (event, expected)) in steps.into_iter().enumerate() {
            assert_eq!(core.handle(event, now), expected, "step {step}");
        }
    }
}
