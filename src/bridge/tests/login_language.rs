// The language of the bridge account, which the bridge reads at each login before it goes to Limbo.
use super::login_hold::{Session, lines};
use super::privacy_run::{CONFIRM, NOTHING, Run};
use super::raw_lines::{admin_raw, raw_settings};
use super::*;

// captured 2027-01-01: the header of the tab list after a login in German.
const GERMAN_HEADER: &str = "Du spielst auf MC.HYPIXEL.NET";

fn header(text: &str) -> Event {
    Event::TabHeader(text.into())
}

#[test]
fn the_header_of_a_login_decides_whether_the_language_changes_before_limbo() {
    let cases = [
        (
            "captured: English",
            Some((100, ENGLISH_HEADER)),
            vec![(100, "limbo"), (600, "g members")],
        ),
        (
            "captured: German",
            Some((100, GERMAN_HEADER)),
            vec![
                (100, "language english"),
                (600, "limbo"),
                (1100, "g members"),
            ],
        ),
        (
            "captured: German at the end of the wait",
            Some((900, GERMAN_HEADER)),
            vec![
                (900, "language english"),
                (1400, "limbo"),
                (1900, "g members"),
            ],
        ),
        (
            "an empty header, which names no language",
            Some((100, "")),
            vec![(1000, "limbo"), (1500, "g members")],
        ),
        ("none", None, vec![(1000, "limbo"), (1500, "g members")]),
        (
            "captured: German after the wait",
            Some((1600, GERMAN_HEADER)),
            vec![(1000, "limbo"), (1500, "g members")],
        ),
    ];
    for (name, shown, expected) in cases {
        let mut session = Session::new();
        assert_eq!(
            session.sent(0, Event::Connected(Side::Minecraft)),
            [],
            "{name}"
        );
        let at = shown.map_or(1000, |(ms, _)| ms);
        let mut sent = session.ticks(0, at - 100);
        if let Some((ms, text)) = shown {
            sent.extend(session.sent(ms, header(text)));
        }
        sent.extend(session.ticks(at, 1900));
        assert_eq!(sent, lines(&expected), "{name}");
    }
}

#[test]
fn each_login_waits_for_a_header_of_its_own() {
    let mut session = Session::new();
    session.sent(0, Event::Connected(Side::Minecraft));
    session.ticks(100, 1500);
    session.sent(1600, header(GERMAN_HEADER));
    session.sent(5000, Event::Disconnected(Side::Minecraft));
    assert_eq!(
        session.sent(6000, Event::Connected(Side::Minecraft)),
        lines(&[])
    );
    assert_eq!(
        session.sent(6100, header(GERMAN_HEADER)),
        lines(&[(6100, "language english")])
    );
}

#[test]
fn a_disconnect_ends_the_wait() {
    let mut session = Session::new();
    session.sent(0, Event::Connected(Side::Minecraft));
    session.sent(500, Event::Disconnected(Side::Minecraft));
    assert_eq!(session.ticks(600, 2900), lines(&[]));
    session.sent(3000, Event::Connected(Side::Minecraft));
    assert_eq!(
        session.ticks(3100, 4900),
        lines(&[(4000, "limbo"), (4500, "g members")])
    );
}

// The line after another one waits half a second, so each disconnect here comes before the next
// line.
#[test]
fn a_disconnect_drops_the_lines_of_the_login_that_wait() {
    let mut session = Session::new();
    session.sent(0, Event::Connected(Side::Minecraft));
    assert_eq!(
        session.sent(100, header(GERMAN_HEADER)),
        lines(&[(100, "language english")])
    );
    session.sent(200, Event::Disconnected(Side::Minecraft));
    session.sent(300, Event::Connected(Side::Minecraft));
    assert_eq!(session.sent(350, header(GERMAN_HEADER)), lines(&[]));
    session.sent(400, Event::Disconnected(Side::Minecraft));
    session.sent(700, Event::Connected(Side::Minecraft));
    assert_eq!(session.ticks(750, 750), lines(&[]));
    assert_eq!(
        session.sent(800, english_header()),
        lines(&[(800, "limbo")])
    );
    assert_eq!(session.ticks(900, 1700), lines(&[(1300, "g members")]));
}

#[test]
fn a_raw_line_and_a_guild_command_wait_for_the_login() {
    let mut core = core_from(raw_settings());
    let start = Instant::now();
    let at = |ms| start + Duration::from_millis(ms);
    core.handle(account_login("TIDEWATERRRRRRRR"), at(0));
    core.handle(Event::Connected(Side::Minecraft), at(0));
    assert_eq!(sends(core.handle(admin_raw("whereami"), at(100))), []);
    let online = slash("online", 9, "t1");
    assert_eq!(sends(core.handle(online, at(200))), []);
    assert_eq!(sends(core.handle(Event::Tick, at(900))), []);
    let sent: Vec<Action> = (1000..7000)
        .step_by(500)
        .flat_map(|ms| sends(core.handle(Event::Tick, at(ms))))
        .filter(|sent| *sent != online_line())
        .collect();
    let line = |text: &str| Action::SendInGame(text.into());
    assert_eq!(
        sent,
        [
            limbo(),
            line("g members"),
            line("whereami"),
            line(ONLINE_QUERY)
        ]
    );
}

// The menu of a run has other names while the account has another language.
#[test]
fn a_run_for_private_messages_waits_for_the_login() {
    let mut run = Run::ready();
    run.event(Event::Disconnected(Side::Minecraft));
    run.event(Event::Connected(Side::Minecraft));
    assert!(!run.press(CONFIRM).contains(&"lobby".into()));
    assert_eq!(run.wait(500), NOTHING);
    assert_eq!(run.event(header(GERMAN_HEADER)), ["language english"]);
    assert_eq!(run.wait(1000), ["limbo", "lobby"]);
}
