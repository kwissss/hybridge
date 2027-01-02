use super::auto_accept::auto_accept;
use super::best_levels::polarblunk_asks;
use super::join_requests::{polarblunk_request, request_post};
use super::player_links::MOJANG_POLARBLUNK;
use super::skyblock_lookups::HYPIXEL_MEMBER_PROFILES;
use super::*;

// From the recorded Apple profile, whose levels skyblock_lookups.rs also expects of /skills.
const LEVEL: &str = "**SkyBlock level** · 552";
const AVERAGE: &str = "**Skill average** · 55.7";
const READ: &str = "-# Linked to <@9> · Updated <t:1700000002:R>";

fn without_auto_accept() -> (Settings, Kept) {
    let (settings, kept) = auto_accept(0);
    (settings.with_auto_accept(false), kept)
}

// The card of PolarBlunk's request, with these lines under its heading.
fn card(facts: &[&str]) -> Action {
    known(request_post("PolarBlunk", facts, "", true), POLARBLUNK)
}

#[test]
fn the_card_shows_the_skill_average_under_the_level() {
    assert_eq!(
        polarblunk_asks(without_auto_accept(), HYPIXEL_MEMBER_PROFILES),
        [card(&[LEVEL, AVERAGE, READ])]
    );
}

// PolarBlunk's recorded profiles after this change to the list.
fn profiles_with(change: impl FnOnce(&mut serde_json::Value)) -> String {
    let mut body: serde_json::Value = serde_json::from_str(HYPIXEL_MEMBER_PROFILES).unwrap();
    change(&mut body["profiles"]);
    body.to_string()
}

#[test]
fn the_card_leaves_out_the_skill_average_when_the_skills_api_is_off() {
    let skills_off = profiles_with(|profiles| {
        profiles[1]["members"][POLARBLUNK.as_str()]["player_data"] = serde_json::json!({});
    });
    assert_eq!(
        polarblunk_asks(without_auto_accept(), &skills_off),
        [card(&[LEVEL, READ])]
    );
}

#[test]
fn the_card_reads_the_profile_with_the_best_level_and_not_the_selected_one() {
    let new_one_selected = profiles_with(|profiles| {
        profiles[0]["selected"] = true.into();
        profiles[1]["selected"] = false.into();
    });
    assert_eq!(
        polarblunk_asks(without_auto_accept(), &new_one_selected),
        [card(&[LEVEL, AVERAGE, READ])]
    );
}

#[test]
fn the_card_reads_the_selected_profile_when_another_one_has_the_same_level() {
    let same_level = profiles_with(|profiles| {
        for profile in profiles.as_array_mut().unwrap() {
            profile["members"][POLARBLUNK.as_str()]["leveling"]["experience"] = 55299.into();
        }
    });
    assert_eq!(
        polarblunk_asks(without_auto_accept(), &same_level),
        [card(&[LEVEL, AVERAGE, READ])]
    );
}

// With a requirement, the card shows only the value that it asks for.
#[test]
fn the_card_leaves_out_the_skill_average_when_the_guild_has_a_requirement() {
    assert_eq!(
        polarblunk_asks(auto_accept(553), HYPIXEL_MEMBER_PROFILES),
        [card(&["❌ SkyBlock level 553 (has **552**)", READ])]
    );
}

#[test]
fn the_card_has_no_skill_average_without_a_level() {
    let failed =
        "**SkyBlock level** · not checked. The Hypixel API is not available. Try again later.";
    assert_eq!(
        polarblunk_asks(without_auto_accept(), "no JSON"),
        [card(&[failed, "-# Linked to <@9>"])]
    );
    assert_eq!(
        polarblunk_asks(without_auto_accept(), r#"{"success":true,"profiles":null}"#),
        [card(&["**SkyBlock level** · no SkyBlock profile", READ])]
    );
    let (settings, kept) = without_auto_accept();
    let (mut core, now) = connected_core_with((settings.with_lookups(false), kept));
    core.handle(polarblunk_request(), now);
    let mojang = fetched(Fetch::UuidOfName("polarblunk".into()), MOJANG_POLARBLUNK);
    assert_eq!(
        untagged(without_saves(core.handle(mojang, now))),
        [card(&["-# Linked to <@9>"])],
        "without a key"
    );
}

#[test]
fn the_card_takes_one_request_to_hypixel() {
    let (mut core, now) = connected_core_with(without_auto_accept());
    let mut actions = core.handle(polarblunk_request(), now);
    let mojang = fetched(Fetch::UuidOfName("polarblunk".into()), MOJANG_POLARBLUNK);
    actions.extend(core.handle(mojang, now));
    let hypixel = fetched(Fetch::Profiles(POLARBLUNK), HYPIXEL_MEMBER_PROFILES);
    actions.extend(core.handle(hypixel, now));
    actions.extend(core.handle(Event::Tick, now + Duration::from_secs(60)));
    let fetches: Vec<&Action> = actions
        .iter()
        .filter(|action| matches!(action, Action::Fetch(_)))
        .collect();
    assert_eq!(
        fetches,
        [
            &Action::Fetch(Fetch::UuidOfName("polarblunk".into())),
            &Action::Fetch(Fetch::Profiles(POLARBLUNK)),
        ]
    );
    assert!(untagged(actions).contains(&card(&[LEVEL, AVERAGE, READ])));
}
