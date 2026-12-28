use super::members_page::BRIDGE_ACCOUNT;
use super::panel::{open, panel_press};
use super::role_queue::role_jobs;
use super::roles::{
    EVENTS, JOIN, MEMBER, PLAIN, read_members, role, second_read_sent, synced_settings,
};
use super::*;

const DEMOTED: &str = "[VIP] Steve was demoted from Officer to Member";
const LEFT: &str = "[VIP] Steve left the guild!";

pub(super) fn with_join_roles() -> (Settings, Kept) {
    let (settings, kept) = synced_settings();
    (
        settings.with_join_roles(vec![role(EVENTS), role(JOIN)]),
        kept,
    )
}

pub(super) fn added(jobs: &[Action], id: u64) -> bool {
    jobs.iter().any(
        |job| matches!(job, Action::SyncRoles(MemberSync { add, .. }) if add.contains(&role(id))),
    )
}

pub(super) fn removed(jobs: &[Action], id: u64) -> bool {
    jobs.iter()
        .any(|job| matches!(job, Action::SyncRoles(sync) if sync.remove.contains(&role(id))))
}

// The join roles of each save.
fn given(actions: &[Action]) -> Vec<Vec<u64>> {
    (saved_join_roles(actions).iter())
        .map(|given| given.iter().map(|(_, role)| role.get()).collect())
        .collect()
}

// The saves of the given join roles.
pub(super) fn saved_join_roles(actions: &[Action]) -> Vec<Vec<(PlayerUuid, NonZeroU64)>> {
    (actions.iter())
        .filter_map(|action| match action {
            Action::Save(Part::GivenJoinRoles(given)) => Some(given.clone()),
            _ => None,
        })
        .collect()
}

// Discord fails this role and changes the others.
pub(super) fn fails(job: &Action, failed: u64) -> Event {
    role_answer(job, |role| {
        if role == failed {
            RoleResult::Failed
        } else {
            RoleResult::Done
        }
    })
}

// The next member list, 6 hours after the first, which shows a guild without Steve.
pub(super) fn list_without_steve(core: &mut Core, now: Instant) -> Vec<Action> {
    let later = second_read_sent(core, now);
    let list = [
        "-----------------------------------------------------",
        "Guild Name: Quiet Harbor Lanterns",
        "                             -- Guild Master --",
        "[VIP+] TIDEWATERRRRRRRR ●  ",
        "Total Members: 1",
        "Online Members: 1",
        "-----------------------------------------------------",
    ];
    let mut actions: Vec<Action> = (list.iter())
        .flat_map(|text| core.handle(line(text), later))
        .collect();
    // The last pending name of the list, so the bridge knows that Steve is outside.
    let account = format!(
        r#"{{"id":"{}","name":"TIDEWATERRRRRRRR"}}"#,
        BRIDGE_ACCOUNT.as_str()
    );
    let named = fetched(Fetch::UuidOfName("tidewaterrrrrrrr".into()), &account);
    actions.extend(core.handle(named, later));
    actions
}

#[test]
fn a_join_role_that_failed_in_a_run_goes_again_with_the_next_sync() {
    let (mut core, now) = core_with_bot_access(synced_settings());
    let listed = role_jobs(read_members(&mut core, now));
    core.handle(confirmed(&listed[0]), now);
    open(&mut core, now);
    let set = panel_press("set:discord.join_roles", &["36"], "b1");
    let run = role_jobs(core.handle(set, now));
    assert!(added(&run, JOIN), "{run:?}");
    assert_eq!(given(&core.handle(fails(&run[0], JOIN), now)), [[0; 0]; 0]);
    let next = role_jobs(core.handle(line(DEMOTED), now));
    assert!(added(&next, JOIN), "{next:?}");
}

#[test]
fn only_the_join_role_that_failed_goes_again() {
    let (mut core, now) = core_with_bot_access(with_join_roles());
    let first = read_members(&mut core, now);
    assert_eq!(given(&first), [[0; 0]; 0]);
    let jobs = role_jobs(first);
    let answered = core.handle(fails(&jobs[0], JOIN), now);
    assert_eq!(given(&answered), [[EVENTS]]);
    let next = role_jobs(core.handle(line(DEMOTED), now));
    assert!(added(&next, JOIN) && !added(&next, EVENTS), "{next:?}");
}

// A member who took a confirmed join role off keeps it off.
#[test]
fn a_failed_nickname_gives_no_join_role_again() {
    let (mut core, now) = core_with_bot_access(with_join_roles());
    let jobs = role_jobs(read_members(&mut core, now));
    let mut answer = confirmed(&jobs[0]);
    if let Event::MemberSynced {
        outcome: SyncOutcome::Answered { nickname, .. },
        ..
    } = &mut answer
    {
        *nickname = NicknameResult::Failed;
    }
    assert_eq!(given(&core.handle(answer, now)), [[EVENTS, JOIN]]);
    let next = role_jobs(core.handle(line(DEMOTED), now));
    assert!(added(&next, PLAIN), "{next:?}");
    assert!(!added(&next, JOIN) && !added(&next, EVENTS), "{next:?}");
}

#[test]
fn a_join_role_that_failed_to_leave_goes_with_the_next_full_sync() {
    let (mut core, now) = core_with_bot_access(with_join_roles());
    let jobs = role_jobs(read_members(&mut core, now));
    core.handle(Event::RoleJobDone, now);
    core.handle(confirmed(&jobs[0]), now);
    let left = core.handle(line(LEFT), now);
    assert_eq!(given(&left), [[0; 0]; 0]);
    let left = role_jobs(left);
    assert!(removed(&left, EVENTS) && removed(&left, JOIN), "{left:?}");
    assert_eq!(given(&core.handle(fails(&left[0], JOIN), now)), [[JOIN]]);
    let listed = role_jobs(list_without_steve(&mut core, now));
    let again: Vec<Action> = (listed.into_iter())
        .filter(|job| removed(std::slice::from_ref(job), JOIN))
        .collect();
    assert_eq!(again.len(), 1);
    let answered = core.handle(confirmed(&again[0]), now);
    assert_eq!(given(&answered), [[0; 0]]);
}

#[test]
fn a_member_who_leaves_before_the_answer_loses_the_join_roles() {
    let (mut core, now) = core_with_bot_access(with_join_roles());
    let jobs = role_jobs(read_members(&mut core, now));
    let left = role_jobs(core.handle(line(LEFT), now));
    assert!(removed(&left, EVENTS) && removed(&left, JOIN), "{left:?}");
    core.handle(confirmed(&jobs[0]), now);
    assert_eq!(given(&core.handle(confirmed(&left[0]), now)), [[0; 0]]);
}

// The roles went with the member, so the bridge gives them again after a new join.
#[test]
fn a_member_who_left_the_guild_and_the_server_holds_no_join_role() {
    let (mut core, now) = core_with_bot_access(with_join_roles());
    let jobs = role_jobs(read_members(&mut core, now));
    core.handle(confirmed(&jobs[0]), now);
    core.handle(line(LEFT), now);
    let gone = Event::MemberSynced {
        server: Some(SERVER),
        member: role(7),
        in_run: false,
        outcome: SyncOutcome::NotOnServer,
    };
    assert_eq!(given(&core.handle(gone, now)), [[0; 0]]);
    let joined = role_jobs(core.handle(line("[VIP] Steve joined the guild!"), now));
    assert!(added(&joined, JOIN) && added(&joined, MEMBER), "{joined:?}");
}
