use super::panel::{input, labels, panel_of};
use super::*;

const OTHER_PANEL: u64 = 910;

// An admin's input on a second panel, which another admin opened.
fn other(control: &str, token: &str) -> Event {
    let Event::PanelInput(mut input) = input(control, &[], &[ADMIN_ROLE], false, token) else {
        unreachable!();
    };
    input.interaction.id = NonZeroU64::new(OTHER_PANEL).unwrap();
    if !control.starts_with("open:") {
        input.control = format!("cfg:{OTHER_PANEL}:{control}");
    }
    Event::PanelInput(input)
}

fn edits(actions: &[Action]) -> Vec<(&str, &Panel)> {
    actions
        .iter()
        .filter_map(|action| match action {
            Action::EditPanel { token, panel } => Some((token.as_str(), panel)),
            _ => None,
        })
        .collect()
}

// Two admins look at the Nicknames page, each on a panel of their own.
fn two_panels_on_nicknames() -> (Core, Instant) {
    let (mut core, now) = ready_core();
    core.handle(
        input("open:nicknames", &[], &[ADMIN_ROLE], false, "a1"),
        now,
    );
    core.handle(other("open:nicknames", "b1"), now);
    (core, now)
}

#[test]
fn a_change_on_one_panel_shows_on_the_other_open_panel_as_one_edit() {
    let (mut core, now) = two_panels_on_nicknames();
    let actions = core.handle(other("toggle:discord.sync_nicknames", "b2"), now);
    assert!(
        labels(panel_of(&actions)).contains(&"Nickname sync: on"),
        "{actions:?}"
    );
    let edits = edits(&actions);
    let [("a1", panel)] = edits.as_slice() else {
        panic!("{edits:?}");
    };
    assert!(
        labels(panel).contains(&"Nickname sync: on"),
        "{:?}",
        labels(panel)
    );
}

#[test]
fn news_that_a_page_does_not_show_leaves_it_unedited() {
    let (mut core, now) = ready_core();
    // Opening the panel checks the API key, which the Nicknames page does not show.
    core.handle(
        input("open:nicknames", &[], &[ADMIN_ROLE], false, "a1"),
        now,
    );
    let checked = core.handle(
        Event::Fetched(Fetched {
            fetch: Fetch::KeyCheck,
            result: Ok(ApiResponse {
                status: 200,
                body: r#"{"success":true}"#.into(),
                rate_limit: None,
            }),
        }),
        now,
    );
    assert_eq!(edits(&checked), []);
    assert_eq!(
        edits(&core.handle(Event::Tick, now + Duration::from_secs(5))),
        []
    );
}

#[test]
fn an_open_panel_gets_at_most_one_edit_in_2_seconds() {
    let (mut core, now) = two_panels_on_nicknames();
    let first = core.handle(other("toggle:discord.sync_nicknames", "b2"), now);
    assert_eq!(edits(&first).len(), 1, "{first:?}");
    let soon = now + Duration::from_secs(1);
    let second = core.handle(other("toggle:discord.sync_nicknames", "b3"), soon);
    assert!(labels(panel_of(&second)).contains(&"Nickname sync: off"));
    assert_eq!(edits(&second), []);
    assert_eq!(
        edits(&core.handle(Event::Tick, now + Duration::from_millis(1900))),
        []
    );
    let due = core.handle(Event::Tick, now + Duration::from_secs(2));
    let edits = edits(&due);
    let [("a1", panel)] = edits.as_slice() else {
        panic!("{edits:?}");
    };
    assert!(
        labels(panel).contains(&"Nickname sync: off"),
        "{:?}",
        labels(panel)
    );
}
