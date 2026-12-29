// The stored names while the bridge account is connected but outside its guild. It sees no member
// leave there, so the member list can still show a player who left the guild since.
use super::account_leaves::KICKED;
use super::invitations::OUTSIDE_GUILD;
use super::join_link_endings::nobody_waits;
use super::join_links::{links_saved, names_saved, searches, steve_waits};
use super::join_reads::{HOUR, World, auto_link, known};
use super::player_links::{found, link};
use super::*;

const NOTHING: [&[Link]; 0] = [];

// How Hypixel shows that the account is outside a guild.
#[derive(Debug, Clone, Copy)]
enum Shown {
    Kick,
    RefusedList,
}

const BOTH: [Shown; 2] = [Shown::Kick, Shown::RefusedList];

// The event makes the member list go out, and Hypixel has not answered it yet.
fn asks_for_the_list(world: &mut World, event: Event) {
    let actions = world.handle(event);
    let actions = shown_over_time(&mut world.core, actions, world.now);
    world.now += Duration::from_secs(5);
    let asks = Action::SendInGame("g members".into());
    assert!(actions.contains(&asks), "{actions:?}");
}

// The read of the guild from the login goes out, and its wait for an answer ends, so it takes no
// line of a later answer.
fn login_reads_end(world: &mut World) {
    world.passes(5);
    world.now += Duration::from_secs(60);
}

// Steve's join line named no rank, so the bridge reads the list for it.
fn asks_for_steves_rank(world: &mut World) {
    login_reads_end(world);
    asks_for_the_list(world, Event::Tick);
}

fn comes_back(world: &mut World) {
    login_reads_end(world);
    world.handle(Event::Tick);
    asks_for_the_list(world, line(ACCOUNT_JOINED));
}

fn goes_outside(world: &mut World, shown: Shown) {
    let actions = match shown {
        Shown::Kick => world.handle(line(KICKED)),
        Shown::RefusedList => {
            asks_for_steves_rank(world);
            world.handle(line(OUTSIDE_GUILD))
        }
    };
    let outside = Action::SetAccountState(AccountState::OutsideGuild);
    assert!(actions.contains(&outside), "{actions:?}");
}

#[test]
fn outside_the_guild_no_search_goes_out_and_a_new_server_member_gets_no_link() {
    for shown in BOTH {
        let mut world = steve_waits();
        goes_outside(&mut world, shown);
        let later = world.passes(2 * HOUR);
        assert_eq!(searches(&later), Vec::<&str>::new(), "{shown:?}");
        assert_eq!(names_saved(&later), None, "{shown:?}");
        nobody_waits(&mut world);
    }
}

#[test]
fn a_search_that_runs_while_the_account_goes_outside_links_nobody() {
    for shown in BOTH {
        let mut world = World::new((auto_link(), known()));
        world.joins("Steve");
        assert_eq!(searches(&world.profile(STEVE, Some("steve"))), ["steve"]);
        goes_outside(&mut world, shown);
        let answered = world.handle(found("steve", Some(9)));
        assert_eq!(links_saved(&answered), NOTHING, "{shown:?}");
        assert_eq!(names_saved(&answered), None, "{shown:?}");
    }
}

#[test]
fn the_first_list_back_in_the_guild_searches_for_a_member_and_removes_the_name_of_one_who_left() {
    for shown in BOTH {
        for (listed, searched) in [
            (&["Quill", "Steve"][..], &["steve"][..]),
            (&["Quill"][..], &[][..]),
        ] {
            let mut world = steve_waits();
            goes_outside(&mut world, shown);
            comes_back(&mut world);
            let actions = world.lists(listed);
            assert_eq!(searches(&actions), searched, "{shown:?}");
            if searched.is_empty() {
                assert_eq!(names_saved(&actions), Some(&[][..]), "{shown:?}");
                nobody_waits(&mut world);
            } else {
                let linked = world.handle(found("steve", Some(9)));
                assert_eq!(links_saved(&linked), [[link(9, "Steve")]], "{shown:?}");
            }
        }
    }
}

// Hypixel can show the kick before the answer to a list that went out earlier.
#[test]
fn a_list_from_before_the_kick_starts_no_search_and_the_next_one_does() {
    let mut world = steve_waits();
    asks_for_steves_rank(&mut world);
    goes_outside(&mut world, Shown::Kick);
    let mut actions = world.lists(&["Quill", "Steve"]);
    actions.extend(world.passes(2 * HOUR));
    assert_eq!(searches(&actions), Vec::<&str>::new());
    nobody_waits(&mut world);
    comes_back(&mut world);
    assert_eq!(searches(&world.lists(&["Quill", "Steve"])), ["steve"]);
}
