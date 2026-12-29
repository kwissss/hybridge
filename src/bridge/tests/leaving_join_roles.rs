use super::accounts::{forcelink, unlink_slash};
use super::leaving_roles::{only, parts};
use super::panel::{open, panel_press};
use super::player_links::{directory_knows, link};
use super::replaced_links::last_name;
use super::role_answers::{added, list_without_steve, removed, saved_join_roles, with_join_roles};
use super::role_queue::{role_jobs, waiting_removals};
use super::roles::{
    EVENTS, JOIN, MEMBER, VERIFIED, bot_role_at, list_again, manage_roles, read_members, role,
    second_read_sent, synced_settings,
};
use super::*;

const LEFT: &str = "[VIP] Steve left the guild!";
const NEW_VERIFIED: u64 = 40;

fn steve_links_again() -> Event {
    forcelink(3, &[ADMIN_ROLE], "7", "Steve")
}

fn sets_verified_role(core: &mut Core, now: Instant) -> Vec<Action> {
    open(core, now);
    let new = NEW_VERIFIED.to_string();
    role_jobs(core.handle(panel_press("set:discord.verified_role", &[&new], "b1"), now))
}

// Discord does this with the role, and changes the others.
fn with_result(job: &Action, id: u64, result: RoleResult) -> Event {
    role_answer(
        job,
        |role| {
            if role == id { result } else { RoleResult::Done }
        },
    )
}

// Answers the jobs, and each job that an answer sends, and gives all of them back.
pub(super) fn answered(core: &mut Core, mut jobs: Vec<Action>, now: Instant) -> Vec<Action> {
    let mut done = Vec::new();
    while !jobs.is_empty() {
        let job = jobs.remove(0);
        jobs.extend(role_jobs(core.handle(confirmed(&job), now)));
        jobs.extend(role_jobs(core.handle(Event::RoleJobDone, now)));
        done.push(job);
    }
    done
}

// The first member list, which shows a guild without Steve.
pub(super) fn first_list_without_steve(core: &mut Core, now: Instant) -> Vec<Action> {
    core.handle(Event::Tick, now);
    let mut actions = Vec::new();
    for text in [
        "-----------------------------------------------------",
        "Guild Name: Quiet Harbor Lanterns",
        "                             -- Guild Master --",
        "[VIP+] TIDEWATERRRRRRRR ●  ",
        "Total Members: 1",
        "Online Members: 1",
        "-----------------------------------------------------",
    ] {
        actions.extend(core.handle(line(text), now));
    }
    actions.extend(core.handle(last_name(), now));
    actions
}

// The verified role is a join role too, and the first member list has not come. The sync of the
// new link gives the verified role to Steve.
fn verified_before_the_list() -> (Core, Instant, Action) {
    let (settings, kept) = synced_settings();
    let settings = settings.with_join_roles(vec![role(VERIFIED), role(EVENTS)]);
    let (mut core, now) = core_with_bot_access((settings, kept));
    let job = only(role_jobs(core.handle(steve_links_again(), now)));
    let jobs = std::slice::from_ref(&job);
    assert!(added(jobs, VERIFIED) && !added(jobs, EVENTS), "{jobs:?}");
    (core, now, job)
}

// Staff gave EVENTS by hand, so it stays.
#[test]
fn a_verified_role_given_before_the_member_list_is_no_given_join_role() {
    for before_the_answer in [false, true] {
        let (mut core, now, job) = verified_before_the_list();
        if !before_the_answer {
            let answer = core.handle(confirmed(&job), now);
            assert_eq!(saved_join_roles(&answer), [[]; 0]);
        }
        let unlinked = role_jobs(core.handle(unlink_slash(7, "", &[]), now));
        assert!(removed(&unlinked, VERIFIED), "{unlinked:?}");
        assert!(!removed(&unlinked, EVENTS), "{unlinked:?}");
    }
}

#[test]
fn another_verified_role_before_the_member_list_takes_no_join_role_that_staff_gave() {
    for before_the_answer in [false, true] {
        let (mut core, now, job) = verified_before_the_list();
        let mut jobs = Vec::new();
        if before_the_answer {
            jobs.push(job);
        } else {
            core.handle(confirmed(&job), now);
        }
        jobs.extend(sets_verified_role(&mut core, now));
        jobs.extend(role_jobs(first_list_without_steve(&mut core, now)));
        let mut jobs = answered(&mut core, jobs, now);
        jobs.extend(role_jobs(core.handle(bot_has_role_sync_permissions(), now)));
        assert!(removed(&jobs, VERIFIED), "{jobs:?}");
        assert!(!removed(&jobs, EVENTS), "{jobs:?}");
    }
}

// Steve left the guild, and Discord took JOIN and answered this for EVENTS.
fn left_with_events(result: RoleResult) -> (Core, Instant, Vec<Action>) {
    let (mut core, now) = core_with_bot_access(with_join_roles());
    let listed = only(role_jobs(read_members(&mut core, now)));
    core.handle(confirmed(&listed), now);
    let left = only(role_jobs(core.handle(line(LEFT), now)));
    let jobs = std::slice::from_ref(&left);
    assert!(removed(jobs, JOIN) && removed(jobs, EVENTS), "{jobs:?}");
    let answer = core.handle(with_result(&left, EVENTS, result), now);
    (core, now, answer)
}

// Staff gave JOIN back by hand after Discord had taken it.
#[test]
fn a_taken_join_role_goes_no_second_time_while_another_one_stays() {
    for result in [RoleResult::Refused, RoleResult::Failed] {
        let (mut core, now, _) = left_with_events(result);
        core.handle(Event::RoleJobDone, now);
        let mut jobs = role_jobs(core.handle(steve_links_again(), now));
        jobs.extend(role_jobs(list_without_steve(&mut core, now)));
        jobs.extend(role_jobs(core.handle(unlink_slash(7, "", &[]), now)));
        assert!(removed(&jobs, MEMBER), "{result:?}: {jobs:?}");
        assert!(!removed(&jobs, JOIN), "{result:?}: {jobs:?}");
        assert_eq!(
            removed(&jobs, EVENTS),
            result == RoleResult::Failed,
            "{jobs:?}"
        );
    }
}

#[test]
fn a_refused_join_role_of_a_member_who_left_is_the_only_one_that_goes_after_a_restart() {
    let (_, _, answer) = left_with_events(RoleResult::Refused);
    let [given] = &saved_join_roles(&answer)[..] else {
        panic!("{answer:?}");
    };
    let given = given.clone();
    let [waiting] = &waiting_removals(answer)[..] else {
        panic!("no save of the leaving role");
    };
    let (settings, kept) = with_join_roles();
    let kept = Kept {
        given_join_roles: given,
        waiting_role_removals: waiting.clone(),
        ..kept
    };
    let (mut core, now) = core_with_bot_access((settings, kept));
    let jobs = role_jobs(first_list_without_steve(&mut core, now));
    assert!(removed(&jobs, EVENTS), "{jobs:?}");
    assert!(!removed(&jobs, JOIN), "{jobs:?}");
}

// JOIN is above the bot's role when Steve leaves, so no answer names it.
#[test]
fn a_join_role_above_the_bot_leaves_alone_once_the_bot_moves_above_it() {
    let (settings, kept) = with_join_roles();
    let kept = Kept {
        given_join_roles: vec![(STEVE, role(EVENTS)), (STEVE, role(JOIN))],
        ..kept
    };
    let (mut core, now) = connected_core_with((settings, kept));
    let positions = [(EVENTS, 5), (JOIN, 25)];
    core.handle(bot_role_at(20, &positions), now);
    let listed = only(role_jobs(read_members(&mut core, now)));
    core.handle(confirmed(&listed), now);
    let left = only(role_jobs(core.handle(line(LEFT), now)));
    core.handle(confirmed(&left), now);
    let jobs = role_jobs(core.handle(steve_links_again(), now));
    assert!(!removed(&jobs, EVENTS), "{jobs:?}");
    let moved = core.handle(bot_role_at(40, &positions), now);
    let jobs = answered(&mut core, role_jobs(moved), now);
    assert!(removed(&jobs, JOIN), "{jobs:?}");
    assert!(!removed(&jobs, EVENTS), "{jobs:?}");
}

// Discord failed to take EVENTS, so a new join gives the join roles again, as after any leave.
#[test]
fn a_member_who_joins_again_gets_the_join_role_that_did_not_leave() {
    let (mut core, now, _) = left_with_events(RoleResult::Failed);
    let (saves, joined) = parts(core.handle(line("[VIP] Steve joined the guild!"), now));
    assert_eq!(saves, [WaitingRemovals::default()]);
    assert!(added(&joined, EVENTS) && added(&joined, JOIN), "{joined:?}");
    let left = role_jobs(core.handle(line(LEFT), now));
    assert!(removed(&left, EVENTS) && removed(&left, JOIN), "{left:?}");
}

// A member who is not on the server has no role.
#[test]
fn a_member_who_left_the_server_has_no_refused_join_role_anymore() {
    let (mut core, now, _) = left_with_events(RoleResult::Refused);
    let again = only(role_jobs(core.handle(steve_links_again(), now)));
    let gone = Event::MemberSynced {
        server: Some(SERVER),
        member: role(7),
        in_run: false,
        outcome: SyncOutcome::NotOnServer,
    };
    assert!(added(std::slice::from_ref(&again), VERIFIED), "{again:?}");
    let answer = core.handle(gone, now);
    assert_eq!(saved_join_roles(&answer), [[]]);
    assert_eq!(waiting_removals(answer), [WaitingRemovals::default()]);
}

// Member 7 unlinks and links again while Discord is slow, and a run that would take the old
// guild member role stops at member 8. The new link gave the role after the unlink took it.
#[test]
fn a_role_that_a_later_sync_gives_again_stays_a_leaving_role() {
    let (settings, kept) = synced_settings();
    let kept = Kept {
        links: vec![link(7, "Steve"), link(8, "Alex")],
        player_names: directory_knows(&["Steve", "Alex"]),
        ..kept
    };
    let (mut core, now) = core_with_bot_access((settings, kept));
    let mut listed = role_jobs(read_members(&mut core, now));
    listed.extend(role_jobs(core.handle(last_name(), now)));
    answered(&mut core, listed, now);
    let unlinked = only(role_jobs(core.handle(unlink_slash(7, "", &[]), now)));
    let linked = only(role_jobs(core.handle(steve_links_again(), now)));
    assert!(added(std::slice::from_ref(&linked), MEMBER), "{linked:?}");
    open(&mut core, now);
    let set = panel_press("set:discord.guild_member_roles", &["35"], "b1");
    let alex = only(role_jobs(core.handle(set, now)));
    let stopped = core.handle(panel_press("roles:stop", &[], "b2"), now);
    assert_eq!(waiting_removals(stopped).len(), 1);
    answered(&mut core, vec![unlinked, linked, alex], now);
    let later = second_read_sent(&mut core, now);
    let next = role_jobs(list_again(&mut core, later));
    assert!(removed(&next, MEMBER), "{next:?}");
}

// The bot loses Manage Roles while Discord is slow to take the join roles of Steve, who joins the
// guild again and unlinks. Discord then refuses to take them.
#[test]
fn an_unlink_takes_the_join_roles_whose_removal_was_still_on_its_way() {
    let (mut core, now) = core_with_bot_access(with_join_roles());
    let listed = role_jobs(read_members(&mut core, now));
    answered(&mut core, listed, now);
    let left = only(role_jobs(core.handle(line(LEFT), now)));
    assert!(removed(std::slice::from_ref(&left), EVENTS), "{left:?}");
    core.handle(manage_roles(false), now);
    core.handle(line("[VIP] Steve joined the guild!"), now);
    core.handle(unlink_slash(7, "", &[]), now);
    core.handle(role_answer(&left, |_| RoleResult::Refused), now);
    let mut jobs = role_jobs(core.handle(Event::RoleJobDone, now));
    jobs.extend(role_jobs(core.handle(manage_roles(true), now)));
    jobs.extend(role_jobs(list_without_steve(&mut core, now)));
    assert!(removed(&jobs, MEMBER), "{jobs:?}");
    assert!(removed(&jobs, EVENTS), "{jobs:?}");
}
