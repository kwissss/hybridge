use super::guild_key_refusals::bridge_page;
use super::guild_keys::{keys, sent, steve_in_the_guild};
use super::lookups::{prefix_from, profiles};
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

#[test]
fn a_key_check_without_an_answer_shows_until_a_later_answer() {
    const CHECKING: &str = "set, checking it with Hypixel";
    const NO_ANSWER: &str = "set, but Hypixel didn't answer the check";
    let timeout = |fetch| {
        Event::Fetched(Fetched {
            fetch,
            result: Err("timed out".into()),
        })
    };
    let status = |fetch, status| fetched_with_limit(fetch, status, "", None);
    let edited = |actions: Vec<Action>| {
        let edit = actions.iter().find_map(|action| match action {
            Action::EditPanel { panel, .. } => Some(text(panel)),
            _ => None,
        });
        edit.unwrap_or_else(|| panic!("no edit: {actions:?}"))
    };
    for (settings, label, check) in [
        (keys(true, false), "API key", Fetch::KeyCheck),
        (keys(false, true), "Guild key", Fetch::GuildKeyCheck),
    ] {
        for failure in [timeout(check.clone()), status(check.clone(), 500)] {
            let (mut core, now) = steve_in_the_guild(settings.clone());
            let at = |seconds| now + Duration::from_secs(seconds);
            core.handle(Event::CheckKey, now);
            let page = bridge_page(&mut core, now);
            assert!(page.contains(&format!("{label}: **{CHECKING}**")), "{page}");

            // A throttled check goes again after the pause, so it is still on its way.
            core.handle(status(check.clone(), 429), at(1));
            assert_eq!(sent(&core.handle(Event::Tick, at(61))).len(), 1);
            let page = bridge_page(&mut core, at(61));
            assert!(page.contains(&format!("{label}: **{CHECKING}**")), "{page}");

            let page = edited(core.handle(failure, at(65)));
            assert!(
                page.contains(&format!("{label}: **{NO_ANSWER}**")),
                "{page}"
            );

            // Staff who open the panel start another check. A lookup can answer for it.
            let overview = text(&open(&mut core, at(70)));
            assert!(
                overview.contains(&format!("{label}: {CHECKING}")),
                "{overview}"
            );
            let overview = edited(core.handle(status(check.clone(), 500), at(75)));
            assert!(
                overview.contains(&format!("{label}: {NO_ANSWER}")),
                "{overview}"
            );
            core.handle(prefix_from(1, "!level Steve"), at(80));
            let overview =
                edited(core.handle(fetched(profiles(STEVE), r#"{"success":true}"#), at(80)));
            assert!(
                overview.contains(&format!("{label}: working")),
                "{overview}"
            );
        }
    }
}
