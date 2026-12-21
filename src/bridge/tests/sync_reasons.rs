use super::accounts::unlink_slash;
use super::panel::{open, panel_press};
use super::roles::{VERIFIED, manage_roles, read_members, role, synced_settings};
use super::*;

fn reasons(actions: &[Action]) -> Vec<&str> {
    actions
        .iter()
        .filter_map(|action| match action {
            Action::SyncRoles { reason, .. } => Some(reason.as_str()),
            _ => None,
        })
        .collect()
}

#[test]
fn a_sync_of_a_listed_member_names_their_rank() {
    let (mut core, now) = core_with_bot_access(synced_settings());
    assert_eq!(
        reasons(&read_members(&mut core, now)),
        ["Steve is Officer in the guild"]
    );
    let demoted = core.handle(line("[VIP] Steve was demoted from Officer to Member"), now);
    assert_eq!(reasons(&demoted), ["Steve is Member in the guild"]);
}

#[test]
fn a_sync_after_a_leave_or_a_join_says_whether_the_member_is_in_the_guild() {
    let (mut core, now) = core_with_bot_access(synced_settings());
    read_members(&mut core, now);
    let left = core.handle(line("[VIP] Steve left the guild!"), now);
    assert_eq!(reasons(&left), ["Steve isn't in the guild"]);
    let joined = core.handle(line("[VIP] Steve joined the guild!"), now);
    assert_eq!(reasons(&joined), ["Steve is in the guild"]);
}

#[test]
fn a_sync_before_the_member_list_names_the_link() {
    let (mut core, now) = core_with_bot_access(synced_settings());
    let joined = core.handle(line("[VIP] Steve joined the guild!"), now);
    assert_eq!(reasons(&joined), ["Linked to Steve in Minecraft"]);
}

#[test]
fn an_unlink_names_the_player() {
    let (mut core, now) = core_with_bot_access(synced_settings());
    let unlinked = core.handle(unlink_slash(7, "", &[]), now);
    assert_eq!(reasons(&unlinked), ["Unlinked from Steve"]);
}

#[test]
fn a_role_that_waited_for_manage_roles_leaves_with_its_own_reason() {
    let (mut core, now) = core_with_bot_access(synced_settings());
    core.handle(manage_roles(false), now);
    assert!(reasons(&core.handle(unlink_slash(7, "", &[]), now)).is_empty());
    let granted = core.handle(manage_roles(true), now);
    assert_eq!(reasons(&granted), ["Role sync no longer gives this role"]);
}

#[test]
fn a_role_that_role_sync_no_longer_manages_leaves_with_its_own_reason() {
    let (mut core, now) = core_with_bot_access((
        settings().with_verified_role(Some(role(VERIFIED))),
        Kept {
            links: vec![super::auto_links::link(7, "Steve")],
            player_names: super::auto_links::directory_knows(&["Steve"]),
            ..Kept::default()
        },
    ));
    open(&mut core, now);
    let cleared = core.handle(panel_press("set:discord.verified_role", &[], "b1"), now);
    assert_eq!(reasons(&cleared), ["Role sync no longer manages this role"]);
}

#[test]
fn a_rename_after_a_read_of_the_roles_names_the_link() {
    const EXEMPT: u64 = 38;
    let (settings, kept) = synced_settings();
    let (mut core, now) = core_with_bot_access((
        settings.with_nickname_exempt_roles(vec![role(EXEMPT)]),
        kept,
    ));
    read_members(&mut core, now);
    let read = core.handle(
        Event::MemberRoles {
            member: role(7),
            roles: MemberRoles::Roles(vec![role(VERIFIED)]),
        },
        now,
    );
    assert_eq!(reasons(&read), ["Linked to Steve in Minecraft"]);
}
