use super::auto_ranks::{MOJANG_DAVE, list_with_dave, members, opened, opened_with, preview, rule};
use super::members_page::edited;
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
        panel_press("auto_ranks:conditions:Elite", &["off", "200", "off"], "b3"),
        now,
    );
    assert!(preview(&mut core, now).ends_with(
        "**2 members would move up now.** Check the list, then confirm.\n\
         Alex · Member → Elite\n\
         Bob · Member → Elite"
    ));
    core.handle(panel_press("auto_ranks:cancel", &[], "b4"), now);
    core.handle(
        panel_press("auto_ranks:conditions:Elite", &["off", "232", "off"], "b5"),
        now,
    );
    assert!(preview(&mut core, now).ends_with("**Nobody would move up now.**"));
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

#[test]
fn the_preview_leaves_out_an_old_name_and_waits_for_a_failed_lookup() {
    let rules = vec![
        rule("Member", None, None, None),
        rule("Elite", None, Some(200), None),
    ];
    let left_out = "-# The run leaves out Dave, because no player has that name.";
    let waits = "-# Still looking up 1 member, so they're not on the list yet.";
    for (status, line, confirms) in [(404, left_out, true), (500, waits, false)] {
        let (mut core, now, _) =
            opened_with((settings(), members(rules.clone())), list_with_dave());
        // Confirm records only a change.
        let days = ["off", "100", "off"];
        core.handle(panel_press("auto_ranks:conditions:Elite", &days, "b0"), now);
        let answer = fetched_with_limit(Fetch::UuidOfName("dave".into()), status, "", None);
        core.handle(answer, now);
        let saved = core.handle(panel_press("auto_ranks:save", &[], "b1"), now);
        let panel = panel_of(&saved);
        let shown = text(panel);
        let rows = "Alex · Member → Elite\nBob · Member → Elite\n";
        assert!(shown.ends_with(&format!("{rows}{line}")), "{shown}");
        let shows = (buttons(panel).iter()).any(|(label, _, _)| *label == "Confirm");
        assert_eq!(shows, confirms);
        let confirmed = core.handle(panel_press("auto_ranks:confirm", &[], "b2"), now);
        assert_eq!(audits(&confirmed).len(), usize::from(confirms));
    }
}
