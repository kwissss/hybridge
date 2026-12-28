// `!events`: what comes next in the SkyBlock calendar.
use super::live_answers::{from_both, told};
use super::lookups::{answers, prefix_from};
use super::next_mayor::core_at;
use super::*;

// The calendar in Unix seconds, by hand. SkyBlock year 533 starts at 1797760500, which is minute 55
// of an hour, and a SkyBlock day takes 1200 seconds. Each number is the start of the year and the
// days before the event.
const YEAR_533: u64 = 1_797_760_500;
const VOTING_ENDS: u64 = YEAR_533 + 88 * 1200;
const EARLY_SUMMER_1: u64 = YEAR_533 + 93 * 1200;
const VOTING_OPENS: u64 = YEAR_533 + 181 * 1200;
const SPOOKY_FESTIVAL: u64 = YEAR_533 + 245 * 1200;
const EARLY_WINTER_1: u64 = YEAR_533 + 279 * 1200;
const SEASON_OF_JERRY: u64 = YEAR_533 + 364 * 1200;
const LATE_WINTER_29: u64 = YEAR_533 + 369 * 1200;
const YEAR_534: u64 = YEAR_533 + 372 * 1200;

// The line in the game and the text in the bridge channel.
fn asked(time: u64, asks: Event) -> (String, String) {
    let (mut core, now) = core_at(settings(), time);
    let actions = core.handle(asks, now);
    let (line, post) = told(shown_over_time(&mut core, actions, now));
    (line.strip_prefix("gc ").expect(&line).into(), post)
}

fn line_at(time: u64) -> String {
    asked(time, prefix_from(7, "!events")).0
}

#[test]
fn the_next_events_show_in_the_game_and_as_live_times_on_discord() {
    for asks in from_both("!events") {
        assert_eq!(
            asked(YEAR_534, asks),
            (
                "Jacob's Contest in 20m, Dark Auction in 1h, Cult of the Fallen Star in 2h".into(),
                "**Jacob's Contest** <t:1798208100:R>, <t:1798208100:t>\n\
                 **Dark Auction** <t:1798210500:R>, <t:1798210500:t>\n\
                 **Cult of the Fallen Star** <t:1798214100:R>, <t:1798214100:t>"
                    .into()
            )
        );
    }
}

#[test]
fn an_event_that_runs_comes_first_with_its_end() {
    for asks in from_both("!events") {
        assert_eq!(
            asked(EARLY_SUMMER_1 + 60, asks),
            (
                "Traveling Zoo now (ends in 59m), Jacob's Contest in 19m, Dark Auction in 59m, \
                 Cult of the Fallen Star in 1h 59m"
                    .into(),
                "**Traveling Zoo** now (ends <t:1797875700:R>, <t:1797875700:t>)\n\
                 **Jacob's Contest** <t:1797873300:R>, <t:1797873300:t>\n\
                 **Dark Auction** <t:1797875700:R>, <t:1797875700:t>\n\
                 **Cult of the Fallen Star** <t:1797879300:R>, <t:1797879300:t>"
                    .into()
            )
        );
    }
}

#[test]
fn from_minute_55_on_the_next_dark_auction_shows() {
    for (time, expected) in [
        (YEAR_533 - 1, "Dark Auction in 1s"),
        (YEAR_533, "Dark Auction in 1h"),
        (YEAR_533 + 1, "Dark Auction in 59m 59s"),
    ] {
        let line = line_at(time);
        assert!(line.contains(expected), "{expected}: {line}");
        assert!(!line.contains("Dark Auction now"), "{line}");
    }
}

#[test]
fn each_event_has_its_days_and_its_length() {
    for (label, name, start, length) in [
        ("the contest", "Jacob's Contest", YEAR_533 + 1200, 1200),
        ("a later contest", "Jacob's Contest", YEAR_533 + 4800, 1200),
        ("day 7", "Cult of the Fallen Star", YEAR_533 + 7200, 300),
        (
            "day 14",
            "Cult of the Fallen Star",
            YEAR_533 + 13 * 1200,
            300,
        ),
        (
            "day 21",
            "Cult of the Fallen Star",
            YEAR_533 + 20 * 1200,
            300,
        ),
        (
            "day 28",
            "Cult of the Fallen Star",
            YEAR_533 + 27 * 1200,
            300,
        ),
        ("Autumn 29", "Spooky Festival", SPOOKY_FESTIVAL, 3600),
        ("Late Winter 24", "Season of Jerry", SEASON_OF_JERRY, 3600),
        ("Early Summer 1", "Traveling Zoo", EARLY_SUMMER_1, 3600),
        ("Early Winter 1", "Traveling Zoo", EARLY_WINTER_1, 3600),
        (
            "Late Winter 29",
            "New Year Celebration",
            LATE_WINTER_29,
            3600,
        ),
    ] {
        let running = format!("{name} now (ends in ");
        let before = line_at(start - 1);
        assert!(
            before.contains(&format!("{name} in 1s")),
            "{label}: {before}"
        );
        let last = line_at(start + length - 1);
        assert!(last.contains(&format!("{running}1s)")), "{label}: {last}");
        assert!(line_at(start).contains(&running), "{label}");
        assert!(!line_at(start + length).contains(&running), "{label}");
    }
}

#[test]
fn a_vote_shows_until_it_opens_and_until_it_ends() {
    for (name, time) in [
        ("Mayor voting opens", VOTING_OPENS),
        ("Mayor voting ends", VOTING_ENDS),
    ] {
        let before = line_at(time - 1);
        assert!(before.contains(&format!("{name} in 1s")), "{before}");
        let after = line_at(time);
        assert!(!after.contains("Mayor"), "{after}");
    }
}

#[test]
fn only_an_event_within_24_hours_shows() {
    for (name, start) in [
        ("Spooky Festival", SPOOKY_FESTIVAL),
        ("Mayor voting opens", VOTING_OPENS),
    ] {
        let before = line_at(start - 86_401);
        assert!(!before.contains(name), "{before}");
        assert!(before.contains("Dark Auction in "), "{before}");
        for (left, shown) in [(86_400, "1d"), (86_399, "23h 59m")] {
            let line = line_at(start - left);
            assert!(line.ends_with(&format!(", {name} in {shown}")), "{line}");
        }
    }
}

#[test]
fn the_next_time_can_be_in_the_next_month_or_the_next_year() {
    let month_2 = YEAR_533 + 31 * 1200;
    for (time, expected) in [
        (
            YEAR_533 + 27 * 1200 + 300,
            "Jacob's Contest in 15m, Dark Auction in 55m, Cult of the Fallen Star in 3h 15m, \
             Mayor voting ends in 20h 15m, Traveling Zoo in 21h 55m",
        ),
        (
            month_2 - 1,
            "Jacob's Contest in 1s, Dark Auction in 40m 1s, Cult of the Fallen Star in 2h, \
             Mayor voting ends in 19h, Traveling Zoo in 20h 40m",
        ),
        (
            month_2,
            "Jacob's Contest now (ends in 20m), Dark Auction in 40m, Cult of the Fallen Star in \
             2h, Mayor voting ends in 19h, Traveling Zoo in 20h 40m",
        ),
        (
            YEAR_534 - 1,
            "New Year Celebration now (ends in 1s), Dark Auction in 1s, Jacob's Contest in 20m \
             1s, Cult of the Fallen Star in 2h",
        ),
        (
            YEAR_534,
            "Jacob's Contest in 20m, Dark Auction in 1h, Cult of the Fallen Star in 2h",
        ),
    ] {
        assert_eq!(line_at(time), expected, "{time}");
    }
}

// No second of a year gives a longer line, and each year has the same days.
#[test]
fn the_fullest_line_fits_in_the_game() {
    let time = SEASON_OF_JERRY - 16 * 3600 + 1;
    assert_eq!(
        line_at(time),
        "Jacob's Contest now (ends in 19m 59s), Cult of the Fallen Star now (ends in 4m 59s), \
         Dark Auction in 39m 59s, Season of Jerry in 15h 59m, New Year Celebration in 17h 39m"
    );
}

#[test]
fn each_member_waits_10_seconds_between_two_answers_of_events() {
    let (mut core, start) = core_at(settings(), YEAR_534);
    let mut count = |second| {
        let now = start + Duration::from_secs(second);
        let actions = core.handle(prefix_from(7, "!events"), now);
        answers(&mut core, actions, now).len()
    };
    assert_eq!([count(0), count(9), count(15)], [1, 0, 1]);
}
