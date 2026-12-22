use super::accounts::forcelink;
use super::auto_links::directory_knows;
use super::leaving_roles::{only, parts};
use super::members_page::BRIDGE_ACCOUNT;
use super::role_answers::{added, fails, list_without_steve, removed, with_join_roles};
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
fn last_name() -> Event {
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

fn given(actions: &[Action]) -> Vec<Vec<(PlayerUuid, NonZeroU64)>> {
    (actions.iter())
        .filter_map(|action| match action {
            Action::Save(Part::GivenJoinRoles(given)) => Some(given.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn a_link_to_a_player_outside_the_guild_takes_the_old_players_join_roles() {
    let (mut core, now) = core_with_given_join_roles();
    core.handle(last_name(), now);
    let actions = core.handle(links("7", "Alex"), now);
    assert_eq!(given(&actions), [[]]);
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
    assert_eq!(given(&actions), [[]]);
    let (saved, jobs) = parts(actions);
    assert_eq!(saved, []);
    let jobs = [only(jobs)];
    for id in [VERIFIED, MEMBER, EVENTS, JOIN] {
        assert!(added(&jobs, id) && !removed(&jobs, id), "{id}: {jobs:?}");
    }
    let answered = core.handle(confirmed(&jobs[0]), now);
    let alex = super::auto_links::link(7, "Alex").uuid;
    assert_eq!(given(&answered), [JOIN_ROLES.map(|id| (alex, role(id)))]);
}

#[test]
fn another_member_who_links_the_old_player_gets_the_join_roles() {
    let (mut core, now) = core_with_given_join_roles();
    core.handle(last_name(), now);
    let first = only(role_jobs(core.handle(links("7", "Alex"), now)));
    core.handle(confirmed(&first), now);
    let jobs = [only(role_jobs(core.handle(links("8", "Steve"), now)))];
    assert!(
        matches!(&jobs[0], Action::SyncRoles { member, .. } if *member == role(8)),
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
    assert_eq!(given(&actions), [[]; 0]);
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
    assert_eq!(given(&answered), [[]]);
    assert_eq!(waiting_removals(answered), [WaitingRemovals::default()]);
}

// Steve left the guild, and the removal of his join roles is on its way at the new link.
#[test]
fn a_join_role_whose_removal_fails_after_the_new_link_goes_again() {
    let (mut core, now) = core_with_given_join_roles();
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
