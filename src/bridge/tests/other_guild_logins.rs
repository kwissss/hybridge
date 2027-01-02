// Between a login and the next whole member list, the bridge account can be in another guild.
use super::accounts::unlink_slash;
use super::auto_ranks::rule;
use super::join_dates::mojang_finds;
use super::members_page::four_members;
use super::motd_schedule::{END, officer_posts, schedule};
use super::old_name_roles::NOTHING;
use super::other_guild::{
    CONFIRM, World, all_records, asked_about, cut, list_of_guild, moved, no_records, other_guild,
    press, role_syncs, sent,
};
use super::other_guild_commands::{MUST_CONFIRM, answers, by_admin, opens, overview, runs};
use super::panel::{panel_of, panel_press, text};
use super::player_links::id;
use super::roles::synced_settings;
use super::*;

const NOT_READ: &str = "Hybridge couldn't read which guild the bridge account is in. It keeps trying, and an admin can confirm the guild on the first page of /config.";
const STEVE_KICKED: &str = "[VIP] Steve was kicked from the guild by [VIP] Dave!";
pub(super) const CONFIRM_KEPT: &str = "guild-confirm:Quiet Harbor Lanterns";

fn mutes(world: &mut World, player: &str) -> Vec<Action> {
    world.handle(by_admin(moderation::officer_slash(
        "mute",
        &[player, "1h"],
        "t1",
    )))
}

fn sends_mute(actions: &[Action]) -> bool {
    sent(actions).iter().any(|line| line.starts_with("g mute "))
}

fn has_button(panel: &Panel, id: &str) -> bool {
    (panel.blocks.iter())
        .any(|block| matches!(block, Block::Section { button, .. } if button.id == id))
}

// The same account was moved to another guild while the bridge was away.
fn logins(name: &str) -> [(&'static str, World); 2] {
    let restarted = World::new(&format!("{name}-restart")).restart();
    let mut reconnected = World::new(&format!("{name}-reconnect"));
    reconnected.reconnect();
    [("restart", restarted), ("reconnect", reconnected)]
}

#[test]
fn a_cut_list_of_another_guild_after_a_login_takes_nothing() {
    for (case, mut world) in logins("other-guild-cut") {
        let mut actions = world.list(cut(other_guild()));
        let muted = runs(&mut world, "mute", &["Carl", "1h"]);
        assert_eq!(answers(&muted), [MUST_CONFIRM], "{case}");
        assert!(!sends_mute(&muted), "{case}");
        actions.extend(world.line(STEVE_KICKED));
        actions.extend(world.wait(3));
        assert_eq!(role_syncs(&actions), Vec::<&MemberSync>::new(), "{case}");
        assert_eq!(world.records(), all_records(), "{case}");
        let listed = world.next_list(other_guild());
        assert_eq!(asked_about(&listed), ["MyGuild"], "{case}");
    }
}

#[test]
fn automatic_ranks_wait_for_a_whole_list_after_a_login() {
    let rules = vec![
        rule("Member", None, None, None),
        rule("Officer", None, Some(1), None),
    ];
    let settings = synced_settings().0.with_auto_ranks(true);
    let parts = vec![Part::RankRules(rules)];
    let mut world = World::keeping(settings, parts, "other-guild-login-ranks");
    world.list(four_members());
    world.now += Duration::from_secs(2 * 86_400);
    world.reconnect();
    let mut actions = world.list(cut(other_guild()));
    actions.extend(world.wait(50));
    let promotes =
        |actions: &[Action]| (sent(actions).iter()).any(|line| line.starts_with("g setrank "));
    assert!(!promotes(&actions), "{actions:?}");
    let mut actions = world.list(four_members());
    actions.extend(world.list(four_members()));
    assert!(promotes(&actions), "{actions:?}");
}

// Hypixel shows only cut lists of the guild, so nothing can tell a move from a new name.
#[test]
fn the_overview_asks_about_the_guild_that_a_cut_list_names() {
    let problem = "**The bridge account is in another guild:** MyGuild. An admin must confirm that it replaces Quiet Harbor Lanterns.";
    let renamed = || list_of_guild("MyGuild", &["Steve", "Alex", "Bob"]);
    for (case, list, records) in [
        ("a move", other_guild as fn() -> Vec<Event>, no_records()),
        ("a new name", renamed, all_records()),
    ] {
        let mut world = World::new("other-guild-cut-question");
        world.reconnect();
        let listed = world.list(cut(list()));
        assert_eq!(asked_about(&listed), NOTHING, "{case}");
        let shown = overview(&mut world, ADMIN_ROLE);
        assert!(text(&shown).contains(problem), "{case}: {}", text(&shown));
        assert!(has_button(&shown, CONFIRM), "{case}");
        assert!(!has_button(&shown, CONFIRM_KEPT), "{case}");
        let old = world.handle(press(CONFIRM_KEPT, ADMIN_ROLE));
        assert_eq!(answers(&old), ["This question is out of date."], "{case}");
        world.handle(press(CONFIRM, ADMIN_ROLE));
        world.list(cut(list()));
        let muted = runs(&mut world, "mute", &["Carl", "1h"]);
        assert!(sends_mute(&muted), "{case}: {muted:?}");
        assert!(!text(&overview(&mut world, ADMIN_ROLE)).contains(problem));
        assert_eq!(world.records(), all_records(), "{case}");
        assert_eq!(asked_about(&world.next_list(list())), NOTHING, "{case}");
        assert_eq!(world.records(), records, "{case}");
    }
}

// An officer who types a command right after a login only sees that it takes a moment longer.
#[test]
fn a_command_right_after_a_login_waits_for_the_member_list() {
    for (list, goes_out) in [
        (four_members as fn() -> Vec<Event>, true),
        (|| cut(four_members()), true),
        (other_guild, false),
    ] {
        for (case, mut world) in logins("other-guild-login-waits") {
            let mut actions = mutes(&mut world, "Carl");
            actions.extend(world.wait(4));
            assert!(!sends_mute(&actions), "{case}");
            assert_eq!(answers(&actions), NOTHING, "{case}");
            assert!(!text(&overview(&mut world, ADMIN_ROLE)).contains("bridge account is in"));
            let listed = world.list(list());
            assert_eq!(sends_mute(&listed), goes_out, "{case}: {listed:?}");
            if !goes_out {
                assert_eq!(answers(&listed), [MUST_CONFIRM], "{case}");
            }
        }
    }
}

#[test]
fn a_command_that_waits_for_the_member_list_waits_for_the_next_one_after_a_disconnect() {
    let mut world = World::new("other-guild-login-lost");
    world.reconnect();
    let mut actions = mutes(&mut world, "Carl");
    actions.extend(world.wait(4));
    assert!(sent(&actions).contains(&"g members"), "{actions:?}");
    actions.extend(world.handle(Event::Disconnected(Side::Minecraft)));
    actions.extend(world.handle(Event::Connected(Side::Minecraft)));
    actions.extend(world.wait(2));
    assert_eq!(answers(&actions), NOTHING);
    let listed = world.list(four_members());
    assert!(sends_mute(&listed), "{listed:?}");
}

// Lists that stay cut show the guild too.
#[test]
fn a_cut_list_with_the_name_of_the_kept_guild_ends_the_wait() {
    let mut world = World::new("other-guild-login-cut");
    world.reconnect();
    world.list(cut(four_members()));
    let muted = runs(&mut world, "mute", &["Bob", "1h"]);
    assert!(sends_mute(&muted), "{muted:?}");
    world.line(STEVE_KICKED);
    assert_ne!(world.records(), all_records());
    // It also ends the question, as after a return to the old guild while the bridge was off.
    let mut world = World::new("other-guild-returned-cut");
    moved(&mut world);
    let mut world = world.restart();
    world.list(cut(four_members()));
    assert_eq!(
        world
            .store
            .kept(wall(2))
            .unwrap()
            .kept_guild
            .unwrap()
            .question,
        None
    );
    assert!(sends_mute(&runs(&mut world, "mute", &["Bob", "1h"])));
}

#[test]
fn an_admin_can_confirm_the_kept_guild_while_hypixel_shows_no_list() {
    let problem = "**Hybridge can't read which guild the bridge account is in.** If it is Quiet Harbor Lanterns, an admin can confirm it.";
    let mut world = World::new("other-guild-no-list");
    world.reconnect();
    let mut actions = mutes(&mut world, "Bob");
    actions.extend(world.wait(12));
    assert_eq!(answers(&actions), [NOT_READ]);
    assert!(!sends_mute(&actions));
    let shown = overview(&mut world, ADMIN_ROLE);
    assert!(text(&shown).contains(problem), "{}", text(&shown));
    assert!(has_button(&shown, CONFIRM_KEPT));
    let shown = overview(&mut world, OFFICER_ROLE);
    assert!(!has_button(&shown, CONFIRM_KEPT));
    world.handle(press(CONFIRM_KEPT, OFFICER_ROLE));
    assert_eq!(
        answers(&runs(&mut world, "mute", &["Bob", "1h"])),
        [NOT_READ]
    );
    world.handle(press(CONFIRM_KEPT, ADMIN_ROLE));
    assert!(sends_mute(&runs(&mut world, "mute", &["Bob", "1h"])));
    assert!(!text(&overview(&mut world, ADMIN_ROLE)).contains(problem));
    // The next failed read asks nothing again.
    world.wait(12);
    assert!(sends_mute(&runs(&mut world, "mute", &["Bob", "2h"])));
    // The admin can be wrong, and a list still takes nothing.
    world.next_list(other_guild());
    assert_eq!(world.records(), all_records());
    let late = world.handle(press(CONFIRM_KEPT, ADMIN_ROLE));
    assert_eq!(answers(&late), ["This question is out of date."]);
}

// An admin confirmed the old guild by mistake, and Hypixel shows only a cut list after that.
#[test]
fn a_cut_list_of_another_guild_after_a_wrong_confirmation_asks_again() {
    let mut world = World::new("other-guild-wrong-confirmation");
    world.reconnect();
    world.wait(12);
    world.handle(press(CONFIRM_KEPT, ADMIN_ROLE));
    // The next failed read.
    world.wait(12);
    world.next_list(cut(other_guild()));
    assert!(has_button(&overview(&mut world, ADMIN_ROLE), CONFIRM));
    let muted = runs(&mut world, "mute", &["Carl", "1h"]);
    assert_eq!(answers(&muted), [MUST_CONFIRM]);
    assert!(!sends_mute(&muted));
    world.line(STEVE_KICKED);
    assert_eq!(world.records(), all_records());
}

// The confirmed guild has only cut lists, so the members of the old one keep everything.
#[test]
fn commands_work_in_a_confirmed_guild_whose_lists_stay_cut() {
    let mut world = World::new("other-guild-confirmed-cut");
    moved(&mut world);
    world.handle(press(CONFIRM, ADMIN_ROLE));
    world.wait(12);
    let refused = runs(&mut world, "mute", &["Carl", "1h"]);
    assert_eq!(answers(&refused), [NOT_READ]);
    world.next_list(cut(other_guild()));
    let muted = runs(&mut world, "mute", &["Carl", "1h"]);
    assert!(sends_mute(&muted), "{muted:?}");
    world.line(STEVE_KICKED);
    assert_eq!(world.records(), all_records());
    world.next_list(other_guild());
    assert_eq!(world.records(), no_records());
}

// The first half of the list came before the connection was lost.
#[test]
fn a_list_from_before_a_reconnect_shows_nothing_about_the_guild() {
    let mut world = World::new("other-guild-old-read");
    world.now += Duration::from_secs(6 * 3600);
    world.wait(2);
    for event in four_members().into_iter().take(5) {
        world.handle(event);
    }
    world.wait(6);
    world.reconnect();
    let mut actions = world.wait(4);
    actions.extend(world.line(STEVE_KICKED));
    actions.extend(mutes(&mut world, "Carl"));
    actions.extend(world.wait(2));
    assert_eq!(world.records(), all_records());
    assert!(!sends_mute(&actions), "{actions:?}");
    assert_eq!(answers(&actions), NOTHING);
    // The read of the login takes the whole new list.
    assert!(sends_mute(&world.list(four_members())));
}

// Hypixel shows the leave after the login and before the list, which no longer has Steve.
#[test]
fn a_leave_between_a_login_and_the_list_counts_once_the_list_shows_the_guild() {
    let whole = || super::other_guild::list_of_guild("Quiet Harbor Lanterns", &["Alex", "Bob"]);
    for (case, list) in [
        ("a whole list", whole as fn() -> Vec<Event>),
        ("a cut list", || cut(four_members())),
    ] {
        let mut world = World::new("other-guild-login-leave");
        world.reconnect();
        world.line(STEVE_KICKED);
        assert_eq!(world.records(), all_records(), "{case}");
        world.list(list());
        let kept = world.store.kept(wall(2)).unwrap();
        let departures: Vec<PlayerUuid> = kept.departures.iter().map(|left| left.uuid).collect();
        assert_eq!(departures, [STEVE], "{case}");
        assert_eq!(kept.rank_holds, [], "{case}");
    }
    let mut world = World::new("other-guild-login-leave-other");
    world.reconnect();
    world.line(STEVE_KICKED);
    world.list(other_guild());
    assert_eq!(world.records(), all_records());
}

// The mute waits for the list, and the member unlinks in the meantime.
#[test]
fn a_mute_between_a_login_and_the_list_keeps_a_member_who_unlinks_out_of_the_game() {
    let mut world = World::new("other-guild-login-mute");
    world.reconnect();
    world.line("[MVP++] Boss has muted [VIP] Alex for 1h");
    world.handle(unlink_slash(8, "", &[]));
    world.list(four_members());
    let mutes = world.store.kept(wall(2)).unwrap().mutes;
    let accounts: Vec<_> = (mutes.iter())
        .map(|mute| (mute.uuid, Vec::from_iter(mute.accounts.clone())))
        .collect();
    assert_eq!(accounts, [(ALEX, vec![id(8)])]);
}

// The lookup of the player ends after the account was kicked from the other guild too.
#[test]
fn a_kick_from_a_guild_that_no_list_showed_takes_nothing() {
    let mut world = World::new("other-guild-late-lookup");
    world.reconnect();
    world.line("[VIP] Stevie was kicked from the guild by [VIP] Dave!");
    world.line(super::account_leaves::KICKED);
    world.handle(mojang_finds("Stevie", STEVE));
    assert_eq!(world.records(), all_records());
}

#[test]
fn a_page_says_why_the_guild_cannot_change_while_hypixel_shows_no_list() {
    let mut world = World::new("other-guild-no-list-page");
    world.reconnect();
    world.wait(12);
    opens(&mut world, "motd", vec![]);
    let page = world.handle(panel_press("area:motd", &[], "b0"));
    let page = text(panel_of(&page));
    let off = "**MOTD changes are off** until Hybridge knows which guild the bridge account is in.";
    assert!(page.contains(off), "{page}");
}

#[test]
fn a_scheduled_motd_that_hypixel_kept_back_says_why() {
    let parts = vec![Part::MotdSchedule(Some(schedule(None)))];
    let mut world = World::keeping(synced_settings().0, parts, "other-guild-no-list-motd");
    world.reconnect();
    world.wait(12);
    world.now += Duration::from_secs(END - 1_700_000_000);
    assert_eq!(
        officer_posts(&world.wait(1)),
        [
            "The scheduled MOTD from <t:1700002800:f> to <t:1700006400:f> didn't start, because Hybridge couldn't read which guild the bridge account was in."
        ]
    );
}
