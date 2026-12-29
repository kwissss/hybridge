use super::accounts::{code_of, forcelink, link_slash, unlink_slash};
use super::leaving_join_roles::first_list_without_steve;
use super::leaving_roles::{only, parts};
use super::members_page::BRIDGE_ACCOUNT;
use super::player_links::directory_knows;
use super::role_answers::{
    added, fails, list_without_steve, removed, saved_join_roles, with_join_roles,
};
use super::role_queue::{role_jobs, waiting_removals};
use super::roles::{EVENTS, JOIN, MEMBER, OFFICER, VERIFIED, manage_roles, read_members, role};
use super::*;

const JOIN_ROLES: [u64; 2] = [EVENTS, JOIN];

// Member 7 is linked to Steve, who is in the guild. The list's sync gives the join roles, and
// Discord has not answered it.
fn core_with_join_roles_on_their_way() -> (Core, Instant, Action) {
    let (settings, kept) = with_join_roles();
    let kept = Kept {
        player_names: directory_knows(&["Steve", "Alex"]),
        ..kept
    };
    let (mut core, now) = core_with_bot_access((settings, kept));
    let listed = only(role_jobs(read_members(&mut core, now)));
    (core, now, listed)
}

fn core_with_given_join_roles() -> (Core, Instant) {
    let (mut core, now, listed) = core_with_join_roles_on_their_way();
    core.handle(confirmed(&listed), now);
    (core, now)
}

// The last pending name of the member list, so the bridge knows who is outside the guild.
pub(super) fn last_name() -> Event {
    let account = format!(
        r#"{{"id":"{}","name":"TIDEWATERRRRRRRR"}}"#,
        BRIDGE_ACCOUNT.as_str()
    );
    fetched(Fetch::UuidOfName("tidewaterrrrrrrr".into()), &account)
}

fn links(member: &str, player: &str) -> Event {
    forcelink(3, &[ADMIN_ROLE], member, player)
}

fn leaving_join_roles() -> WaitingRemovals {
    WaitingRemovals {
        dropped: Vec::new(),
        members: vec![(role(7), JOIN_ROLES.map(role).to_vec(), Some(STEVE))],
    }
}

#[test]
fn a_link_to_a_player_outside_the_guild_takes_the_old_players_join_roles() {
    let (mut core, now) = core_with_given_join_roles();
    core.handle(last_name(), now);
    let actions = core.handle(links("7", "Alex"), now);
    assert_eq!(saved_join_roles(&actions), [[]]);
    let (saved, jobs) = parts(actions);
    assert_eq!(saved, [leaving_join_roles()]);
    let jobs = [only(jobs)];
    for id in [MEMBER, OFFICER, EVENTS, JOIN] {
        assert!(removed(&jobs, id), "{id}: {jobs:?}");
    }
    assert!(!removed(&jobs, VERIFIED), "{jobs:?}");
    let answered = core.handle(confirmed(&jobs[0]), now);
    assert_eq!(waiting_removals(answered), [WaitingRemovals::default()]);
}

// While a listed name waits for Mojang, it can be Alex's.
#[test]
fn the_old_players_join_roles_leave_once_the_new_player_is_known_to_be_outside() {
    let (mut core, now) = core_with_given_join_roles();
    let (saved, linked) = parts(core.handle(links("7", "Alex"), now));
    assert_eq!(saved, [leaving_join_roles()]);
    let named = role_jobs(core.handle(last_name(), now));
    for id in JOIN_ROLES {
        assert!(!removed(&linked, id), "{id}: {linked:?}");
        assert!(removed(&named, id), "{id}: {named:?}");
    }
}

#[test]
fn a_link_to_another_player_in_the_guild_keeps_the_join_roles() {
    let (mut core, now) = core_with_given_join_roles();
    core.handle(line("[VIP] Alex joined the guild!"), now);
    let actions = core.handle(links("7", "Alex"), now);
    assert_eq!(saved_join_roles(&actions), [[]]);
    let (saved, jobs) = parts(actions);
    assert_eq!(saved, [leaving_join_roles()]);
    let jobs = [only(jobs)];
    for id in [VERIFIED, MEMBER, EVENTS, JOIN] {
        assert!(added(&jobs, id) && !removed(&jobs, id), "{id}: {jobs:?}");
    }
    let answered = core.handle(confirmed(&jobs[0]), now);
    let alex = super::player_links::link(7, "Alex").uuid;
    assert_eq!(
        saved_join_roles(&answered),
        [JOIN_ROLES.map(|id| (alex, role(id)))]
    );
    assert_eq!(waiting_removals(answered), [WaitingRemovals::default()]);
}

#[test]
fn another_member_who_links_the_old_player_gets_the_join_roles() {
    let (mut core, now) = core_with_given_join_roles();
    core.handle(last_name(), now);
    let first = only(role_jobs(core.handle(links("7", "Alex"), now)));
    core.handle(confirmed(&first), now);
    let jobs = [only(role_jobs(core.handle(links("8", "Steve"), now)))];
    assert!(
        matches!(&jobs[0], Action::SyncRoles(MemberSync { member, .. }) if *member == role(8)),
        "{jobs:?}"
    );
    assert!(added(&jobs, EVENTS) && added(&jobs, JOIN), "{jobs:?}");
}

#[test]
fn the_old_players_join_roles_wait_for_manage_roles() {
    let (mut core, now) = core_with_given_join_roles();
    core.handle(last_name(), now);
    core.handle(manage_roles(false), now);
    let (saved, linked) = parts(core.handle(links("7", "Alex"), now));
    assert_eq!(saved, [leaving_join_roles()]);
    let granted = role_jobs(core.handle(manage_roles(true), now));
    for id in JOIN_ROLES {
        assert!(!removed(&linked, id), "{id}: {linked:?}");
        assert!(removed(&granted, id), "{id}: {granted:?}");
    }
}

#[test]
fn a_new_link_to_the_same_player_changes_no_join_role() {
    let (mut core, now) = core_with_given_join_roles();
    let actions = core.handle(links("7", "Steve"), now);
    assert_eq!(saved_join_roles(&actions), [[]; 0]);
    let (saved, jobs) = parts(actions);
    assert_eq!(saved, []);
    assert!(added(&jobs, VERIFIED), "{jobs:?}");
    for id in JOIN_ROLES {
        assert!(!added(&jobs, id) && !removed(&jobs, id), "{id}: {jobs:?}");
    }
}

#[test]
fn join_roles_on_their_way_for_the_old_player_leave_too() {
    let (mut core, now, listed) = core_with_join_roles_on_their_way();
    core.handle(last_name(), now);
    let jobs = [only(role_jobs(core.handle(links("7", "Alex"), now)))];
    assert!(removed(&jobs, EVENTS) && removed(&jobs, JOIN), "{jobs:?}");
    core.handle(confirmed(&listed), now);
    let answered = core.handle(confirmed(&jobs[0]), now);
    assert_eq!(saved_join_roles(&answered), [[]]);
    assert_eq!(waiting_removals(answered), [WaitingRemovals::default()]);
}

// Steve left the guild, and the removal of his join roles is on its way at the new link.
#[test]
fn a_join_role_whose_removal_fails_after_the_new_link_goes_again() {
    let (mut core, now) = core_with_given_join_roles();
    core.handle(Event::RoleJobDone, now);
    core.handle(last_name(), now);
    let left = only(role_jobs(
        core.handle(line("[VIP] Steve left the guild!"), now),
    ));
    let linked = only(role_jobs(core.handle(links("7", "Alex"), now)));
    core.handle(fails(&left, JOIN), now);
    core.handle(confirmed(&linked), now);
    let listed = role_jobs(list_without_steve(&mut core, now));
    assert!(removed(&listed, JOIN), "{listed:?}");
    assert!(!removed(&listed, EVENTS), "{listed:?}");
}

// Where the actions save the links, and where they save the roles that leave member 7
// with the link to Steve.
fn save_order(actions: &[Action]) -> (usize, usize) {
    let links = (actions.iter()).position(|action| matches!(action, Action::Save(Part::Links(_))));
    let roles = (actions.iter()).position(|action| match action {
        Action::Save(Part::WaitingRoleRemovals(saved)) => (saved.members.iter())
            .any(|(member, _, player)| (*member, *player) == (role(7), Some(STEVE))),
        _ => false,
    });
    let found = links.zip(roles);
    found.unwrap_or_else(|| panic!("a save is missing: {actions:?}"))
}

// A crash between the two saves must not lose the roles that leave with the old link.
#[test]
fn each_way_to_end_a_link_saves_the_leaving_roles_before_the_links() {
    type Ends = fn(&mut Core, Instant) -> Vec<Action>;
    let cases: [(&str, Ends); 5] = [
        ("unlink", |core, now| {
            core.handle(unlink_slash(7, "", &[]), now)
        }),
        ("forcelink of the player", |core, now| {
            core.handle(links("8", "Steve"), now)
        }),
        ("forcelink of the member", |core, now| {
            core.handle(links("7", "Alex"), now)
        }),
        ("link code", |core, now| link_by_code(core, 8, now)),
        ("Hypixel profile", |core, now| {
            super::hypixel_profile_links::link_by_profile(core, now)
        }),
    ];
    for (name, ends) in cases {
        let (mut core, now) = core_with_given_join_roles();
        core.handle(last_name(), now);
        let actions = ends(&mut core, now);
        let (links, roles) = save_order(&actions);
        assert!(roles < links, "{name}: {actions:?}");
    }
}

fn link_by_code(core: &mut Core, member: u64, now: Instant) -> Vec<Action> {
    let code = code_of(&core.handle(link_slash(member, "t1", &[""]), now));
    core.handle(
        line(&format!("Guild > [VIP] Steve [Officer]: !link {code}")),
        now,
    )
}

// A crash between the two saves must not leave a member without the link and without the leaving
// roles that the link ended.
#[test]
fn a_new_link_is_saved_before_the_leaving_roles_that_it_ends() {
    let (mut core, now) = core_with_given_join_roles();
    core.handle(unlink_slash(7, "", &[]), now);
    let actions = link_by_code(&mut core, 7, now);
    let (links, roles) = save_order(&actions);
    assert!(links < roles, "{actions:?}");
}

// Steve and Alex are both in the guild, and member 7 is linked to Steve. The link to Alex gives
// the join roles again, and Discord changes nothing of its sync.
fn relinked_while_discord_fails(given: bool) -> (Core, Instant) {
    let (mut core, now, listed) = core_with_join_roles_on_their_way();
    core.handle(line("[VIP] Alex joined the guild!"), now);
    core.handle(last_name(), now);
    if given {
        core.handle(confirmed(&listed), now);
    }
    let linked = only(role_jobs(core.handle(links("7", "Alex"), now)));
    if !given {
        core.handle(confirmed(&listed), now);
    }
    core.handle(role_answer(&linked, |_| RoleResult::Failed), now);
    (core, now)
}

#[test]
fn a_join_role_of_the_old_player_leaves_after_the_sync_of_the_new_link_failed() {
    let ways: [fn() -> Event; 3] = [
        || line("[VIP] Alex left the guild!"),
        || unlink_slash(7, "", &[]),
        || links("7", "Bob"),
    ];
    for given in [true, false] {
        for ends in ways {
            let (mut core, now) = relinked_while_discord_fails(given);
            let mut jobs = role_jobs(core.handle(ends(), now));
            jobs.extend(role_jobs(core.handle(
                fetched(
                    Fetch::UuidOfName("bob".into()),
                    r#"{"id":"b0bb0bb0bb0bb0bb0bb0bb0bb0bb0bb0","name":"Bob"}"#,
                ),
                now,
            )));
            assert!(removed(&jobs, EVENTS), "{given} {:?}: {jobs:?}", ends());
            assert!(removed(&jobs, JOIN), "{given} {:?}: {jobs:?}", ends());
        }
    }
}

// The bridge after a crash that let only these actions through, while member 7 was linked to
// Steve and had the join roles.
fn restarted_after(done: &[Action]) -> (Core, Instant) {
    let (settings, kept) = with_join_roles();
    let mut kept = Kept {
        player_names: directory_knows(&["Steve", "Alex"]),
        given_join_roles: JOIN_ROLES.map(|id| (STEVE, role(id))).to_vec(),
        ..kept
    };
    for action in done {
        match action {
            Action::Save(Part::Links(links)) => kept.links = links.clone(),
            Action::Save(Part::GivenJoinRoles(given)) => kept.given_join_roles = given.clone(),
            Action::Save(Part::WaitingRoleRemovals(waiting)) => {
                kept.waiting_role_removals = waiting.clone();
            }
            _ => {}
        }
    }
    core_with_bot_access((settings, kept))
}

// Whichever saves a crash cuts off, the next member who links Steve gets the join roles.
#[test]
fn a_crash_while_a_link_ends_leaves_no_given_join_role_of_the_old_player() {
    let ways: [fn() -> Event; 3] = [
        || unlink_slash(7, "", &[]),
        || links("8", "Steve"),
        || links("7", "Alex"),
    ];
    for ends in ways {
        let (mut core, now) = core_with_given_join_roles();
        core.handle(last_name(), now);
        let actions = core.handle(ends(), now);
        assert_eq!(saved_join_roles(&actions).first(), Some(&vec![]));
        for cut in 0..=actions.len() {
            let (mut core, now) = restarted_after(&actions[..cut]);
            let mut jobs = role_jobs(read_members(&mut core, now));
            jobs.extend(role_jobs(core.handle(last_name(), now)));
            jobs.extend(role_jobs(core.handle(links("8", "Steve"), now)));
            jobs.retain(|job| matches!(job, Action::SyncRoles(sync) if sync.member == role(8)));
            for id in JOIN_ROLES {
                assert!(added(&jobs, id), "{id} {:?} cut {cut}: {jobs:?}", ends());
            }
        }
    }
}

// Whichever saves a crash cuts off, member 7 loses the join roles once neither player is in the
// guild.
#[test]
fn a_crash_while_a_member_links_another_player_loses_no_given_join_role() {
    let (mut core, now) = core_with_given_join_roles();
    core.handle(line("[VIP] Alex joined the guild!"), now);
    core.handle(last_name(), now);
    let actions = core.handle(links("7", "Alex"), now);
    for cut in 0..=actions.len() {
        let (mut core, now) = restarted_after(&actions[..cut]);
        let jobs = role_jobs(first_list_without_steve(&mut core, now));
        for id in JOIN_ROLES {
            assert!(removed(&jobs, id), "{id} cut {cut}: {jobs:?}");
        }
    }
}
