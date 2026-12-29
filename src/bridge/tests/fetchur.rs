// !fetchur follows from the date in New York. Its midnight is 05:00 UTC, and 04:00 UTC in summer
// time, which runs from the second Sunday of March to the first Sunday of November.
use super::fun::steve_types;
use super::live_answers::{from_both, told};
use super::*;

// The answer in the game at a Unix time.
fn wants_at(time: u64) -> String {
    let (line, _) = shown_at(time, steve_types("!fetchur"));
    line.strip_prefix("gc ").unwrap().into()
}

// The line in the game, and the text in the bridge channel.
fn shown_at(time: u64, asks: Event) -> (String, String) {
    // settled_core_with settles 3 seconds after the wall clock of the settings.
    let start = settings().with_wall_start(unix_time(time - 3));
    let kept = seen_members(&[(STEVE, "Steve", time)]);
    let (mut core, now) = settled_core_with((start, kept));
    let actions = core.handle(asks, now);
    told(shown_over_time(&mut core, actions, now))
}

#[test]
fn fetchur_starts_the_list_again_on_the_first_of_the_month() {
    // 2026-12-01T23:48:00Z.
    let first = 1_796_168_880;
    for (day, item) in [
        (1, "20 Yellow Stained Glass"),
        (2, "1 Compass"),
        (3, "20 Mithril"),
        (4, "1 Firework Rocket"),
        (5, "1 coffee"),
        (6, "1 door"),
        (7, "3 Rabbit's Foot"),
        (8, "1 Superboom TNT"),
        (9, "1 Pumpkin"),
        (10, "1 Flint and Steel"),
        (11, "50 Emerald"),
        (12, "50 Red Wool"),
        (13, "20 Yellow Stained Glass"),
        (24, "50 Red Wool"),
        (25, "20 Yellow Stained Glass"),
        (31, "3 Rabbit's Foot"),
    ] {
        assert_eq!(
            wants_at(first + (day - 1) * 86_400),
            format!("Fetchur wants {item} today, next item in 5h 12m"),
        );
    }
}

#[test]
fn fetchur_changes_at_midnight_in_new_york() {
    for (label, time, item, next) in [
        (
            "2026-12-02T04:59:59Z",
            1_796_187_599,
            "20 Yellow Stained Glass",
            "1s",
        ),
        ("2026-12-02T05:00:00Z", 1_796_187_600, "1 Compass", "1d"),
        // The first of the next month and of the next year.
        (
            "2027-01-01T04:59:00Z",
            1_798_779_540,
            "3 Rabbit's Foot",
            "1m",
        ),
        (
            "2027-01-01T05:00:00Z",
            1_798_779_600,
            "20 Yellow Stained Glass",
            "1d",
        ),
        (
            "2027-07-02T03:59:59Z",
            1_814_500_799,
            "20 Yellow Stained Glass",
            "1s",
        ),
        ("2027-07-02T04:00:00Z", 1_814_500_800, "1 Compass", "1d"),
        // The clocks change on 2027-03-14, a day of 23 hours. The second Sunday is on the 8th at the
        // earliest, as in 2026.
        (
            "2027-03-14T04:59:59Z",
            1_805_000_399,
            "20 Yellow Stained Glass",
            "1s",
        ),
        ("2027-03-14T05:00:00Z", 1_805_000_400, "1 Compass", "23h"),
        ("2027-03-15T03:59:59Z", 1_805_083_199, "1 Compass", "1s"),
        ("2027-03-15T04:00:00Z", 1_805_083_200, "20 Mithril", "1d"),
        (
            "2026-03-08T05:00:00Z",
            1_772_946_000,
            "1 Superboom TNT",
            "23h",
        ),
        // The clocks change on 2027-11-07, a day of 25 hours. The first Sunday can be the 1st, as in
        // 2026.
        ("2027-11-07T03:59:59Z", 1_825_559_999, "1 door", "1s"),
        (
            "2027-11-07T04:00:00Z",
            1_825_560_000,
            "3 Rabbit's Foot",
            "1d 1h",
        ),
        (
            "2027-11-08T04:59:59Z",
            1_825_649_999,
            "3 Rabbit's Foot",
            "1s",
        ),
        (
            "2027-11-08T05:00:00Z",
            1_825_650_000,
            "1 Superboom TNT",
            "1d",
        ),
        (
            "2026-11-01T04:00:00Z",
            1_793_505_600,
            "20 Yellow Stained Glass",
            "1d 1h",
        ),
    ] {
        assert_eq!(
            wants_at(time),
            format!("Fetchur wants {item} today, next item in {next}"),
            "{label}"
        );
    }
}

// 1798347600 is 2026-12-27T05:00:00Z, a day before the next item.
#[test]
fn fetchur_shows_the_next_item_as_a_live_time_in_the_bridge_channel() {
    for asks in from_both("!fetchur") {
        assert_eq!(
            shown_at(1_798_347_600, asks),
            (
                "gc Fetchur wants 20 Mithril today, next item in 1d".into(),
                "Fetchur wants **20 Mithril** today, next item <t:1798434000:R>, <t:1798434000:t>"
                    .into()
            )
        );
    }
}
