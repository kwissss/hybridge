use super::auto_links::{directory_knows, link};
use super::panel::{open, panel_of, panel_press, rows, text};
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
    Action::SyncRoles {
        channel: Some(GUILD_CHANNEL),
        member: id(member),
        add: vec![id(NEW_ROLE)],
        remove: vec![id(OLD_ROLE)],
        nickname: None,
        roles_out_of_reach: Vec::new(),
        in_run: true,
        reason: format!(
            "Linked to {} in Minecraft",
            ["Steve", "Alex", "Bob"][member as usize - 7]
        ),
    }
}

fn syncs(actions: &[Action]) -> Vec<&Action> {
    actions
        .iter()
        .filter(|action| matches!(action, Action::SyncRoles { .. }))
        .collect()
}

// The text of each audit entry, without its footer of the time.
fn entries(actions: &[Action]) -> Vec<String> {
    actions
        .iter()
        .filter_map(|action| match action {
            Action::Audit { card, .. } => {
                let text = card.sections.first()?;
                Some(
                    text.rsplit_once('\n')
                        .map_or(text.clone(), |(entry, _)| entry.into()),
                )
            }
            _ => None,
        })
        .collect()
}

fn answer(member: u64, outcome: SyncOutcome) -> Event {
    Event::MemberSynced {
        member: id(member),
        outcome,
    }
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
    let (next, shown) = answered(&mut core, answer(7, SyncOutcome::Done), now);
    assert_eq!(syncs(&next), [&synced(8)]);
    assert!(text(&shown).contains("Syncing roles… 1 of 3 done."));
    let next = core.handle(answer(8, SyncOutcome::Done), now);
    assert_eq!(syncs(&next), [&synced(9)]);
    let (last, shown) = answered(&mut core, answer(9, SyncOutcome::Done), seconds(now, 3));
    assert!(syncs(&last).is_empty());
    assert_eq!(
        entries(&last),
        ["**Role sync**\nSynced the roles of 3 members."]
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
    core.handle(answer(7, SyncOutcome::NicknameRefused), now);
    core.handle(answer(8, SyncOutcome::NotOnServer), now);
    let (last, shown) = answered(&mut core, answer(9, SyncOutcome::Failed), seconds(now, 3));
    // The roles go before the rename, so Steve counts as synced. The Nicknames page lists the
    // members whom Discord refused to rename, so the summary has no line for him.
    let summary = "Synced the roles of 1 member.\n\
         -# Not on the Discord server: Alex.\n\
         -# Discord didn't take the changes for Bob. The next sync tries again.";
    assert_eq!(entries(&last), [format!("**Role sync**\n{summary}")]);
    assert!(text(&shown).contains(summary), "{}", text(&shown));
}

#[test]
fn stop_ends_the_run_after_the_member_in_flight() {
    let (mut core, now, _) = new_verified_role();
    let stopped = core.handle(panel_press("roles:stop", &[], "b2"), now);
    assert!(syncs(&stopped).is_empty());
    let shown = text(panel_of(&stopped));
    assert!(shown.contains("Stopping after **Steve**…"), "{shown}");
    let last = core.handle(answer(7, SyncOutcome::Done), now);
    assert!(syncs(&last).is_empty());
    let summary = "Stopped. Synced the roles of 1 member.\n\
         -# 2 members not reached keep their old roles until the next sync.";
    assert_eq!(entries(&last), [format!("**Role sync**\n{summary}")]);
}

// The roles that the bridge no longer manages leave the members that the run did not reach at
// the next sync.
#[test]
fn members_not_reached_lose_the_dropped_role_at_the_next_sync() {
    let (mut core, now, _) = new_verified_role();
    core.handle(panel_press("roles:stop", &[], "b2"), now);
    core.handle(answer(7, SyncOutcome::Done), now);
    core.handle(Event::Tick, now);
    let next = feed_online_list(&mut core, now);
    for member in [8, 9] {
        assert!(
            next.contains(&Action::SyncRoles {
                channel: Some(GUILD_CHANNEL),
                member: id(member),
                add: Vec::new(),
                remove: vec![id(OLD_ROLE)],
                nickname: None,
                roles_out_of_reach: Vec::new(),
                in_run: false,
                reason: "Role sync no longer manages this role".into(),
            }),
            "{member}: {next:?}"
        );
    }
}

#[test]
fn a_new_resync_during_a_run_starts_it_over_with_every_member() {
    let (mut core, now, _) = new_verified_role();
    core.handle(answer(7, SyncOutcome::Done), now);
    let again = core.handle(panel_press("set:discord.join_roles", &["5"], "b3"), now);
    // The member in flight answers first, and counts for nothing.
    assert!(syncs(&again).is_empty());
    assert!(text(panel_of(&again)).contains("Syncing roles… 0 of 3 done."));
    let next = core.handle(answer(8, SyncOutcome::Done), now);
    let [Action::SyncRoles { member, remove, .. }] = syncs(&next).as_slice() else {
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
        actions.extend(core.handle(answer(member, SyncOutcome::Done), now));
    }
    assert!(
        !actions
            .iter()
            .any(|action| matches!(action, Action::SyncRoles { in_run: true, .. })),
        "{actions:?}"
    );
    let entries = entries(&actions);
    assert!(
        !entries
            .iter()
            .any(|entry| entry.contains("Synced the roles")),
        "{entries:?}"
    );
}
