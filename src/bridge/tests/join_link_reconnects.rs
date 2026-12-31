// The stored names after a lost connection. The member list from before a lost Minecraft connection
// can still show a player who left the guild while the bridge was away.
use super::guild_keys::{APPLICATION, sent};
use super::join_link_endings::nobody_waits;
use super::join_links::{joined_server, links_saved, names_saved, searches, steve_waits};
use super::join_reads::{HOUR, World, auto_link, known};
use super::player_links::{found, link};
use super::seen::{DISCONNECT, RECONNECT};
use super::*;

const NOTHING: [&[Link]; 0] = [];

// The bridge logs in after a minute, when no read from before waits for its answer, and asks for the
// member list, which Hypixel has not shown yet.
fn reconnects(world: &mut World) {
    world.passes(60);
    let login = world.handle(RECONNECT);
    let actions = shown_over_time(&mut world.core, login, world.now);
    world.now += Duration::from_secs(5);
    let asks = Action::SendInGame("g members".into());
    assert!(actions.contains(&asks), "{actions:?}");
}

#[test]
fn after_a_lost_connection_no_search_and_no_link_go_ahead_of_the_member_list() {
    for back in [false, true] {
        let mut world = steve_waits();
        world.handle(DISCONNECT);
        if back {
            reconnects(&mut world);
        }
        assert_eq!(searches(&world.passes(2 * HOUR)), Vec::<&str>::new());
        let came = world.handle(joined_server(SERVER, 9, "steve"));
        assert_eq!(links_saved(&came), NOTHING, "{back}");
        assert_eq!(names_saved(&came), None, "{back}");
        if !back {
            reconnects(&mut world);
        }
        let mut actions = world.lists(&["Quill", "Steve"]);
        assert_eq!(searches(&actions), ["steve"], "{back}");
        actions.extend(world.handle(found("steve", Some(9))));
        assert_eq!(links_saved(&actions), [[link(9, "Steve")]], "{back}");
    }
}

#[test]
fn the_list_after_a_lost_connection_removes_the_name_of_a_player_who_left() {
    let mut world = steve_waits();
    world.handle(DISCONNECT);
    reconnects(&mut world);
    let listed = world.lists(&["Quill"]);
    assert_eq!(names_saved(&listed), Some(&[][..]));
    nobody_waits(&mut world);
}

#[test]
fn a_search_that_runs_while_the_connection_drops_links_nobody_and_goes_out_again() {
    for answered in ["while down", "before the list", "after the list"] {
        let mut world = World::new((auto_link(), known()));
        world.joins("Steve");
        assert_eq!(searches(&world.profile(STEVE, Some("steve"))), ["steve"]);
        world.handle(DISCONNECT);
        let answer = |world: &mut World| {
            let late = world.handle(found("steve", Some(8)));
            assert_eq!(links_saved(&late), NOTHING, "{answered}");
            assert_eq!(names_saved(&late), None, "{answered}");
            late
        };
        let mut actions = Vec::new();
        if answered == "while down" {
            actions.extend(answer(&mut world));
        }
        reconnects(&mut world);
        if answered == "before the list" {
            actions.extend(answer(&mut world));
        }
        assert_eq!(searches(&actions), Vec::<&str>::new(), "{answered}");
        actions.extend(world.lists(&["Quill", "Steve"]));
        if answered == "after the list" {
            // A second search would take the answer that is still to come for its own.
            assert_eq!(searches(&actions), Vec::<&str>::new());
            actions.extend(answer(&mut world));
        }
        assert_eq!(searches(&actions), ["steve"], "{answered}");
        let linked = world.handle(found("steve", Some(9)));
        assert_eq!(links_saved(&linked), [[link(9, "Steve")]], "{answered}");
    }
}

#[test]
fn a_join_between_the_login_and_the_list_waits_for_the_list() {
    let mut world = World::new((auto_link(), known()));
    world.handle(DISCONNECT);
    reconnects(&mut world);
    let joined = world.joins("Alex");
    assert_eq!(sent(&joined), []);
    assert_eq!(searches(&joined), Vec::<&str>::new());
    let listed = world.lists(&["Quill", "Alex"]);
    assert_eq!(sent(&listed), [(Fetch::Player(ALEX), APPLICATION)]);
    assert_eq!(searches(&world.profile(ALEX, Some("alex"))), ["alex"]);
}

// The member list does not depend on Discord, and the next one can be 6 hours away.
#[test]
fn a_lost_discord_connection_does_not_hold_the_searches() {
    let mut world = steve_waits();
    world.handle(Event::Disconnected(Side::Discord));
    world.passes(60);
    let mut actions = world.handle(Event::Connected(Side::Discord));
    actions.extend(world.passes(HOUR));
    assert_eq!(searches(&actions), ["steve"]);
}
