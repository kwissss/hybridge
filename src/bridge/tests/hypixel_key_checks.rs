use super::panel::{member_press, open, text};
use super::*;

#[test]
fn a_rejected_hypixel_key_alerts_once_and_shows_in_the_panel() {
    let (mut core, now) = ready_core();
    let response = |status: u16| {
        Event::Fetched(Fetched {
            fetch: Fetch::Profiles(player_uuid("abcabcabcabcabcabcabcabcabcabcab")),
            result: Ok(ApiResponse {
                status,
                body: r#"{"success":false,"cause":"Invalid API key"}"#.into(),
                rate_limit: None,
                retry_after: None,
            }),
        })
    };
    let alerts = |actions: Vec<Action>| {
        actions
            .into_iter()
            .filter(|action| matches!(action, Action::Alert { .. }))
            .count()
    };
    assert_eq!(alerts(core.handle(response(403), now)), 1);
    assert_eq!(alerts(core.handle(response(403), now)), 0);
    let shown = text(&open(&mut core, now));
    assert!(shown.contains("API key: rejected by Hypixel"), "{shown}");
    core.handle(response(200), now);
    assert_eq!(alerts(core.handle(response(403), now)), 1);
}

#[test]
fn the_api_key_is_checked_at_start_and_open_panels_show_the_result() {
    let (mut core, now) = ready_core();
    assert!(text(&open(&mut core, now)).contains("API key: set, checking it with Hypixel"));
    let checks: Vec<Action> = core
        .handle(Event::CheckKey, now)
        .into_iter()
        .filter(|action| matches!(action, Action::Fetch(_)))
        .collect();
    // The panel's own check is still waiting, so the start check adds nothing.
    assert_eq!(checks, []);
    let edits = core.handle(
        Event::Fetched(Fetched {
            fetch: Fetch::KeyCheck,
            result: Ok(ApiResponse {
                status: 200,
                body: r#"{"success":true}"#.into(),
                rate_limit: None,
                retry_after: None,
            }),
        }),
        now,
    );
    let [Action::EditPanel { panel, .. }] = edits.as_slice() else {
        panic!("{edits:?}");
    };
    assert!(text(panel).contains("API key: working"), "{}", text(panel));
}

#[test]
fn opening_the_panel_checks_an_unchecked_key_once() {
    let (mut core, now) = ready_core();
    let opened = core.handle(
        member_press("open:overview", &[], &[ADMIN_ROLE], false, "t1"),
        now,
    );
    assert!(
        opened.contains(&Action::Fetch(Fetch::KeyCheck)),
        "{opened:?}"
    );
    let again = core.handle(
        member_press("open:overview", &[], &[ADMIN_ROLE], false, "t2"),
        now,
    );
    assert!(
        !again.contains(&Action::Fetch(Fetch::KeyCheck)),
        "{again:?}"
    );
}
