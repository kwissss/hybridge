// The link of a player who joined the guild to the server member whom their Hypixel profile
// names, and the searches for that member while the bridge keeps the name.
use super::guild_keys::sent;
use super::join_reads::{DAY, HOUR, World, auto_link, known};
use super::old_server_answers::{leaves_old_server, starts_on_new_server};
use super::player_links::{found, found_on, id, link, mojang, named};
use super::*;

pub(super) fn searches(actions: &[Action]) -> Vec<&str> {
    (actions.iter())
        .filter_map(|action| match action {
            Action::FindMember { username, .. } => Some(username.as_str()),
            _ => None,
        })
        .collect()
}

pub(super) fn stored(uuid: PlayerUuid, username: &str, until: SystemTime) -> JoinLink {
    JoinLink {
        uuid,
        username: username.into(),
        until,
    }
}

// The rows of the last save of the stored names.
pub(super) fn names_saved(actions: &[Action]) -> Option<&[JoinLink]> {
    (actions.iter().rev()).find_map(|action| match action {
        Action::Save(Part::JoinLinks(names)) => Some(names.as_slice()),
        _ => None,
    })
}

pub(super) fn links_saved(actions: &[Action]) -> Vec<&[Link]> {
    (actions.iter())
        .filter_map(|action| match action {
            Action::Save(Part::Links(links)) => Some(links.as_slice()),
            _ => None,
        })
        .collect()
}

pub(super) fn joined_server(server: NonZeroU64, member: u64, username: &str) -> Event {
    Event::JoinedServer {
        server,
        member: id(member),
        username: username.into(),
        bot: false,
    }
}

// Steve joined 2 seconds after the wall start, and his profile named the account steve, which no
// member of the server has yet.
pub(super) fn steve_waits() -> World {
    let mut world = World::new((auto_link(), known()));
    world.joins("Steve");
    let read = world.profile(STEVE, Some("steve"));
    assert_eq!(searches(&read), ["steve"]);
    let nobody = world.handle(found("steve", None));
    assert_eq!(links_saved(&nobody), Vec::<&[Link]>::new());
    world
}

// The core after a restart with Steve's stored name, before the first member list.
pub(super) fn restarted(settings: Settings, kept: Kept) -> World {
    World::unlisted((
        settings,
        Kept {
            join_links: vec![stored(STEVE, "steve", wall(DAY))],
            ..kept
        },
    ))
}

#[test]
fn a_profile_that_names_a_server_member_makes_the_link_the_audit_entry_and_the_notice() {
    let mut world = World::new((auto_link(), known()));
    world.joins("Steve");
    let read = world.profile(STEVE, Some("Steve.D"));
    let name = [stored(STEVE, "steve.d", wall(2 + 7 * DAY))];
    assert_eq!(names_saved(&read), Some(&name[..]));
    assert_eq!(searches(&read), ["steve.d"]);

    let linked = world.handle(found("steve.d", Some(9)));
    let steve = link(9, "Steve");
    assert_eq!(links_saved(&linked), [std::slice::from_ref(&steve)]);
    assert_eq!(names_saved(&linked), Some(&[][..]));
    let notices = Action::Save(Part::LinkNotices(vec![steve.clone()]));
    assert!(linked.contains(&notices), "{linked:?}");
    let audit = log_entry(
        "🔗",
        "Account linked",
        GREEN,
        Some(STEVE),
        &[
            ("Player", "Steve"),
            ("Member", "<@9>"),
            ("By", "Auto-link"),
            (
                "Reason",
                "Steve's Hypixel profile names their Discord account.",
            ),
        ],
        2,
    );
    assert!(linked.contains(&audit), "{linked:?}");

    let spoke = world.handle(discord("Alice", "hi"));
    let noticed =
        |action: &Action| matches!(action, Action::LinkNotice { link, .. } if *link == steve);
    assert!(spoke.iter().any(noticed), "{spoke:?}");
}

// An answer that the bridge still keeps sends no request, and the rejoin counts the 7 days anew.
#[test]
fn a_kept_profile_stores_the_name_at_the_join_without_a_request() {
    let mut world = World::new((auto_link(), known()));
    world.joins("Steve");
    world.profile(STEVE, Some("steve"));
    world.leaves("Steve");
    world.passes(HOUR - 1);
    let joined = world.joins("Steve");
    assert_eq!(sent(&joined), []);
    let name = [stored(STEVE, "steve", wall(2 + HOUR - 1 + 7 * DAY))];
    assert_eq!(names_saved(&joined), Some(&name[..]));
}

#[test]
fn the_seven_days_count_from_the_join_line_and_not_from_the_answers() {
    let mut world = World::new(auto_link());
    world.joins("Steve");
    world.now += Duration::from_secs(5);
    world.handle(mojang("Steve"));
    world.now += Duration::from_secs(5);
    let read = world.profile(STEVE, Some("steve"));
    let name = [stored(STEVE, "steve", wall(2 + 7 * DAY))];
    assert_eq!(names_saved(&read), Some(&name[..]));
}

#[test]
fn a_profile_without_a_username_that_a_member_can_have_stores_nothing() {
    for name in [None, Some("steve#1234"), Some("Steve The Miner"), Some("s")] {
        let mut world = World::new((auto_link(), known()));
        world.joins("Steve");
        let mut actions = world.profile(STEVE, name);
        actions.extend(world.passes(DAY));
        assert_eq!(names_saved(&actions), None, "{name:?}");
        assert_eq!(searches(&actions), Vec::<&str>::new(), "{name:?}");
        let account = name.unwrap_or("steve");
        let came = world.handle(joined_server(SERVER, 9, account));
        assert_eq!(links_saved(&came), Vec::<&[Link]>::new(), "{name:?}");
        let tagless = world.handle(joined_server(SERVER, 9, "steve"));
        assert_eq!(links_saved(&tagless), Vec::<&[Link]>::new(), "{name:?}");
    }
}

#[test]
fn an_account_that_has_a_link_ends_the_wait_without_a_link() {
    for by_search in [true, false] {
        let mut world = World::new((
            auto_link(),
            Kept {
                links: vec![link(9, "Alex")],
                ..known()
            },
        ));
        world.joins("Steve");
        world.profile(STEVE, Some("steve"));
        let ended = match by_search {
            true => world.handle(found("steve", Some(9))),
            false => world.handle(joined_server(SERVER, 9, "steve")),
        };
        assert_eq!(links_saved(&ended), Vec::<&[Link]>::new());
        assert_eq!(names_saved(&ended), Some(&[][..]));
    }
}

#[test]
fn two_stored_players_with_one_username_get_no_link_and_both_names_go() {
    for by_search in [true, false] {
        let mut world = steve_waits();
        world.joins("Alex");
        world.profile(ALEX, Some("Steve"));
        let ended = match by_search {
            true => world.handle(found("steve", Some(9))),
            false => world.handle(joined_server(SERVER, 9, "steve")),
        };
        assert_eq!(links_saved(&ended), Vec::<&[Link]>::new());
        assert_eq!(names_saved(&ended), Some(&[][..]));
        assert_eq!(searches(&world.passes(DAY)), Vec::<&str>::new());
    }
}

#[test]
fn of_two_stored_players_with_one_username_the_one_who_stays_gets_the_link() {
    let mut world = steve_waits();
    world.joins("Alex");
    world.profile(ALEX, Some("steve"));
    world.handle(found("steve", None));
    world.leaves("Steve");
    let linked = world.handle(joined_server(SERVER, 9, "steve"));
    assert_eq!(links_saved(&linked), [[link(9, "Alex")]]);
}

#[test]
fn the_hourly_search_links_a_player_who_joins_the_server_later() {
    let mut world = steve_waits();
    let mut actions = world.passes(HOUR - 600);
    assert_eq!(searches(&actions), Vec::<&str>::new());
    actions.extend(world.passes(600));
    assert_eq!(searches(&actions), ["steve"]);
    actions.extend(world.handle(found("steve", Some(9))));
    assert_eq!(links_saved(&actions), [[link(9, "Steve")]]);
    assert_eq!(sent(&actions), []);
}

#[test]
fn the_search_after_a_start_links_a_player_who_joined_the_server_while_the_bridge_was_off() {
    let mut world = restarted(auto_link(), known());
    let early = world.passes(HOUR);
    assert_eq!(searches(&early), Vec::<&str>::new());
    // No link by a stored name goes ahead of the list either.
    let came = world.handle(joined_server(SERVER, 9, "steve"));
    assert_eq!(links_saved(&came), Vec::<&[Link]>::new());
    let mut actions = world.lists(&["Quill", "Steve"]);
    assert_eq!(searches(&actions), ["steve"]);
    actions.extend(world.handle(found("steve", Some(9))));
    assert_eq!(links_saved(&actions), [[link(9, "Steve")]]);
    assert_eq!(sent(&actions), []);
}

#[test]
fn an_account_that_joins_the_server_is_linked_at_once_unless_it_is_a_bot() {
    let mut world = steve_waits();
    let joined = |member, bot| Event::JoinedServer {
        server: SERVER,
        member: id(member),
        username: "steve".into(),
        bot,
    };
    let bot = world.handle(joined(8, true));
    assert_eq!(links_saved(&bot), Vec::<&[Link]>::new());
    assert_eq!(names_saved(&bot), None);
    let linked = world.handle(joined(9, false));
    assert_eq!(links_saved(&linked), [[link(9, "Steve")]]);
    let notices = Action::Save(Part::LinkNotices(vec![link(9, "Steve")]));
    assert!(linked.contains(&notices), "{linked:?}");
    assert_eq!(sent(&linked), []);
    // Discord named the account before the join, and the name is gone now.
    assert_eq!(searches(&world.passes(DAY)), Vec::<&str>::new());
}

#[test]
fn an_account_that_joins_another_server_is_not_linked() {
    let mut world = steve_waits();
    let elsewhere = world.handle(joined_server(OTHER_SERVER, 9, "steve"));
    assert_eq!(links_saved(&elsewhere), Vec::<&[Link]>::new());
}

#[test]
fn a_member_who_unlinked_is_linked_again_at_a_new_join() {
    let mut world = World::new((auto_link(), known()));
    world.joins("Steve");
    world.profile(STEVE, Some("steve"));
    world.handle(found("steve", Some(9)));
    world.handle(slash("unlink", 9, "t1"));
    assert_eq!(searches(&world.passes(DAY)), Vec::<&str>::new());
    world.leaves("Steve");
    world.joins("Steve");
    world.profile(STEVE, Some("steve"));
    let again = world.handle(found("steve", Some(9)));
    assert_eq!(links_saved(&again), [[link(9, "Steve")]]);
}

#[test]
fn searches_run_one_at_a_time_and_go_on_after_a_failed_one() {
    let mut world = World::unlisted((
        auto_link(),
        Kept {
            join_links: vec![
                stored(STEVE, "steve", wall(DAY)),
                stored(ALEX, "alex", wall(DAY)),
            ],
            ..known()
        },
    ));
    let listed = world.lists(&["Quill", "Steve", "Alex"]);
    assert_eq!(searches(&listed), ["steve"]);
    let failed = |username: &str| Event::MemberFound {
        server: Some(SERVER),
        username: username.into(),
        search: MemberSearch::Failed,
    };
    assert_eq!(searches(&world.handle(failed("steve"))), ["alex"]);
    assert_eq!(names_saved(&world.handle(failed("alex"))), None);
    assert_eq!(searches(&world.passes(HOUR)), ["steve"]);
    assert_eq!(searches(&world.handle(found("steve", None))), ["alex"]);
}

#[test]
fn the_hourly_round_leaves_out_a_name_whose_search_still_runs() {
    let mut world = World::new((auto_link(), known()));
    world.joins("Steve");
    world.profile(STEVE, Some("steve"));
    assert_eq!(searches(&world.passes(HOUR)), Vec::<&str>::new());
    assert_eq!(
        searches(&world.handle(found("steve", None))),
        Vec::<&str>::new()
    );
    assert_eq!(searches(&world.passes(HOUR)), ["steve"]);
}

#[test]
fn a_search_that_a_move_to_another_server_cuts_goes_out_again_on_the_new_one() {
    let mut world = World::unlisted((
        auto_link(),
        Kept {
            bridge_server: Some(SERVER),
            join_links: vec![stored(STEVE, "steve", wall(DAY))],
            ..known()
        },
    ));
    assert_eq!(searches(&world.lists(&["Quill", "Steve"])), ["steve"]);
    leaves_old_server(&mut world.core, world.now);
    assert_eq!(searches(&world.passes(HOUR)), Vec::<&str>::new());
    let opened = starts_on_new_server(&mut world.core, world.now);
    let on_new = Action::FindMember {
        server: Some(OTHER_SERVER),
        username: "steve".into(),
    };
    assert!(opened.contains(&on_new), "{opened:?}");
    let old = world.handle(found_on(Some(SERVER), "steve", Some(8)));
    assert_eq!(links_saved(&old), Vec::<&[Link]>::new());
    let linked = world.handle(found_on(Some(OTHER_SERVER), "steve", Some(9)));
    assert_eq!(links_saved(&linked), [[link(9, "Steve")]]);
}

#[test]
fn no_search_goes_out_while_the_bot_is_off_the_server() {
    let mut world = steve_waits();
    world.handle(Event::RemovedFromServer(SERVER));
    assert_eq!(searches(&world.passes(DAY)), Vec::<&str>::new());
    let back = world.handle(bot_has_role_sync_permissions());
    assert_eq!(searches(&back), ["steve"]);
}

// Its answer says nothing about the members after the bot's return.
#[test]
fn a_search_that_runs_while_the_bot_leaves_the_server_goes_out_again_after_the_return() {
    let mut world = World::new((auto_link(), known()));
    world.joins("Steve");
    world.profile(STEVE, Some("steve"));
    world.handle(Event::RemovedFromServer(SERVER));
    world.handle(bot_has_role_sync_permissions());
    let old = world.handle(found("steve", Some(8)));
    assert_eq!(links_saved(&old), Vec::<&[Link]>::new());
    assert_eq!(searches(&old), ["steve"]);
}

#[test]
fn the_search_after_a_start_waits_for_the_names_of_the_list() {
    let mut world = restarted(auto_link(), Kept::default());
    world.handle(mojang("Quill"));
    let listed = world.lists(&["Quill", "Steve"]);
    assert_eq!(searches(&listed), Vec::<&str>::new());
    assert_eq!(searches(&world.handle(mojang("Steve"))), ["steve"]);
}

// The list can still show that one of the two left while the bridge was off.
#[test]
fn two_stored_players_with_one_username_wait_for_the_first_list() {
    let mut world = World::unlisted((
        auto_link(),
        Kept {
            join_links: vec![
                stored(STEVE, "steve", wall(DAY)),
                stored(ALEX, "steve", wall(DAY)),
            ],
            ..known()
        },
    ));
    let early = world.handle(joined_server(SERVER, 9, "steve"));
    assert_eq!(names_saved(&early), None);
    world.lists(&["Quill", "Alex"]);
    let linked = world.handle(found("steve", Some(9)));
    assert_eq!(links_saved(&linked), [[link(9, "Alex")]]);
}

// The profile that a read got while the page Link members is open is no join.
#[test]
fn a_profile_that_another_feature_reads_links_nobody() {
    let mut world = World::new((auto_link(), known()));
    let read = world.handle(fetched(Fetch::Player(STEVE), &named(Some("steve"))));
    assert_eq!(names_saved(&read), None);
    assert_eq!(searches(&read), Vec::<&str>::new());
}

// The list can show either of the two by an old name, so nothing tells yet that one of them left.
#[test]
fn two_stored_players_with_one_username_wait_while_the_list_can_show_one_by_an_old_name() {
    let mut world = World::unlisted((
        auto_link(),
        Kept {
            join_links: vec![
                stored(STEVE, "steve", wall(DAY)),
                stored(ALEX, "steve", wall(DAY)),
            ],
            ..known()
        },
    ));
    world.lists(&["Quill", "Alex", "OldSteve"]);
    world.handle(no_player("oldsteve"));
    let came = world.handle(joined_server(SERVER, 9, "steve"));
    assert_eq!(links_saved(&came), Vec::<&[Link]>::new());
    assert_eq!(names_saved(&came), None);
    world.leaves("Steve");
    let linked = world.handle(joined_server(SERVER, 9, "steve"));
    assert_eq!(links_saved(&linked), [[link(9, "Alex")]]);
}
