use super::account_standing::LIMBO_GREETING;
use super::boop::slash_boop;
use super::moderation::officer_slash;
use super::queries::{INFO, info_shown};
use super::*;

const DAY: Duration = Duration::from_secs(24 * 60 * 60);

fn unhandled(line: &str, count: u32) -> Action {
    Action::LogUnhandled {
        line: line.into(),
        count,
    }
}

fn logged(actions: Vec<Action>) -> Vec<Action> {
    actions
        .into_iter()
        .filter(|action| matches!(action, Action::LogUnhandled { .. }))
        .collect()
}

#[test]
fn only_lines_that_the_bridge_does_not_handle_are_logged() {
    let cases = [
        (
            "captured: lobby join",
            "[MVP+] Lanternmoth joined the lobby!",
            vec![unhandled("[MVP+] Lanternmoth joined the lobby!", 1)],
        ),
        (
            "captured: status reminder",
            "REMINDER: Your Online Status is currently set to Busy",
            vec![unhandled(
                "REMINDER: Your Online Status is currently set to Busy",
                1,
            )],
        ),
        (
            "captured: own guild chat line",
            "Guild > [VIP+] TIDEWATERRRRRRRR [GM]: hybridge test 1795900973: guild chat at 10:30",
            vec![],
        ),
        (
            "guild chat line",
            "Guild > [MVP+] Steve [Officer]: hi",
            vec![],
        ),
        // An empty message is still a chat line, which relays nothing.
        (
            "empty guild chat message",
            "Guild > [MVP+] Steve [Officer]: ",
            vec![],
        ),
        (
            "captured: repeated message rejection",
            REPEAT,
            vec![unhandled(REPEAT, 1)],
        ),
        (
            "captured: too many commands",
            TOO_MANY,
            vec![unhandled(TOO_MANY, 1)],
        ),
        ("captured: excessive spam", SPAM, vec![unhandled(SPAM, 1)]),
        ("captured: Limbo greeting", LIMBO_GREETING[0], vec![]),
        ("captured: Limbo hint", LIMBO_GREETING[1], vec![]),
        ("blank line", "  ", vec![]),
        (
            "boundary",
            "-----------------------------------------------------",
            vec![],
        ),
        (
            "a line between boundaries in the packet",
            "-----------------------------------------------------\n[MVP+] Lanternmoth joined the lobby!\n-----------------------------------------------------",
            vec![unhandled("[MVP+] Lanternmoth joined the lobby!", 1)],
        ),
        (
            "captured: dashes glued on",
            "You can only demote up to your own rank!----------------------------------------------------",
            vec![unhandled("You can only demote up to your own rank!", 1)],
        ),
        (
            "an empty line and a closing boundary in the packet",
            "[MVP+] Lanternmoth joined the lobby!\n\n-----------------------------------------------------",
            vec![unhandled("[MVP+] Lanternmoth joined the lobby!", 1)],
        ),
    ];
    for (label, text, expected) in cases {
        let (mut core, now) = settled_core();
        assert_eq!(logged(core.handle(line(text), now)), expected, "{label}");
    }
}

#[test]
fn a_line_that_a_waiting_guild_command_takes_is_not_logged() {
    let (mut core, now) = ready_core();
    core.handle(slash("guildinfo", 7, "t1"), now);
    let actions: Vec<Action> = INFO
        .iter()
        .flat_map(|text| core.handle(line(text), now))
        .collect();
    assert_eq!(logged(actions), []);
}

fn refusals() -> impl Iterator<Item = &'static str> {
    REJECTIONS.into_iter().chain([TOO_FAST, TOO_MANY, SPAM])
}

#[test]
fn a_refusal_that_nothing_takes_is_logged() {
    for refusal in refusals() {
        let (mut core, now) = settled_core();
        core.handle(discord("Alice", "hi"), now);
        core.handle(echo("Alice: hi"), now);
        assert_eq!(
            logged(core.handle(line(refusal), now)),
            [unhandled(refusal, 1)],
            "{refusal}"
        );
    }
}

// The bridge gave up on the message after 3 seconds, so nothing takes the refusal.
#[test]
fn a_refusal_that_comes_too_late_for_its_message_is_logged() {
    let (mut core, now) = settled_core();
    core.handle(discord("Alice", "hi"), now);
    core.handle(Event::Tick, now + Duration::from_secs(3));
    let late = core.handle(line(REPEAT), now + Duration::from_secs(4));
    assert_eq!(logged(late), [unhandled(REPEAT, 1)]);
}

#[test]
fn a_refusal_of_a_message_or_a_command_is_not_logged() {
    let unmute = || officer_slash("unmute", &["Steve"], "t1");
    for refusal in refusals() {
        for (label, event) in [("message", discord("Alice", "hi")), ("unmute", unmute())] {
            let (mut core, now) = settled_core();
            assert_eq!(sends(core.handle(event, now)).len(), 1, "{label}");
            let actions = core.handle(line(refusal), now);
            assert_eq!(logged(actions), [], "{label}: {refusal}");
        }
    }
    let (mut core, now) = settled_core();
    core.handle(slash_boop("alex"), now);
    assert_eq!(logged(core.handle(line(REPEAT), now)), [], "boop");
}

#[test]
fn a_repeated_line_is_logged_once_a_day_with_its_count() {
    let lobby = "[MVP+] Lanternmoth joined the lobby!";
    let (mut core, now) = ready_core();
    assert_eq!(logged(core.handle(line(lobby), now)), [unhandled(lobby, 1)]);
    for minutes in [1, 60, 23 * 60] {
        let at = now + Duration::from_secs(minutes * 60);
        assert_eq!(logged(core.handle(line(lobby), at)), [], "{minutes}");
    }
    assert_eq!(
        logged(core.handle(Event::Tick, now + DAY - Duration::from_secs(1))),
        []
    );
    assert_eq!(
        logged(core.handle(Event::Tick, now + DAY)),
        [unhandled(lobby, 3)]
    );
    assert_eq!(
        logged(core.handle(Event::Tick, now + 2 * DAY)),
        [],
        "a day without the line logs nothing"
    );
    assert_eq!(
        logged(core.handle(line(lobby), now + 2 * DAY)),
        [unhandled(lobby, 1)],
        "the line comes again after a quiet day"
    );
}

#[test]
fn past_1000_lines_the_oldest_is_forgotten_first() {
    let (mut core, now) = ready_core();
    let text = |n: u64| format!("Unknown line number {n}");
    for n in 0..1001 {
        let at = now + Duration::from_millis(n);
        assert_eq!(
            logged(core.handle(line(&text(n)), at)),
            [unhandled(&text(n), 1)]
        );
    }
    let later = now + Duration::from_secs(2);
    assert_eq!(
        logged(core.handle(line(&text(1)), later)),
        [],
        "the second line is still kept"
    );
    assert_eq!(
        logged(core.handle(line(&text(0)), later)),
        [unhandled(&text(0), 1)],
        "the first line was forgotten"
    );
}

// Shaped like what Hypixel showed live after a login, one packet per line, with a made-up MOTD:
// a line of spaces, the framed title, the MOTD, and the closing divider.
pub(super) const LOGIN_MOTD: [&str; 5] = [
    "                                    ",
    "--------------  Guild: Message Of The Day  --------------",
    "Welcome to Made Up Guild!",
    "Be kind in guild chat.",
    "-----------------------------------------------------",
];

#[test]
fn the_guild_motd_at_login_is_a_known_block() {
    let lobby = "[MVP+] Lanternmoth joined the lobby!";
    let packets = [
        LOGIN_MOTD.map(String::from).to_vec(),
        vec![LOGIN_MOTD.join("\n")],
    ];
    for (label, packets) in ["one packet per line", "one packet"].iter().zip(packets) {
        let (mut core, now) = settled_core();
        let mut actions = Vec::new();
        for text in packets.iter().map(String::as_str).chain(LIMBO_GREETING) {
            actions.extend(core.handle(line(text), now));
        }
        actions.extend(core.handle(line(lobby), now));
        assert_eq!(logged(actions), [unhandled(lobby, 1)], "{label}");
    }
}

// Captured on 2026-12-21 with its colors: dark red, white, red, and white.
const WATCHDOG: [(&str, &[(usize, u32)]); 6] = [
    ("", &[]),
    ("[WATCHDOG ANNOUNCEMENT]", &[(0, MC_DARK_RED)]),
    (
        "Watchdog has banned 4,014 players in the last 7 days.",
        &[(0, MC_WHITE), (20, MC_RED), (25, MC_WHITE)],
    ),
    (
        "Staff have banned an additional 9,361 in the last 7 days.",
        &[(0, MC_WHITE), (32, MC_RED), (37, MC_WHITE)],
    ),
    (
        "Blacklisted modifications are a bannable offense!",
        &[(0, MC_RED)],
    ),
    ("", &[]),
];

fn colored(text: &str, colors: &[(usize, u32)]) -> Event {
    Event::ChatLine(ChatText {
        text: text.into(),
        colors: colors.to_vec(),
        sender: None,
    })
}

#[test]
fn the_watchdog_broadcast_is_known() {
    let lobby = "[MVP+] Lanternmoth joined the lobby!";
    let (mut core, now) = settled_core();
    let mut actions = Vec::new();
    for (text, colors) in WATCHDOG {
        actions.extend(core.handle(colored(text, colors), now));
    }
    actions.extend(core.handle(line(lobby), now));
    assert_eq!(logged(actions), [unhandled(lobby, 1)]);
}

#[test]
fn the_watchdog_broadcast_does_not_reach_a_waiting_command() {
    let (mut core, now) = settled_core();
    core.handle(slash("guildinfo", 7, "t1"), now);
    let mut actions = core.handle(line(INFO[0]), now);
    for (text, colors) in WATCHDOG {
        actions.extend(core.handle(colored(text, colors), now));
    }
    for text in &INFO[1..] {
        actions.extend(core.handle(line(text), now));
    }
    assert_eq!(actions, [info_shown()]);
}

// The count is red between white words, so its colors move with its length.
fn count_colors(start: usize, count: &str) -> Vec<(usize, u32)> {
    vec![
        (0, MC_WHITE),
        (start, MC_RED),
        (start + count.len(), MC_WHITE),
    ]
}

#[test]
fn the_watchdog_counts_may_be_any_number() {
    let watchdog = |count: &str| {
        let text = format!("Watchdog has banned {count} players in the last 7 days.");
        colored(&text, &count_colors(20, count))
    };
    let staff = |count: &str| {
        let text = format!("Staff have banned an additional {count} in the last 7 days.");
        colored(&text, &count_colors(32, count))
    };
    let apples = "Watchdog has banned 1 apples in the last 7 days.";
    let unlogged = |text: &str| vec![unhandled(text, 1)];
    let cases = [
        ("one ban by Watchdog", watchdog("1"), vec![]),
        (
            "millions of bans by Watchdog",
            watchdog("12,345,678"),
            vec![],
        ),
        ("no ban by staff", staff("0"), vec![]),
        ("a million bans by staff", staff("1,000,000"), vec![]),
        (
            "another word than players",
            colored(apples, &count_colors(20, "1")),
            unlogged(apples),
        ),
        (
            "the words without colors",
            line("Watchdog has banned 1 players in the last 7 days."),
            unlogged("Watchdog has banned 1 players in the last 7 days."),
        ),
        (
            "the heading in white",
            colored("[WATCHDOG ANNOUNCEMENT]", &[(0, MC_WHITE)]),
            unlogged("[WATCHDOG ANNOUNCEMENT]"),
        ),
    ];
    for (label, event, expected) in cases {
        let (mut core, now) = settled_core();
        assert_eq!(logged(core.handle(event, now)), expected, "{label}");
    }
}
