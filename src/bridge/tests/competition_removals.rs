use super::competition_standings::signed_up;
use super::competition_world::{Shows, World, november, refusal};
use super::panel::{panel_of, panel_press, rows, text};
use super::setting_entries::audits;
use super::*;
use crate::bridge::components::{COMPONENTS, component_count};

const PAGE: &str = "competitions";
const RULE: &str = "A removed player is off the standings and can't sign up. Letting them back also \
                    brings back their sign-up.";
const REFUSED: &str = "Alex was removed from Winter Rush. Ask an admin to change that.";

fn control(world: &World, action: &str) -> String {
    format!("{PAGE}:{action}:{}", world.stored()[0].id)
}

fn submit(world: &mut World, action: &str, name: &str) -> Vec<Action> {
    let control = control(world, action);
    world.on_page(PAGE, &control, &[name])
}

#[test]
fn an_admin_removes_a_player_who_cannot_sign_up_again() {
    let mut world = signed_up("removals-remove", &["Alex", "Bob"]);
    world.go_to(november(16, 0, 5));
    world.weigh(&[(ALEX, 110.0), (BOB, 101.0)]);
    world.go_to(november(17, 0, 10));
    world.forget();
    let opened = world.open(PAGE);
    assert_eq!(rows(panel_of(&opened))[0], ["Change", "Players", "Cancel"]);
    let players = control(&world, "players");
    let shown = world.handle(panel_press(&players, &[], "b1"));
    let shown = panel_of(&shown);
    assert!(text(shown).contains(&format!("**Winter Rush** has 2 players.\n{RULE}\n")));
    assert_eq!(rows(shown)[0], ["Remove a player", "Done"]);
    // The name counts in any case. The page stays at the players.
    let control = control(&world, "removed");
    let removed = world.handle(panel_press(&control, &[" alex "], "b1"));
    assert_eq!(
        audits(&removed),
        [
            "Competition Winter Rush · Members › Competitions\n**Before** · Alex signed up\n\
             **After** · Alex removed"
        ]
    );
    let shown = panel_of(&removed);
    assert!(text(shown).contains(&format!(
        "**Winter Rush** has 1 player.\n{RULE}\n-# Removed: Alex\n"
    )));
    assert_eq!(
        rows(shown)[0],
        ["Remove a player", "Let a player back", "Done"]
    );
    let done = world.handle(panel_press("competitions:keep", &[], "b1"));
    assert_eq!(rows(panel_of(&done))[0], ["Change", "Players", "Cancel"]);
    // The card in the guild channel follows.
    world.wait(5);
    let (_, card, _) = world.edits.last().unwrap();
    assert_eq!(card.sections[3], "**1** member has signed up.");
    assert!(card.sections[1].starts_with("🥇 **Bob** · 1\n-# "));
    assert_eq!(world.lines, Vec::<String>::new());
    // Neither the game nor the button lets the player back, also after a restart.
    world.start_again();
    world.wait(30);
    assert_eq!(world.in_game("Alex", "!comp join"), REFUSED);
    let id = world.stored()[0].id;
    let pressed = world.presses(&format!("competition:{id}:join"), 7);
    assert_eq!(pressed, format!("**Competition**\n{REFUSED}"));
    world.go_to(november(19, 0, 5));
    assert_eq!(world.stored()[0].standings, [(BOB, 1.0)]);
}

#[test]
fn an_admin_lets_a_removed_player_back() {
    let mut world = signed_up("removals-readmit", &["Alex"]);
    submit(&mut world, "removed", "Alex");
    assert_eq!(
        world.in_game("Alex", "!comp leave"),
        "Alex isn't signed up for Winter Rush."
    );
    let line = world.in_game("Bob", "!comp");
    assert!(line.contains("Nobody has signed up yet."), "{line}");
    // Nobody is signed up, and the page still leads to the removed player.
    let opened = world.open(PAGE);
    assert!(text(panel_of(&opened)).contains("· nobody signed up yet"));
    assert_eq!(rows(panel_of(&opened))[0], ["Change", "Players", "Cancel"]);
    let back = submit(&mut world, "readmitted", "Alex");
    assert_eq!(
        audits(&back),
        [
            "Competition Winter Rush · Members › Competitions\n**Before** · Alex removed\n\
             **After** · Alex signed up"
        ]
    );
    let opened = world.open(PAGE);
    assert!(!text(panel_of(&opened)).contains("Removed"));
    let again = world.in_game("Alex", "!comp join");
    assert_eq!(again, "Alex is already signed up for Winter Rush.");
}

#[test]
fn a_name_that_is_not_in_the_competition_changes_nothing() {
    let mut world = signed_up("removals-unknown", &["Alex"]);
    let before = world.stored();
    let refused = submit(&mut world, "removed", "B_ob");
    let unknown =
        "**Settings**\nNobody named B\\_ob is signed up or in the guild. Check the spelling.";
    assert_eq!(refusal(&refused).unwrap(), unknown);
    let refused = submit(&mut world, "readmitted", "Alex");
    let unknown = "**Settings**\nNobody named Alex was removed. Check the spelling.";
    assert_eq!(refusal(&refused).unwrap(), unknown);
    assert_eq!(world.stored(), before);
}

// A player who signs off right before the removal can't come back with the whole gain.
#[test]
fn an_admin_removes_a_guild_member_who_is_not_signed_up() {
    let mut world = signed_up("removals-left", &["Alex"]);
    world.in_game("Alex", "!comp leave");
    let removed = submit(&mut world, "removed", "alex");
    assert_eq!(
        audits(&removed),
        [
            "Competition Winter Rush · Members › Competitions\n**Before** · Alex not signed up\n\
             **After** · Alex removed"
        ]
    );
    assert_eq!(world.in_game("Alex", "!comp join"), REFUSED);
    let again = submit(&mut world, "removed", "Alex");
    let already = "**Settings**\nAlex is already removed. \"Let a player back\" undoes that.";
    assert_eq!(refusal(&again).unwrap(), already);
}

// An undone mistake signs up nobody, and brings back who was signed up, up to the result.
#[test]
fn letting_a_player_back_between_the_end_and_the_result_restores_the_state_before() {
    let mut world = signed_up("removals-undo", &["Alex", "Bob"]);
    world.go_to(november(16, 0, 5));
    world.weigh(&[(ALEX, 110.0), (BOB, 101.0), (CARL, 190.0)]);
    world.go_to(november(18, 23, 59));
    world.shows.insert(BOB, Shows::Nothing);
    world.go_to(november(19, 0, 30));
    for player in ["Alex", "Carl"] {
        submit(&mut world, "removed", player);
        submit(&mut world, "readmitted", player);
    }
    world.go_to(november(19, 1, 5));
    assert_eq!(world.stored()[0].standings, [(ALEX, 10.0), (BOB, 1.0)]);
}

#[test]
fn a_form_that_comes_after_the_competition_says_so() {
    let mut world = signed_up("removals-late", &["Alex", "Bob"]);
    let actions = ["removed", "readmitted", "changed"];
    let controls = actions.map(|action| control(&world, action));
    let gone = "**Settings**\nThis competition is over or was cancelled.";
    let refused = |world: &mut World| {
        for control in &controls {
            let answer = world.on_page(PAGE, control, &["Alex"]);
            assert_eq!(refusal(&answer).unwrap(), gone, "{control}");
        }
    };
    world.go_to(november(19, 0, 5));
    let ended = world.stored();
    refused(&mut world);
    assert_eq!(world.stored(), ended);
    assert_eq!(world.plan("Next", "2023-11-20", "2023-11-21"), None);
    let id = world.stored().iter().map(|one| one.id).max().unwrap();
    world.on_page(PAGE, &format!("{PAGE}:cancelled:{id}"), &[]);
    for action in actions {
        let answer = world.on_page(PAGE, &format!("{PAGE}:{action}:{id}"), &["Alex"]);
        assert_eq!(refusal(&answer).unwrap(), gone, "{action}");
    }
}

#[test]
fn a_new_member_whose_name_mojang_has_not_answered_yet_is_no_misspelling() {
    let mut world = signed_up("removals-pending", &["Alex"]);
    world.members.push("Dave");
    world.mojang_works = false;
    world.start_again();
    world.wait(3);
    let refused = submit(&mut world, "removed", "Dave");
    let wait = "**Settings**\nHybridge doesn't know the account of Dave yet. Try again later.";
    assert_eq!(refusal(&refused).unwrap(), wait);
}

// The card in the guild channel keeps its last state then, and the result is right.
#[test]
fn a_player_removed_between_the_end_and_the_result_is_not_in_it() {
    let mut world = signed_up("removals-end", &["Alex", "Bob"]);
    world.go_to(november(16, 0, 5));
    world.weigh(&[(ALEX, 110.0), (BOB, 101.0)]);
    world.go_to(november(18, 23, 59));
    // Without a read of Bob after the end, the result takes an hour.
    world.shows.insert(BOB, Shows::Nothing);
    world.go_to(november(19, 0, 30));
    world.forget();
    submit(&mut world, "removed", "Alex");
    world.go_to(november(19, 0, 59));
    assert_eq!(world.edits, []);
    world.go_to(november(19, 1, 5));
    assert_eq!(world.stored()[0].standings, [(BOB, 1.0)]);
}

// Alex and Bob are signed up, and Carl is removed.
fn planned(id: u64) -> Competition {
    let day = wall(0) + Duration::from_secs(id * 86_400);
    Competition {
        id,
        name: format!("Rush {id}"),
        first: day,
        last: day,
        sign_up_until: None,
        first_set: wall(0),
        stage: Stage::Planned,
        sign_ups: [ALEX, BOB].into(),
        removed_players: [CARL].into(),
        card: None,
        post_due: false,
        line_due: None,
        standings: vec![],
        unread: 0,
    }
}

// A name that a player gave up can belong to another one.
#[test]
fn a_removed_player_with_the_old_name_does_not_hide_one_who_is_signed_up() {
    let names = [(CARL, "Alex", 0), (ALEX, "Alex", 60)];
    let names = names.map(|(uuid, name, at)| PlayerName {
        uuid,
        name: name.into(),
        at: wall(at),
    });
    let (mut core, now) = settled_core_with((
        super::coleweight_rounds::leaderboards_on(),
        Kept {
            competitions: vec![planned(1)],
            player_names: names.into(),
            ..Kept::default()
        },
    ));
    let open = super::panel::member_press("open:competitions", &[], &[ADMIN_ROLE], false, "t1");
    core.handle(open, now);
    let removed = core.handle(panel_press("competitions:removed:1", &["Alex"], "b1"), now);
    let saved = removed.iter().find_map(|action| match action {
        Action::Save(Part::Competitions(CompetitionChange::Written(written))) => Some(written),
        _ => None,
    });
    assert_eq!(saved.unwrap().removed_players, [ALEX, CARL].into());
}

#[test]
fn the_page_of_five_competitions_with_players_fits_in_a_message() {
    let (mut core, now) = settled_core_with((
        super::coleweight_rounds::leaderboards_on(),
        Kept {
            competitions: (1..=5).map(planned).collect(),
            ..Kept::default()
        },
    ));
    let open = super::panel::member_press("open:competitions", &[], &[ADMIN_ROLE], false, "t1");
    core.handle(open, now);
    let shown = core.handle(panel_press("competitions:players:3", &[], "b1"), now);
    let labels: Vec<usize> = rows(panel_of(&shown)).iter().map(Vec::len).collect();
    assert_eq!(labels[..5], [3; 5]);
    assert!(component_count(panel_of(&shown)) <= COMPONENTS);
}

#[test]
fn an_admin_cannot_remove_a_member_behind_an_old_name_who_is_not_signed_up() {
    let mut world = signed_up("removals-old-name", &["Alex"]);
    world.shows_steve_by_an_old_name();
    let refused = submit(&mut world, "removed", "Steve");
    let unknown =
        "**Settings**\nNobody named Steve is signed up or in the guild. Check the spelling.";
    assert_eq!(refusal(&refused).unwrap(), unknown);
    assert_eq!(world.stored()[0].removed_players, [].into());
}
