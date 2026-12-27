use super::auto_accept::accepts;
use super::auto_ranks::profile;
use super::coleweight::hidden;
use super::coleweight::{asked, at_place, coleweight, turn_coleweight_off};
use super::join_requests::JOINED;
use super::join_requests::{NO_STATS, NOT_BANNED, REQUEST, request_post};
use super::lookups::answered;
use super::lookups::profiles;
use super::moderation::officer_slash;
use super::offers::{INVITED, feed, info};
use super::panel::{member_press, panel_press};
use super::waitlist::open_waitlist;
use super::waitlist_level::pressed;
use super::*;

type Change = fn(&mut Core, Instant);

// Steve asks to join, and Hypixel has not sent his SkyBlock level yet.
fn level_waits() -> (Core, Instant) {
    let (settings, kept) = open_waitlist();
    let settings = settings.with_auto_accept(true).with_min_level(200);
    let (mut core, now) = settled_core_with((settings, kept));
    let request = core.handle(line(REQUEST), now);
    assert!(request.contains(&Action::Fetch(profiles(STEVE))));
    (core, now)
}

fn level_200() -> Event {
    fetched(profiles(STEVE), &profile(STEVE, 20_000))
}

fn set(core: &mut Core, control: &str, values: &[&str], now: Instant) {
    let open = member_press("open:joining", &[], &[ADMIN_ROLE], false, "t1");
    core.handle(open, now);
    let changed = core.handle(panel_press(control, values, "b7"), now);
    let audits = |action: &Action| matches!(action, Action::Audit { .. });
    assert!(changed.iter().any(audits), "control: {control} changes");
}

#[test]
fn a_change_while_the_level_is_on_its_way_stops_auto_accept() {
    type Change = fn(&mut Core, Instant);
    let changes: [(&str, bool, Change); 4] = [
        ("control: nothing", true, |_, _| {}),
        ("a ban", false, |core, now| {
            core.handle(officer_slash("ban", &["Steve", "griefing"], "t5"), now);
        }),
        ("auto-accept off", false, |core, now| {
            set(core, "toggle:joining.auto_accept", &[], now);
        }),
        ("a member joins the queue", false, |core, now| {
            core.handle(pressed(9, "b1"), now);
            core.handle(fetched(profiles(ALEX), &profile(ALEX, 30_000)), now);
        }),
    ];
    let wrong: Vec<&str> = (changes.into_iter())
        .filter(|(_, taken, change)| {
            let (mut core, now) = level_waits();
            change(&mut core, now);
            let answer = core.handle(level_200(), now);
            let sent = sends_over_time(&mut core, answer, now);
            accepts(&sent) != *taken
        })
        .map(|(label, ..)| label)
        .collect();
    assert_eq!(wrong, [""; 0]);
}

// Steve asks to join, and the coleweight service has not sent his place yet.
fn place_waits() -> (Core, Instant) {
    let (settings, kept) = open_waitlist();
    let settings = settings
        .with_lookups(false)
        .with_coleweight(true)
        .with_auto_accept(true)
        .with_max_coleweight_place(Some(5_000));
    let (mut core, now) = settled_core_with((settings, kept));
    let request = core.handle(line(REQUEST), now);
    assert_eq!(asked(&request), [coleweight(STEVE)]);
    (core, now)
}

fn place_100(uuid: PlayerUuid) -> Event {
    fetched(coleweight(uuid), &at_place(100))
}

fn ban_steve(core: &mut Core, now: Instant) {
    core.handle(officer_slash("ban", &["Steve", "griefing"], "t5"), now);
}

fn turn_auto_accept_off(core: &mut Core, now: Instant) {
    set(core, "toggle:joining.auto_accept", &[], now);
}

#[test]
fn a_change_while_the_coleweight_is_on_its_way_stops_auto_accept() {
    let changes: [(&str, bool, Change); 4] = [
        ("control: nothing", true, |_, _| {}),
        ("a ban", false, ban_steve),
        ("auto-accept off", false, turn_auto_accept_off),
        ("a member joins the queue", false, |core, now| {
            core.handle(pressed(9, "b1"), now);
            core.handle(place_100(ALEX), now);
        }),
    ];
    let wrong: Vec<&str> = (changes.into_iter())
        .filter(|(_, taken, change)| {
            let (mut core, now) = place_waits();
            change(&mut core, now);
            let answer = core.handle(place_100(STEVE), now);
            let sent = sends_over_time(&mut core, answer, now);
            accepts(&sent) != *taken
        })
        .map(|(label, ..)| label)
        .collect();
    assert_eq!(wrong, [""; 0]);
}

// The posted join request cards.
fn cards(actions: Vec<Action>) -> Vec<Action> {
    let mut posts = untagged(actions);
    posts.retain(|action| format!("{action:?}").contains("wants to join the guild"));
    posts
}

fn card(facts: &[&str], accept: bool) -> Action {
    let facts = [&["🔗 Linked to <@8>."], facts].concat();
    known(request_post("Steve", &facts, "", accept), STEVE)
}

const BANNED: &str = "🚫 Banned: griefing";
const LEVEL_200: &str = "📈 SkyBlock level 200.";
const NOBODY_WAITS: &str = "⏳ Not on the waitlist.";

#[test]
fn the_officers_get_the_card_that_fits_the_change() {
    let changes: [(&str, Change, Action); 3] = [
        (
            "a ban",
            ban_steve,
            card(&[BANNED, LEVEL_200, NO_STATS, NOBODY_WAITS], false),
        ),
        (
            "auto-accept off",
            turn_auto_accept_off,
            card(&[NOT_BANNED, LEVEL_200, NO_STATS, NOBODY_WAITS], true),
        ),
        (
            "a member joins the queue",
            |core, now| {
                core.handle(pressed(9, "b1"), now);
                core.handle(fetched(profiles(ALEX), &profile(ALEX, 30_000)), now);
            },
            card(
                &[
                    NOT_BANNED,
                    LEVEL_200,
                    NO_STATS,
                    "⏳ Not on the waitlist, and 1 player is waiting.",
                ],
                true,
            ),
        ),
    ];
    for (label, change, expected) in changes {
        let (mut core, now) = level_waits();
        change(&mut core, now);
        assert_eq!(cards(core.handle(level_200(), now)), [expected], "{label}");
    }
}

#[test]
fn a_ban_shows_on_the_card_of_a_player_whom_the_level_rules_out() {
    let too_low = fetched(profiles(STEVE), &profile(STEVE, 10_000));
    let level_100 = [BANNED, "📈 SkyBlock level 100.", NO_STATS, NOBODY_WAITS];
    let no_level = [
        BANNED,
        "📈 Still looking up the SkyBlock level.",
        NOBODY_WAITS,
    ];
    for (label, event, after, expected) in [
        ("too low", too_low, 0, card(&level_100, false)),
        ("too late", Event::Tick, 3, card(&no_level, false)),
    ] {
        let (mut core, now) = level_waits();
        ban_steve(&mut core, now);
        let answer = core.handle(event, now + Duration::from_secs(after));
        assert_eq!(cards(answer), [expected], "{label}");
    }
}

// With coleweight off, the waitlist takes Steve without his place.
#[test]
fn an_offer_while_the_coleweight_is_on_its_way_lets_the_player_in() {
    for (label, offered) in [("control: no offer", false), ("an offer", true)] {
        let (mut core, now) = place_waits();
        turn_coleweight_off(&mut core, now);
        let later = now + Duration::from_secs(1);
        if offered {
            let queued = core.handle(pressed(8, "b1"), now);
            assert_eq!(sends(queued), [Action::SendInGame("g info".into())]);
            feed(&mut core, info("Members: 124/125"), now);
            let invite = sends(core.handle(Event::Tick, later));
            assert_eq!(invite, [Action::SendInGame("g invite Steve".into())]);
            core.handle(line(INVITED), later);
        }
        let place_5001 = fetched(coleweight(STEVE), &at_place(5_001));
        let answer = core.handle(place_5001, later);
        let sent = sends_over_time(&mut core, answer, later);
        assert_eq!(accepts(&sent), offered, "{label}");
    }
}

// The audit entry of an auto-accept that no minimum counted for.
const NO_MINIMUM: &str = "Linked to <@8>, and not banned.";

#[test]
fn a_minimum_level_removed_while_the_level_is_on_its_way_does_not_count() {
    let level = |at: u64| fetched(profiles(STEVE), &profile(STEVE, at * 100));
    let outcome = |removed: bool, answer: Option<Event>| {
        let (mut core, now) = level_waits();
        let mut actions = Vec::new();
        if removed {
            let open = member_press("open:joining", &[], &[ADMIN_ROLE], false, "t1");
            core.handle(open, now);
            actions.extend(core.handle(panel_press("text:joining.min_level", &["0"], "b7"), now));
        }
        actions.extend(match answer {
            Some(answer) => core.handle(answer, now),
            None => core.handle(Event::Tick, now + Duration::from_secs(3)),
        });
        let sent = sends_over_time(&mut core, actions, now + Duration::from_secs(3));
        if !accepts(&sent) {
            return "the officers decide".to_string();
        }
        let joined = core.handle(line(JOINED), now + Duration::from_secs(20));
        let text = format!("{joined:?}");
        let reason = &text[text.find("Linked to").expect("the audit entry")..];
        reason
            .split(['"', '\\'])
            .next()
            .unwrap_or_default()
            .to_string()
    };
    let failed = || answered(profiles(STEVE), 500, "");
    // Control: with the minimum, each of these goes to the officers.
    for answer in [Some(level(100)), Some(failed()), None] {
        assert_eq!(outcome(false, answer), "the officers decide");
    }
    let removed = [Some(level(100)), Some(failed()), None].map(|answer| outcome(true, answer));
    assert_eq!(removed, [NO_MINIMUM; 3]);
}

#[test]
fn a_minimum_place_removed_while_the_coleweight_is_on_its_way_does_not_count() {
    // Control: with the minimum, each of these goes to the officers.
    for removed in [false, true] {
        for (label, answer) in [
            ("too low", fetched(coleweight(STEVE), &at_place(5_001))),
            ("hidden", fetched(coleweight(STEVE), &hidden())),
            ("failed", answered(coleweight(STEVE), 502, "")),
            ("no answer", Event::Tick),
        ] {
            let (mut core, now) = place_waits();
            let mut actions = Vec::new();
            if removed {
                let open = member_press("open:joining", &[], &[ADMIN_ROLE], false, "t1");
                core.handle(open, now);
                let none = panel_press("text:joining.max_coleweight_place", &["off"], "b7");
                actions.extend(core.handle(none, now));
            }
            let at_once = accepts(&actions);
            let late = now + Duration::from_secs(3);
            actions.extend(core.handle(answer, late));
            let sent = sends_over_time(&mut core, actions, late);
            assert_eq!([accepts(&sent), at_once], [removed; 2], "{label}");
            let joined = core.handle(line(JOINED), now + Duration::from_secs(20));
            let audited = format!("{joined:?}").contains(NO_MINIMUM);
            assert_eq!(audited, removed, "{label}");
        }
    }
}

#[test]
fn the_officers_read_that_the_player_has_no_skyblock_profile() {
    let (mut core, now) = level_waits();
    let nothing = fetched(profiles(STEVE), r#"{"success":true,"profiles":null}"#);
    let note = "Auto-accept didn't take this player, because they have no SkyBlock profile.";
    let facts = [
        "🔗 Linked to <@8>.",
        NOT_BANNED,
        "📈 Couldn't check the SkyBlock level. Steve has no SkyBlock profile.",
        NOBODY_WAITS,
    ];
    let expected = known(request_post("Steve", &facts, note, true), STEVE);
    assert_eq!(cards(core.handle(nothing, now)), [expected]);
}
