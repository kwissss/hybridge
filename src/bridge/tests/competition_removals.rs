use super::competition_standings::signed_up;
use super::competition_world::{World, november, refusal};
use super::panel::{panel_of, panel_press, rows, text};
use super::setting_entries::audits;
use super::*;
use crate::bridge::components::{COMPONENTS, component_count};

const PAGE: &str = "competitions";
const RULE: &str = "A removed player is off the standings and can't sign up again.";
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
            "Competition Winter Rush · Members › Competitions\n**Before:** Alex signed up\n\
             **After:** Alex removed"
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
    assert!(card.sections[2].starts_with("🥇 **Bob** · 1\n-# "));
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
    assert_eq!(world.stored()[0].sign_ups, [].into());
    // Nobody is signed up, and the page still leads to the removed player.
    let opened = world.open(PAGE);
    assert_eq!(rows(panel_of(&opened))[0], ["Change", "Players", "Cancel"]);
    let back = submit(&mut world, "readmitted", "Alex");
    assert_eq!(
        audits(&back),
        [
            "Competition Winter Rush · Members › Competitions\n**Before:** Alex removed\n\
             **After:** Alex can sign up again"
        ]
    );
    let opened = world.open(PAGE);
    assert_eq!(rows(panel_of(&opened))[0], ["Change", "Cancel"]);
    let line = world.in_game("Alex", "!comp join");
    assert!(
        line.starts_with("Alex signed up for Winter Rush."),
        "{line}"
    );
}

#[test]
fn a_name_that_is_not_in_the_competition_changes_nothing() {
    let mut world = signed_up("removals-unknown", &["Alex"]);
    let before = world.stored();
    let refused = submit(&mut world, "removed", "B_ob");
    let unknown = "**Settings**\nNobody named B\\_ob is signed up. Check the spelling.";
    assert_eq!(refusal(&refused).unwrap(), unknown);
    let refused = submit(&mut world, "readmitted", "Alex");
    let unknown = "**Settings**\nNobody named Alex was removed. Check the spelling.";
    assert_eq!(refusal(&refused).unwrap(), unknown);
    assert_eq!(world.stored(), before);
}

#[test]
fn the_page_of_five_competitions_with_players_fits_in_a_message() {
    let first = |place: u64| wall(0) + Duration::from_secs(place * 86_400);
    let competitions = (1..=5).map(|id| Competition {
        id,
        name: format!("Rush {id}"),
        first: first(id),
        last: first(id),
        first_set: wall(0),
        stage: Stage::Planned,
        sign_ups: [ALEX, BOB].into(),
        removed_players: [CARL].into(),
        card: None,
        post_due: false,
        line_due: None,
        standings: vec![],
        unread: 0,
    });
    let (mut core, now) = settled_core_with((
        super::coleweight_rounds::leaderboards_on(),
        Kept {
            competitions: competitions.collect(),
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
