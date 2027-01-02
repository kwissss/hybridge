// Bans and the kicks of banned players while the account can be in another guild or in none.
use super::account_leaves::KICKED;
use super::bans::ban;
use super::join_dates::mojang_finds;
use super::old_name_roles::NOTHING;
use super::other_guild::{
    CONFIRM, World, changes, cut, list_of_guild, moved, other_guild, press, sent,
};
use super::other_guild_commands::{MUST_CONFIRM, answers, checked, runs};
use super::other_guild_features::{next_read, sends, until_read};
use super::player_links::directory_knows;
use super::roles::synced_settings;
use super::*;

fn ban_cards(actions: &[Action]) -> Vec<String> {
    (actions.iter())
        .filter_map(|action| match action {
            Action::Post {
                post: Post::Card { card, .. },
                ..
            } if (card.buttons.iter()).any(|button| button.id.starts_with("ban-kick:")) => {
                Some(card_text(card))
            }
            _ => None,
        })
        .collect()
}

#[test]
fn a_ban_before_the_confirmation_says_that_it_counts_and_asks_about_the_kick_later() {
    let with_steve = || list_of_guild("MyGuild", &["Carl", "Dave", "Steve"]);
    for (case, list, asks) in [
        ("in both guilds", with_steve(), true),
        ("only in the old guild", other_guild(), false),
    ] {
        let mut world = World::new("other-guild-late-ban-card");
        moved(&mut world);
        let actions = runs(&mut world, "ban", &["Steve", "griefing"]);
        assert_eq!(
            answers(&actions),
            [format!(
                "Hybridge banned **Steve**.\n**Reason** · griefing\nNo kick yet. {MUST_CONFIRM}"
            )],
            "{case}"
        );
        assert_eq!(sent(&actions), NOTHING, "{case}");
        assert_eq!(world.store.kept(wall(2)).unwrap().bans.len(), 1, "{case}");
        assert_eq!(ban_cards(&actions), Vec::<String>::new(), "{case}");
        world.handle(press(CONFIRM, ADMIN_ROLE));
        let actions = world.list(list);
        let card = "### Steve is banned but still in the guild\n**Reason** · griefing\n-# Banned by <@5> <t:1700000023:R>";
        assert_eq!(
            ban_cards(&actions),
            Vec::from_iter(asks.then_some(card)),
            "{case}"
        );
    }
}

// The question about the kick was open when the bridge account moved.
#[test]
fn a_kick_of_a_ban_that_the_move_stops_is_asked_about_later() {
    let mut world = World::new("other-guild-ban-question");
    runs(&mut world, "ban", &["Steve", "griefing"]);
    moved(&mut world);
    let actions = checked(&mut world, "Steve");
    assert_eq!(answers(&actions), [format!("❌\u{2002}{MUST_CONFIRM}")]);
    assert_eq!(sent(&actions), NOTHING);
    assert_eq!(ban_cards(&actions), Vec::<String>::new());
    // The account goes back instead.
    world.line(super::account_leaves::LEFT);
    let mut actions = world.line(ACCOUNT_JOINED);
    actions.extend(world.list(super::members_page::four_members()));
    assert_eq!(ban_cards(&actions).len(), 1, "{actions:?}");
}

// PolarBlunk is banned and in the guild.
fn with_polarblunk() -> Vec<Event> {
    list_of_guild(
        "Quiet Harbor Lanterns",
        &["Steve", "Alex", "Bob", "PolarBlunk"],
    )
}

fn polarblunk_banned() -> Part {
    Part::Bans(vec![Ban {
        uuid: POLARBLUNK,
        ..ban("griefing", None)
    }])
}

#[test]
fn a_banned_player_whom_a_failed_list_saved_is_kicked_by_the_next_one() {
    for (case, before, after, cut_first) in [
        ("the lookup ends before the list fails", 0, 12, false),
        ("the lookup ends after it", 12, 0, false),
        ("the next list is cut", 12, 0, true),
    ] {
        let bans = polarblunk_banned();
        let mut world = World::keeping(synced_settings().0, vec![bans], "other-guild-saved-ban");
        world.line("[MVP+] PolarBlunk joined the guild!");
        world.reconnect();
        let mut actions = world.wait(before);
        actions.extend(world.handle(mojang_finds("PolarBlunk", POLARBLUNK)));
        actions.extend(world.wait(after));
        if cut_first {
            actions.extend(next_read(&mut world, cut(with_polarblunk())));
        }
        assert!(!sends(&actions, "g kick "), "{case}: {actions:?}");
        let actions = next_read(&mut world, with_polarblunk());
        assert!(sends(&actions, "g kick "), "{case}: {actions:?}");
        world.line("You do not have permission to do this!");
        let actions = world.next_list(with_polarblunk());
        assert!(!sends(&actions, "g kick "), "{case}: {actions:?}");
    }
}

// The list was on its way when the account was kicked.
#[test]
fn a_list_from_before_a_leave_kicks_nobody_and_the_next_one_does() {
    let bans = polarblunk_banned();
    let mut world = World::keeping(synced_settings().0, vec![bans], "other-guild-leave-ban");
    world.line("[MVP+] PolarBlunk joined the guild!");
    world.reconnect();
    world.wait(12);
    world.handle(mojang_finds("PolarBlunk", POLARBLUNK));
    let mut actions = until_read(&mut world);
    actions.extend(world.line(KICKED));
    actions.extend(world.list(with_polarblunk()));
    assert!(!sends(&actions, "g kick "), "{actions:?}");
    let mut actions = world.line(ACCOUNT_JOINED);
    actions.extend(world.list(with_polarblunk()));
    assert!(sends(&actions, "g kick "), "{actions:?}");
}

// Hypixel refuses the kick, because the account left before the line went out.
#[test]
fn a_kick_that_waits_when_the_account_leaves_goes_out_after_the_return() {
    let parts = vec![
        polarblunk_banned(),
        Part::PlayerNames(changes(directory_knows(&["PolarBlunk"]))),
    ];
    let mut world = World::keeping(synced_settings().0, parts, "other-guild-waiting-kick");
    world.now += Duration::from_secs(6 * 3_600);
    until_read(&mut world);
    let actions: Vec<Action> = (with_polarblunk().into_iter())
        .flat_map(|event| world.handle(event))
        .collect();
    assert!(!sends(&actions, "g kick "), "{actions:?}");
    world.line(KICKED);
    assert!(sends(&world.wait(4), "g kick "));
    world.line("You must be in a guild to use this command!");
    world.wait(10);
    let mut actions = world.line(ACCOUNT_JOINED);
    actions.extend(world.list(with_polarblunk()));
    assert!(sends(&actions, "g kick "), "{actions:?}");
}

// Mojang tells whose name the old list shows only after the account was kicked.
#[test]
fn a_banned_name_that_a_lookup_finds_after_a_leave_is_kicked_after_the_return() {
    let bans = polarblunk_banned();
    let mut world = World::keeping(synced_settings().0, vec![bans], "other-guild-late-name");
    world.now += Duration::from_secs(6 * 3_600);
    let mut actions = until_read(&mut world);
    actions.extend(world.line(KICKED));
    actions.extend(world.list(with_polarblunk()));
    actions.extend(world.handle(mojang_finds("PolarBlunk", POLARBLUNK)));
    actions.extend(world.wait(5));
    assert!(!sends(&actions, "g kick "), "{actions:?}");
    let mut actions = world.line(ACCOUNT_JOINED);
    actions.extend(world.list(with_polarblunk()));
    assert!(sends(&actions, "g kick "), "{actions:?}");
}
