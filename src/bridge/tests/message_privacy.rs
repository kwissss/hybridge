use super::panel::{AVATAR, labels, panel_of, panel_press, text, values};
use super::privacy_run::{CONFIRM, GOES_BACK, NOTHING, Run, STARTED, done, item, other_item};
use super::*;

const SECTION: &str = "Let anyone message the bridge account";
const WARNING: &str = "The bridge account leaves Limbo, opens a menu in a lobby, and clicks in it. \
    Hypixel has published no permission for this. It can lead to a ban of the account.";

#[test]
fn the_bridge_page_asks_with_a_warning_before_it_starts_a_run() {
    let mut run = Run::ready();
    let page = run
        .core
        .handle(panel_press("area:bridge_topic", &[], "b1"), run.now);
    assert!(
        values(panel_of(&page)).contains(&(SECTION, "Allow")),
        "{page:?}"
    );
    let asked = run
        .core
        .handle(panel_press("message_privacy:account", &[], "b2"), run.now);
    assert!(text(panel_of(&asked)).contains(WARNING), "{asked:?}");
    assert!(
        labels(panel_of(&asked)).contains(&"Allow"),
        "{:?}",
        labels(panel_of(&asked))
    );
    assert_eq!(sends(asked), []);
    let cancelled = run.core.handle(
        panel_press("cancel_message_privacy:account", &[], "b3"),
        run.now,
    );
    assert!(!text(panel_of(&cancelled)).contains(WARNING));
    assert!(values(panel_of(&cancelled)).contains(&(SECTION, "Allow")));
    assert_eq!(sends(cancelled), []);
}

#[test]
fn a_run_takes_the_question_off_the_page() {
    let mut run = Run::ready();
    run.press("message_privacy:account");
    let confirmed = run.core.handle(panel_press(CONFIRM, &[], "b2"), run.now);
    let shown = confirmed.iter().find_map(|action| match action {
        Action::EditPanel { panel, .. } => Some(text(panel)),
        _ => None,
    });
    let shown = shown.expect("a redrawn page");
    assert!(
        shown.contains(SECTION) && !shown.contains(WARNING),
        "{shown}"
    );
}

// The clicks go from the value in the menu over the next ones to None, and each one names the menu
// that Hypixel opened last.
#[test]
fn a_run_from_each_value_clicks_until_the_menu_shows_none() {
    let cases: [(&str, &[&str], &str); 5] = [
        ("None", &[], "It was None already. Nothing was clicked."),
        (
            "Max",
            &["High", "Medium", "Low", "None"],
            "Private Message Privacy was Max and is now None.",
        ),
        (
            "High",
            &["Medium", "Low", "None"],
            "Private Message Privacy was High and is now None.",
        ),
        (
            "Medium",
            &["Low", "None"],
            "Private Message Privacy was Medium and is now None.",
        ),
        (
            "Low",
            &["None"],
            "Private Message Privacy was Low and is now None.",
        ),
    ];
    for (first, next, result) in cases {
        let mut run = Run::in_lobby();
        run.wait(500);
        let mut seen = run.menu(1, first);
        for (container, value) in (2..).zip(next) {
            assert_eq!(seen, NOTHING, "{first}");
            let click = format!("click 37 in {}", container - 1);
            assert_eq!(run.wait(2000), [click], "{first}");
            run.wait(300);
            let confirmation = format!("Private Message Privacy is now set to {value}!");
            assert_eq!(run.line(&confirmation), NOTHING, "{first}");
            seen = run.menu(container, value);
        }
        let last = format!("close {}", next.len() + 1);
        let [reply, audit] = done(result);
        assert_eq!(seen, [last, reply, audit, "limbo".into()], "{first}");
        run.wait(300);
        assert_eq!(run.event(Event::InLimbo(true)), NOTHING, "{first}");
        assert_eq!(run.wait(20_000), NOTHING, "{first}");
    }
}

#[test]
fn the_audit_card_names_the_admin_who_started_the_run() {
    let mut run = Run::in_menu("Low");
    run.wait(2000);
    run.line("Private Message Privacy is now set to None!");
    let at = 1_700_000_000 + 3 + 3;
    run.menu(2, "None");
    let card = Card {
        footnote: None,
        spaced: false,
        undivided_buttons: false,
        color: Some(GREEN),
        head: Some(CardHead::Picture(AVATAR.into())),
        waits: None,
        sections: vec![format!(
            "**Private Message Privacy**\n\
            Private Message Privacy was Low and is now None.\n\
            -# By <@7> · <t:{at}:f>"
        )],
        buttons: Vec::new(),
    };
    assert!(run.actions.contains(&audited(card)), "{:?}", run.actions);
}

#[test]
fn a_click_waits_2_seconds_after_its_menu_came() {
    let mut run = Run::in_menu("Medium");
    assert_eq!(run.wait(1900), NOTHING);
    assert_eq!(run.wait(100), ["click 37 in 1"]);
    run.wait(200);
    // The menu can come before the line.
    assert_eq!(run.menu(2, "Low"), NOTHING);
    run.wait(1000);
    assert_eq!(
        run.line("Private Message Privacy is now set to Low!"),
        NOTHING
    );
    assert_eq!(run.wait(900), NOTHING);
    assert_eq!(run.wait(100), ["click 37 in 2"]);
}

#[test]
fn a_run_clicks_the_first_item_of_that_name() {
    let mut run = Run::in_lobby();
    run.event(Event::GameMenuOpened(GameMenu {
        container: 5,
        title: "Social Settings".into(),
        items: vec![
            other_item(10, "Private Message Sounds"),
            item(12, "Low"),
            item(37, "Low"),
        ],
    }));
    assert_eq!(run.wait(2000), ["click 12 in 5"]);
}

#[test]
fn a_run_saves_nothing_and_adds_no_row_to_the_change_history() {
    let mut run = Run::ready();
    let page = |run: &mut Run| {
        let page = run
            .core
            .handle(panel_press("area:bridge_topic", &[], "b9"), run.now);
        text(panel_of(&page))
    };
    let before = page(&mut run);
    run.press(CONFIRM);
    run.wait(1000);
    run.event(Event::InLimbo(false));
    run.wait(500);
    run.menu(1, "Low");
    assert_eq!(run.wait(2000), ["click 37 in 1"]);
    run.line("Private Message Privacy is now set to None!");
    run.menu(2, "None");
    run.wait(500);
    run.event(Event::InLimbo(true));
    assert_eq!(page(&mut run), before);
    let saved: Vec<&Action> = (run.actions.iter())
        .filter(|action| {
            matches!(
                action,
                Action::Save(_) | Action::SaveSetting(_) | Action::RecordChange(_)
            )
        })
        .collect();
    assert_eq!(saved, Vec::<&Action>::new());
}

#[test]
fn a_member_below_admin_can_neither_ask_nor_confirm() {
    for control in ["message_privacy:account", CONFIRM] {
        let mut run = Run::ready();
        let by_officer = panel::member_press(
            &format!("cfg:900:{control}"),
            &[],
            &[OFFICER_ROLE],
            false,
            "b1",
        );
        assert_eq!(
            run.event(by_officer),
            ["reply: Only admins can change settings."],
            "{control}"
        );
        assert_eq!(run.wait(3000), NOTHING, "{control}");
    }
}

#[test]
fn a_second_press_during_a_run_changes_nothing_and_says_so() {
    let busy = "reply: The bridge is already on it. Try again in a minute.";
    for control in ["message_privacy:account", CONFIRM] {
        let mut run = Run::in_menu("Low");
        run.wait(1000);
        assert_eq!(run.press(control), [busy], "{control}");
        assert_eq!(run.wait(1000), ["click 37 in 1"], "{control}");
        run.line("Private Message Privacy is now set to None!");
        run.menu(2, "None");
        // The account is on its way back to Limbo.
        assert_eq!(run.press(control), [busy], "{control}");
        run.wait(500);
        run.event(Event::InLimbo(true));
        assert_eq!(run.press(CONFIRM), [&format!("reply: {STARTED}"), "lobby"]);
    }
}

#[test]
fn no_run_starts_while_the_bridge_is_not_logged_in() {
    for control in ["message_privacy:account", CONFIRM] {
        let mut run = Run::ready();
        run.event(Event::Disconnected(Side::Minecraft));
        assert_eq!(
            run.press(control),
            ["reply: The bridge is not connected to Hypixel."],
            "{control}"
        );
        assert_eq!(run.wait(1000), NOTHING, "{control}");
    }
}

// The pauses of the return start over at 10 seconds.
#[test]
fn a_lost_limbo_after_a_run_goes_again_after_a_growing_pause() {
    let mut run = Run::in_lobby();
    run.wait(500);
    assert!(run.menu(1, "None").contains(&"limbo".into()));
    assert_eq!(run.wait(9900), NOTHING);
    assert_eq!(run.wait(100), ["limbo"]);
    assert_eq!(run.wait(19_900), NOTHING);
    assert_eq!(run.wait(100), ["limbo"]);
}

#[test]
fn a_lobby_that_no_location_event_shows_stops_the_run_after_10_seconds() {
    let mut run = Run::ready();
    run.press(CONFIRM);
    assert_eq!(run.wait(9900), NOTHING);
    let [reply, audit] = done(&format!(
        "The bridge account didn't reach a lobby in 10 seconds. {GOES_BACK} If it happens again, use /privacy in the game on that account."
    ));
    assert_eq!(run.wait(100), [reply, audit, "limbo".into()]);
}

// Without a location event, the bridge cannot see whether a `limbo` worked.
#[test]
fn a_run_that_never_saw_the_lobby_sends_one_limbo() {
    let mut run = Run::ready();
    run.press(CONFIRM);
    let sent = run.wait(1_300_000);
    assert_eq!(sent.iter().filter(|sent| *sent == "limbo").count(), 1);
}
