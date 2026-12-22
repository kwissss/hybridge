use super::accounts::{forcelink, unlink_slash};
use super::panel::{open, panel_press};
use super::role_answers::{list_without_steve, removed};
use super::role_queue::role_jobs;
use super::roles::{
    JOIN, MEMBER, OFFICER, PLAIN, VERIFIED, bot_role_at, read_members, role, synced_settings,
};
use super::*;

const POSITIONS: [(u64, i64); 5] = [
    (VERIFIED, 5),
    (MEMBER, 6),
    (OFFICER, 7),
    (PLAIN, 8),
    (JOIN, 9),
];

// Discord refuses the officer role and changes the others.
fn refuses_officer(job: &Action) -> Event {
    role_answer(job, |role| match role {
        OFFICER => RoleResult::Refused,
        _ => RoleResult::Done,
    })
}

fn alerts(actions: &[Action]) -> Vec<&Action> {
    (actions.iter())
        .filter(|action| matches!(action, Action::Alert { .. }))
        .collect()
}

fn refused_alert() -> Action {
    alert(
        AlertKind::RoleNotTaken,
        "Discord refused to take <@&33> from <@7>. Remove it by hand.",
        YELLOW,
    )
}

// Steve unlinked, and Discord refused to take the officer role from him.
fn after_a_refusal() -> (Core, Instant, Vec<Action>) {
    let (mut core, now) = connected_core_with(synced_settings());
    core.handle(bot_role_at(20, &POSITIONS), now);
    let listed = role_jobs(read_members(&mut core, now));
    core.handle(confirmed(&listed[0]), now);
    let unlinked = role_jobs(core.handle(unlink_slash(7, "", &[]), now));
    let answered = core.handle(refuses_officer(&unlinked[0]), now);
    (core, now, answered)
}

#[test]
fn a_refused_removal_goes_again_after_the_bots_highest_role_moves() {
    let (mut core, now, _) = after_a_refusal();
    let access = core.handle(bot_role_at(20, &POSITIONS), now);
    assert_eq!(role_jobs(access), []);
    let listed = role_jobs(list_without_steve(&mut core, now));
    assert_eq!(listed, []);
    let moved = role_jobs(core.handle(bot_role_at(21, &POSITIONS), now));
    assert!(removed(&moved, OFFICER), "{moved:?}");
}

#[test]
fn a_refused_removal_goes_again_after_that_role_moves() {
    let (mut core, now, _) = after_a_refusal();
    let mut positions = POSITIONS;
    positions[0].1 = 4;
    let other = core.handle(bot_role_at(20, &positions), now);
    assert_eq!(role_jobs(other), []);
    positions[2].1 = 3;
    let moved = role_jobs(core.handle(bot_role_at(20, &positions), now));
    assert!(removed(&moved, OFFICER), "{moved:?}");
}

#[test]
fn a_refused_removal_posts_one_alert_for_each_try() {
    let (mut core, now, answered) = after_a_refusal();
    assert_eq!(alerts(&answered), [&refused_alert()]);
    let same = core.handle(bot_role_at(20, &POSITIONS), now);
    assert_eq!(alerts(&same), [] as [&Action; 0]);
    let moved = role_jobs(core.handle(bot_role_at(21, &POSITIONS), now));
    let again = core.handle(refuses_officer(&moved[0]), now);
    assert_eq!(alerts(&again), [&refused_alert()]);
}

#[test]
fn a_temporary_failure_posts_no_alert() {
    let (mut core, now) = core_with_bot_access(synced_settings());
    let unlinked = role_jobs(core.handle(unlink_slash(7, "", &[]), now));
    let failed = role_answer(&unlinked[0], |_| RoleResult::Failed);
    assert_eq!(alerts(&core.handle(failed, now)), [] as [&Action; 0]);
}

// The summary of the run names the refused role.
#[test]
fn a_refused_removal_in_a_run_posts_no_alert() {
    let (mut core, now) = connected_core_with(synced_settings());
    core.handle(bot_role_at(20, &POSITIONS), now);
    open(&mut core, now);
    let press = panel_press("set:discord.verified_role", &[], "b1");
    let run = role_jobs(core.handle(press, now));
    let refused = role_answer(&run[0], |role| match role {
        VERIFIED => RoleResult::Refused,
        _ => RoleResult::Done,
    });
    let ended = core.handle(refused, now);
    assert_eq!(alerts(&ended), [] as [&Action; 0]);
    assert!(
        format!("{ended:?}").contains("Discord refused to change <@&31> for Steve."),
        "{ended:?}"
    );
}

// The new run leaves this answer out of its summary.
#[test]
fn a_refused_removal_of_a_run_that_starts_over_posts_an_alert() {
    let (mut core, now) = connected_core_with(synced_settings());
    core.handle(bot_role_at(20, &POSITIONS), now);
    open(&mut core, now);
    let press = panel_press("set:discord.verified_role", &[], "b1");
    let run = role_jobs(core.handle(press, now));
    core.handle(panel_press("set:discord.join_roles", &["35"], "b2"), now);
    let refused = role_answer(&run[0], |role| match role {
        VERIFIED => RoleResult::Refused,
        _ => RoleResult::Done,
    });
    let alert = alert(
        AlertKind::RoleNotTaken,
        "Discord refused to take <@&31> from <@7>. Remove it by hand.",
        YELLOW,
    );
    assert_eq!(alerts(&core.handle(refused, now)), [&alert]);
}

// The role goes no second time when Steve unlinks again, so this alert is the only notice.
#[test]
fn a_refused_removal_of_a_member_who_linked_again_posts_an_alert() {
    let (mut core, now) = connected_core_with(synced_settings());
    core.handle(bot_role_at(20, &POSITIONS), now);
    let listed = role_jobs(read_members(&mut core, now));
    core.handle(confirmed(&listed[0]), now);
    let unlinked = role_jobs(core.handle(unlink_slash(7, "", &[]), now));
    core.handle(forcelink(3, &[ADMIN_ROLE], "7", "Steve"), now);
    let answered = core.handle(refuses_officer(&unlinked[0]), now);
    assert_eq!(alerts(&answered), [&refused_alert()]);
}

#[test]
fn a_refused_join_role_goes_again_only_after_the_bots_role_moves() {
    let (settings, kept) = synced_settings();
    let settings = settings.with_join_roles(vec![role(JOIN)]);
    let (mut core, now) = connected_core_with((settings, kept));
    core.handle(bot_role_at(20, &POSITIONS), now);
    let gives = |jobs: &[Action]| {
        (jobs.iter())
            .any(|job| matches!(job, Action::SyncRoles { add, .. } if add.contains(&role(JOIN))))
    };
    let listed = role_jobs(read_members(&mut core, now));
    assert!(gives(&listed), "{listed:?}");
    let refused = role_answer(&listed[0], |role| match role {
        JOIN => RoleResult::Refused,
        _ => RoleResult::Done,
    });
    // A role that was only not given needs no hand.
    assert_eq!(alerts(&core.handle(refused, now)), [] as [&Action; 0]);
    let demoted = "[VIP] Steve was demoted from Officer to Member";
    let next = role_jobs(core.handle(line(demoted), now));
    assert!(!next.is_empty() && !gives(&next), "{next:?}");
    core.handle(bot_role_at(21, &POSITIONS), now);
    let promoted = "[VIP] Steve was promoted from Member to Officer";
    let next = role_jobs(core.handle(line(promoted), now));
    assert!(gives(&next), "{next:?}");
}

#[test]
fn a_removal_that_failed_and_then_was_refused_goes_again_after_the_bots_role_moves() {
    let (mut core, now) = connected_core_with(synced_settings());
    core.handle(bot_role_at(20, &POSITIONS), now);
    let listed = role_jobs(read_members(&mut core, now));
    core.handle(confirmed(&listed[0]), now);
    let unlinked = role_jobs(core.handle(unlink_slash(7, "", &[]), now));
    let failed = role_answer(&unlinked[0], |_| RoleResult::Failed);
    core.handle(failed, now);
    let again = role_jobs(list_without_steve(&mut core, now));
    core.handle(refuses_officer(&again[0]), now);
    let moved = role_jobs(core.handle(bot_role_at(21, &POSITIONS), now));
    assert!(removed(&moved, OFFICER), "{moved:?}");
}
