use super::reaction_bridge::{Bridge, WAIT};
use super::*;

pub(super) struct Session {
    core: Core,
    start: Instant,
}

impl Session {
    pub(super) fn new() -> Self {
        let mut session = Session {
            core: core_from(settings()),
            start: Instant::now(),
        };
        session.sent(0, account_login("TIDEWATERRRRRRRR"));
        session
    }

    // The lines that go into the game, each with its time in milliseconds.
    pub(super) fn sent(&mut self, ms: u64, event: Event) -> Vec<(u64, String)> {
        let actions = self
            .core
            .handle(event, self.start + Duration::from_millis(ms));
        let lines = actions.into_iter().filter_map(|action| match action {
            Action::SendInGame(line) => Some((ms, line)),
            _ => None,
        });
        lines.collect()
    }

    // A tick each 100 ms. Hypixel shows each line of guild chat back at once.
    pub(super) fn ticks(&mut self, from: u64, to: u64) -> Vec<(u64, String)> {
        let mut sent = Vec::new();
        for ms in (from..=to).step_by(100) {
            let lines = self.sent(ms, Event::Tick);
            for (_, line) in &lines {
                if let Some(text) = line.strip_prefix("gc ") {
                    self.sent(ms, echo(text));
                }
            }
            sent.extend(lines);
        }
        sent
    }
}

pub(super) fn lines(lines: &[(u64, &str)]) -> Vec<(u64, String)> {
    (lines.iter())
        .map(|&(ms, line)| (ms, line.into()))
        .collect()
}

#[test]
fn after_a_login_the_online_line_waits_2_seconds_and_a_guild_command_does_not() {
    let mut session = Session::new();
    session.sent(0, Event::Connected(Side::Minecraft));
    let first = session.sent(0, english_header());
    assert_eq!(first, lines(&[(0, "limbo")]));
    assert_eq!(
        session.ticks(100, 10_000),
        lines(&[(500, "g members"), (2000, "gc Bridge is online.")])
    );
}

#[test]
fn a_members_message_waits_too_and_goes_after_the_online_line() {
    let mut session = Session::new();
    session.sent(0, Event::Connected(Side::Minecraft));
    session.sent(0, english_header());
    session.sent(100, discord("Alice", "hello"));
    let officer = DiscordMessage {
        channel: OFFICER_CHANNEL,
        ..message("hello officers")
    };
    session.sent(200, Event::DiscordMessage(Box::new(officer)));
    assert_eq!(
        session.ticks(300, 3000),
        lines(&[
            (500, "g members"),
            (2000, "gc Bridge is online."),
            (2500, "gc Alice: hello"),
            (3000, "oc Alice: hello officers"),
        ])
    );
}

#[test]
fn a_second_login_holds_the_chat_lines_again() {
    let mut session = Session::new();
    session.sent(0, Event::Connected(Side::Minecraft));
    session.ticks(100, 1500);
    session.sent(1600, Event::Disconnected(Side::Minecraft));
    session.sent(1700, Event::Connected(Side::Minecraft));
    let sent = session.ticks(1800, 10_000);
    let chat: Vec<_> = (sent.into_iter())
        .filter(|(_, line)| line.starts_with("gc "))
        .collect();
    assert_eq!(chat, lines(&[(3700, "gc Bridge is online.")]));
}

// The wait of the reaction line ends half a second after the login.
#[test]
fn a_reaction_line_waits_too() {
    let mut bridge = Bridge::with_line();
    bridge.fire(0, 7);
    bridge.handle(2000, Event::Disconnected(Side::Minecraft));
    let login = bridge.at(WAIT - 500);
    logs_in(&mut bridge.core, login);
    let hold = bridge.sends(WAIT - 400, WAIT + 1400);
    assert_eq!(hold, [Action::SendInGame("g members".into())]);
    assert_eq!(
        bridge.sends(WAIT + 1500, 9000),
        [online_line(), gc("Loaf [to] Steve: reacted :fire:")]
    );
}
