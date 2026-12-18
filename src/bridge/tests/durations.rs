use super::auto_links::{MOJANG_STEVE, STEVE};
use super::moderation::{OFFICER, audit, officer_slash, refused};
use super::*;

#[test]
fn mute_sends_each_unit_in_hypixels_format() {
    let cases = [
        ("45s", "45s"),
        ("45 sec", "45s"),
        ("1 second", "1s"),
        ("45 seconds", "45s"),
        ("5m", "5m"),
        ("5 min", "5m"),
        ("1 minute", "1m"),
        ("90 minutes", "90m"),
        ("2h", "2h"),
        ("2 hr", "2h"),
        ("1 hour", "1h"),
        ("3 hours", "3h"),
        ("1d", "1d"),
        ("1 day", "1d"),
        ("3 days", "3d"),
        ("1w", "7d"),
        ("1 week", "7d"),
        ("2 weeks", "14d"),
        ("1mo", "30d"),
        ("1 month", "30d"),
        ("1 months", "30d"),
        ("120s", "2m"),
        ("1h30m", "90m"),
        ("1 hour 30 minutes", "90m"),
        ("1d 12h", "36h"),
        ("1w1d", "8d"),
        ("2 Weeks", "14d"),
    ];
    for (duration, hypixel) in cases {
        let (mut core, now) = ready_core();
        let actions = core.handle(officer_slash("mute", &["Steve", duration], "t1"), now);
        assert_eq!(
            sends(actions),
            [Action::SendInGame(format!("g mute Steve {hypixel}"))],
            "{duration}"
        );
    }
}

const UNREADABLE: &str =
    "Write the duration as numbers and units, for example 30m, 1h30m, 2 weeks, or 1 month.";

#[test]
fn an_unreadable_duration_gets_examples() {
    for duration in ["30", "30x", "h", "1h30", "1 year", "1.5h", "0m", "-5m"] {
        let (mut core, now) = ready_core();
        let command = format!("/mute Steve {duration}");
        assert_eq!(
            core.handle(officer_slash("mute", &["Steve", duration], "t1"), now),
            [
                refused("Mute", UNREADABLE),
                audit("Mute", &command, UNREADABLE, RED)
            ],
            "{duration}"
        );
        assert_eq!(
            core.handle(
                officer_slash("ban", &["Steve", "spam", duration], "t1"),
                now
            ),
            [refused("Ban", UNREADABLE)],
            "{duration}"
        );
    }
}

// A ban is the bridge's own list, so it takes any length, also past Hypixel's longest mute.
#[test]
fn ban_takes_plain_durations_without_a_limit() {
    let cases = [
        ("90 sec", 90),
        ("90 minutes", 5_400),
        ("1h30m", 5_400),
        ("1 hour 30 minutes", 5_400),
        ("12 hr", 43_200),
        ("3 days", 259_200),
        ("2 weeks", 1_209_600),
        ("1mo", 2_592_000),
        ("6 months", 15_552_000),
        ("1 month 2 weeks", 3_801_600),
    ];
    for (duration, seconds) in cases {
        let (mut core, now) = ready_core();
        core.handle(
            officer_slash("ban", &["Steve", "spam", duration], "t1"),
            now,
        );
        let actions = core.handle(
            fetched(Fetch::UuidOfName("steve".into()), MOJANG_STEVE),
            now,
        );
        // ready_core starts 2 seconds after the wall clock of settings().
        let at = std::time::UNIX_EPOCH + Duration::from_secs(1_700_000_002);
        let saved = Action::Save(Part::Bans(vec![Ban {
            uuid: STEVE.into(),
            player: "Steve".into(),
            reason: "spam".into(),
            officer: OFFICER,
            at,
            until: Some(at + Duration::from_secs(seconds)),
        }]));
        assert!(actions.contains(&saved), "{duration}: {actions:?}");
    }
}

// captured: Hypixel took 30d and 43200m, and refused 31d and 43201m with
// "You cannot mute someone for more than one month".
#[test]
fn mute_names_hypixels_longest_mute() {
    let refusal = "Write a duration of at most 30 days, the longest mute on Hypixel.";
    for duration in ["31d", "43201m", "5 weeks", "1 month 1 second", "2 months"] {
        let (mut core, now) = ready_core();
        let command = format!("/mute Steve {duration}");
        assert_eq!(
            core.handle(officer_slash("mute", &["Steve", duration], "t1"), now),
            [
                refused("Mute", refusal),
                audit("Mute", &command, refusal, RED)
            ],
            "{duration}"
        );
    }
    let (mut core, now) = ready_core();
    let actions = core.handle(officer_slash("mute", &["Steve", "43200m"], "t1"), now);
    assert_eq!(
        sends(actions),
        [Action::SendInGame("g mute Steve 30d".into())]
    );
}
