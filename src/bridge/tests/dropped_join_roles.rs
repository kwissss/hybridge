use super::accounts::unlink_slash;
use super::leaving_roles::{NEW_VERIFIED, dropped_from, losing, next, only, parts};
use super::panel::{open, panel_press};
use super::player_links::{directory_knows, link};
use super::role_answers::{added, fails, removed};
use super::role_queue::{role_jobs, waiting_removals};
use super::roles::{VERIFIED, manage_roles, read_members, role, synced_settings};
use super::*;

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
