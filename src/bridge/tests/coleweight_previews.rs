use super::auto_rank_runs::{logged_in, on, read};
use super::auto_ranks::{members, opened, rule};
use super::coleweight::{asked, at_place, coleweight, has_none, throttled};
use super::coleweight_ranks::{answer_reads, member_elite_officer, placed, with_coleweight};
use super::joining_page::private_text;
use super::lookups::answered;
use super::members_page::edited;
use super::panel::{member_press, panel_of, panel_press, text};
use super::purge::buttons;
use super::setting_entries::audits;
use super::*;

// The page is open, and Elite has only the start's conditions in the kept rules.
fn page(rules: Vec<RankRule>) -> (Core, Instant) {
    let (core, now, listed) = opened(with_coleweight((settings(), members(rules))));
    assert_eq!(asked(&listed), []);
    (core, now)
}

fn start_and_elite() -> Vec<RankRule> {
    vec![
        rule("Member", None, None, None),
        rule("Elite", None, Some(300), None),
    ]
}

fn elite_asks_for(place: &str) -> Event {
    panel_press(
        "auto_ranks:conditions:Elite",
        &["off", "off", "off", place],
        "b1",
    )
}

#[test]
fn an_admin_sets_a_place_from_1_to_5000() {
    let (mut core, now) = page(start_and_elite());
    let form = core.handle(panel_press("auto_ranks:edit", &["Elite"], "b0"), now);
    let [
        Action::PanelRespond {
            response: PanelResponse::Form { fields, .. },
            ..
        },
    ] = form.as_slice()
    else {
        panic!("{form:?}");
    };
    assert_eq!(fields.len(), 4);
    assert_eq!(
        (fields[3].label.as_str(), fields[3].value.as_str()),
        ("Coleweight top (100 = top 100), or off", "off")
    );
    for wrong in ["0", "5001", "top 10"] {
        let refused = core.handle(elite_asks_for(wrong), now);
        assert_eq!(
            private_text(&refused),
            "Write a Coleweight place from 1 to 5,000, such as 1000, or off.",
            "{wrong}"
        );
    }
    for (place, line) in [
        ("5000", "**Elite** · Coleweight place in the top 5,000\n"),
        ("1", "**Elite** · Coleweight place in the top 1\n"),
        ("OFF", "**Elite** · needs a condition\n"),
    ] {
        let set = core.handle(elite_asks_for(place), now);
        let shown = text(panel_of(&set));
        assert!(shown.contains(line), "{shown}");
        // Only the preview reads places.
        assert_eq!(asked(&set), []);
    }
}

#[test]
fn the_preview_fills_in_as_places_arrive_and_a_failed_read_does_not_block_confirm() {
    let (mut core, now) = page(start_and_elite());
    core.handle(elite_asks_for("5000"), now);
    let saved = core.handle(panel_press("auto_ranks:save", &[], "b2"), now);
    let shown = text(panel_of(&saved));
    assert!(
        shown.ends_with(
            "**Nobody would move up now.**\n\
             -# Coleweight places read for 0 of 3. The list fills in as they come."
        ),
        "{shown}"
    );
    let refused = core.handle(panel_press("auto_ranks:confirm", &[], "b3"), now);
    assert_eq!(
        private_text(&refused),
        "The preview isn't done yet. Confirm once it shows every member."
    );
    let mut at = now;
    let mut reads = asked(&saved);
    let mut pages = Vec::new();
    for _ in 0..3 {
        let [Fetch::Coleweight(uuid)] = reads[..] else {
            panic!("{reads:?}");
        };
        at += Duration::from_secs(2);
        let answer = match uuid {
            BOB => answered(coleweight(BOB), 502, ""),
            uuid => fetched(coleweight(uuid), &at_place(5_000)),
        };
        pages.push(edited(&core.handle(answer, at)));
        at += Duration::from_secs(2);
        reads = asked(&core.handle(Event::Tick, at));
    }
    assert!(pages[0].contains("-# Coleweight places read for 1 of 3."));
    assert!(pages[1].contains("-# Coleweight places read for 2 of 3."));
    assert!(
        pages[2].ends_with(
            "**1 member would move up now.** Check the list, then confirm.\n\
             Alex · Member → Elite\n\
             -# Couldn't check the Coleweight of 1 member, so they stay at their rank."
        ),
        "{}",
        pages[2]
    );
    let page = core.handle(panel_press("auto_ranks:next", &[], "b4"), at);
    assert_eq!(buttons(panel_of(&page))[1].0, "Confirm");
    let confirmed = core.handle(panel_press("auto_ranks:confirm", &[], "b5"), at);
    assert_eq!(
        audits(&confirmed),
        [
            "Rank rules · Members › Automatic ranks\n**Before** · Member; Elite with 300 days in the guild\n**After** · Member; Elite with Coleweight place in the top 5,000"
        ]
    );
}

#[test]
fn the_preview_counts_members_without_a_coleweight_with_the_failed_reads() {
    let (mut core, now) = page(start_and_elite());
    core.handle(elite_asks_for("5000"), now);
    let saved = core.handle(panel_press("auto_ranks:save", &[], "b2"), now);
    let (_, _, all) = answer_reads(&mut core, saved, now, |uuid| match uuid {
        ALEX => fetched(coleweight(ALEX), &at_place(5_001)),
        BOB => answered(coleweight(BOB), 502, ""),
        uuid => has_none(uuid),
    });
    let shown = edited(&all[all.len() - 1..]);
    assert!(
        shown.ends_with(
            "-# Couldn't check the Coleweight of 2 members, so they stay at their rank."
        ),
        "{shown}"
    );
}

// Confirmed rules start a run at once. A read younger than a day counts, so that run asks again
// only about the failed one.
#[test]
fn a_run_after_the_preview_reads_only_what_the_preview_did_not() {
    let (settings, kept) = with_coleweight(on(start_and_elite()));
    // The last run was an hour before the start.
    let kept = Kept {
        last_rank_run: Some(wall(2) - Duration::from_secs(3_600)),
        ..kept
    };
    let (mut core, now, _) = logged_in((settings, kept));
    let open = member_press("open:auto_ranks", &[], &[ADMIN_ROLE], false, "t1");
    let opened = core.handle(open, now);
    let (later, _) = read(&mut core, opened, now);
    core.handle(elite_asks_for("5000"), later);
    let saved = core.handle(panel_press("auto_ranks:save", &[], "b2"), later);
    let bob_fails = |uuid| match uuid {
        BOB => answered(coleweight(BOB), 502, ""),
        uuid => fetched(coleweight(uuid), &at_place(5_001)),
    };
    let (at, first, _) = answer_reads(&mut core, saved, later, bob_fails);
    assert_eq!(first.len(), 3);
    let at = at + Duration::from_secs(60);
    let confirmed = core.handle(panel_press("auto_ranks:confirm", &[], "b3"), at);
    let (later, listed) = read(&mut core, confirmed, at);
    let (_, again, _) = answer_reads(&mut core, listed, later, bob_fails);
    assert_eq!(again, [BOB]);
}

// The reads of a run count from its start, so the next daily run reads everybody again.
#[test]
fn each_daily_run_reads_every_member_again() {
    let (mut core, now, started) = logged_in(with_coleweight(on(member_elite_officer())));
    let good = |uuid| fetched(coleweight(uuid), &at_place(17_745));
    let (later, listed) = read(&mut core, started, now);
    let (_, first, _) = answer_reads(&mut core, listed, later, good);
    let tomorrow = now + Duration::from_secs(86_400);
    let started = core.handle(Event::Tick, tomorrow);
    let (later, listed) = read(&mut core, started, tomorrow);
    let (_, second, _) = answer_reads(&mut core, listed, later, good);
    assert_eq!((first.len(), second.len()), (4, 4));
}

#[test]
fn a_rank_that_becomes_the_start_drops_its_place() {
    let rules = vec![placed("Elite", 5_000), placed("Officer", 100)];
    let (mut core, now) = page(rules);
    let saved = core.handle(panel_press("auto_ranks:save", &[], "b1"), now);
    assert!(
        text(panel_of(&saved))
            .contains("-# Elite is now the start, so its conditions were removed.")
    );
}

#[test]
fn while_coleweight_is_off_the_preview_reads_nothing() {
    let (mut core, now, _) = opened((settings(), members(member_elite_officer())));
    let page = core.handle(panel_press("area:auto_ranks", &[], "b1"), now);
    assert!(!text(panel_of(&page)).contains("ninjune.dev"));
    let saved = core.handle(panel_press("auto_ranks:save", &[], "b2"), now);
    assert_eq!(asked(&saved), []);
    assert_eq!(
        asked(&core.handle(Event::Tick, now + Duration::from_secs(3))),
        []
    );
    let panel = panel_of(&saved);
    assert!(text(panel).ends_with("**Nobody would move up now.**"));
    assert_eq!(buttons(panel)[1].0, "Confirm");
}

// The admin does not wait for hours, and the members without a place stay at their rank.
#[test]
fn a_long_throttle_ends_the_reads_of_the_preview_and_confirm_appears() {
    let (mut core, now) = page(start_and_elite());
    core.handle(elite_asks_for("5000"), now);
    let throttle = Duration::from_secs(6 * 3_600);
    let failed = "**Nobody would move up now.**\n\
                  -# Couldn't check the Coleweight of 3 members, so they stay at their rank.";
    let saved = core.handle(panel_press("auto_ranks:save", &[], "b2"), now);
    let [Fetch::Coleweight(first)] = asked(&saved)[..] else {
        panic!("{saved:?}");
    };
    let answered = core.handle(throttled(first, Some(throttle)), now);
    let shown = edited(&answered);
    assert!(shown.ends_with(failed), "{shown}");
    assert_eq!(asked(&answered), []);
    // A new preview during the throttle has its answer at once too.
    core.handle(panel_press("auto_ranks:cancel", &[], "b3"), now);
    let at = now + Duration::from_secs(60);
    let saved = core.handle(panel_press("auto_ranks:save", &[], "b4"), at);
    let shown = edited(&saved);
    assert!(shown.ends_with(failed), "{shown}");
    assert_eq!(asked(&saved), []);
    let page = core.handle(panel_press("auto_ranks:next", &[], "b5"), at);
    assert_eq!(buttons(panel_of(&page))[1].0, "Confirm");
}

#[test]
fn the_audit_of_new_rules_lists_all_the_conditions_of_a_rank() {
    let every_condition = RankRule {
        global_place: Some(5),
        ..rule("Elite", Some(250_000), Some(365), Some(500))
    };
    let (mut core, now) = page(vec![rule("Member", None, None, None), every_condition]);
    let days = &["off", "300", "off", "off"];
    core.handle(panel_press("auto_ranks:conditions:Elite", days, "b1"), now);
    core.handle(panel_press("auto_ranks:save", &[], "b2"), now);
    let confirmed = core.handle(panel_press("auto_ranks:confirm", &[], "b3"), now);
    assert_eq!(
        audits(&confirmed),
        [
            "Rank rules · Members › Automatic ranks\n**Before** · Member; Elite with 250,000 guild experience in 7 days, 365 days in the guild, SkyBlock level 500, and Coleweight place in the top 5\n**After** · Member; Elite with 300 days in the guild"
        ]
    );
}
