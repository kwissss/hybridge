// The lookup of the mined ores. The profiles are written by hand.
use serde_json::{Value, json};

use super::answer_ages::polarblunk_profiles;
use super::live_answers::{from_both, told};
use super::skyblock_lookups::{game_answer, told_lookup};
use super::*;

// The day of 1700000002, when ready_core_with starts. It ends 6,398 seconds later.
const TODAY: u64 = 19_675;

fn mined(total: u64, daily: Value) -> String {
    polarblunk_profiles(json!({
        "player_stats": {"pets": {"milestone": {"ores_mined": total}}},
        "mining_core": daily,
    }))
}

fn daily(ores: u64, day: u64) -> Value {
    json!({"daily_ores_mined": ores, "daily_ores_mined_day": day})
}

#[test]
fn ores_shows_the_total_and_the_count_of_today() {
    let only_total = "PolarBlunk (Apple) 1,204,300 ores mined";
    for (label, daily, expected) in [
        (
            "today",
            daily(12_400, TODAY),
            "PolarBlunk (Apple) 1,204,300 ores mined, 12,400 today",
        ),
        ("yesterday", daily(12_400, TODAY - 1), only_total),
        ("none today", daily(0, TODAY), only_total),
        (
            "without a day",
            json!({"daily_ores_mined": 12_400}),
            only_total,
        ),
        ("without a count", json!(null), only_total),
    ] {
        let profiles = mined(1_204_300, daily);
        let answer = game_answer("!ores PolarBlunk", &profiles);
        assert_eq!(answer, expected, "{label}");
    }
    let one = mined(1, json!(null));
    assert_eq!(
        game_answer("!ores PolarBlunk", &one),
        "PolarBlunk (Apple) 1 ore mined"
    );
}

// Hypixel keeps a day of its own for each kind.
#[test]
fn ores_shows_the_kinds_of_today_with_the_highest_first() {
    let of = |day: u64, mithril: u64| {
        let mut daily = daily(42_000, TODAY);
        for (kind, ores, day) in [
            ("mithril_ore", mithril, TODAY),
            ("gemstone", 30_000, day),
            ("glacite", 3_000, day),
        ] {
            daily[format!("daily_ores_mined_{kind}")] = ores.into();
            daily[format!("daily_ores_mined_day_{kind}")] = day.into();
        }
        game_answer("!ores PolarBlunk", &mined(1_204_300, daily))
    };
    let start = "PolarBlunk (Apple) 1,204,300 ores mined, 42,000 today";
    for (day, mithril, kinds) in [
        (
            TODAY,
            9_000,
            " (Gemstone 30,000, Mithril 9,000, Glacite 3,000)",
        ),
        (TODAY - 1, 9_000, " (Mithril 9,000)"),
        (TODAY - 1, 0, ""),
    ] {
        assert_eq!(of(day, mithril), format!("{start}{kinds}"));
    }
}

#[test]
fn ores_says_that_it_found_none() {
    for member in [
        json!({}),
        json!({"player_stats": {"pets": {}}}),
        json!({"player_stats": {"pets": {"milestone": {"ores_mined": 0}}}}),
    ] {
        let answer = game_answer("!ores PolarBlunk", &polarblunk_profiles(member));
        assert_eq!(answer, "No ores found for PolarBlunk (Apple).");
    }
}

// The answers to a member who asks after each of these seconds, all from one read of Hypixel.
fn posts(daily: Value, read: u64, asked: &[u64]) -> Vec<String> {
    let (mut core, start) = ready_core_with(knows_steve());
    let mut now = start + Duration::from_secs(read);
    let [_, asks] = from_both("!ores PolarBlunk");
    let profiles = mined(1_204_300, daily);
    let mut posts = vec![told_lookup(&mut core, asks, &profiles, now).1];
    for seconds in asked {
        now = start + Duration::from_secs(*seconds);
        let [_, asks] = from_both("!ores PolarBlunk");
        let actions = core.handle(asks, now);
        let reads = |action: &Action| matches!(action, Action::Fetch(Fetch::Profiles(_)));
        assert!(!actions.iter().any(reads), "{actions:?}");
        posts.push(told(shown_over_time(&mut core, actions, now)).1);
    }
    posts
}

#[test]
fn ores_leaves_the_count_out_once_its_day_is_over() {
    let total = "**PolarBlunk** (Apple) **1,204,300** ores mined";
    let age = "\n-# Updated <t:1700003002:R>.";
    // The second answer comes from the cache, after the day ended.
    assert_eq!(
        posts(daily(12_400, TODAY), 3_000, &[6_500]),
        [format!("{total}, 12,400 today"), format!("{total}{age}"),]
    );
    // The data is from the next day.
    for (day, expected) in [
        (TODAY, total.to_string()),
        (TODAY + 1, format!("{total}, 12,400 today")),
    ] {
        assert_eq!(posts(daily(12_400, day), 6_400, &[]), [expected]);
    }
}
