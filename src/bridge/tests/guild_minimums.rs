use super::accounts::forcelink;
use super::auto_accept::accepts;
use super::auto_ranks::profile;
use super::coleweight::{asked, at_place, coleweight, hidden, turn_coleweight_off};
use super::join_requests::REQUEST;
use super::lookups::{HYPIXEL_NO_PROFILES, answered, profiles};
use super::panel::{member_press, panel_press};
use super::waitlist::open_waitlist;
use super::waitlist_level::{JOINED, pressed, replaced};
use super::*;

#[derive(Clone, Copy)]
enum Minimum {
    // SkyBlock level 200.
    Level,
    // Coleweight place 5,000.
    Place,
}

impl Minimum {
    fn settings(self, settings: Settings) -> Settings {
        match self {
            Minimum::Level => settings.with_min_level(200),
            Minimum::Place => settings
                .with_coleweight(true)
                .with_max_coleweight_place(Some(5_000)),
        }
    }

    fn fetch(self) -> Fetch {
        match self {
            Minimum::Level => profiles(STEVE),
            Minimum::Place => coleweight(STEVE),
        }
    }

    // An admin removes the minimum.
    fn removed(self, core: &mut Core, now: Instant) -> Vec<Action> {
        let (control, none) = match self {
            Minimum::Level => ("text:joining.min_level", "0"),
            Minimum::Place => ("text:joining.max_coleweight_place", "off"),
        };
        let open = member_press("open:joining", &[], &[ADMIN_ROLE], false, "t1");
        core.handle(open, now);
        let changed = core.handle(panel_press(control, &[none], "b7"), now);
        let audits = |action: &Action| matches!(action, Action::Audit { .. });
        assert!(changed.iter().any(audits), "{control} changes");
        changed
    }
}

// Whether auto-accept and the waitlist take Steve, who asks while the guild has this minimum.
fn taken(minimum: Minimum, removed: bool, answer: fn() -> Event) -> [bool; 2] {
    let outcome = |asks: Event| {
        let (settings, kept) = open_waitlist();
        let settings = minimum.settings(settings.with_auto_accept(true));
        let (mut core, now) = settled_core_with((settings, kept));
        let waits = core.handle(asks, now);
        assert!(waits.contains(&Action::Fetch(minimum.fetch())), "{waits:?}");
        let mut actions = Vec::new();
        if removed {
            actions.extend(minimum.removed(&mut core, now));
        }
        actions.extend(core.handle(answer(), now));
        (core, actions, now)
    };
    let (mut core, actions, now) = outcome(line(REQUEST));
    let accepted = accepts(&sends_over_time(&mut core, actions, now));
    let (_, actions, _) = outcome(pressed(8, "b1"));
    [accepted, actions.contains(&replaced("b1", JOINED, GREEN))]
}

#[test]
fn auto_accept_and_the_waitlist_judge_each_answer_alike() {
    // 100 experience is one SkyBlock level.
    let level_199 = || fetched(profiles(STEVE), &profile(STEVE, 19_999));
    let level_200 = || fetched(profiles(STEVE), &profile(STEVE, 20_000));
    let no_profile = || fetched(profiles(STEVE), HYPIXEL_NO_PROFILES);
    let no_level = || answered(profiles(STEVE), 500, "");
    let place_5000 = || fetched(coleweight(STEVE), &at_place(5_000));
    let place_5001 = || fetched(coleweight(STEVE), &at_place(5_001));
    let hidden_api = || fetched(coleweight(STEVE), &hidden());
    let no_place = || answered(coleweight(STEVE), 502, "");
    type Row = (&'static str, Minimum, bool, fn() -> Event, bool);
    let rows: [Row; 11] = [
        ("level: no minimum", Minimum::Level, true, level_199, true),
        (
            "level: no minimum, failed",
            Minimum::Level,
            true,
            no_level,
            true,
        ),
        ("level: met", Minimum::Level, false, level_200, true),
        ("level: below", Minimum::Level, false, level_199, false),
        (
            "level: no profile",
            Minimum::Level,
            false,
            no_profile,
            false,
        ),
        ("level: failed", Minimum::Level, false, no_level, false),
        ("place: no minimum", Minimum::Place, true, place_5001, true),
        ("place: met", Minimum::Place, false, place_5000, true),
        ("place: not met", Minimum::Place, false, place_5001, false),
        ("place: hidden", Minimum::Place, false, hidden_api, false),
        ("place: failed", Minimum::Place, false, no_place, false),
    ];
    for (label, minimum, removed, answer, expected) in rows {
        assert_eq!(taken(minimum, removed, answer), [expected; 2], "{label}");
    }
}

#[test]
fn the_waitlist_still_judges_a_place_that_comes_after_coleweight_goes_off() {
    let missed = "You're at coleweight place 5,001, and the guild asks for the top 5,000. Press Join again once you reach it.";
    for (place, text, color) in [(5_000, JOINED, GREEN), (5_001, missed, RED)] {
        let (settings, kept) = open_waitlist();
        let settings = Minimum::Place.settings(settings);
        let (mut core, now) = ready_core_with((settings, kept));
        let waits = core.handle(pressed(8, "b1"), now);
        assert_eq!(asked(&waits), [coleweight(STEVE)]);
        turn_coleweight_off(&mut core, now);
        let found = core.handle(fetched(coleweight(STEVE), &at_place(place)), now);
        assert_eq!(found[0], replaced("b1", text, color), "place {place}");
    }
}

// The member of Alex waits for the level, and an admin then links them to Steve.
#[test]
fn a_removed_minimum_level_counts_for_a_sign_up_whose_link_moved() {
    let try_again = "Hybridge couldn't check your SkyBlock level. Try again in a minute.";
    for (moved, removed, text, color) in
        [(true, false, try_again, RED), (true, true, JOINED, GREEN)]
    {
        let (settings, kept) = open_waitlist();
        let settings = Minimum::Level.settings(settings);
        let (mut core, now) = ready_core_with((settings, kept));
        let waits = core.handle(pressed(9, "b1"), now);
        assert!(waits.contains(&Action::Fetch(profiles(ALEX))), "{waits:?}");
        if moved {
            core.handle(forcelink(3, &[ADMIN_ROLE], "9", "Steve"), now);
        }
        if removed {
            Minimum::Level.removed(&mut core, now);
        }
        let level_199 = fetched(profiles(ALEX), &profile(ALEX, 19_999));
        let found = without_saves(core.handle(level_199, now));
        let expected = replaced("b1", text, color);
        assert_eq!(found[0], expected, "moved: {moved}, removed: {removed}");
    }
}
