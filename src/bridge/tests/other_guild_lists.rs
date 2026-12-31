// Which member lists are of another guild, and when the question about it ends.
use super::account_leaves::{KICKED, LEFT};
use super::next_rank_promotions::failed;
use super::old_name_roles::NOTHING;
use super::other_guild::{
    CONFIRM, World, all_records, asked_about, list_of_guild, list_with, moved, no_records,
    other_guild, press, role_syncs, sent, without_name,
};
use super::*;

const NO_SYNC: Vec<&MemberSync> = Vec::new();

fn took_nothing(world: &World, actions: &[Action], case: &str) {
    assert_eq!(asked_about(actions), NOTHING, "{case}");
    let removed = |sync: &&MemberSync| !sync.remove.is_empty() && sync.reason.contains("isn't in");
    assert!(!role_syncs(actions).iter().any(removed), "{case}");
    assert_eq!(world.records(), all_records(), "{case}");
}

// The account moved while the bridge was off, or during its reconnect.
#[test]
fn the_first_list_after_a_restart_takes_nothing_while_it_shows_another_guild() {
    let mut world = World::new("other-guild-restart").restart();
    let actions = world.list(other_guild());
    assert_eq!(asked_about(&actions), ["MyGuild"]);
    assert_eq!(role_syncs(&actions), NO_SYNC);
    assert_eq!(world.records(), all_records());
}

#[test]
fn a_login_with_an_account_of_another_guild_takes_nothing() {
    let mut world = World::new("other-guild-login");
    world.handle(Event::Disconnected(Side::Minecraft));
    world.handle(Event::Connected(Side::Minecraft));
    world.handle(account_login("Dave"));
    let actions = world.list(list_with("MyGuild", "Dave", &["Carl"]));
    assert_eq!(asked_about(&actions), ["MyGuild"]);
    assert_eq!(role_syncs(&actions), NO_SYNC);
    assert_eq!(world.records(), all_records());
}

#[test]
fn a_restart_keeps_the_question_and_asks_nothing_again() {
    let mut world = World::new("other-guild-asked");
    moved(&mut world);
    let mut world = world.restart();
    let actions = world.list_again();
    took_nothing(&world, &actions, "before the confirmation");
    world.handle(press(CONFIRM, ADMIN_ROLE));
    let mut world = world.restart();
    assert_eq!(world.records(), all_records());
    let actions = world.list_again();
    assert_eq!(asked_about(&actions), NOTHING);
    assert_eq!(world.records(), no_records());
    // The new guild is the bridge's guild now, also for the next list and the next start.
    let mut world = world.restart();
    assert_eq!(asked_about(&world.list_again()), NOTHING);
}

#[test]
fn a_renamed_guild_asks_nothing_and_loses_nothing() {
    for (case, members) in [
        ("the same members", vec!["Steve", "Alex", "Bob"]),
        ("two of the three", vec!["Steve", "Bob", "Carl", "Dave"]),
    ] {
        let mut world = World::new("other-guild-rename");
        let actions = world.next_list(list_of_guild("MyGuild", &members));
        assert_eq!(asked_about(&actions), NOTHING, "{case}");
        let mut world = world.restart();
        let actions = world.list(list_of_guild("MyGuild", &members));
        assert_eq!(asked_about(&actions), NOTHING, "{case}");
    }
}

// After a longer stop, the player directory does not know the names that it once knew, so each
// listed name can be a kept member's.
#[test]
fn a_renamed_guild_whose_names_have_no_uuid_yet_waits_for_the_lookups() {
    let names = ["Steven", "Alexa", "Bobby"];
    let players = [STEVE, ALEX, BOB];
    let mojang = |index: usize| {
        let body = format!(r#"{{"id":"{}","name":"{}"}}"#, players[index], names[index]);
        fetched(Fetch::UuidOfName(names[index].to_ascii_lowercase()), &body)
    };
    let mut world = World::new("other-guild-rename-lookups");
    let mut actions = world.next_list(list_of_guild("MyGuild", &names));
    actions.extend(world.handle(mojang(0)));
    took_nothing(&world, &actions, "while a lookup is open");
    actions.extend(world.handle(mojang(1)));
    actions.extend(world.handle(mojang(2)));
    took_nothing(&world, &actions, "after the lookups");
    // The list counts now, so a member who leaves loses their records.
    world.line("[VIP] Bobby left the guild!");
    assert_ne!(world.records(), all_records());
}

#[test]
fn the_question_comes_once_the_lookups_show_no_kept_member() {
    let names = ["Notch", "Jeb"];
    for unnamed in [false, true] {
        let mut world = World::new("other-guild-lookups");
        let held = world.next_list(list_of_guild("MyGuild", &names));
        assert_eq!(asked_about(&held), NOTHING);
        let answer = |name: &str| match unnamed {
            true => failed(&Fetch::UuidOfName(name.to_ascii_lowercase())),
            false => super::player_links::mojang(name),
        };
        assert_eq!(asked_about(&world.handle(answer("Notch"))), NOTHING);
        assert_eq!(asked_about(&world.handle(answer("Jeb"))), ["MyGuild"]);
        assert_eq!(world.records(), all_records());
    }
}

#[test]
fn the_return_to_the_old_guild_closes_the_question_and_loses_nothing() {
    for left in [LEFT, KICKED] {
        let mut world = World::new("other-guild-return");
        moved(&mut world);
        let mut actions = world.line(left);
        let late = world.handle(press(CONFIRM, ADMIN_ROLE));
        assert!(!late.iter().any(|action| matches!(action, Action::Save(_))));
        actions.extend(world.line(ACCOUNT_JOINED));
        actions.extend(world.list(super::members_page::four_members()));
        took_nothing(&world, &actions, left);
        world.line("[VIP] Steve left the guild!");
        assert_ne!(world.records(), all_records());
    }
}

#[test]
fn a_third_guild_replaces_the_question() {
    let mut world = World::new("other-guild-third");
    moved(&mut world);
    world.line(LEFT);
    let mut actions = world.line(ACCOUNT_JOINED);
    actions.extend(world.list(list_of_guild("Lunar Foxes", &["Carl", "Dave"])));
    assert_eq!(asked_about(&actions), ["Lunar Foxes"]);
    world.handle(press(CONFIRM, ADMIN_ROLE));
    world.next_list(list_of_guild("Lunar Foxes", &["Carl", "Dave"]));
    assert_eq!(world.records(), all_records());
    world.handle(press("guild-confirm:Lunar Foxes", ADMIN_ROLE));
    world.list(list_of_guild("Lunar Foxes", &["Carl", "Dave"]));
    assert_eq!(world.records(), no_records());
}

// A list with half of the kept members is of the same guild, whatever the bridge asked before.
#[test]
fn a_list_with_half_of_the_kept_members_closes_the_question() {
    let mut world = World::new("other-guild-half");
    moved(&mut world);
    let actions = world.next_list(list_of_guild("MyGuild", &["Steve", "Alex", "Bob"]));
    took_nothing(&world, &actions, "the kept members");
    let kept = world.store.kept(wall(2)).unwrap().kept_guild.unwrap();
    assert_eq!((kept.name.as_str(), kept.question), ("MyGuild", None));
}

// The bridge never kept a guild, as after the update to the first release that keeps one.
#[test]
fn a_database_without_a_kept_guild_takes_its_first_list() {
    let world = World::new("other-guild-first");
    let kept = Part::KeptGuild(None);
    world.store.save(&kept, wall(2)).unwrap();
    let mut world = world.restart();
    let actions = world.list(other_guild());
    assert_eq!(asked_about(&actions), NOTHING);
    assert_eq!(world.records(), no_records());
}

// Hypixel's line with the guild's name can get lost like any other line.
#[test]
fn a_list_without_the_name_of_its_guild_takes_nothing_and_goes_again() {
    let mut world = World::new("other-guild-nameless");
    world.line(KICKED);
    let mut actions = world.line(ACCOUNT_JOINED);
    actions.extend(world.list(without_name(other_guild())));
    took_nothing(&world, &actions, "another guild");
    let kept = world.store.kept(wall(2)).unwrap().kept_guild.unwrap();
    assert_eq!(kept.members.len(), 4);
    // A bridge account that was outside a guild reads the list every 5 minutes.
    actions = world.wait(300);
    assert!(sent(&actions).contains(&"g members"));
    actions.extend(world.list(super::members_page::four_members()));
    took_nothing(&world, &actions, "the guild of the bridge");
}

pub(super) fn mojang_answer(uuid: PlayerUuid, name: &str) -> Event {
    let body = format!(r#"{{"id":"{uuid}","name":"{name}"}}"#);
    fetched(Fetch::UuidOfName(name.to_ascii_lowercase()), &body)
}

// The held list is from before the lines that come during its lookups.
#[test]
fn a_leave_and_a_join_during_the_lookups_of_a_renamed_guild_count() {
    let mut world = World::new("other-guild-lookups-news");
    world.next_list(list_of_guild("MyGuild", &["Steve", "Alexa", "Bobby"]));
    world.line("[VIP] Steve left the guild!");
    world.line("[VIP] Carl joined the guild!");
    assert_eq!(world.records(), all_records());
    world.handle(mojang_answer(ALEX, "Alexa"));
    let actions = world.handle(mojang_answer(BOB, "Bobby"));
    assert_eq!(asked_about(&actions), NOTHING);
    let steve = (role_syncs(&actions).into_iter())
        .rfind(|sync| sync.member.get() == 7)
        .unwrap();
    let member = super::roles::role(super::roles::MEMBER);
    assert!(steve.remove.contains(&member), "{steve:?}");
    let kept = world.store.kept(wall(2)).unwrap();
    assert!(!kept.last_seen.iter().any(|seen| seen.uuid == STEVE));
    let departures: Vec<PlayerUuid> = kept.departures.iter().map(|left| left.uuid).collect();
    assert_eq!(departures, [STEVE]);
    let members = kept.kept_guild.unwrap().members;
    assert!(members.iter().any(|(uuid, _)| *uuid == CARL));
}
