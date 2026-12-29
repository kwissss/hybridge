// What ends the wait for the server member whom a joined player's Hypixel profile named, and the
// work that is on its way then.
use super::accounts::forcelink;
use super::bans::ban;
use super::join_links::{
    joined_server, links_saved, names_saved, restarted, searches, steve_waits, stored,
};
use super::join_reads::{DAY, HOUR, World, auto_link, known};
use super::panel::{open, panel_press};
use super::player_links::{found, link, mojang};
use super::*;

const NOTHING: [&[Link]; 0] = [];

// The account comes to the server, and the bridge links nobody to it.
pub(super) fn nobody_waits(world: &mut World) {
    let came = world.handle(joined_server(SERVER, 9, "steve"));
    assert_eq!(links_saved(&came), NOTHING);
    assert_eq!(searches(&world.passes(2 * HOUR)), Vec::<&str>::new());
}

fn resets(world: &mut World) -> Vec<Action> {
    open(&mut world.core, world.now);
    world.handle(panel_press("area:roles", &[], "b1"));
    world.handle(panel_press("reset:roles", &[], "b2"));
    world.handle(panel_press("confirm_reset:roles", &[], "b3"))
}

fn steve_reads() -> World {
    let mut world = World::new((auto_link(), known()));
    world.joins("Steve");
    world
}

#[test]
fn a_name_goes_seven_days_after_the_join() {
    let mut world = steve_waits();
    let before = world.passes(7 * DAY - 600);
    assert_eq!(names_saved(&before), None);
    assert_eq!(names_saved(&world.passes(600)), Some(&[][..]));
    nobody_waits(&mut world);
}

#[test]
fn a_name_whose_seven_days_ended_while_the_bridge_was_off_goes_at_the_start() {
    let mut core = core_from((
        auto_link(),
        Kept {
            join_links: vec![
                stored(STEVE, "steve", wall(0)),
                stored(ALEX, "alex", wall(DAY)),
            ],
            ..known()
        },
    ));
    let first = core.handle(Event::Tick, Instant::now() + Duration::from_secs(1));
    let alex = [stored(ALEX, "alex", wall(DAY))];
    assert_eq!(names_saved(&first), Some(&alex[..]));
}

#[test]
fn a_name_goes_when_the_player_gets_another_link() {
    let mut world = steve_waits();
    let linked = world.handle(forcelink(3, &[ADMIN_ROLE], "5", "Steve"));
    assert_eq!(links_saved(&linked), [[link(5, "Steve")]]);
    assert_eq!(names_saved(&linked), Some(&[][..]));
    nobody_waits(&mut world);
}

#[test]
fn a_link_during_the_read_stores_no_name() {
    let mut world = steve_reads();
    world.handle(forcelink(3, &[ADMIN_ROLE], "5", "Steve"));
    world.handle(slash("unlink", 5, "t1"));
    let read = world.profile(STEVE, Some("steve"));
    assert_eq!(names_saved(&read), None);
    nobody_waits(&mut world);
}

#[test]
fn a_name_goes_when_the_player_leaves_the_guild() {
    for gone in [
        "[VIP] Steve left the guild!",
        "[VIP] Steve was kicked from the guild by [VIP] Quill!",
    ] {
        let mut world = steve_waits();
        assert_eq!(names_saved(&world.handle(line(gone))), Some(&[][..]));
        nobody_waits(&mut world);
    }
}

// A player who joins left before, so the bridge missed that line.
#[test]
fn a_name_from_an_earlier_join_goes_at_the_next_one() {
    let mut world = steve_waits();
    world.passes(4 * HOUR);
    assert_eq!(names_saved(&world.joins("Steve")), Some(&[][..]));
    let read = world.profile(STEVE, Some("newer"));
    let name = [stored(STEVE, "newer", wall(2 + 4 * HOUR + 7 * DAY))];
    assert_eq!(names_saved(&read), Some(&name[..]));
}

#[test]
fn a_player_who_leaves_during_the_read_gets_no_stored_name() {
    let mut world = steve_reads();
    world.leaves("Steve");
    let read = world.profile(STEVE, Some("steve"));
    assert_eq!(names_saved(&read), None);
    nobody_waits(&mut world);
}

#[test]
fn a_name_goes_when_the_first_list_shows_that_the_player_left() {
    let mut world = restarted(auto_link(), known());
    let listed = world.lists(&["Quill"]);
    assert_eq!(names_saved(&listed), Some(&[][..]));
    assert_eq!(searches(&listed), Vec::<&str>::new());
    nobody_waits(&mut world);
}

// The unknown name can be Steve's new one until Mojang answers.
#[test]
fn a_name_waits_while_the_first_list_names_a_player_whom_the_bridge_does_not_know() {
    let mut world = restarted(auto_link(), known());
    let listed = world.lists(&["Quill", "Newt"]);
    assert_eq!(names_saved(&listed), None);
    assert_eq!(searches(&listed), Vec::<&str>::new());
    let came = world.handle(joined_server(SERVER, 9, "steve"));
    assert_eq!(links_saved(&came), NOTHING);
    assert_eq!(names_saved(&world.handle(mojang("Newt"))), Some(&[][..]));
}

#[test]
fn a_banned_player_with_a_stored_name_gets_no_link() {
    let mut world = restarted(
        auto_link(),
        Kept {
            bans: vec![ban("griefing", None)],
            ..known()
        },
    );
    let listed = world.lists(&["Quill", "Steve"]);
    assert_eq!(searches(&listed), Vec::<&str>::new());
    nobody_waits(&mut world);
}

#[test]
fn the_names_go_when_the_setting_goes_off_by_its_switch_or_a_reset() {
    for by_switch in [true, false] {
        let mut world = steve_waits();
        let off = match by_switch {
            true => world.switch(),
            false => resets(&mut world),
        };
        assert_eq!(names_saved(&off), Some(&[][..]));
        nobody_waits(&mut world);
        // On again, the setting finds no old name.
        assert_eq!(names_saved(&world.switch()), None);
        nobody_waits(&mut world);
    }
}

#[test]
fn a_start_with_the_setting_off_removes_the_names() {
    let mut core = core_from(Kept {
        join_links: vec![stored(STEVE, "steve", wall(DAY))],
        ..known()
    });
    let first = core.handle(Event::Tick, Instant::now() + Duration::from_secs(1));
    assert_eq!(names_saved(&first), Some(&[][..]));
}

#[test]
fn the_setting_going_off_during_a_read_ends_it_also_when_it_is_on_again_before_the_answer() {
    for on_again in [false, true] {
        let mut world = steve_reads();
        world.switch();
        if on_again {
            world.switch();
        }
        let read = world.profile(STEVE, Some("steve"));
        assert_eq!(names_saved(&read), None);
        assert_eq!(searches(&read), Vec::<&str>::new());
        nobody_waits(&mut world);
    }
}

#[test]
fn the_setting_going_off_during_a_search_ends_it_also_when_it_is_on_again_before_the_answer() {
    for on_again in [false, true] {
        let mut world = steve_reads();
        world.profile(STEVE, Some("steve"));
        world.joins("Alex");
        // This name waits for the running search.
        assert_eq!(
            searches(&world.profile(ALEX, Some("alex"))),
            Vec::<&str>::new()
        );
        world.switch();
        if on_again {
            world.switch();
        }
        let answered = world.handle(found("steve", Some(9)));
        assert_eq!(links_saved(&answered), NOTHING);
        assert_eq!(searches(&answered), Vec::<&str>::new());
        nobody_waits(&mut world);
    }
}

// Discord can also answer the search with an account that got a link during the search.
#[test]
fn a_link_that_the_account_gets_during_the_search_ends_the_wait() {
    let mut world = steve_reads();
    world.profile(STEVE, Some("steve"));
    world.handle(forcelink(3, &[ADMIN_ROLE], "9", "Alex"));
    let answered = world.handle(found("steve", Some(9)));
    assert_eq!(links_saved(&answered), NOTHING);
    assert_eq!(names_saved(&answered), Some(&[][..]));
}

// The answer of the search that ended can also name an account for a player who joined since.
#[test]
fn a_join_after_the_setting_went_off_and_on_waits_for_a_search_of_its_own() {
    let mut world = steve_reads();
    world.profile(STEVE, Some("steve"));
    world.switch();
    world.switch();
    world.leaves("Steve");
    assert_eq!(searches(&world.joins("Steve")), Vec::<&str>::new());
    let old = world.handle(found("steve", Some(8)));
    assert_eq!(links_saved(&old), NOTHING);
    assert_eq!(searches(&old), ["steve"]);
    let new = world.handle(found("steve", Some(9)));
    assert_eq!(links_saved(&new), [[link(9, "Steve")]]);
}
