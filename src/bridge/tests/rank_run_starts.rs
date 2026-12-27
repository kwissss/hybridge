use super::auto_rank_runs::{logged_in, read};
use super::auto_ranks::guild;
use super::coleweight::{asked, at_place, coleweight, throttled};
use super::coleweight_ranks::promotions;
use super::coleweight_rounds::{COSTS, both_on, costs, placed_alex};
use super::panel::{member_press, panel_press};
use super::rank_graces::DAY;
use super::soopy::steve_types;
use super::*;

const ANSWER: Duration = Duration::from_secs(2);

// Alex reaches the place of Elite after the first day. A round and a run are due each day at the
// same time, and an admin can open a preview one second before the first ones. Gives the day of
// Alex's promotion.
fn promoted_on_day(preview: bool) -> Option<u32> {
    let (settings, kept) = both_on();
    let due = Some(wall(30) - DAY);
    let kept = Kept {
        last_rank_run: due,
        coleweight: ColeweightHistory {
            last_round: due,
            ..kept.coleweight
        },
        ..kept
    };
    let (mut core, now, _) = logged_in((settings, kept));
    let open = member_press("open:auto_ranks", &[], &[ADMIN_ROLE], false, "t1");
    let opened = core.handle(open, now);
    read(&mut core, opened, now);
    // now is wall(4), so both are due at second 16, 26 seconds after the guild data was read. The
    // daily read of the guild data comes before the later runs in the same way.
    let first_day = now + Duration::from_secs(10);
    let mut on_the_way: Vec<(Instant, Fetch)> = Vec::new();
    for day in 1..=3 {
        for second in 0..90 {
            let at = first_day + DAY * (day - 1) + Duration::from_secs(second);
            let mut actions = Vec::new();
            if preview && (day, second) == (1, 15) {
                actions.extend(core.handle(panel_press("auto_ranks:save", &[], "b1"), at));
            }
            actions.extend(core.handle(Event::Tick, at));
            let due: Vec<_> = (on_the_way.extract_if(.., |(answers, _)| *answers <= at)).collect();
            for (_, fetch) in due {
                let answer = match fetch {
                    Fetch::ColeweightCosts => costs(COSTS),
                    Fetch::Coleweight(uuid) if day > 1 => placed_alex(uuid),
                    Fetch::Coleweight(uuid) => fetched(coleweight(uuid), &at_place(17_745)),
                    Fetch::Guild(uuid) => fetched(Fetch::Guild(uuid), &guild()),
                    _ => continue,
                };
                actions.extend(core.handle(answer, at));
            }
            if !promotions(&actions).is_empty() {
                return Some(day);
            }
            on_the_way.extend(actions.into_iter().filter_map(|action| match action {
                Action::Fetch(fetch) => Some((at + ANSWER, fetch)),
                _ => None,
            }));
        }
    }
    None
}

#[test]
fn a_preview_before_a_daily_run_does_not_delay_the_promotions_by_a_day() {
    assert_eq!(promoted_on_day(false), Some(2), "control");
    assert_eq!(promoted_on_day(true), Some(2));
}

// The run is due at second 16 of the wall clock, 12 seconds after the login, and the round this
// many seconds after the run. Gives the time of the login and the time when the run is due.
fn run_due_before_round(seconds: u64) -> (Core, Instant, Instant) {
    let (settings, kept) = both_on();
    let kept = Kept {
        last_rank_run: Some(wall(16) - DAY),
        coleweight: ColeweightHistory {
            last_round: Some(wall(16 + seconds) - DAY),
            ..kept.coleweight
        },
        ..kept
    };
    let (core, now, _) = logged_in((settings, kept));
    (core, now, now + Duration::from_secs(12))
}

fn run_started(actions: &[Action], second: u64) -> bool {
    actions.contains(&Action::Save(Part::LastRankRun(Some(wall(second)))))
}

#[test]
fn a_run_waits_for_a_round_that_is_due_within_ten_minutes_and_for_no_later_one() {
    for (seconds, run_waits) in [(540, true), (660, false)] {
        let (mut core, _, due) = run_due_before_round(seconds);
        let first = core.handle(Event::Tick, due);
        assert_eq!(run_started(&first, 16), !run_waits, "{seconds}: {first:?}");
        let round = core.handle(Event::Tick, due + Duration::from_secs(seconds));
        assert_eq!(asked(&round), [Fetch::ColeweightCosts], "{seconds}");
        assert_eq!(run_started(&round, 16 + seconds), run_waits, "{seconds}");
    }
}

#[test]
fn a_run_whose_round_cannot_start_starts_ten_minutes_after_it_was_due() {
    let (mut core, now, due) = run_due_before_round(0);
    // No round starts during a throttle of ninjune.dev.
    core.handle(steve_types("!cw"), now);
    core.handle(throttled(STEVE, Some(Duration::from_secs(3_600))), now);
    for second in 0..600 {
        let waits = core.handle(Event::Tick, due + Duration::from_secs(second));
        assert!(!run_started(&waits, 16 + second), "{second}: {waits:?}");
    }
    let started = core.handle(Event::Tick, due + Duration::from_secs(600));
    assert!(run_started(&started, 616), "{started:?}");
}

#[test]
fn a_run_after_new_rules_starts_at_once_while_a_round_is_due() {
    let (mut core, now, due) = run_due_before_round(0);
    core.handle(steve_types("!cw"), now);
    core.handle(throttled(STEVE, Some(Duration::from_secs(3_600))), now);
    let waits = core.handle(Event::Tick, due);
    assert!(!run_started(&waits, 16), "{waits:?}");
    let at = due + Duration::from_secs(5);
    // Rules without a place, so the preview needs no read of ninjune.dev.
    let presses = [
        member_press("open:auto_ranks", &[], &[ADMIN_ROLE], false, "t1"),
        panel_press(
            "auto_ranks:conditions:Elite",
            &["off", "1", "off", "off"],
            "b1",
        ),
        panel_press(
            "auto_ranks:conditions:Officer",
            &["off", "900", "off", "off"],
            "b2",
        ),
        panel_press("auto_ranks:save", &[], "b3"),
        panel_press("auto_ranks:confirm", &[], "b4"),
    ];
    let mut confirmed: Vec<Action> = (presses.into_iter())
        .flat_map(|press| core.handle(press, at))
        .collect();
    confirmed.extend(core.handle(Event::Tick, at));
    assert!(run_started(&confirmed, 21), "{confirmed:?}");
}
