use super::auto_ranks::{
    MOJANG_DAVE, list_with_dave, members, opened, opened_with, preview, profile, rule,
};
use super::joining_page::private_text;
use super::members_page::{edited, fetches};
use super::panel::{panel_of, panel_press, text};
use super::purge::buttons;
use super::setting_entries::audits;
use super::*;

#[test]
fn only_members_of_chosen_ranks_move_and_only_up() {
    // Elite alone is the start, and Steve is an Officer, a rank off the ladder.
    let rules = vec![rule("Elite", None, None, None)];
    let (mut core, now, _) = opened((settings(), members(rules)));
    assert!(preview(&mut core, now).ends_with("**Nobody would move up now.**"));
    core.handle(panel_press("auto_ranks:cancel", &[], "b1"), now);
    core.handle(panel_press("auto_ranks:choose:Member", &[], "b2"), now);
    core.handle(
        panel_press("auto_ranks:conditions:Elite", &["5000", "200", "off"], "b3"),
        now,
    );
    assert!(preview(&mut core, now).ends_with(
        "**2 members would move up now.** Check the list, then confirm.\n\
         Alex · Member → Elite\n\
         Bob · Member → Elite"
    ));
    core.handle(panel_press("auto_ranks:cancel", &[], "b4"), now);
    core.handle(
        panel_press("auto_ranks:conditions:Elite", &["5000", "232", "off"], "b5"),
        now,
    );
    assert!(preview(&mut core, now).ends_with("**Nobody would move up now.**"));
}

#[test]
fn the_preview_fills_in_as_levels_arrive_and_confirm_waits_for_every_level() {
    let rules = vec![
        rule("Member", None, None, None),
        rule("Elite", None, None, Some(200)),
    ];
    let (mut core, now, listed) = opened((settings(), members(rules)));
    let mut asked = fetches(&listed);
    asked.sort_by_key(|fetch| format!("{fetch:?}"));
    assert_eq!(asked, [&Fetch::Profiles(ALEX), &Fetch::Profiles(BOB)]);
    // Confirm records only a change.
    core.handle(
        panel_press("auto_ranks:conditions:Elite", &["off", "off", "150"], "b0"),
        now,
    );
    let shown = preview(&mut core, now);
    assert!(
        shown.ends_with(
            "**Nobody would move up now.**\n\
             -# SkyBlock levels known for 0 of 2. The list fills in as they come."
        ),
        "{shown}"
    );
    let refused = core.handle(panel_press("auto_ranks:confirm", &[], "b1"), now);
    assert_eq!(
        private_text(&refused),
        "The preview isn't done yet. Confirm once it shows every member."
    );
    // The guild data edited the page, and each level comes after the 2 seconds between edits.
    let alex = core.handle(
        fetched(Fetch::Profiles(ALEX), &profile(ALEX, 23_456)),
        now + Duration::from_secs(2),
    );
    assert!(edited(&alex).ends_with(
        "Alex · Member → Elite\n\
         -# SkyBlock levels known for 1 of 2. The list fills in as they come."
    ));
    // Bob has no SkyBlock profile, so his level is 0.
    let bob = core.handle(
        fetched(Fetch::Profiles(BOB), r#"{"success":true,"profiles":null}"#),
        now + Duration::from_secs(4),
    );
    assert!(edited(&bob).ends_with("Alex · Member → Elite"));
    let confirmed = core.handle(
        panel_press("auto_ranks:confirm", &[], "b2"),
        now + Duration::from_secs(4),
    );
    assert_eq!(audits(&confirmed).len(), 1);
}

#[test]
fn a_member_whom_the_directory_does_not_know_keeps_the_preview_from_complete() {
    let rules = vec![
        rule("Member", None, None, None),
        rule("Elite", None, Some(200), None),
    ];
    let (mut core, now, _) = opened_with((settings(), members(rules)), list_with_dave());
    // Confirm records only a change.
    core.handle(
        panel_press("auto_ranks:conditions:Elite", &["off", "100", "off"], "b0"),
        now,
    );
    let saved = core.handle(panel_press("auto_ranks:save", &[], "b1"), now);
    let panel = panel_of(&saved);
    assert!(
        text(panel).ends_with(
            "Alex · Member → Elite\n\
             Bob · Member → Elite\n\
             -# Still looking up 1 member, so they're not on the list yet."
        ),
        "{}",
        text(panel)
    );
    assert!(
        !buttons(panel)
            .iter()
            .any(|(label, _, _)| *label == "Confirm")
    );
    // The guild data edited the page, and the next edit can come 2 seconds later.
    let found = core.handle(
        fetched(Fetch::UuidOfName("dave".into()), MOJANG_DAVE),
        now + Duration::from_secs(2),
    );
    let shown = edited(&found);
    assert!(
        shown.ends_with(
            "Bob · Member → Elite\n\
             -# 1 member has no join date yet, so days in the guild can't count for them."
        ),
        "{shown}"
    );
    let confirmed = core.handle(
        panel_press("auto_ranks:confirm", &[], "b2"),
        now + Duration::from_secs(2),
    );
    assert_eq!(audits(&confirmed).len(), 1);
}
