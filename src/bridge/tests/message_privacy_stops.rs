// Each thing that ends a run early. The reply says what the bridge saw and where the account is.
use super::privacy_run::{
    CONFIRM, GOES_BACK, NOTHING, Run, STARTED, done, item, other_item, social_settings,
};
use super::*;

const BY_HAND: &str =
    "The bridge account goes back to Limbo. Use /privacy in the game on that account instead.";
const RECONNECT: &str = "Try again once the bridge is connected.";

// The menu closes, the result shows, and the account goes back. No click follows.
fn stops(run: &mut Run, seen: Vec<String>, closed: Option<i32>, saw: &str) {
    stops_with(run, seen, closed, &format!("{saw} {GOES_BACK}"));
}

fn stops_with(run: &mut Run, seen: Vec<String>, closed: Option<i32>, result: &str) {
    let mut expected: Vec<String> = closed
        .map(|menu| format!("close {menu}"))
        .into_iter()
        .collect();
    expected.extend(done(result));
    expected.push("limbo".into());
    assert_eq!(seen, expected);
    run.event(Event::InLimbo(true));
    assert_eq!(run.wait(20_000), NOTHING, "{result}");
}

fn set_to(value: &str) -> String {
    format!("Private Message Privacy is now set to {value}!")
}

#[test]
fn a_menu_that_does_not_open_stops_the_run_after_5_seconds() {
    let mut run = Run::in_lobby();
    assert_eq!(run.wait(4900), NOTHING);
    let seen = run.wait(100);
    stops(
        &mut run,
        seen,
        None,
        "Hypixel didn't open the menu in 5 seconds.",
    );
}

#[test]
fn a_menu_with_another_title_counts_as_no_menu() {
    let mut run = Run::in_lobby();
    let other = GameMenu {
        title: "Game Menu".into(),
        ..social_settings(7, "High")
    };
    assert_eq!(run.event(Event::GameMenuOpened(other)), NOTHING);
    assert_eq!(run.wait(4900), NOTHING);
    let seen = run.wait(100);
    stops(
        &mut run,
        seen,
        Some(7),
        "Hypixel didn't open the menu in 5 seconds.",
    );
}

#[test]
fn a_click_without_its_line_or_its_menu_stops_the_run_after_5_seconds() {
    let no_line = "Hypixel didn't confirm the click in 5 seconds. The menu showed";
    let cases = [
        (None, None, 1, format!("{no_line} High last.")),
        (None, Some("Medium"), 2, format!("{no_line} Medium last.")),
        (
            Some("Medium"),
            None,
            1,
            "Hypixel didn't open the menu again in 5 seconds. The menu showed High last.".into(),
        ),
    ];
    for (line, menu, closed, saw) in cases {
        let mut run = Run::clicked("High");
        run.wait(1000);
        if let Some(value) = line {
            run.line(&set_to(value));
        }
        if let Some(value) = menu {
            run.menu(2, value);
        }
        assert_eq!(run.wait(3900), NOTHING, "{saw}");
        let seen = run.wait(100);
        stops(&mut run, seen, Some(closed), &saw);
    }
}

// The lines of the run go out behind a chat line that waits for its answer.
#[test]
fn the_wait_for_the_lobby_starts_when_the_line_goes_out() {
    let mut run = Run::ready();
    assert_eq!(run.event(discord("Alice", "hi")), ["gc Alice: hi"]);
    assert_eq!(run.press(CONFIRM).len(), 1);
    assert_eq!(run.wait(3900), NOTHING);
    assert_eq!(run.wait(100), ["lobby"]);
    assert_eq!(run.wait(9900), NOTHING);
    assert_eq!(run.wait(100).last().unwrap(), "limbo");
}

#[test]
fn a_menu_without_the_expected_item_stops_the_run() {
    let unmarked = GameMenuItem {
        lines: vec!["Options:".into(), "   None (Anyone)".into()],
        ..item(37, "None")
    };
    let unknown = GameMenuItem {
        lines: vec!["➠ Some*one (Friends)".into()],
        ..item(37, "None")
    };
    let cases = [
        (
            vec![other_item(37, "Friend Request Privacy")],
            "The menu has no Private Message Privacy.",
        ),
        (
            vec![unmarked],
            "The menu marks no value of Private Message Privacy.",
        ),
        (
            vec![unknown],
            "The menu shows an unknown value of Private Message Privacy, Some\\*one.",
        ),
    ];
    for (items, saw) in cases {
        let mut run = Run::in_lobby();
        run.wait(500);
        let seen = run.event(Event::GameMenuOpened(GameMenu {
            items: items.clone(),
            ..social_settings(1, "None")
        }));
        stops_with(&mut run, seen, Some(1), &format!("{saw} {BY_HAND}"));

        let mut run = Run::clicked("High");
        run.wait(500);
        run.line(&set_to("Medium"));
        let seen = run.event(Event::GameMenuOpened(GameMenu {
            items,
            ..social_settings(2, "None")
        }));
        stops_with(
            &mut run,
            seen,
            Some(2),
            &format!("{saw} The menu showed High last. {BY_HAND}"),
        );
    }
}

#[test]
fn a_line_with_another_value_than_the_next_one_stops_the_run() {
    for (value, shown) in [
        ("Low", "Low"),
        ("None", "None"),
        ("High", "High"),
        ("A*b", "A\\*b"),
    ] {
        let mut run = Run::clicked("High");
        run.wait(500);
        let seen = run.line(&set_to(value));
        let saw = format!(
            "Hypixel set Private Message Privacy to {shown}, not to Medium. The menu showed High last."
        );
        stops(&mut run, seen, Some(1), &saw);
    }
}

#[test]
fn a_line_without_a_click_stops_the_run() {
    let mut run = Run::in_menu("High");
    let seen = run.line(&set_to("Medium"));
    let saw =
        "Hypixel set Private Message Privacy to Medium without a click. The menu showed High last.";
    stops(&mut run, seen, Some(1), saw);
}

#[test]
fn a_new_menu_that_does_not_fit_the_line_stops_the_run() {
    let saw = "Hypixel set Private Message Privacy to Medium, but the menu shows Low.";
    let mut run = Run::clicked("High");
    run.line(&set_to("Medium"));
    let seen = run.menu(2, "Low");
    stops(&mut run, seen, Some(2), saw);

    let mut run = Run::clicked("High");
    assert_eq!(run.menu(2, "Low"), NOTHING);
    let seen = run.line(&set_to("Medium"));
    stops(&mut run, seen, Some(2), saw);
}

#[test]
fn a_menu_that_closed_before_the_click_stops_the_run() {
    let saw = "The menu closed or changed before the click. The menu showed High last.";
    // The adapter found it closed.
    let mut run = Run::clicked("High");
    let seen = run.event(Event::GameMenuNotOpen);
    stops(&mut run, seen, Some(1), saw);

    let mut run = Run::in_menu("High");
    assert_eq!(run.event(Event::GameMenuClosed), NOTHING);
    let seen = run.wait(2000);
    stops(&mut run, seen, None, saw);

    let mut run = Run::in_menu("High");
    let other = GameMenu {
        title: "Game Menu".into(),
        ..social_settings(2, "High")
    };
    run.event(Event::GameMenuOpened(other));
    let seen = run.wait(2000);
    stops(&mut run, seen, Some(2), saw);
}

// Hypixel can close the old menu before it opens the new one.
#[test]
fn a_menu_that_closes_after_the_click_does_not_stop_the_run() {
    let mut run = Run::clicked("Medium");
    assert_eq!(run.event(Event::GameMenuClosed), NOTHING);
    run.line(&set_to("Low"));
    assert_eq!(run.menu(2, "Low"), NOTHING);
    assert_eq!(run.wait(2000), ["click 37 in 2"]);
}

// Right after a login, the answer of the registration can still name Limbo.
#[test]
fn limbo_before_the_arrival_in_the_lobby_does_not_stop_the_run() {
    let mut run = Run::ready();
    run.press(CONFIRM);
    run.wait(1000);
    assert_eq!(run.event(Event::InLimbo(true)), NOTHING);
    run.wait(1000);
    assert_eq!(run.event(Event::InLimbo(false)), ["privacy"]);
}

#[test]
fn limbo_after_the_arrival_in_the_lobby_stops_the_run_without_another_limbo() {
    let saw = "Hypixel moved the bridge account back to Limbo.";
    let shown = format!("{saw} The menu showed High last. Try again.");
    let cases = [
        (Run::in_lobby(), None, format!("{saw} Try again.")),
        (Run::in_menu("High"), Some("close 1"), shown.clone()),
        (Run::clicked("High"), Some("close 1"), shown),
    ];
    for (mut run, close, result) in cases {
        let mut expected: Vec<String> = close.map(String::from).into_iter().collect();
        expected.extend(done(&result));
        assert_eq!(run.event(Event::InLimbo(true)), expected);
        assert_eq!(run.wait(20_000), NOTHING);
    }
}

fn runs_at_each_step() -> [Run; 5] {
    let mut waiting = Run::of(settled_core_with(knows_steve()));
    let asked = waiting.line("Guild > [VIP] Steve [Member]: !online");
    assert_eq!(asked, ["g online"]);
    assert_eq!(waiting.press(CONFIRM), [format!("reply: {STARTED}")]);
    let mut leaving = Run::ready();
    leaving.press(CONFIRM);
    [
        waiting,
        leaving,
        Run::in_lobby(),
        Run::in_menu("High"),
        Run::clicked("High"),
    ]
}

#[test]
fn a_lost_connection_ends_the_run_and_the_next_login_sends_limbo() {
    for (step, mut run) in runs_at_each_step().into_iter().enumerate() {
        let saw = "The bridge lost the connection to Hypixel.";
        let result = match step {
            3 | 4 => format!("{saw} The menu showed High last. {RECONNECT}"),
            _ => format!("{saw} {RECONNECT}"),
        };
        assert_eq!(
            run.event(Event::Disconnected(Side::Minecraft)),
            done(&result),
            "{step}"
        );
        assert_eq!(run.wait(5000), NOTHING, "{step}");
        assert_eq!(
            run.event(Event::Connected(Side::Minecraft)),
            ["limbo"],
            "{step}"
        );
        run.wait(1000);
        // A menu or a line that comes now belongs to no run.
        assert_eq!(run.menu(9, "High"), NOTHING, "{step}");
    }
}

#[test]
fn a_stop_of_the_bridge_ends_the_run_and_sends_nothing() {
    for (step, mut run) in runs_at_each_step().into_iter().enumerate() {
        let saw = "The bridge stopped.";
        let result = match step {
            3 | 4 => format!("{saw} The menu showed High last. {RECONNECT}"),
            _ => format!("{saw} {RECONNECT}"),
        };
        assert_eq!(
            run.event(Event::ShuttingDown(StopReason::Sigterm)),
            done(&result),
            "{step}"
        );
    }
}

// Each step takes as long as it may, and the lines of the run wait behind an answer that never
// comes.
#[test]
fn a_run_ends_after_60_seconds() {
    let mut run = Run::ready();
    let start = run.now;
    assert_eq!(
        run.event(slash_in(OTHER_CHANNEL, "online", None)),
        ["g online"]
    );
    run.press(CONFIRM);
    run.wait(9900);
    assert_eq!(run.event(discord("Alice", "hi")), ["gc Alice: hi"]);
    let left = run.wait(4000);
    assert!(left.contains(&"lobby".into()), "{left:?}");
    run.wait(9800);
    run.event(discord("Alice", "hello"));
    assert_eq!(run.event(Event::InLimbo(false)), NOTHING);
    let opened = run.wait(4000);
    assert!(opened.contains(&"privacy".into()), "{opened:?}");
    run.wait(4900);
    run.menu(1, "Max");
    for (container, value) in [(2, "High"), (3, "Medium"), (4, "Low")] {
        assert_eq!(run.wait(2000).len(), 1, "{value}");
        run.wait(4900);
        run.line(&set_to(value));
        assert_eq!(run.menu(container, value), NOTHING, "{value}");
    }
    assert_eq!(run.wait(2000), ["click 37 in 4"]);
    let left = Duration::from_secs(60) - (run.now - start);
    assert_eq!(run.wait(left.as_millis() as u64 - 100), NOTHING);
    let seen = run.wait(100);
    let saw = "The run took longer than 60 seconds. The menu showed Low last.";
    stops(&mut run, seen, Some(4), saw);
}
