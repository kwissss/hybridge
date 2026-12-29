// A linked member who leaves the Discord server and comes back, which Discord tells only a bot
// with the Server Members intent.
use super::panel::{open, panel_of, panel_press, text};
use super::role_answers::{added, saved_join_roles, with_join_roles};
use super::role_queue::role_jobs;
use super::roles::{EVENTS, JOIN, MEMBER, OFFICER, PLAIN, VERIFIED, read_members, role, sync};
use super::*;

fn joined_server(server: NonZeroU64, member: u64) -> Event {
    Event::JoinedServer {
        server,
        member: role(member),
        username: "steve".into(),
        bot: false,
    }
}

// Steve is an officer in the guild, and Discord gave him all his roles.
fn synced_core() -> (Core, Instant) {
    let (mut core, now) = core_with_bot_access(with_join_roles());
    let jobs = role_jobs(read_members(&mut core, now));
    core.handle(confirmed(&jobs[0]), now);
    (core, now)
}

fn all_roles() -> Action {
    sync(
        &[VERIFIED, MEMBER, OFFICER, EVENTS, JOIN],
        &[PLAIN],
        "Steve is Officer in the guild",
    )
}

#[test]
fn a_linked_guild_member_who_joins_the_server_gets_every_role_and_the_nickname_at_once() {
    let (mut core, now) = synced_core();
    let joined = core.handle(joined_server(SERVER, 7), now);
    assert_eq!(saved_join_roles(&joined), [[]]);
    assert_eq!(role_jobs(joined), [all_roles()]);
    let answered = core.handle(confirmed(&all_roles()), now);
    assert_eq!(
        saved_join_roles(&answered),
        [[(STEVE, role(EVENTS)), (STEVE, role(JOIN))]]
    );
}

#[test]
fn only_a_linked_member_of_the_bridges_server_syncs_after_a_join() {
    for (server, member, syncs) in [(SERVER, 8, 0), (OTHER_SERVER, 7, 0), (SERVER, 7, 1)] {
        let (mut core, now) = synced_core();
        let joined = core.handle(joined_server(server, member), now);
        assert_eq!(saved_join_roles(&joined).len(), syncs, "{server} {member}");
        assert_eq!(role_jobs(joined).len(), syncs, "{server} {member}");
    }
}

#[test]
fn a_linked_member_outside_the_guild_who_joins_the_server_gets_no_join_role() {
    let (mut core, now) = synced_core();
    let left = role_jobs(core.handle(line("[VIP] Steve left the guild!"), now));
    core.handle(confirmed(&left[0]), now);
    let joined = role_jobs(core.handle(joined_server(SERVER, 7), now));
    let outside = sync(
        &[VERIFIED],
        &[MEMBER, OFFICER, PLAIN],
        "Steve isn't in the guild",
    );
    assert_eq!(joined, [outside]);
}

// The member comes back while a sync that found them off the server is still unanswered.
#[test]
fn a_join_during_a_sync_that_gives_a_join_role_still_gives_it() {
    let (mut core, now) = core_with_bot_access(with_join_roles());
    let before = role_jobs(read_members(&mut core, now));
    assert!(added(&before, EVENTS), "{before:?}");
    let joined = role_jobs(core.handle(joined_server(SERVER, 7), now));
    assert_eq!(joined, [all_roles()]);
}

#[test]
fn a_sync_that_finds_the_member_off_the_server_lets_the_next_one_give_the_join_roles() {
    let (mut core, now) = synced_core();
    let demoted = "[VIP] Steve was demoted from Officer to Member";
    let first = role_jobs(core.handle(line(demoted), now));
    assert!(!added(&first, EVENTS), "{first:?}");
    let gone = Event::MemberSynced {
        server: Some(SERVER),
        member: role(7),
        in_run: false,
        outcome: SyncOutcome::NotOnServer,
    };
    assert_eq!(saved_join_roles(&core.handle(gone, now)), [[]]);
    let promoted = "[VIP] Steve was promoted from Member to Officer";
    let next = role_jobs(core.handle(line(promoted), now));
    assert_eq!(next, [all_roles()]);
}

const NEXT_SYNC: &str = "-# A member who rejoins the Discord server gets their roles at the next \
    sync. To give them back at once, turn on the Server Members intent under Bot in the Discord \
    Developer Portal, then restart the bridge.";

#[test]
fn the_role_sync_page_names_the_intent_only_while_the_bridge_runs_without_it() {
    for (intent, shown) in [(None, false), (Some(true), false), (Some(false), true)] {
        let (mut core, now) = synced_core();
        if let Some(intent) = intent {
            core.handle(Event::MembersIntent(intent), now);
        }
        open(&mut core, now);
        let page = core.handle(panel_press("area:roles", &[], "b1"), now);
        let page = text(panel_of(&page));
        assert!(page.contains("## Role sync"), "{page}");
        assert_eq!(page.contains(NEXT_SYNC), shown, "{intent:?}: {page}");
    }
}
