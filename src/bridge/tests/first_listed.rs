// When a member list first had a member whom the bridge has not seen in the game.

use super::chat_uuids::line_from;
use super::join_dates::mojang_finds;
use super::members_page::{BRIDGE_ACCOUNT, feed, four_members, list_of, listed};
use super::name_changes::mojang_fails;
use super::other_guild::{CONFIRM, World, changes, list_of_guild, list_with, other_guild, press};
use super::player_directory::guild_with;
use super::player_links::directory_knows;
use super::*;

const GUILD: &str = "Quiet Harbor Lanterns";

fn first_listed(uuid: PlayerUuid, at: SystemTime) -> FirstListed {
    FirstListed { uuid, at }
}

fn first_listed_saves(actions: Vec<Action>) -> Vec<Action> {
    actions
        .into_iter()
        .filter(|action| matches!(action, Action::Save(Part::FirstListed(_))))
        .collect()
}

fn written(uuids: &[PlayerUuid], at: SystemTime) -> Action {
    let rows = uuids.iter().map(|uuid| first_listed(*uuid, at)).collect();
    Action::Save(Part::FirstListed(changes(rows)))
}

// The guild's list came with Steve online and Alex and Bob offline. The bridge never saw Alex and
// Bob, and it knows all names.
fn never_saw_alex_and_bob(name: &str) -> World {
    let rows = RowChanges {
        written: vec![],
        removed: vec![ALEX, BOB],
    };
    World::keeping(settings(), vec![Part::LastSeen(rows)], name)
}

fn stored(world: &World) -> Vec<FirstListed> {
    world.store.kept(wall(0)).unwrap().first_listed
}

fn time_of(world: &World, uuid: PlayerUuid) -> Option<SystemTime> {
    let rows = stored(world);
    rows.iter().find(|row| row.uuid == uuid).map(|row| row.at)
}

fn has_last_seen(world: &World, uuid: PlayerUuid) -> bool {
    let kept = world.store.kept(wall(0)).unwrap();
    kept.last_seen.iter().any(|seen| seen.uuid == uuid)
}

fn offline(members: &[&str]) -> Vec<Event> {
    list_of_guild(GUILD, members)
}

// A core that knows these names, and the time at which its first member list comes.
fn waits_for_list(names: &[&str]) -> (Core, Instant) {
    let kept = Kept {
        player_names: directory_knows(names),
        ..Kept::default()
    };
    ready_core_with(kept)
}

#[test]
fn the_first_list_sets_the_time_of_each_offline_member_without_a_last_seen_time() {
    let (mut core, now) = waits_for_list(&["Steve", "Alex", "Bob"]);
    let actions = feed(&mut core, four_members(), now);
    assert_eq!(
        first_listed_saves(actions),
        [written(&[ALEX, BOB], wall(2))]
    );
}

#[test]
fn a_stored_time_stays_through_later_lists_and_a_restart() {
    let mut world = never_saw_alex_and_bob("first-listed-stays");
    let first = stored(&world);
    assert_eq!(first.len(), 2, "{first:?}");
    world.next_list(four_members());
    assert_eq!(stored(&world), first);
    let mut world = world.restart();
    world.list(four_members());
    world.next_list(four_members());
    assert_eq!(stored(&world), first);
}

#[test]
fn no_time_is_set_while_an_online_name_is_looked_up() {
    let (mut core, now) = waits_for_list(&["Alex", "Bob"]);
    let asked = feed(&mut core, four_members(), now);
    assert_eq!(first_listed_saves(asked), []);
    let later = now + Duration::from_secs(30);
    let found = core.handle(mojang_finds("Steve", STEVE), later);
    assert_eq!(first_listed_saves(found), [written(&[ALEX, BOB], wall(32))]);
}

#[test]
fn a_name_whose_uuid_comes_later_gets_its_time_then() {
    let (mut core, now) = waits_for_list(&["Steve", "Bob"]);
    feed(&mut core, four_members(), now);
    let failed = core.handle(mojang_fails("alex"), now);
    assert_eq!(first_listed_saves(failed), [written(&[BOB], wall(2))]);
    let later = now + Duration::from_secs(90);
    core.handle(officer_seen("Alex"), later);
    let found = core.handle(mojang_finds("Alex", ALEX), later);
    assert_eq!(first_listed_saves(found), [written(&[ALEX], wall(92))]);
}

fn officer_seen(name: &str) -> Event {
    discord("Alice", &format!("!seen {name}"))
}

#[test]
fn whatever_shows_the_member_in_the_game_removes_the_time_at_once() {
    for (label, event, last_seen) in [
        ("login", line("Guild > Alex joined."), true),
        ("logout", line("Guild > Alex left."), true),
        ("guild chat", line("Guild > [VIP] Alex [Member]: hi"), false),
        ("with a UUID", line_from(ALEX, "Guild > Alex: hi"), false),
        ("officer chat", line("Officer > [VIP] Alex: hi"), false),
        ("join", line("[VIP] Alex joined the guild!"), false),
    ] {
        let mut world = never_saw_alex_and_bob("first-listed-seen");
        let before = time_of(&world, ALEX).expect(label);
        world.handle(event);
        assert_eq!(time_of(&world, ALEX), None, "{label}");
        assert_eq!(has_last_seen(&world, ALEX), last_seen, "{label}");
        assert!(time_of(&world, BOB).is_some(), "{label}");
        // A later list without Alex online starts a new time, unless he has a last seen time.
        world.next_list(offline(&["Steve", "Alex", "Bob"]));
        let after = time_of(&world, ALEX);
        assert_eq!(after.is_none(), last_seen, "{label}");
        assert!(after.is_none_or(|at| at > before), "{label}");
    }
}

#[test]
fn an_online_dot_removes_the_time() {
    let mut world = never_saw_alex_and_bob("first-listed-online");
    world.next_list(list_of(vec![
        line("                             -- Member --"),
        listed(
            "[VIP+] TIDEWATERRRRRRRR ●  Alex ●  Bob ●  ",
            &[true, true, false],
        ),
    ]));
    assert_eq!(time_of(&world, ALEX), None);
    assert!(has_last_seen(&world, ALEX));
    assert!(time_of(&world, BOB).is_some());
}

// A list waits for the lookup of an online name, and a crash can come before its answer. A time
// that is still in the database would then count again.
#[test]
fn a_time_that_goes_during_the_lookups_of_a_list_goes_from_the_database_at_once() {
    for text in ["Guild > Alex joined.", "[VIP] Alex left the guild!"] {
        let mut world = never_saw_alex_and_bob("first-listed-crash");
        world.next_list(list_of(vec![
            line("                             -- Member --"),
            listed(
                "[VIP+] TIDEWATERRRRRRRR ●  Notch ●  Alex ●  Bob ●  ",
                &[true, true, false, false],
            ),
        ]));
        assert!(time_of(&world, ALEX).is_some(), "{text}");
        world.line(text);
        assert_eq!(time_of(&world, ALEX), None, "{text}");
    }
}

#[test]
fn a_member_who_leaves_loses_the_time() {
    for text in [
        "[VIP] Alex left the guild!",
        "[VIP] Alex was kicked from the guild by [VIP] Steve!",
        "a list without Alex",
    ] {
        let mut world = never_saw_alex_and_bob("first-listed-left");
        match text {
            "a list without Alex" => world.next_list(offline(&["Steve", "Bob"])),
            text => world.line(text),
        };
        assert_eq!(time_of(&world, ALEX), None, "{text}");
        assert!(time_of(&world, BOB).is_some(), "{text}");
    }
}

// The list has Notch in place of Alex, who can have a new name.
#[test]
fn the_time_stays_while_the_member_can_be_listed_under_another_name() {
    let mut world = never_saw_alex_and_bob("first-listed-unknown");
    let first = stored(&world);
    world.next_list(offline(&["Steve", "Notch", "Bob"]));
    assert_eq!(stored(&world), first, "the lookup is open");
    world.handle(mojang_fails("notch"));
    assert_eq!(stored(&world), first, "the lookup failed");
    world.next_list(offline(&["Steve", "Notch", "Bob"]));
    world.handle(no_player("notch"));
    assert_eq!(stored(&world), first, "an old name");
}

// Hypixel lists a new name only after a login, which the bridge missed.
#[test]
fn a_member_listed_under_a_new_name_starts_a_new_time() {
    let mut world = never_saw_alex_and_bob("first-listed-renamed");
    let (alex, bob) = (time_of(&world, ALEX), time_of(&world, BOB));
    world.next_list(offline(&["Steve", "Alexa", "Bob"]));
    assert_eq!(time_of(&world, ALEX), alex);
    world.handle(mojang_finds("Alexa", ALEX));
    assert!(time_of(&world, ALEX) > alex);
    assert_eq!(time_of(&world, BOB), bob);
}

// Mojang did not answer for the login, and a command then finds the name before the list has it.
#[test]
fn a_new_name_that_a_command_finds_before_the_list_starts_a_new_time() {
    let mut world = never_saw_alex_and_bob("first-listed-found");
    let (alex, bob) = (time_of(&world, ALEX), time_of(&world, BOB));
    world.line("Guild > Alexa joined.");
    world.handle(mojang_fails("alexa"));
    world.line("Guild > Alexa left.");
    world.handle(mojang_fails("alexa"));
    assert_eq!(time_of(&world, ALEX), alex);
    world.handle(discord("Alice", "!seen Alexa"));
    world.handle(mojang_finds("Alexa", ALEX));
    world.next_list(offline(&["Steve", "Alexa", "Bob"]));
    assert!(time_of(&world, ALEX) > alex);
    assert_eq!(time_of(&world, BOB), bob);
}

// The rank change puts Alex into the kept guild before the list that has him again.
#[test]
fn a_member_who_comes_back_unseen_and_gets_a_rank_before_the_list_starts_a_new_time() {
    let mut world = never_saw_alex_and_bob("first-listed-back-rank");
    let (alex, bob) = (time_of(&world, ALEX), time_of(&world, BOB));
    world.next_list(offline(&["Steve", "Notch", "Bob"]));
    world.handle(mojang_fails("notch"));
    world.reconnect();
    world.line("[VIP] Bob was promoted from Member to Officer");
    world.line("[VIP] Alex was promoted from Member to Officer");
    world.list(offline(&["Steve", "Alex", "Bob"]));
    assert!(time_of(&world, ALEX) > alex);
    assert_eq!(time_of(&world, BOB), bob);
}

// The bridge missed the leave and the join. Without an answer for Notch, the time stayed.
#[test]
fn a_member_who_comes_back_unseen_starts_a_new_time() {
    for restarts in [false, true] {
        let mut world = never_saw_alex_and_bob("first-listed-back");
        let (alex, bob) = (time_of(&world, ALEX), time_of(&world, BOB));
        world.next_list(offline(&["Steve", "Notch", "Bob"]));
        world.handle(mojang_fails("notch"));
        assert_eq!(time_of(&world, ALEX), alex);
        if restarts {
            world.settings = settings().with_wall_start(wall(86_400));
            world = world.restart();
            world.list(offline(&["Steve", "Alex", "Bob"]));
        } else {
            world.next_list(offline(&["Steve", "Alex", "Bob"]));
        }
        assert!(time_of(&world, ALEX) > alex, "restarts: {restarts}");
        assert_eq!(time_of(&world, BOB), bob, "restarts: {restarts}");
    }
}

// Notch is in both guilds, and only the lookup for the held list finds him.
#[test]
fn a_list_that_is_held_back_sets_and_removes_no_time() {
    let mut world = never_saw_alex_and_bob("first-listed-held");
    world.next_list(offline(&["Steve", "Alex", "Bob", "Notch"]));
    world.handle(mojang_fails("notch"));
    let first = stored(&world);
    let other = || list_of_guild("MyGuild", &["Carl", "Dave", "Notch"]);
    world.next_list(other());
    assert_eq!(stored(&world), first, "while the lookup is open");
    let notch = player_uuid("0123456789abcdef0123456789abcdef");
    world.handle(mojang_finds("Notch", notch));
    assert_eq!(
        stored(&world),
        first,
        "while the bridge asks about the guild"
    );
    world.handle(press(CONFIRM, ADMIN_ROLE));
    world.list(other());
    let listed: Vec<PlayerUuid> = stored(&world).iter().map(|row| row.uuid).collect();
    assert_eq!(listed, [notch, CARL, DAVE], "after the confirmation");
}

// The lines of another guild change no last seen time, but they show the player in the game.
#[test]
fn a_line_while_the_bridge_asks_about_another_guild_removes_the_time() {
    for text in ["Guild > Alex joined.", "[VIP] Alex joined the guild!"] {
        let mut world = never_saw_alex_and_bob("first-listed-other-line");
        world.next_list(other_guild());
        world.line(text);
        assert_eq!(time_of(&world, ALEX), None, "{text}");
        assert!(time_of(&world, BOB).is_some(), "{text}");
    }
}

#[test]
fn the_bridge_account_has_no_time_and_the_old_account_starts_with_the_next_list() {
    let mut world = never_saw_alex_and_bob("first-listed-account");
    assert_eq!(time_of(&world, BRIDGE_ACCOUNT), None);
    assert!(time_of(&world, ALEX).is_some());
    world.handle(Event::Disconnected(Side::Minecraft));
    world.handle(account_login("Alex"));
    assert_eq!(time_of(&world, ALEX), None, "at the login");
    assert_eq!(time_of(&world, BRIDGE_ACCOUNT), None);
    world.handle(Event::Connected(Side::Minecraft));
    world.handle(english_header());
    let members = ["TIDEWATERRRRRRRR", "Steve", "Bob"];
    world.list(list_with(GUILD, "Alex", &members));
    assert_eq!(time_of(&world, ALEX), None, "after a list");
    assert!(time_of(&world, BRIDGE_ACCOUNT) > time_of(&world, BOB));
}

// Alex's name is from 15 days ago. The game still lists him by it, and Mojang knows him by a new
// one.
#[test]
fn a_time_keeps_the_uuid_of_a_member_whose_name_is_older_than_14_days() {
    let old = PlayerName {
        at: wall(0) - Duration::from_secs(15 * 86_400),
        ..directory_knows(&["Alex"]).remove(0)
    };
    for (rows, found) in [
        (vec![first_listed(ALEX, unix_time(1_690_000_000))], true),
        (vec![], false),
    ] {
        let (mut core, now) = ready_core_with(Kept {
            player_names: [directory_knows(&["Steve", "Bob"]), vec![old.clone()]].concat(),
            first_listed: rows,
            ..Kept::default()
        });
        let actions = feed(&mut core, four_members(), now);
        let asked = Action::Fetch(Fetch::UuidOfName("alex".into()));
        assert_eq!(!actions.contains(&asked), found);
    }
}

// The guild data shows that Alex is not in the guild, and Notch is another member's old name.
#[test]
fn guild_data_without_the_member_removes_the_time() {
    let mut world = never_saw_alex_and_bob("first-listed-guild-data");
    world.next_list(offline(&["Steve", "Notch", "Bob"]));
    world.handle(no_player("notch"));
    assert!(time_of(&world, ALEX).is_some());
    world.handle(super::panel::member_press(
        "open:purge",
        &[],
        &[ADMIN_ROLE],
        false,
        "t1",
    ));
    let guild = guild_with(&[(BRIDGE_ACCOUNT, 0), (STEVE, 0), (BOB, 0), (CARL, 0)]);
    let guild = guild.replace(r#""guild":{"#, &format!(r#""guild":{{"name":"{GUILD}","#));
    world.handle(fetched(Fetch::Guild(BRIDGE_ACCOUNT), &guild));
    assert_eq!(time_of(&world, ALEX), None);
    assert!(time_of(&world, BOB).is_some());
}
