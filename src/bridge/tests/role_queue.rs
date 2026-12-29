use super::accounts::unlink_slash;
use super::player_links::link;
use super::roles::{
    EVENTS, JOIN, MEMBER, OFFICER, PLAIN, VERIFIED, bot_role_at, manage_roles, read_members, role,
    sync, synced_settings,
};
use super::*;

// The role sync queue between the core and the role worker holds 256 jobs.
const QUEUE: usize = 256;

pub(super) fn role_jobs(actions: Vec<Action>) -> Vec<Action> {
    (actions.into_iter())
        .filter(|action| {
            matches!(
                action,
                Action::SyncRoles { .. } | Action::ReadNicknames { .. }
            )
        })
        .collect()
}

// The role jobs that leave the core as this many jobs finish.
pub(super) fn released(core: &mut Core, done: usize, now: Instant) -> Vec<Action> {
    (0..done)
        .flat_map(|_| role_jobs(core.handle(Event::RoleJobDone, now)))
        .collect()
}

pub(super) fn waiting_removals(actions: Vec<Action>) -> Vec<WaitingRemovals> {
    saved_removals(&actions)
}

// The saves of the leaving roles.
pub(super) fn saved_removals(actions: &[Action]) -> Vec<WaitingRemovals> {
    (actions.iter())
        .filter_map(|action| match action {
            Action::Save(Part::WaitingRoleRemovals(waiting)) => Some(waiting.clone()),
            _ => None,
        })
        .collect()
}

fn member_of(action: &Action) -> u64 {
    match action {
        Action::SyncRoles(MemberSync { member, .. }) => member.get(),
        other => panic!("not a role sync: {other:?}"),
    }
}

// 299 linked players outside the guild, with Discord IDs 1001 to 1299, and Steve's link last,
// so one member list syncs more members than the queue holds. The read of the members takes a
// place in it too.
pub(super) fn core_with_many_links(change: impl FnOnce(Settings) -> Settings) -> (Core, Instant) {
    core_with_bot_access({
        let (settings, kept) = synced_settings();
        let mut links: Vec<Link> = (1..=299)
            .map(|n| link(1000 + n, &format!("p{n}")))
            .collect();
        links.push(link(7, "Steve"));
        (change(settings), Kept { links, ..kept })
    })
}

#[test]
fn a_full_role_queue_holds_the_rest_in_the_core_and_a_chat_line_still_relays() {
    let (mut core, now) = core_with_many_links(|settings| settings);
    let synced = role_jobs(read_members(&mut core, now));
    assert_eq!(synced.len(), QUEUE - 1);
    assert_eq!(member_of(&synced[0]), 1001);
    assert_eq!(member_of(&synced[QUEUE - 2]), 1255);

    let relayed = core.handle(line("Guild > [VIP] Steve: hello"), now);
    assert!(
        matches!(
            relayed.as_slice(),
            [Action::Post { post: Post::Chat(ChatPost { channel, .. }), .. }] if *channel == GUILD_CHANNEL
        ),
        "{relayed:?}"
    );

    // Each finished job makes room for one more.
    let next = released(&mut core, 1, now);
    assert_eq!(next.iter().map(member_of).collect::<Vec<_>>(), [1256]);
    let rest: Vec<u64> = released(&mut core, 50, now).iter().map(member_of).collect();
    let mut expected: Vec<u64> = (1257..=1299).collect();
    expected.push(7);
    assert_eq!(rest, expected);
}

// A later sync of a member whose sync still waits joins it, so the queue in the core holds at
// most one sync for each member. The join roles that the first sync gives stay in it.
#[test]
fn a_later_sync_of_a_waiting_member_joins_the_waiting_sync() {
    let (mut core, now) =
        core_with_many_links(|settings| settings.with_join_roles(vec![role(EVENTS), role(JOIN)]));
    read_members(&mut core, now);
    let actions = core.handle(line("[VIP] Steve was demoted from Officer to Member"), now);
    assert_eq!(role_jobs(actions), []);
    let jobs = released(&mut core, 60, now);
    assert_eq!(jobs.len(), 45);
    assert_eq!(
        jobs[44],
        sync(
            &[VERIFIED, MEMBER, EVENTS, JOIN, PLAIN],
            &[OFFICER],
            "Steve is Officer in the guild; Steve is Member in the guild"
        )
    );
}

// Discord takes at most 512 characters in an audit log reason, so the earliest reasons of a
// waiting sync give way to the latest.
#[test]
fn a_waiting_sync_keeps_its_latest_reasons_within_512_characters() {
    let (mut core, now) = core_with_many_links(|settings| settings);
    read_members(&mut core, now);
    for n in 1..=20 {
        let promoted = format!("[VIP] Steve was promoted from Member to Rank{n:02}");
        core.handle(line(&promoted), now);
    }
    let jobs = released(&mut core, 60, now);
    let Some(Action::SyncRoles(MemberSync { reason, .. })) = jobs.last() else {
        panic!("{jobs:?}");
    };
    assert!(reason.chars().count() <= 512, "{reason}");
    assert!(
        reason.ends_with("Steve is Rank19 in the guild; Steve is Rank20 in the guild"),
        "{reason}"
    );
    assert!(!reason.contains("Rank01"), "{reason}");
}

// Steve's rank changes while his sync waits add no job.
#[test]
fn a_member_waits_with_at_most_one_sync() {
    let (mut core, now) =
        core_with_many_links(|settings| settings.with_nickname_exempt_roles(vec![role(EVENTS)]));
    assert_eq!(role_jobs(read_members(&mut core, now)).len(), QUEUE - 1);
    for _ in 0..5 {
        for change in [
            "demoted from Officer to Member",
            "promoted from Member to Officer",
        ] {
            let actions = core.handle(line(&format!("[VIP] Steve was {change}")), now);
            assert_eq!(role_jobs(actions), []);
        }
    }
    let jobs = released(&mut core, 1000, now);
    // 300 links with 1 job each, of which 255 went at once.
    assert_eq!(jobs.len(), 45);
    assert_eq!(member_of(&jobs[44]), 7);
}

#[test]
fn a_waiting_sync_takes_the_exempt_roles_that_an_admin_sets_meanwhile() {
    let (mut core, now) = core_with_many_links(|settings| settings);
    read_members(&mut core, now);
    super::panel::open(&mut core, now);
    let exempt = EVENTS.to_string();
    let press = super::panel::panel_press(
        "set:discord.nickname_exempt_roles",
        &[exempt.as_str()],
        "b1",
    );
    core.handle(press, now);
    let jobs = released(&mut core, 45, now);
    assert_eq!(
        jobs[44],
        keeping_name(
            sync(
                &[VERIFIED, MEMBER, OFFICER],
                &[PLAIN],
                "Steve is Officer in the guild"
            ),
            &[EVENTS]
        )
    );
}

// Discord refuses a role at or above the bot's highest role, also when the bot's role moved down
// while the sync waited.
#[test]
fn a_waiting_sync_leaves_the_roles_that_are_now_above_the_bot() {
    let (mut core, now) = core_with_many_links(|settings| settings);
    read_members(&mut core, now);
    let positions = [(VERIFIED, 5), (MEMBER, 6), (OFFICER, 25), (PLAIN, 30)];
    core.handle(bot_role_at(20, &positions), now);
    let jobs = released(&mut core, 60, now);
    assert_eq!(jobs.len(), 45);
    assert_eq!(
        jobs[44],
        keeping_name(
            sync(&[VERIFIED, MEMBER], &[], "Steve is Officer in the guild"),
            &[OFFICER, PLAIN]
        )
    );
}

#[test]
fn without_manage_roles_a_waiting_sync_changes_no_role() {
    let (mut core, now) = core_with_many_links(|settings| settings);
    read_members(&mut core, now);
    core.handle(manage_roles(false), now);
    let jobs = released(&mut core, 60, now);
    assert_eq!(jobs.len(), 45);
    assert_eq!(jobs[44], sync(&[], &[], "Steve is Officer in the guild"));
    for job in &jobs {
        assert!(
            matches!(job, Action::SyncRoles(sync) if sync.add.is_empty() && sync.remove.is_empty()),
            "{job:?}"
        );
    }
}

// The unlink saved the roles, so the waiting sync that loses them saves nothing more.
#[test]
fn a_waiting_removal_of_an_unlinked_member_waits_for_manage_roles() {
    let (mut core, now) = core_with_many_links(|settings| settings);
    read_members(&mut core, now);
    let unlinked = core.handle(unlink_slash(7, "", &[]), now);
    assert!(
        !(unlinked.iter()).any(|action| matches!(action, Action::SyncRoles { .. })),
        "{unlinked:?}"
    );
    let roles = [VERIFIED, MEMBER, OFFICER, PLAIN].map(role).to_vec();
    assert_eq!(
        waiting_removals(unlinked),
        [WaitingRemovals {
            dropped: Vec::new(),
            members: vec![(role(7), roles.clone(), Some(STEVE))],
        }]
    );
    core.handle(manage_roles(false), now);
    let later: Vec<Action> = (0..60)
        .flat_map(|_| core.handle(Event::RoleJobDone, now))
        .collect();
    assert_eq!(waiting_removals(later), []);

    let granted = role_jobs(core.handle(manage_roles(true), now));
    assert_eq!(
        granted[0],
        Action::SyncRoles(MemberSync {
            server: Some(SERVER),
            member: role(7),
            add: Vec::new(),
            remove: roles,
            nickname: None,
            roles_keeping_name: Vec::new(),
            in_run: false,
            reason: "Unlinked from Steve".into(),
        })
    );
}

// The bridge takes the join roles only once, as the player leaves the guild, so no later sync of
// the linked member takes them.
#[test]
fn a_waiting_removal_of_a_join_role_waits_for_manage_roles() {
    let (mut core, now) =
        core_with_many_links(|settings| settings.with_join_roles(vec![role(EVENTS)]));
    read_members(&mut core, now);
    let left = core.handle(line("[VIP] Steve left the guild!"), now);
    assert_eq!(role_jobs(left), []);
    core.handle(manage_roles(false), now);
    let later: Vec<Action> = (0..60)
        .flat_map(|_| core.handle(Event::RoleJobDone, now))
        .collect();
    assert_eq!(
        waiting_removals(later),
        [WaitingRemovals {
            dropped: Vec::new(),
            members: vec![(role(7), vec![role(EVENTS)], None)],
        }]
    );
}

// Without nickname sync, a sync that may change no role has nothing to do. The queue is empty
// after its 256 jobs finish, so 256 later jobs fit: the first one of the sync run that Manage
// Roles starts, and the syncs of 255 rank changes.
#[test]
fn a_dropped_waiting_sync_takes_no_place_in_the_queue() {
    let (mut core, now) = core_with_many_links(|settings| settings.with_sync_nicknames(false));
    assert_eq!(role_jobs(read_members(&mut core, now)).len(), QUEUE - 1);
    core.handle(manage_roles(false), now);
    assert_eq!(released(&mut core, QUEUE, now), []);
    let run = role_jobs(core.handle(manage_roles(true), now));
    assert_eq!(run.len(), 1);
    let changes = [
        "[VIP] Steve was demoted from Officer to Member",
        "[VIP] Steve was promoted from Member to Officer",
    ];
    let later: usize = (changes.into_iter().cycle())
        .take(QUEUE)
        .map(|change| role_jobs(core.handle(line(change), now)).len())
        .sum();
    assert_eq!(later, QUEUE - 1);
}

#[test]
fn without_manage_nicknames_a_waiting_sync_renames_nobody() {
    let (mut core, now) = core_with_many_links(|settings| settings);
    read_members(&mut core, now);
    let without = bot_access(BotAccess {
        manage_roles: true,
        ..BotAccess::default()
    });
    core.handle(without, now);
    let jobs = released(&mut core, 60, now);
    assert_eq!(jobs.len(), 45);
    for job in &jobs {
        assert!(
            matches!(
                job,
                Action::SyncRoles(MemberSync { nickname: None, add, .. })
                    if !add.is_empty()
            ),
            "{job:?}"
        );
    }
}

// The unlink saved the roles already, and a second removal would name a wrong reason.
#[test]
fn an_unlink_after_the_loss_of_manage_roles_saves_the_roles_of_a_waiting_sync_once() {
    let (mut core, now) = core_with_many_links(|settings| settings);
    read_members(&mut core, now);
    core.handle(manage_roles(false), now);
    let roles = [VERIFIED, MEMBER, OFFICER, PLAIN].map(role).to_vec();
    let unlinked = WaitingRemovals {
        dropped: Vec::new(),
        members: vec![(role(7), roles, Some(STEVE))],
    };
    let saved = waiting_removals(core.handle(unlink_slash(7, "", &[]), now));
    assert_eq!(saved, [unlinked]);
    let later: Vec<Action> = (0..60)
        .flat_map(|_| core.handle(Event::RoleJobDone, now))
        .collect();
    assert_eq!(waiting_removals(later), []);
}

// The bridge gives a join role only once, so one that never went out must not count as given.
#[test]
fn a_join_role_that_a_waiting_sync_could_not_give_goes_with_a_later_sync() {
    let (mut core, now) =
        core_with_many_links(|settings| settings.with_join_roles(vec![role(EVENTS)]));
    read_members(&mut core, now);
    core.handle(manage_roles(false), now);
    let saved: Vec<Action> = (0..60)
        .flat_map(|_| core.handle(Event::RoleJobDone, now))
        .filter(|action| matches!(action, Action::Save(Part::GivenJoinRoles(_))))
        .collect();
    assert_eq!(saved, []);
    // The queue has room again for the syncs that follow.
    released(&mut core, QUEUE, now);
    core.handle(manage_roles(true), now);
    let promoted = "[VIP] Steve was promoted from Member to Officer";
    let synced = role_jobs(core.handle(line(promoted), now));
    assert!(
        matches!(&synced[..], [Action::SyncRoles(sync)] if sync.add.contains(&role(EVENTS))),
        "{synced:?}"
    );
}
