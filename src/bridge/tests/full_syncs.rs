use super::player_links::{directory_knows, link};
use super::role_answers::list_without_steve;
use super::role_queue::{core_with_many_links, role_jobs};
use super::roles::{
    MEMBER, MEMBERS, OFFICER, PLAIN, VERIFIED, list_again, manage_roles, read_members, role,
    second_read_sent, sync, synced_settings,
};
use super::*;

fn core_with_two_links(change: impl FnOnce(Settings) -> Settings) -> (Core, Instant) {
    let (settings, kept) = synced_settings();
    core_with_bot_access((
        change(settings),
        Kept {
            links: vec![link(7, "Steve"), link(8, "Alex")],
            player_names: directory_knows(&["Steve", "Alex"]),
            ..kept
        },
    ))
}

pub(super) fn read_of(members: &[u64]) -> Action {
    Action::ReadLinkedMembers {
        server: Some(SERVER),
        members: members.iter().map(|&member| role(member)).collect(),
    }
}

fn is_read(action: &Action) -> bool {
    matches!(action, Action::ReadLinkedMembers { .. })
}

#[test]
fn a_full_sync_reads_its_members_once_ahead_of_their_role_syncs() {
    let (mut core, now) = core_with_two_links(|settings| settings);
    let listed = read_members(&mut core, now);
    let read = (listed.iter().position(is_read)).expect("the sync reads its members");
    let (before, after) = listed.split_at(read);
    assert_eq!(after[0], read_of(&[7, 8]));
    assert!(!after[1..].iter().any(is_read), "{listed:?}");
    let before = (before.iter()).any(|action| matches!(action, Action::SyncRoles { .. }));
    assert!(!before, "{listed:?}");
    let synced: Vec<u64> = (after.iter())
        .filter_map(|action| match action {
            Action::SyncRoles(sync) => Some(sync.member.get()),
            _ => None,
        })
        .collect();
    assert_eq!(synced, [7, 8]);
}

#[test]
fn a_sync_of_one_member_reads_no_list() {
    let (mut core, now) = core_with_two_links(|settings| settings);
    read_members(&mut core, now);
    let demoted = core.handle(line("[VIP] Steve was demoted from Officer to Member"), now);
    assert!(!demoted.iter().any(is_read), "{demoted:?}");
    assert_eq!(role_jobs(demoted).len(), 1);
}

// Without Manage Roles and without nickname sync, no role job sends a request.
#[test]
fn a_full_sync_that_changes_nobody_reads_no_list() {
    for (granted, reads) in [(true, 1), (false, 0)] {
        let (mut core, now) = core_with_two_links(|settings| settings.with_sync_nicknames(false));
        core.handle(manage_roles(granted), now);
        let listed = read_members(&mut core, now);
        let found = listed.iter().filter(|action| is_read(action)).count();
        assert_eq!(found, reads, "{listed:?}");
    }
}

// The queue is full after the first member list, so the reads of the later ones wait. Their role
// syncs join the waiting ones, so the newest read goes ahead of them all.
#[test]
fn at_most_one_read_waits_and_it_goes_ahead_of_the_waiting_syncs() {
    let (mut core, now) = core_with_many_links(|settings| settings);
    read_members(&mut core, now);
    let later = list_without_steve(&mut core, now);
    assert!(!later.iter().any(is_read), "{later:?}");
    let later = list_without_steve(&mut core, now + Duration::from_secs(6 * 3600));
    assert!(!later.iter().any(is_read), "{later:?}");
    let now = now + Duration::from_secs(12 * 3600);

    let next = core.handle(Event::RoleJobDone, now);
    let [Action::ReadLinkedMembers { members, .. }] = &next[..] else {
        panic!("{next:?}");
    };
    assert_eq!(members.len(), 300);
    let rest: Vec<Action> = (0..1000)
        .flat_map(|_| core.handle(Event::RoleJobDone, now))
        .collect();
    assert!(!rest.iter().any(is_read), "{rest:?}");
    assert_eq!(role_jobs(rest).len(), 300);
}

#[test]
fn full_syncs_during_a_read_become_one() {
    let (mut core, now) = core_with_two_links(|settings| settings);
    let mut sent = read_members(&mut core, now);
    // Control: the first member list starts a full sync.
    assert_eq!(sent.iter().filter(|action| is_read(action)).count(), 1);
    for hours in 0..4 {
        sent.extend(list_without_steve(
            &mut core,
            now + Duration::from_secs(hours * 6 * 3600),
        ));
    }
    let now = now + Duration::from_secs(40 * 3600);
    sent.extend((0..50).flat_map(|_| core.handle(Event::RoleJobDone, now)));
    let reads = sent.iter().filter(|action| is_read(action)).count();
    assert_eq!(reads, 2, "reads of the server's members");
}

#[test]
fn a_member_syncs_at_once_during_a_read_while_no_job_waits() {
    let (mut core, now) = core_with_two_links(|settings| settings);
    read_members(&mut core, now);
    let demoted = core.handle(line("[VIP] Steve was demoted from Officer to Member"), now);
    assert_eq!(
        role_jobs(demoted),
        [sync(
            &[VERIFIED, MEMBER, PLAIN],
            &[OFFICER],
            "Steve is Member in the guild"
        )]
    );
}

#[test]
fn a_member_who_waits_behind_a_held_read_gets_the_newest_roles() {
    let (mut core, now) = core_with_two_links(|settings| settings);
    read_members(&mut core, now);
    let now = second_read_sent(&mut core, now);
    assert_eq!(role_jobs(list_again(&mut core, now)), []);
    let demoted = core.handle(line("[VIP] Steve was demoted from Officer to Member"), now);
    assert_eq!(role_jobs(demoted), []);

    let next = core.handle(Event::RoleJobDone, now);
    assert_eq!(next[0], read_of(&[7, 8]));
    let next = role_jobs(next);
    assert_eq!(
        next[0],
        sync(
            &[VERIFIED, MEMBER, PLAIN],
            &[OFFICER],
            "Steve is Officer in the guild; Steve is Member in the guild"
        )
    );
    assert_eq!(next.len(), 2, "{next:?}");
}

#[test]
fn only_the_event_that_completes_a_member_list_notes_a_full_sync() {
    let (mut core, now) = core_with_two_links(|settings| settings);
    core.handle(Event::Tick, now);
    let noted = MEMBERS.map(|text| core.handle_traced(line(text), now).1.full_sync);
    let (last, before) = noted.split_last().expect("the list has lines");
    assert!(*last && !before.contains(&true), "{noted:?}");

    let demoted = line("[VIP] Steve was demoted from Officer to Member");
    let (actions, note) = core.handle_traced(demoted, now);
    assert_eq!(role_jobs(actions).len(), 1);
    assert!(!note.full_sync);
}
