// The member list was read before a rename, so it still has the old name. The stored name of the
// renamed player got too old while the bridge runs to tell whose the listed name is. At a start, it
// would be forgotten.
use super::members_page::feed;
use super::name_changes::{
    assert_tells_the_guild, members_with_dots, mojang_fails, mojang_names_steve, new_name_cards,
    new_name_lines, reconnect, role_syncs, synced_roles,
};
use super::player_links::link;
use super::*;

fn linked_steve() -> Link {
    Link {
        uuid: STEVE,
        ..link(7, "OldSteve")
    }
}

// The list shows OldSteve, and Mojang has not answered yet who that is.
fn old_name_listed(links: Vec<Link>) -> (Core, Instant) {
    let (mut core, mut now) = ready_core_with((
        synced_roles(settings().with_sync_nicknames(true)),
        Kept {
            links,
            player_names: vec![PlayerName {
                uuid: STEVE,
                name: "OldSteve".into(),
                at: wall(0) - Duration::from_secs(14 * 24 * 3600 - 60),
            }],
            ..Kept::default()
        },
    ));
    core.handle(bot_has_role_sync_permissions(), now);
    now += Duration::from_secs(120);
    reconnect(&mut core, &mut now);
    let asked = feed(&mut core, members_with_dots(&["OldSteve"], false), now);
    assert!(
        asked.contains(&Action::Fetch(Fetch::UuidOfName("oldsteve".into()))),
        "{asked:?}"
    );
    (core, now)
}

#[test]
fn a_member_whose_old_name_is_still_listed_brings_the_notice_at_the_login() {
    let (mut core, now) = old_name_listed(Vec::new());
    core.handle(no_player("oldsteve"), now);
    core.handle(line("Guild > Steve joined."), now);
    let actions = core.handle(mojang_names_steve(), now);
    assert_tells_the_guild(&mut core, actions, now);
}

fn tells_the_guild(core: &mut Core, actions: Vec<Action>, now: Instant) -> bool {
    let cards = new_name_cards(&actions).len();
    let lines = new_name_lines(core, actions, now).len();
    assert_eq!(cards, lines);
    cards == 1
}

// While Mojang has not said whose the listed name is, it can be another member's. The list does not
// hold the UUID of the login yet, so a role sync would take the roles of a member.
#[test]
fn a_login_under_a_new_name_syncs_no_roles_while_the_list_has_the_old_name() {
    for (lookup, answer, told) in [
        ("open", None, false),
        ("failed", Some(mojang_fails("oldsteve")), false),
        ("no player", Some(no_player("oldsteve")), true),
    ] {
        let (mut core, now) = old_name_listed(vec![linked_steve()]);
        if let Some(answer) = answer {
            core.handle(answer, now);
        }
        core.handle(line("Guild > Steve joined."), now);
        let actions = core.handle(mojang_names_steve(), now);
        assert_eq!(role_syncs(&actions), Vec::<&Action>::new(), "{lookup}");
        assert_eq!(tells_the_guild(&mut core, actions, now), told, "{lookup}");
    }
}

// The listed name can be a member's who took it after Steve and has a new name too, so only a
// login shows that Steve is a member.
#[test]
fn a_looked_up_outsider_who_once_had_a_listed_name_brings_no_notice() {
    let command = || discord("Alice", "!seen Steve");
    let login = || line("Guild > Steve joined.");
    let leave = || line("[VIP] Steve left the guild!");
    for (case, answer, asked, told) in [
        ("open", None, command(), false),
        ("failed", Some(mojang_fails("oldsteve")), command(), false),
        ("no player", Some(no_player("oldsteve")), command(), false),
        ("a leave", Some(no_player("oldsteve")), leave(), false),
        ("a login", Some(no_player("oldsteve")), login(), true),
    ] {
        let (mut core, now) = old_name_listed(Vec::new());
        if let Some(answer) = answer {
            core.handle(answer, now);
        }
        core.handle(asked, now);
        let actions = core.handle(mojang_names_steve(), now);
        assert_eq!(tells_the_guild(&mut core, actions, now), told, "{case}");
    }
}
