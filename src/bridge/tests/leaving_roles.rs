use super::accounts::{forcelink, unlink_slash};
use super::leaving_join_roles::answered;
use super::panel::{open, panel_press};
use super::player_links::{directory_knows, link};
use super::role_answers::{added, fails, list_without_steve, removed, with_join_roles};
use super::role_queue::{role_jobs, saved_removals, waiting_removals};
use super::roles::{
    EVENTS, JOIN, MEMBER, OFFICER, PLAIN, VERIFIED, bot_role_at, manage_roles, read_members, role,
    second_read_sent, synced_settings,
};
use super::*;

const NEW_VERIFIED: u64 = 40;
const NEWER_VERIFIED: u64 = 41;
const POSITIONS: [(u64, i64); 4] = [(VERIFIED, 5), (MEMBER, 6), (OFFICER, 7), (PLAIN, 8)];

fn unlinked(roles: &[u64]) -> WaitingRemovals {
    WaitingRemovals {
        dropped: Vec::new(),
        members: vec![(
            role(7),
            roles.iter().map(|&id| role(id)).collect(),
            Some(STEVE),
        )],
    }
}

// The dropped verified role that these members keep.
fn dropped_from(members: &[u64]) -> WaitingRemovals {
    WaitingRemovals {
        dropped: Vec::new(),
        members: (members.iter())
            .map(|&member| (role(member), vec![role(VERIFIED)], None))
            .collect(),
    }
}

// The members who lose the role with these jobs.
fn losing(jobs: &[Action], id: u64) -> Vec<u64> {
    (jobs.iter())
        .filter(|job| removed(std::slice::from_ref(job), id))
        .map(|job| match job {
            Action::SyncRoles(MemberSync { member, .. }) => member.get(),
            other => panic!("not a role sync: {other:?}"),
        })
        .collect()
}

fn failed(job: &Action) -> Event {
    role_answer(job, |_| RoleResult::Failed)
}

fn not_on_server(member: u64, in_run: bool) -> Event {
    Event::MemberSynced {
        server: Some(SERVER),
        member: role(member),
        in_run,
        outcome: SyncOutcome::NotOnServer,
    }
}

// The saves of the leaving roles, and the role jobs.
pub(super) fn parts(actions: Vec<Action>) -> (Vec<WaitingRemovals>, Vec<Action>) {
    (saved_removals(&actions), role_jobs(actions))
}

pub(super) fn only(mut jobs: Vec<Action>) -> Action {
    assert_eq!(jobs.len(), 1, "{jobs:?}");
    jobs.remove(0)
}

fn steve_unlinks(core: &mut Core, now: Instant) -> Action {
    only(role_jobs(core.handle(unlink_slash(7, "", &[]), now)))
}

#[test]
fn an_unlink_saves_its_leaving_roles_until_discord_confirms_that_they_are_gone() {
    let (mut core, now) = core_with_bot_access(synced_settings());
    let actions = core.handle(unlink_slash(7, "", &[]), now);
    let roles = [VERIFIED, MEMBER, OFFICER, PLAIN];
    let saved = Action::Save(Part::WaitingRoleRemovals(unlinked(&roles)));
    let save = actions.iter().position(|action| *action == saved);
    let sync = (actions.iter()).position(|action| matches!(action, Action::SyncRoles { .. }));
    assert!(save.is_some() && save < sync, "{actions:?}");
    let job = only(role_jobs(actions));
    let answered = core.handle(fails(&job, OFFICER), now);
    assert_eq!(waiting_removals(answered), [unlinked(&[OFFICER])]);
}

#[test]
fn the_leaving_roles_of_an_unlink_go_after_a_restart() {
    let (settings, kept) = synced_settings();
    let kept = Kept {
        links: Vec::new(),
        waiting_role_removals: unlinked(&[OFFICER]),
        ..kept
    };
    let (mut core, now) = connected_core_with((settings, kept));
    let jobs = role_jobs(core.handle(manage_roles(true), now));
    assert_eq!(losing(&jobs, OFFICER), [7]);
    let answered = core.handle(confirmed(&jobs[0]), now);
    assert_eq!(waiting_removals(answered), [WaitingRemovals::default()]);
}

#[test]
fn a_leaving_role_that_failed_goes_again_at_the_next_full_sync_only() {
    let (mut core, now) = core_with_bot_access(synced_settings());
    let listed = role_jobs(read_members(&mut core, now));
    core.handle(Event::RoleJobDone, now);
    core.handle(confirmed(&listed[0]), now);
    let job = steve_unlinks(&mut core, now);
    core.handle(failed(&job), now);
    let access = core.handle(bot_has_role_sync_permissions(), now);
    assert_eq!(role_jobs(access), []);
    let jobs = role_jobs(list_without_steve(&mut core, now));
    assert_eq!(losing(&jobs, OFFICER), [7]);
}

#[test]
fn a_new_link_keeps_the_roles_that_it_gives() {
    let (mut core, now) = core_with_bot_access(with_join_roles());
    let listed = role_jobs(read_members(&mut core, now));
    core.handle(Event::RoleJobDone, now);
    core.handle(confirmed(&listed[0]), now);
    let job = steve_unlinks(&mut core, now);
    let linked = core.handle(forcelink(3, &[ADMIN_ROLE], "7", "Steve"), now);
    // The officer gets no Member rank role, and the join roles wait for the sync that gives them.
    assert_eq!(waiting_removals(linked), [unlinked(&[PLAIN, EVENTS, JOIN])]);
    core.handle(failed(&job), now);
    let later = second_read_sent(&mut core, now);
    let mut jobs = role_jobs(core.handle(bot_has_role_sync_permissions(), later));
    jobs.extend(role_jobs(super::roles::list_again(&mut core, later)));
    assert_eq!(losing(&jobs, PLAIN).first(), Some(&7));
    for kept in [VERIFIED, MEMBER, OFFICER, EVENTS, JOIN] {
        assert_eq!(losing(&jobs, kept), [0; 0], "{kept}");
    }
}

// Until the first member list, the bridge cannot tell which roles the link gives, so it takes
// none that it may give.
#[test]
fn a_leaving_role_of_a_linked_member_waits_for_the_first_member_list() {
    let (settings, kept) = synced_settings();
    let kept = Kept {
        waiting_role_removals: unlinked(&[VERIFIED, OFFICER, PLAIN]),
        ..kept
    };
    let (mut core, now) = connected_core_with((settings, kept));
    let (saves, first) = parts(core.handle(manage_roles(true), now));
    assert_eq!(saves, [unlinked(&[OFFICER, PLAIN])]);
    assert!(!removed(&first, VERIFIED), "{first:?}");
    assert!(!removed(&first, OFFICER), "{first:?}");
    let listed = role_jobs(read_members(&mut core, now));
    assert!(!removed(&listed, OFFICER), "{listed:?}");
    assert!(removed(&listed, PLAIN), "{listed:?}");
}

#[test]
fn a_member_who_is_not_on_the_server_has_no_leaving_roles() {
    let (mut core, now) = core_with_bot_access(synced_settings());
    steve_unlinks(&mut core, now);
    let answered = core.handle(not_on_server(7, false), now);
    assert_eq!(waiting_removals(answered), [WaitingRemovals::default()]);
}

// The bot's role moves above the officer role later.
#[test]
fn an_unlink_keeps_a_role_above_the_bot_until_the_bot_moves_above_it() {
    let (mut core, now) = connected_core_with(synced_settings());
    let positions = [(VERIFIED, 5), (MEMBER, 6), (OFFICER, 25), (PLAIN, 7)];
    core.handle(bot_role_at(20, &positions), now);
    let job = steve_unlinks(&mut core, now);
    let answered = core.handle(confirmed(&job), now);
    assert_eq!(waiting_removals(answered), [unlinked(&[OFFICER])]);
    let same = core.handle(bot_role_at(20, &positions), now);
    assert_eq!(role_jobs(same), []);
    let moved = role_jobs(core.handle(bot_role_at(40, &positions), now));
    assert_eq!(losing(&moved, OFFICER), [7]);
    // The removal is on its way, so another access sends no second one.
    let again = core.handle(bot_role_at(40, &positions), now);
    assert_eq!(role_jobs(again), []);
}

// Three linked members, and a new verified role, so a sync run takes the old one.
fn run_that_drops_a_role() -> (Core, Instant, Action) {
    let (mut core, now) = connected_core_with((
        settings().with_verified_role(Some(role(VERIFIED))),
        Kept {
            links: vec![link(7, "Steve"), link(8, "Alex"), link(9, "Bob")],
            player_names: directory_knows(&["Steve", "Alex", "Bob"]),
            ..Kept::default()
        },
    ));
    core.handle(bot_role_at(20, &POSITIONS), now);
    open(&mut core, now);
    let new = NEW_VERIFIED.to_string();
    let press = panel_press("set:discord.verified_role", &[&new], "b1");
    let started = role_jobs(core.handle(press, now));
    (core, now, only(started))
}

// The run's next job, after this answer.
fn next(core: &mut Core, answer: Event, now: Instant) -> Action {
    only(role_jobs(core.handle(answer, now)))
}

#[test]
fn a_dropped_role_that_one_member_kept_goes_again_from_that_member() {
    let (mut core, now, steve) = run_that_drops_a_role();
    let alex = next(&mut core, confirmed(&steve), now);
    let bob = next(&mut core, fails(&alex, VERIFIED), now);
    let ended = core.handle(confirmed(&bob), now);
    assert_eq!(waiting_removals(ended), [dropped_from(&[8])]);
    let access = core.handle(bot_role_at(20, &POSITIONS), now);
    assert_eq!(role_jobs(access), []);
    core.handle(Event::Tick, now);
    let listed = role_jobs(feed_online_list(&mut core, now));
    assert_eq!(losing(&listed, VERIFIED), [8]);
}

#[test]
fn a_run_that_loses_manage_roles_keeps_the_dropped_role_of_the_later_members() {
    let (mut core, now, steve) = run_that_drops_a_role();
    core.handle(manage_roles(false), now);
    let alex = next(&mut core, confirmed(&steve), now);
    assert!(!removed(std::slice::from_ref(&alex), VERIFIED), "{alex:?}");
    let bob = next(&mut core, confirmed(&alex), now);
    let ended = core.handle(confirmed(&bob), now);
    assert_eq!(waiting_removals(ended).last(), Some(&dropped_from(&[8, 9])));
    let granted = role_jobs(core.handle(manage_roles(true), now));
    assert_eq!(losing(&granted, VERIFIED), [8, 9]);
}

#[test]
fn a_stopped_run_keeps_the_dropped_role_of_the_member_in_flight() {
    let (mut core, now, steve) = run_that_drops_a_role();
    let stopped = core.handle(panel_press("roles:stop", &[], "b2"), now);
    let [saved] = &waiting_removals(stopped)[..] else {
        panic!("not one save");
    };
    let mut members: Vec<u64> = saved.members.iter().map(|(id, ..)| id.get()).collect();
    members.sort_unstable();
    assert_eq!(members, [7, 8, 9]);
    let answered = core.handle(confirmed(&steve), now);
    assert_eq!(waiting_removals(answered), [dropped_from(&[8, 9])]);
}

fn sets_verified_role(core: &mut Core, id: u64, now: Instant) -> Vec<Action> {
    let press = panel_press("set:discord.verified_role", &[&id.to_string()], "b1");
    core.handle(press, now)
}

// An admin sets the old verified role again and replaces it again before the last answer of the
// stopped run.
#[test]
fn the_end_of_a_stopped_run_keeps_a_role_that_was_dropped_again() {
    let (mut core, now, steve) = run_that_drops_a_role();
    core.handle(panel_press("roles:stop", &[], "b2"), now);
    core.handle(manage_roles(false), now);
    sets_verified_role(&mut core, VERIFIED, now);
    sets_verified_role(&mut core, NEW_VERIFIED, now);
    core.handle(confirmed(&steve), now);
    let granted = role_jobs(core.handle(manage_roles(true), now));
    assert_eq!(losing(&granted, VERIFIED), [7]);
}

// The old verified role is set again while the run passes Alex.
#[test]
fn the_end_of_a_run_keeps_a_role_that_was_dropped_again() {
    let (mut core, now, steve) = run_that_drops_a_role();
    core.handle(manage_roles(false), now);
    sets_verified_role(&mut core, VERIFIED, now);
    let alex = next(&mut core, confirmed(&steve), now);
    let bob = next(&mut core, confirmed(&alex), now);
    sets_verified_role(&mut core, NEW_VERIFIED, now);
    core.handle(confirmed(&bob), now);
    let granted = role_jobs(core.handle(manage_roles(true), now));
    let jobs = answered(&mut core, granted, now);
    assert!(losing(&jobs, VERIFIED).contains(&8), "{jobs:?}");
}

#[test]
fn a_run_after_a_stop_takes_the_role_that_the_last_answer_failed_to_take() {
    let (mut core, now, steve) = run_that_drops_a_role();
    core.handle(panel_press("roles:stop", &[], "b2"), now);
    sets_verified_role(&mut core, NEWER_VERIFIED, now);
    let again = next(&mut core, fails(&steve, VERIFIED), now);
    assert_eq!(losing(&[again], VERIFIED), [7]);
}

// The stopped run no longer reaches Steve, so nothing asks for the role before the next full sync.
#[test]
fn a_role_that_failed_after_a_run_started_over_and_stopped_waits_for_a_full_sync() {
    let (mut core, now, steve) = run_that_drops_a_role();
    sets_verified_role(&mut core, NEWER_VERIFIED, now);
    core.handle(panel_press("roles:stop", &[], "b2"), now);
    core.handle(fails(&steve, VERIFIED), now);
    let access = role_jobs(core.handle(bot_role_at(20, &POSITIONS), now));
    assert_eq!(losing(&access, VERIFIED), [8, 9]);
}

// No member was linked at the first access, so no sync run took the dropped role.
#[test]
fn a_dropped_role_that_goes_with_a_member_list_stays_saved_until_the_answer() {
    let (settings, kept) = synced_settings();
    let kept = Kept {
        links: Vec::new(),
        waiting_role_removals: WaitingRemovals {
            dropped: vec![role(JOIN)],
            members: Vec::new(),
        },
        ..kept
    };
    let (mut core, now) = core_with_bot_access((settings, kept));
    let linked = only(role_jobs(
        core.handle(forcelink(3, &[ADMIN_ROLE], "7", "Steve"), now),
    ));
    core.handle(confirmed(&linked), now);
    let (saves, jobs) = parts(read_members(&mut core, now));
    let left = WaitingRemovals {
        dropped: Vec::new(),
        members: vec![(role(7), vec![role(JOIN)], None)],
    };
    assert_eq!(saves, [left]);
    assert_eq!(losing(&jobs, JOIN), [7]);
    let answered = core.handle(confirmed(&jobs[0]), now);
    assert_eq!(waiting_removals(answered), [WaitingRemovals::default()]);
}

// The run skips a member without a link, so the unlink takes the dropped role too.
#[test]
fn an_unlink_during_a_run_takes_the_dropped_role_too() {
    let (mut core, now, _) = run_that_drops_a_role();
    let unlinked = role_jobs(core.handle(unlink_slash(9, "", &[]), now));
    assert_eq!(losing(&unlinked, VERIFIED), [9]);
}

// Without a synced role, the run has nothing to do for a member while the bot cannot take the
// old one.
#[test]
fn a_dropped_role_above_the_bot_leaves_once_the_bot_moves_above_it() {
    let (mut core, now) = connected_core_with((
        settings().with_verified_role(Some(role(VERIFIED))),
        Kept {
            links: vec![link(7, "Steve"), link(8, "Alex")],
            player_names: directory_knows(&["Steve", "Alex"]),
            ..Kept::default()
        },
    ));
    core.handle(bot_role_at(3, &POSITIONS), now);
    open(&mut core, now);
    let press = panel_press("set:discord.verified_role", &[], "b1");
    let (saves, jobs) = parts(core.handle(press, now));
    assert_eq!(jobs, []);
    assert_eq!(saves.last(), Some(&dropped_from(&[7, 8])));
    let moved = role_jobs(core.handle(bot_role_at(20, &POSITIONS), now));
    assert_eq!(losing(&moved, VERIFIED), [7, 8]);
}

// Sets the verified role to another one, and then the old one as a join role while the run goes.
fn verified_role_becomes_a_join_role(core: &mut Core, now: Instant) -> (Action, WaitingRemovals) {
    open(core, now);
    let new = NEW_VERIFIED.to_string();
    let started = core.handle(panel_press("set:discord.verified_role", &[&new], "b1"), now);
    let (mut saves, jobs) = parts(started);
    let old = VERIFIED.to_string();
    let joined = core.handle(panel_press("set:discord.join_roles", &[&old], "b2"), now);
    saves.extend(waiting_removals(joined));
    (
        only(jobs),
        saves.pop().expect("the run saves the dropped role"),
    )
}

// Until the first member list, the bridge cannot tell whether the join role is the member's.
#[test]
fn a_dropped_role_that_is_now_a_join_role_stays_with_a_guild_member_after_a_restart() {
    let (mut core, now) = core_with_bot_access(synced_settings());
    let listed = role_jobs(read_members(&mut core, now));
    core.handle(confirmed(&listed[0]), now);
    let (first, saved) = verified_role_becomes_a_join_role(&mut core, now);
    let given = role_jobs(core.handle(confirmed(&first), now));
    assert!(added(&given, VERIFIED), "{given:?}");
    let (settings, kept) = synced_settings();
    let settings = settings
        .with_verified_role(Some(role(NEW_VERIFIED)))
        .with_join_roles(vec![role(VERIFIED)]);
    let kept = Kept {
        waiting_role_removals: saved,
        given_join_roles: vec![(STEVE, role(VERIFIED))],
        ..kept
    };
    let (mut core, now) = connected_core_with((settings, kept));
    let started = role_jobs(core.handle(manage_roles(true), now));
    assert!(added(&started, NEW_VERIFIED), "{started:?}");
    assert!(!removed(&started, VERIFIED), "{started:?}");
    let ended = core.handle(confirmed(&started[0]), now);
    assert_eq!(waiting_removals(ended).last(), Some(&dropped_from(&[7])));
    let (saves, listed) = parts(read_members(&mut core, now));
    assert_eq!(saves.last(), Some(&WaitingRemovals::default()));
    assert!(!removed(&listed, VERIFIED), "{listed:?}");
}

#[test]
fn a_dropped_role_that_is_now_a_join_role_stays_when_the_run_starts_over() {
    let (settings, kept) = synced_settings();
    let kept = Kept {
        links: vec![link(7, "Steve"), link(8, "Alex")],
        player_names: directory_knows(&["Steve", "Alex"]),
        ..kept
    };
    let (mut core, now) = core_with_bot_access((settings, kept));
    for job in role_jobs(read_members(&mut core, now)) {
        core.handle(confirmed(&job), now);
    }
    let (first, _) = verified_role_becomes_a_join_role(&mut core, now);
    let steve = next(&mut core, confirmed(&first), now);
    assert!(added(std::slice::from_ref(&steve), VERIFIED), "{steve:?}");
    let alex = next(&mut core, confirmed(&steve), now);
    core.handle(panel_press("set:discord.verified_role", &["41"], "b3"), now);
    let again = [next(&mut core, confirmed(&alex), now)];
    assert!(removed(&again, NEW_VERIFIED), "{again:?}");
    assert!(!removed(&again, VERIFIED), "{again:?}");
}

// The refusal also holds back the join role, so no answer counts it as given.
#[test]
fn a_dropped_role_that_is_now_a_join_role_leaves_after_a_refusal_and_an_unlink() {
    let (mut core, now) = core_with_bot_access(synced_settings());
    let listed = role_jobs(read_members(&mut core, now));
    core.handle(confirmed(&listed[0]), now);
    let (first, _) = verified_role_becomes_a_join_role(&mut core, now);
    let refused = role_answer(&first, |role| {
        if role == VERIFIED {
            RoleResult::Refused
        } else {
            RoleResult::Done
        }
    });
    let again = next(&mut core, refused, now);
    core.handle(confirmed(&again), now);
    let saved = waiting_removals(core.handle(unlink_slash(7, "", &[]), now));
    let [WaitingRemovals { members, .. }] = &saved[..] else {
        panic!("not one save: {saved:?}");
    };
    let leaving = members.iter().flat_map(|(_, roles, _)| roles);
    assert!(
        leaving
            .into_iter()
            .any(|leaving| *leaving == role(VERIFIED))
    );
}

// The join role setting gives the role to guild members only.
#[test]
fn a_dropped_role_that_is_now_a_join_role_leaves_a_member_outside_the_guild() {
    let (mut core, now) = core_with_bot_access(synced_settings());
    let listed = role_jobs(read_members(&mut core, now));
    core.handle(confirmed(&listed[0]), now);
    let left = role_jobs(core.handle(line("[VIP] Steve left the guild!"), now));
    core.handle(confirmed(&left[0]), now);
    let (first, _) = verified_role_becomes_a_join_role(&mut core, now);
    let again = next(&mut core, fails(&first, VERIFIED), now);
    assert_eq!(losing(&[again], VERIFIED), [7]);
}
