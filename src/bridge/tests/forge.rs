// !forge. Paul took office at the end of the vote of SkyBlock year 532, 88 SkyBlock days of 20
// minutes into year 533, which started at 1797760500.
use serde_json::{Value, json};

use super::answer_ages::polarblunk_profiles;
use super::live_answers::{from_both, told};
use super::skyblock_events::{ELECTION, OPEN_ELECTION};
use super::skyblock_lookups::MOJANG_POLARBLUNK;
use super::*;

const TERM: u64 = 1_797_760_500 + 88 * 1200;
const HOUR: u64 = 3600;
// The time of each question.
const NOW: u64 = TERM + 100 * HOUR;

// The captured election, with Molten Forge as a perk of the mayor or of the minister.
fn molten_forge(place: &str) -> String {
    let perk = match place {
        "mayor" => "Benediction",
        _ => "Mythological Ritual",
    };
    let with = ELECTION.replacen(perk, "Molten Forge", 1);
    assert_ne!(with, ELECTION);
    with
}

// The captured election of a vote in this SkyBlock year.
fn won_in(year: u64, election: &str) -> String {
    let mut json: Value = serde_json::from_str(election).unwrap();
    json["mayor"]["election"]["year"] = year.into();
    json.to_string()
}

// A profile with these items in the Forge, as the ID and the start.
fn forging(items: &[(&str, u64)]) -> Value {
    let slots = (items.iter().zip(1..)).map(|((id, start), slot): (_, u32)| {
        let entry = json!({
            "type": "FORGING",
            "id": id,
            "startTime": start * 1000,
            "slot": slot,
            "notified": false,
        });
        (slot.to_string(), entry)
    });
    json!({
        "forge": {"forge_processes": {"forge_1": Value::Object(slots.collect())}},
        "skill_tree": {"nodes": {"mining": {"mining_speed": 50}}},
    })
}

fn with_quick_forge(level: u64, mut member: Value) -> Value {
    member["skill_tree"]["nodes"]["mining"]["quick_forge"] = level.into();
    member
}

// The line in the game, and the text in the bridge channel. None stands for no answer about the
// election.
fn shown_for(asks: Event, member: &Value, election: Option<&str>) -> (String, String) {
    let start = settings().with_wall_start(unix_time(NOW - 3));
    let kept = seen_members(&[(STEVE, "Steve", NOW), (POLARBLUNK, "PolarBlunk", NOW)]);
    let (mut core, now) = settled_core_with((start, kept));
    let mut actions = core.handle(asks, now);
    for (fetch, status, body) in [
        (
            Fetch::Election,
            if election.is_some() { 200 } else { 503 },
            election.unwrap_or_default(),
        ),
        (
            Fetch::UuidOfName("polarblunk".into()),
            200,
            MOJANG_POLARBLUNK,
        ),
        (
            Fetch::Profiles(POLARBLUNK),
            200,
            &polarblunk_profiles(member.clone()),
        ),
    ] {
        if actions.contains(&Action::Fetch(fetch.clone())) {
            let event = fetched_with_limit(fetch, status, body, None);
            actions.extend(core.handle(event, now));
        }
    }
    told(shown_over_time(&mut core, actions, now))
}

fn game_line(member: &Value, election: Option<&str>) -> String {
    let asks = line("Guild > [VIP] Steve [Member]: !forge PolarBlunk");
    let (line, _) = shown_for(asks, member, election);
    line.strip_prefix("gc ").unwrap().into()
}

// Without Molten Forge, a Refined Mithril takes 6 hours, and this one started 2 hours ago.
#[test]
fn quick_forge_makes_an_item_ready_sooner() {
    let member = || forging(&[("REFINED_MITHRIL", NOW - 2 * HOUR)]);
    for (label, member, left) in [
        ("without the perk", member(), "4h"),
        ("level 0", with_quick_forge(0, member()), "4h"),
        // 10.5% of 21,600 seconds is 2,268, 19.5% is 4,212, and 30% is 6,480.
        ("level 1", with_quick_forge(1, member()), "3h 22m"),
        ("level 19", with_quick_forge(19, member()), "2h 49m"),
        ("level 20", with_quick_forge(20, member()), "2h 12m"),
    ] {
        assert_eq!(
            game_line(&member, Some(ELECTION)),
            format!("PolarBlunk (Apple) forge, Refined Mithril in {left}"),
            "{label}"
        );
    }
}

#[test]
fn quick_forge_counts_in_the_skill_tree_slot_in_use() {
    let mut member = with_quick_forge(1, forging(&[("REFINED_MITHRIL", NOW - 2 * HOUR)]));
    member["skill_tree"]["nodes"]["mining_2"] = json!({"quick_forge": 20});
    for (slot, left) in [(1, "3h 22m"), (2, "2h 12m"), (3, "4h")] {
        member["skill_tree"]["selected_skill_tree_slot"] = json!({"mining": slot});
        assert_eq!(
            game_line(&member, Some(ELECTION)),
            format!("PolarBlunk (Apple) forge, Refined Mithril in {left}"),
            "{slot}"
        );
    }
}

// The perk takes 6 hours to 4.5, and with Quick Forge 20 to 3 hours and 9 minutes.
#[test]
fn molten_forge_counts_for_an_item_that_started_in_the_term() {
    let at = |start| forging(&[("REFINED_MITHRIL", start)]);
    let recent = at(NOW - 2 * HOUR);
    // A Mammoth takes 7 days.
    let old = |start| forging(&[("MAMMOTH", start)]);
    let mayor = molten_forge("mayor");
    let before = won_in(531, &mayor);
    for (label, member, election, expected) in [
        (
            "no perk",
            recent.clone(),
            Some(ELECTION),
            "Refined Mithril in 4h",
        ),
        (
            "the mayor",
            recent.clone(),
            Some(mayor.as_str()),
            "Refined Mithril in 2h 30m",
        ),
        (
            "the minister",
            recent.clone(),
            Some(&molten_forge("minister")),
            "Refined Mithril in 2h 30m",
        ),
        (
            "both perks",
            with_quick_forge(20, recent.clone()),
            Some(&mayor),
            "Refined Mithril in 1h 9m",
        ),
        (
            "the first second of the term",
            old(TERM),
            Some(&mayor),
            "Mammoth in 1d 2h",
        ),
        (
            "an earlier term",
            old(TERM - 1),
            Some(&mayor),
            "Mammoth in at most 2d 19h",
        ),
        (
            "an earlier term than one without the perk",
            old(TERM - 1),
            Some(ELECTION),
            "Mammoth in at most 2d 19h",
        ),
        (
            "Hypixel still names the last mayor",
            recent.clone(),
            Some(&before),
            "Refined Mithril in at most 4h",
        ),
        (
            "no answer about the election",
            recent.clone(),
            None,
            "Refined Mithril in at most 4h",
        ),
        // Jerry has the perks of another mayor for 6 hours each.
        (
            "Jerry",
            recent.clone(),
            Some(&won_in(532, OPEN_ELECTION)),
            "Refined Mithril in at most 4h",
        ),
        // It is ready without any perk too.
        (
            "an old item that is ready",
            old(NOW - 168 * HOUR),
            None,
            "Mammoth ready",
        ),
    ] {
        assert_eq!(
            game_line(&member, election),
            format!("PolarBlunk (Apple) forge, {expected}"),
            "{label}"
        );
    }
}

#[test]
fn a_profile_from_before_the_skill_tree_slots_counts_without_quick_forge() {
    let mut member = forging(&[
        ("REFINED_MITHRIL", NOW - 2 * HOUR),
        ("REFINED_DIAMOND", NOW - 8 * HOUR),
    ]);
    member["mining_core"] = json!({"nodes": {"forge_time": 20}});
    member["skill_tree"] = json!(null);
    assert_eq!(
        game_line(&member, Some(ELECTION)),
        "PolarBlunk (Apple) forge, Refined Diamond ready, Refined Mithril in at most 4h"
    );
}

#[test]
fn forge_lists_the_soonest_item_first_and_one_without_a_known_time_last() {
    let member = forging(&[
        ("NEW_DRILL_9", NOW - 3 * HOUR),
        // 3 days.
        ("MOLE", NOW - HOUR),
        // 30 hours.
        ("DRILL_ENGINE", NOW - 3 * HOUR),
        // 20 hours.
        ("PERFECT_JASPER_GEM", NOW - 20 * HOUR),
    ]);
    for asks in from_both("!forge PolarBlunk") {
        assert_eq!(
            shown_for(asks, &member, Some(ELECTION)),
            (
                "gc PolarBlunk (Apple) forge, Perfect Jasper Gemstone ready, Drill Motor in 1d 3h, \
                 Mole in 2d 23h, New Drill 9 started 3h ago"
                    .into(),
                format!(
                    "**PolarBlunk** (Apple) forge\n\
                     Perfect Jasper Gemstone **ready**\n\
                     Drill Motor <t:{0}:R>, <t:{0}:t>\n\
                     Mole <t:{1}:R>, <t:{1}:t>\n\
                     New Drill 9 started <t:{2}:R>",
                    NOW + 27 * HOUR,
                    NOW + 71 * HOUR,
                    NOW - 3 * HOUR
                )
            )
        );
    }
}

#[test]
fn a_time_that_can_come_sooner_says_so_in_the_bridge_channel() {
    let member = forging(&[("REFINED_MITHRIL", NOW - 2 * HOUR)]);
    let (_, post) = shown_for(discord("Alice", "!forge PolarBlunk"), &member, None);
    let ready = NOW + 4 * HOUR;
    assert_eq!(
        post,
        format!(
            "**PolarBlunk** (Apple) forge\nRefined Mithril <t:{ready}:R>, <t:{ready}:t> at the latest"
        )
    );
}

// The Forge has at most 7 slots.
#[test]
fn a_full_forge_shows_as_many_items_as_fit_in_the_game_and_all_in_the_bridge_channel() {
    let member = forging(&[("PERFECT_AQUAMARINE_GEM", NOW - 90 * 60); 7]);
    let (line, post) = shown_for(discord("Alice", "!forge PolarBlunk"), &member, None);
    let one = "Perfect Aquamarine Gemstone in at most 18h 30m";
    assert_eq!(
        line,
        format!("gc PolarBlunk (Apple) forge, {one}, {one}, {one}, and 4 more")
    );
    assert_eq!(post.matches("Perfect Aquamarine Gemstone").count(), 7);
}

#[test]
fn an_empty_forge_and_a_player_without_one_get_a_sentence() {
    let empty = "PolarBlunk (Apple) has nothing in the Forge.";
    for (member, expected) in [
        (forging(&[]), empty),
        (json!({"forge": {}}), empty),
        (json!({}), "No Forge items found for PolarBlunk (Apple)."),
    ] {
        assert_eq!(game_line(&member, Some(ELECTION)), expected);
    }
}

#[test]
fn forge_asks_about_the_election_once_for_5_minutes_and_not_without_an_api_key() {
    let asks = |user| super::lookups::prefix_from(user, "!forge PolarBlunk");
    let reads = |actions: &[Action]| {
        (actions.iter())
            .filter(|action| **action == Action::Fetch(Fetch::Election))
            .count()
    };
    let (mut core, now) = settled_core();
    assert_eq!(reads(&core.handle(asks(1), now)), 1);
    assert_eq!(reads(&core.handle(asks(2), now)), 0);
    let answered = core.handle(fetched_with_limit(Fetch::Election, 503, "", None), now);
    let name = Action::Fetch(Fetch::UuidOfName("polarblunk".into()));
    assert!(answered.contains(&name), "{answered:?}");
    // After a failed read, the next one waits for 60 seconds.
    let at = |seconds| now + Duration::from_secs(seconds);
    assert_eq!(reads(&core.handle(asks(3), at(59))), 0);
    assert_eq!(reads(&core.handle(asks(4), at(60))), 1);
    core.handle(fetched(Fetch::Election, ELECTION), at(60));
    assert_eq!(reads(&core.handle(asks(5), at(359))), 0);
    let (mut core, now) = settled_core_with(settings().with_lookups(false));
    let refused = core.handle(asks(1), now);
    assert_eq!(reads(&refused), 0);
    assert_eq!(
        super::lookups::answers(&mut core, refused, now),
        [gc(
            "Lookups need a Hypixel key. The person who hosts the bridge can set one."
        )]
    );
}
