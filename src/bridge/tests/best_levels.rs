use super::auto_accept::auto_accept;
use super::auto_links::MOJANG_POLARBLUNK;
use super::auto_rank_runs::{logged_in, on, read};
use super::auto_ranks::{profile, rule};
use super::join_requests::{NO_STATS, NOT_BANNED, READ, polarblunk_request, request_post};
use super::lookups::{answers, prefix_from};
use super::*;

// Written by hand in the shape of Hypixel's profiles endpoint: the player last played a new
// profile, and their best one is neither the first nor the last.
fn new_profile_selected(uuid: PlayerUuid) -> String {
    format!(
        r#"{{"success":true,"profiles":[
            {{"cute_name":"Lime","selected":true,"members":{{"{uuid}":{{"leveling":{{"experience":1250}}}}}}}},
            {{"cute_name":"Apple","selected":false,"members":{{"{uuid}":{{"leveling":{{"experience":53923}}}}}}}},
            {{"cute_name":"Coconut","selected":false,"members":{{"{uuid}":{{"leveling":{{"experience":28567}}}}}}}}]}}"#
    )
}

// PolarBlunk asks to join, and Hypixel answers with these profiles.
pub(super) fn polarblunk_asks(start: impl Start, profiles: &str) -> Vec<Action> {
    let (mut core, now) = connected_core_with(start);
    core.handle(polarblunk_request(), now);
    let mojang = fetched(Fetch::UuidOfName("polarblunk".into()), MOJANG_POLARBLUNK);
    core.handle(mojang, now);
    let hypixel = fetched(Fetch::Profiles(POLARBLUNK), profiles);
    untagged(core.handle(hypixel, now))
}

#[test]
fn auto_accept_takes_a_player_whose_best_profile_has_the_minimum_level() {
    assert_eq!(
        polarblunk_asks(auto_accept(539), &new_profile_selected(POLARBLUNK)),
        [Action::SendInGame("g accept PolarBlunk".into())]
    );
}

#[test]
fn the_join_request_card_shows_the_level_of_the_best_profile() {
    let facts = [
        "🔗 Linked to <@9>.",
        NOT_BANNED,
        "📈 SkyBlock level 539.",
        NO_STATS,
        READ,
    ];
    let card = request_post("PolarBlunk", &facts, "", true);
    let (settings, kept) = auto_accept(0);
    assert_eq!(
        polarblunk_asks(
            (settings.with_auto_accept(false), kept),
            &new_profile_selected(POLARBLUNK)
        ),
        [known(card, POLARBLUNK)]
    );
}

#[test]
fn a_deleted_profile_with_a_higher_level_does_not_count() {
    let deleted =
        r#""leveling":{"experience":53923},"profile":{"deletion_notice":{"timestamp":1}}"#;
    let profiles =
        new_profile_selected(POLARBLUNK).replace(r#""leveling":{"experience":53923}"#, deleted);
    assert!(profiles.contains("deletion_notice"));
    let facts = [
        "🔗 Linked to <@9>.",
        NOT_BANNED,
        "📈 SkyBlock level 285.",
        NO_STATS,
        READ,
    ];
    let note = "Auto-accept didn't take this player, because their SkyBlock level is 285, below the minimum of 286.";
    let card = request_post("PolarBlunk", &facts, note, true);
    assert_eq!(
        polarblunk_asks(auto_accept(286), &profiles),
        [known(card, POLARBLUNK)]
    );
}

#[test]
fn level_still_answers_with_the_selected_profile() {
    let (mut core, now) = settled_core();
    core.handle(prefix_from(7, "!level polarblunk"), now);
    let mojang = fetched(Fetch::UuidOfName("polarblunk".into()), MOJANG_POLARBLUNK);
    core.handle(mojang, now);
    let hypixel = fetched(
        Fetch::Profiles(POLARBLUNK),
        &new_profile_selected(POLARBLUNK),
    );
    let actions = core.handle(hypixel, now);
    assert_eq!(
        answers(&mut core, actions, now),
        [gc(
            "SkyBlock level for PolarBlunk (Lime): 12 | Total XP: 1,250 | XP for level 13: 50"
        )]
    );
}

#[test]
fn an_automatic_rank_rule_promotes_a_member_by_the_level_of_the_best_profile() {
    let rules = vec![
        rule("Member", None, None, None),
        rule("Elite", None, None, Some(539)),
    ];
    let (mut core, now, started) = logged_in(on(rules));
    let (later, _) = read(&mut core, started, now);
    let alex = fetched(Fetch::Profiles(ALEX), &new_profile_selected(ALEX));
    let bob = fetched(Fetch::Profiles(BOB), &profile(BOB, 1250));
    let mut actions = core.handle(alex, later);
    actions.extend(core.handle(bob, later));
    assert_eq!(
        sends_over_time(&mut core, actions, later),
        [Action::SendInGame("g setrank Alex Elite".into())]
    );
}
