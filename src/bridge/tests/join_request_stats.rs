use super::auto_accept::auto_accept;
use super::best_levels::polarblunk_asks;
use super::join_requests::{NOT_BANNED, READ, polarblunk_request, request_post};
use super::player_links::MOJANG_POLARBLUNK;
use super::skyblock_lookups::HYPIXEL_MEMBER_PROFILES;
use super::*;

// From the recorded Apple profile, whose levels skyblock_lookups.rs also expects of /skills,
// /catacombs, and /slayer.
const LEVEL: &str = "📈 SkyBlock level 552.";
const STATS: &str = "Skill average 55.7 · Catacombs 40 · Slayers 9/9/8/8/6/5";

fn without_auto_accept() -> (Settings, Kept) {
    let (settings, kept) = auto_accept(0);
    (settings.with_auto_accept(false), kept)
}

// The card of PolarBlunk's request, with these lines under the link and the ban.
fn card(facts: &[&str], note: &str) -> Action {
    let facts = [&["🔗 Linked to <@9>.", NOT_BANNED], facts].concat();
    known(request_post("PolarBlunk", &facts, note, true), POLARBLUNK)
}

#[test]
fn the_card_shows_skills_catacombs_and_slayers_under_the_level() {
    assert_eq!(
        polarblunk_asks(without_auto_accept(), HYPIXEL_MEMBER_PROFILES),
        [card(&[LEVEL, STATS, READ], "")]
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
    let stats = "Catacombs 40 · Slayers 9/9/8/8/6/5";
    assert_eq!(
        polarblunk_asks(without_auto_accept(), &skills_off),
        [card(&[LEVEL, stats, READ], "")]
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
        [card(&[LEVEL, STATS, READ], "")]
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
        [card(&[LEVEL, STATS, READ], "")]
    );
}

#[test]
fn the_card_shows_the_line_when_auto_accept_did_not_take_the_player() {
    let low = "Auto-accept didn't take this player, because their SkyBlock level is 552, below the minimum of 553.";
    assert_eq!(
        polarblunk_asks(auto_accept(553), HYPIXEL_MEMBER_PROFILES),
        [card(&[LEVEL, STATS, READ], low)]
    );
    let (settings, _) = auto_accept(0);
    let no_link =
        "Auto-accept didn't take this player, because they have no linked Discord account.";
    let facts = [
        "🔗 Not linked to a Discord account.",
        NOT_BANNED,
        LEVEL,
        STATS,
        READ,
    ];
    assert_eq!(
        polarblunk_asks(settings, HYPIXEL_MEMBER_PROFILES),
        [known(
            request_post("PolarBlunk", &facts, no_link, true),
            POLARBLUNK
        )]
    );
}

#[test]
fn the_card_has_no_line_without_a_level() {
    let refused = |text: &str| format!("📈 Couldn't check the SkyBlock level. {text}");
    let failed = refused("The Hypixel API is not available. Try again later.");
    assert_eq!(
        polarblunk_asks(without_auto_accept(), "no JSON"),
        [card(&[&failed], "")]
    );
    let no_profile = refused("PolarBlunk has no SkyBlock profile.");
    assert_eq!(
        polarblunk_asks(without_auto_accept(), r#"{"success":true,"profiles":null}"#),
        [card(&[&no_profile, READ], "")]
    );
    let (settings, kept) = without_auto_accept();
    let (mut core, now) = connected_core_with((settings.with_lookups(false), kept));
    core.handle(polarblunk_request(), now);
    let mojang = fetched(Fetch::UuidOfName("polarblunk".into()), MOJANG_POLARBLUNK);
    assert_eq!(
        untagged(without_saves(core.handle(mojang, now))),
        [card(&[], "")],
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
    assert!(untagged(actions).contains(&card(&[LEVEL, STATS, READ], "")));
}
