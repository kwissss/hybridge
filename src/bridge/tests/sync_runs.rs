use super::accounts::unlink_slash;
use super::panel::{open, panel_of, panel_press, rows, text};
use super::player_links::{directory_knows, link};
use super::role_queue::waiting_removals;
use super::roles::manage_roles;
use super::*;

const OLD_ROLE: u64 = 31;
const NEW_ROLE: u64 = 32;

fn id(id: u64) -> NonZeroU64 {
    NonZeroU64::new(id).unwrap()
}

// Three linked members, with the verified role set.
fn three_links() -> (Settings, Kept) {
    (
        settings().with_verified_role(Some(id(OLD_ROLE))),
        Kept {
            links: vec![link(7, "Steve"), link(8, "Alex"), link(9, "Bob")],
            player_names: directory_knows(&["Steve", "Alex", "Bob"]),
            ..Kept::default()
        },
    )
}

fn synced(member: u64) -> Action {
    Action::SyncRoles(MemberSync {
        server: Some(SERVER),
        member: id(member),
        add: vec![id(NEW_ROLE)],
        remove: vec![id(OLD_ROLE)],
        nickname: None,
        roles_keeping_name: Vec::new(),
        in_run: true,
        reason: format!(
            "Linked to {} in Minecraft",
            ["Steve", "Alex", "Bob"][member as usize - 7]
        ),
    })
}

fn syncs(actions: &[Action]) -> Vec<&Action> {
    actions
        .iter()
        .filter(|action| matches!(action, Action::SyncRoles { .. }))
        .collect()
}

// The entry about the end of a run in the tests of three links.
fn run_ended(header: &str, color: u32, facts: &[(&str, &str)], at: u64) -> Action {
    log_entry("🎭", header, color, None, facts, at)
}

fn entries(actions: &[Action]) -> Vec<&Action> {
    (actions.iter())
        .filter(|action| matches!(action, Action::Audit { .. }))
        .collect()
}

// The answer to the sync that gives the new role and takes the old one.
fn answer(member: u64, result: RoleResult) -> Event {
    role_answer(&synced(member), |_| result)
}

// The admin sets a new verified role on the Role sync page, which starts a sync run.
// Role removals that wait for the next sync go only once Discord sent the bot's access.
fn new_verified_role() -> (Core, Instant, Vec<Action>) {
    let (mut core, now) = connected_core_with(three_links());
    core.handle(super::roles::manage_roles(true), now);
    open(&mut core, now);
    core.handle(panel_press("area:roles", &[], "b0"), now);
    let actions = core.handle(
        panel_press("set:discord.verified_role", &[&NEW_ROLE.to_string()], "b1"),
        now,
    );
    (core, now, actions)
}

// The panel's edit after the answer, which redraws an open panel at most every 2 seconds.
fn answered(core: &mut Core, event: Event, at: Instant) -> (Vec<Action>, Panel) {
    let actions = core.handle(event, at);
    let panel = actions
        .iter()
        .find_map(|action| match action {
            Action::EditPanel { panel, .. } => Some(panel.clone()),
            _ => None,
        })
        .unwrap_or_else(|| panic!("no edit: {actions:?}"));
    (actions, panel)
}

fn seconds(now: Instant, count: u64) -> Instant {
    now + Duration::from_secs(count)
}

#[test]
fn a_bulk_resync_goes_one_member_at_a_time_and_shows_its_progress() {
    let (mut core, now, actions) = new_verified_role();
    assert_eq!(syncs(&actions), [&synced(7)]);
    let shown = text(panel_of(&actions));
    assert!(shown.contains("Syncing roles… 0 of 3 done."), "{shown}");
    assert!(rows(panel_of(&actions)).contains(&vec!["Stop"]), "{shown}");
    assert_eq!(entries(&actions).len(), 1, "only the setting's entry");
    let (next, shown) = answered(&mut core, answer(7, RoleResult::Done), now);
    assert_eq!(syncs(&next), [&synced(8)]);
    assert!(text(&shown).contains("Syncing roles… 1 of 3 done."));
    let next = core.handle(answer(8, RoleResult::Done), now);
    assert_eq!(syncs(&next), [&synced(9)]);
    let (last, shown) = answered(&mut core, answer(9, RoleResult::Done), seconds(now, 3));
    assert!(syncs(&last).is_empty());
    assert_eq!(
        entries(&last),
        [&run_ended(
            "Role sync finished",
            GREEN,
            &[("Members checked", "3")],
            5
        )]
    );
    assert!(
        text(&shown).contains("Synced the roles of 3 members."),
        "{}",
        text(&shown)
    );
    assert!(!rows(&shown).contains(&vec!["Stop"]));
    let reopened = core.handle(panel_press("area:roles", &[], "b9"), seconds(now, 4));
    assert!(!text(panel_of(&reopened)).contains("Synced the roles"));
}

#[test]
fn the_summary_names_the_members_that_failed_and_why() {
    let (mut core, now, _) = new_verified_role();
    core.handle(super::renamed(id(7), true, NicknameResult::Refused), now);
    let alex = Event::MemberSynced {
        server: Some(SERVER),
        member: id(8),
        in_run: true,
        outcome: SyncOutcome::NotOnServer,
    };
    core.handle(alex, now);
    let (last, shown) = answered(&mut core, answer(9, RoleResult::Failed), seconds(now, 3));
    // The roles go before the rename, so Steve counts as synced. The Nicknames page lists the
    // members whom Discord refused to rename, so the summary has no line for him.
    let summary = "Synced the roles of 1 member.\n\
         -# Not on the Discord server: Alex.\n\
         -# Discord didn't take the changes for Bob. The next sync tries again.";
    let facts = [
        ("Members checked", "3"),
        ("Not on the server", "Alex"),
        ("Not changed", "Bob"),
    ];
    assert_eq!(
        entries(&last),
        [&run_ended("Role sync finished", YELLOW, &facts, 5)]
    );
    assert!(text(&shown).contains(summary), "{}", text(&shown));
}

#[test]
fn the_summary_names_ten_members_and_counts_the_others() {
    let players: Vec<String> = (1..=11).map(|count| format!("Player{count}")).collect();
    let ten = "Player1, Player2, Player3, Player4, Player5, Player6, Player7, Player8, Player9, \
         Player10";
    for (count, names) in [(10, ten.to_string()), (11, format!("{ten}, and 1 more"))] {
        let players: Vec<&str> = players[..count].iter().map(String::as_str).collect();
        let (settings, kept) = three_links();
        let kept = Kept {
            links: (101..)
                .zip(&players)
                .map(|(member, player)| link(member, player))
                .collect(),
            player_names: directory_knows(&players),
            ..kept
        };
        let (mut core, now) = core_with_bot_access((settings, kept));
        open(&mut core, now);
        core.handle(
            panel_press("set:discord.verified_role", &[&NEW_ROLE.to_string()], "b1"),
            now,
        );
        let mut last = Vec::new();
        for member in (101..).take(count) {
            let gone = Event::MemberSynced {
                server: Some(SERVER),
                member: id(member),
                in_run: true,
                outcome: SyncOutcome::NotOnServer,
            };
            last = core.handle(gone, now);
        }
        assert_eq!(
            entries(&last),
            [&run_ended(
                "Role sync finished",
                YELLOW,
                &[
                    ("Members checked", &count.to_string()),
                    ("Not on the server", &names)
                ],
                2
            )]
        );
    }
}

#[test]
fn a_member_who_unlinks_before_their_turn_leaves_the_total() {
    let (mut core, now, _) = new_verified_role();
    core.handle(unlink_slash(8, "", &[]), now);
    let (next, shown) = answered(&mut core, answer(7, RoleResult::Done), seconds(now, 3));
    assert_eq!(syncs(&next), [&synced(9)]);
    let shown = text(&shown);
    assert!(shown.contains("Syncing roles… 1 of 2 done."), "{shown}");
}

// The next sync does not send a refused role again, so the summary does not say so.
#[test]
fn the_summary_names_a_refused_role_as_refused() {
    let (mut core, now, _) = new_verified_role();
    let refused = |member| {
        role_answer(&synced(member), |role| match role {
            OLD_ROLE => RoleResult::Refused,
            _ => RoleResult::Done,
        })
    };
    core.handle(refused(7), now);
    core.handle(refused(8), now);
    let last = core.handle(answer(9, RoleResult::Done), now);
    let facts = [
        ("Members checked", "3"),
        (
            "Refused by Discord",
            "<@&31> for <@7> (Steve)\n<@&31> for <@8> (Alex)",
        ),
        ("What to do", "Change these roles by hand."),
    ];
    assert_eq!(
        entries(&last),
        [&run_ended("Role sync finished", YELLOW, &facts, 2)]
    );
}

// The new run sends no request for the refused role, so its own summary cannot name it.
#[test]
fn a_run_that_starts_over_names_the_role_that_was_refused_before() {
    let (mut core, now, _) = new_verified_role();
    let refused = role_answer(&synced(7), |role| match role {
        OLD_ROLE => RoleResult::Refused,
        _ => RoleResult::Done,
    });
    core.handle(refused, now);
    let again = core.handle(panel_press("set:discord.join_roles", &["5"], "b3"), now);
    let facts = [
        ("Members checked", "1"),
        ("Refused by Discord", "<@&31> for <@7> (Steve)"),
        ("What to do", "Change these roles by hand."),
    ];
    assert_eq!(
        entries(&again)[1..],
        [&run_ended("Role sync stopped", YELLOW, &facts, 2)]
    );
}

#[test]
fn stop_ends_the_run_after_the_member_in_flight() {
    let (mut core, now, _) = new_verified_role();
    let stopped = core.handle(panel_press("roles:stop", &[], "b2"), now);
    assert!(syncs(&stopped).is_empty());
    let shown = text(panel_of(&stopped));
    assert!(shown.contains("Stopping after **Steve**…"), "{shown}");
    let (last, shown) = answered(&mut core, answer(7, RoleResult::Done), seconds(now, 3));
    assert!(syncs(&last).is_empty());
    let facts = [("Members checked", "1"), ("Not reached", "2")];
    assert_eq!(
        entries(&last),
        [&run_ended("Role sync stopped", YELLOW, &facts, 5)]
    );
    let summary = "Stopped. Synced the roles of 1 member.\n\
         -# 2 members not reached keep their old roles until the next sync.";
    assert!(text(&shown).contains(summary), "{}", text(&shown));
}

// The roles that the bridge no longer manages leave the members that the run did not reach at
// the next sync.
#[test]
fn members_not_reached_lose_the_dropped_role_at_the_next_sync() {
    let (mut core, now, _) = new_verified_role();
    core.handle(panel_press("roles:stop", &[], "b2"), now);
    core.handle(answer(7, RoleResult::Done), now);
    core.handle(Event::Tick, now);
    let next = feed_online_list(&mut core, now);
    for member in [8, 9] {
        assert!(
            next.contains(&Action::SyncRoles(MemberSync {
                server: Some(SERVER),
                member: id(member),
                add: Vec::new(),
                remove: vec![id(OLD_ROLE)],
                nickname: None,
                roles_keeping_name: Vec::new(),
                in_run: false,
                reason: "Role sync no longer manages this role".into(),
            })),
            "{member}: {next:?}"
        );
    }
}

#[test]
fn a_new_resync_during_a_run_starts_it_over_with_every_member() {
    let (mut core, now, _) = new_verified_role();
    core.handle(answer(7, RoleResult::Done), now);
    let again = core.handle(panel_press("set:discord.join_roles", &["5"], "b3"), now);
    // The member in flight answers first, and counts for nothing.
    assert!(syncs(&again).is_empty());
    assert!(text(panel_of(&again)).contains("Syncing roles… 0 of 3 done."));
    let next = core.handle(answer(8, RoleResult::Done), now);
    let [Action::SyncRoles(MemberSync { member, remove, .. })] = syncs(&next).as_slice() else {
        panic!("{next:?}");
    };
    assert_eq!((member.get(), remove.as_slice()), (7, &[id(OLD_ROLE)][..]));
}

// Without Manage Roles, a new role can't change any member's roles, so no sync run starts and
// no summary says that it synced them.
#[test]
fn without_manage_roles_a_role_change_starts_no_sync_run() {
    let (mut core, now) = connected_core_with(three_links());
    core.handle(super::roles::manage_roles(false), now);
    open(&mut core, now);
    core.handle(panel_press("area:roles", &[], "b0"), now);
    let mut actions = core.handle(
        panel_press("set:discord.verified_role", &[&NEW_ROLE.to_string()], "b1"),
        now,
    );
    for member in [7, 8, 9] {
        actions.extend(core.handle(answer(member, RoleResult::Done), now));
    }
    assert!(
        !actions
            .iter()
            .any(|action| matches!(action, Action::SyncRoles(MemberSync { in_run: true, .. }))),
        "{actions:?}"
    );
    assert_eq!(
        entry_texts(&actions).len(),
        1,
        "only the setting's entry: {actions:?}"
    );
}

fn dropped(roles: &[u64]) -> WaitingRemovals {
    WaitingRemovals {
        dropped: roles.iter().map(|&role| id(role)).collect(),
        members: Vec::new(),
    }
}

pub(super) fn takes(actions: &[Action], role: u64) -> Vec<u64> {
    syncs(actions)
        .into_iter()
        .filter_map(|action| match action {
            Action::SyncRoles(MemberSync { member, remove, .. }) if remove.contains(&id(role)) => {
                Some(member.get())
            }
            _ => None,
        })
        .collect()
}

// A crash gives the bridge no time to save, so the dropped role is saved before any member
// loses it.
#[test]
fn a_run_saves_its_dropped_role_before_the_first_role_job_and_clears_it_at_the_end() {
    let (mut core, now, started) = new_verified_role();
    let saved = Action::Save(Part::WaitingRoleRemovals(dropped(&[OLD_ROLE])));
    let place = |wanted: &Action| started.iter().position(|action| action == wanted);
    let (save, job) = (place(&saved), place(&synced(7)));
    assert!(save.is_some() && save < job, "{started:?}");
    let mut during = core.handle(answer(7, RoleResult::Done), now);
    during.extend(core.handle(answer(8, RoleResult::Done), now));
    assert_eq!(waiting_removals(during), []);
    let ended = core.handle(answer(9, RoleResult::Done), now);
    assert_eq!(waiting_removals(ended), [WaitingRemovals::default()]);
}

#[test]
fn a_restart_during_a_run_takes_the_dropped_role_at_the_first_full_sync() {
    let (_, _, started) = new_verified_role();
    let [saved] = &waiting_removals(started)[..] else {
        panic!("no single save of the dropped role");
    };
    let (settings, kept) = three_links();
    let (mut core, now) = connected_core_with((
        settings.with_verified_role(Some(id(NEW_ROLE))),
        Kept {
            waiting_role_removals: saved.clone(),
            ..kept
        },
    ));
    let mut actions = core.handle(manage_roles(true), now);
    for member in [7, 8, 9] {
        actions.extend(core.handle(answer(member, RoleResult::Done), now));
    }
    assert_eq!(takes(&actions, OLD_ROLE), [7, 8, 9]);
    assert_eq!(waiting_removals(actions), [WaitingRemovals::default()]);
}

#[test]
fn an_access_or_a_member_list_during_a_run_sends_no_dropped_role_again() {
    let (mut core, now, started) = new_verified_role();
    assert_eq!(takes(&started, OLD_ROLE), [7]);
    let mut during = core.handle(manage_roles(true), now);
    during.extend(super::roles::read_members(&mut core, now));
    assert_eq!(takes(&during, OLD_ROLE), [0; 0]);
    assert_eq!(waiting_removals(during), []);
    let next = core.handle(answer(7, RoleResult::Done), now);
    assert_eq!(takes(&next, OLD_ROLE), [8]);
}

#[test]
fn a_run_that_starts_over_saves_only_newly_dropped_roles() {
    let (mut core, now, _) = new_verified_role();
    let none = core.handle(panel_press("set:discord.join_roles", &["5"], "b2"), now);
    assert_eq!(waiting_removals(none), []);
    let more = core.handle(panel_press("set:discord.verified_role", &["33"], "b3"), now);
    assert_eq!(waiting_removals(more), [dropped(&[OLD_ROLE, NEW_ROLE])]);
}

#[test]
fn a_run_that_drops_no_role_saves_no_waiting_removal() {
    let (mut core, now) = core_with_bot_access(three_links());
    open(&mut core, now);
    let mut actions = core.handle(panel_press("set:discord.join_roles", &["5"], "b1"), now);
    assert_eq!(syncs(&actions).len(), 1, "{actions:?}");
    for member in [7, 8, 9] {
        actions.extend(core.handle(answer(member, RoleResult::Done), now));
    }
    assert_eq!(waiting_removals(actions), []);
}

// The bridge has read no member list, so it does not know yet who should have the role.
#[test]
fn a_dropped_role_that_the_admin_sets_again_during_the_run_stays() {
    let (settings, kept) = three_links();
    let settings = settings
        .with_verified_role(None)
        .with_guild_member_roles(vec![id(OLD_ROLE)]);
    let (mut core, now) = core_with_bot_access((settings, kept));
    open(&mut core, now);
    let set = |role: u64, press: &str| {
        panel_press(
            "set:discord.guild_member_roles",
            &[&role.to_string()],
            press,
        )
    };
    let started = core.handle(set(NEW_ROLE, "b1"), now);
    assert_eq!(takes(&started, OLD_ROLE), [7]);
    let again = core.handle(set(OLD_ROLE, "b2"), now);
    assert_eq!(takes(&again, OLD_ROLE), [0; 0]);
    let mut later = Vec::new();
    for member in [7, 7, 8, 9] {
        later.extend(core.handle(answer(member, RoleResult::Done), now));
    }
    assert_eq!(takes(&later, NEW_ROLE), [7, 8, 9]);
    assert_eq!(takes(&later, OLD_ROLE), [0; 0]);
    assert_eq!(waiting_removals(again), [dropped(&[NEW_ROLE])]);
}
